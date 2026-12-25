//! The text of a scene or resource file (.tscn, .tres) as its sections, and back.

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub body: Vec<String>,
}

impl Section {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == key).map(|a| a.1.as_str())
    }
    pub fn unquoted(&self, key: &str) -> Option<String> {
        self.attr(key).map(unquote)
    }
    pub fn set_attr(&mut self, key: &str, value: &str) {
        if let Some(a) = self.attrs.iter_mut().find(|a| a.0 == key) {
            a.1 = value.to_string();
        } else {
            self.attrs.push((key.to_string(), value.to_string()));
        }
    }
    pub fn remove_attr(&mut self, key: &str) {
        self.attrs.retain(|a| a.0 != key);
    }
}

pub fn unquote(v: &str) -> String {
    let t = v.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\")
    } else {
        t.to_string()
    }
}

fn is_header(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('[') else { return false };
    ["gd_scene", "gd_resource", "ext_resource", "sub_resource", "node", "connection", "editable", "resource"]
        .iter()
        .any(|t| rest.starts_with(t) && rest[t.len()..].starts_with([' ', ']']))
}

fn parse_header(line: &str) -> Option<(String, Vec<(String, String)>)> {
    let inner = line.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut chars = inner.chars().peekable();
    let mut tag = String::new();
    while let Some(&c) = chars.peek() {
        if c == ' ' {
            break;
        }
        tag.push(c);
        chars.next();
    }
    let mut attrs = vec![];
    loop {
        while chars.peek() == Some(&' ') {
            chars.next();
        }
        if chars.peek().is_none() {
            break;
        }
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' {
                break;
            }
            key.push(c);
            chars.next();
        }
        if chars.next() != Some('=') {
            break;
        }
        let mut val = String::new();
        let (mut depth, mut inq) = (0i32, false);
        while let Some(&c) = chars.peek() {
            if inq {
                val.push(c);
                chars.next();
                if c == '\\' {
                    if let Some(n) = chars.next() {
                        val.push(n);
                    }
                } else if c == '"' {
                    inq = false;
                }
                continue;
            }
            if c == '"' {
                inq = true;
            } else if c == '(' || c == '[' || c == '{' {
                depth += 1;
            } else if c == ')' || c == ']' || c == '}' {
                depth -= 1;
            } else if c == ' ' && depth <= 0 {
                break;
            }
            val.push(c);
            chars.next();
        }
        attrs.push((key, val));
    }
    Some((tag, attrs))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub sections: Vec<Section>,
    pub preamble: Vec<String>,
}

pub fn parse_tscn(text: &str) -> Doc {
    let (doc, balanced) = parse_tscn_with(text, true);
    if balanced { doc } else { parse_tscn_with(text, false).0 }
}

fn parse_tscn_with(text: &str, track_strings: bool) -> (Doc, bool) {
    let mut doc = Doc { sections: vec![], preamble: vec![] };
    let mut in_string = false;
    for line in text.lines() {
        let was_in_string = in_string;
        let mut escaped = false;
        for c in line.chars() {
            if escaped {
                escaped = false;
            } else if c == '\\' && in_string {
                escaped = true;
            } else if c == '"' {
                in_string = !in_string;
            }
        }
        if !(track_strings && was_in_string) && is_header(line) {
            if let Some((tag, attrs)) = parse_header(line) {
                doc.sections.push(Section { tag, attrs, body: vec![] });
                continue;
            }
        }
        match doc.sections.last_mut() {
            Some(s) => s.body.push(line.to_string()),
            None => doc.preamble.push(line.to_string()),
        }
    }
    (doc, !in_string)
}

pub fn to_text(doc: &Doc) -> String {
    let mut out = String::new();
    for l in &doc.preamble {
        out.push_str(l);
        out.push('\n');
    }
    for s in &doc.sections {
        out.push('[');
        out.push_str(&s.tag);
        for (k, v) in &s.attrs {
            out.push(' ');
            out.push_str(k);
            out.push('=');
            out.push_str(v);
        }
        out.push_str("]\n");
        let mut body = s.body.clone();
        while body.last().is_some_and(|l| l.trim().is_empty()) {
            body.pop();
        }
        for l in &body {
            out.push_str(l);
            out.push('\n');
        }
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

pub fn node_path(parent: Option<&str>, name: &str) -> String {
    match parent {
        None => ".".into(),
        Some(".") => name.to_string(),
        Some(p) => format!("{p}/{name}"),
    }
}
