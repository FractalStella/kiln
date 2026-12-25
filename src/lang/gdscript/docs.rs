use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

// ---------------------------------------------------------------- model
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Method,
    Property,
    Signal,
    Constant,
    Constructor,
    Operator,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Godot,
    Kiln,
    Project,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arg {
    pub name: String,
    pub ty: String,
    pub default: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub name: String,
    pub kind: Kind,
    pub args: Vec<Arg>,
    pub ret: String,
    pub ty: String,
    pub default: String,
    pub q: String,
    pub doc: String,
    pub line: u32,
    pub group: String,
    pub deprecated: String,
}

#[derive(Clone, Debug)]
pub struct ClassDoc {
    pub name: String,
    pub inherits: String,
    pub brief: String,
    pub desc: String,
    pub members: Vec<Member>,
    pub tutorials: Vec<(String, String)>,
    pub origin: Origin,
    pub file: String,
}

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub id: String,
    pub group: String,
    pub title: String,
    pub aliases: Vec<String>,
    pub sig: String,
    pub summary: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Class(String),
    Member(String, String),
    Entry(String),
    /// A word of the Ember language (`lang::dot_ember::help`).
    Word(String),
    Url(String),
}

impl Member {
    pub fn signature(&self) -> String {
        let args = self
            .args
            .iter()
            .map(|a| {
                let mut s = a.name.clone();
                if !a.ty.is_empty() {
                    s.push_str(": ");
                    s.push_str(&a.ty);
                }
                if !a.default.is_empty() {
                    s.push_str(" = ");
                    s.push_str(&a.default);
                }
                s
            })
            .collect::<Vec<_>>()
            .join(", ");
        match self.kind {
            Kind::Method | Kind::Operator => format!(
                "{}({}){}",
                self.name,
                args,
                if self.ret.is_empty() || self.ret == "void" { String::new() } else { format!(" -> {}", self.ret) }
            ),
            Kind::Constructor => format!("{}({})", self.ret, args),
            Kind::Signal => format!("signal {}({})", self.name, args),
            Kind::Property => {
                if self.ty.is_empty() {
                    self.name.clone()
                } else {
                    format!("{}: {}", self.name, self.ty)
                }
            }
            Kind::Constant => {
                if self.default.is_empty() {
                    self.name.clone()
                } else {
                    format!("{} = {}", self.name, self.default)
                }
            }
        }
    }
}

pub struct Docs {
    pub classes: HashMap<String, ClassDoc>,
    pub entries: Vec<Entry>,
    by_id: HashMap<String, usize>,
}

// ---------------------------------------------------------------- loading
#[derive(Deserialize, Default)]
#[serde(default)]
struct JArg(String, String, String);
#[derive(Deserialize, Default)]
#[serde(default)]
struct JMethod {
    n: String,
    r: String,
    a: Vec<JArg>,
    q: String,
    d: String,
    x: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct JProp {
    n: String,
    t: String,
    v: String,
    e: String,
    d: String,
    x: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct JSig {
    n: String,
    a: Vec<JArg>,
    d: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct JConst {
    n: String,
    v: String,
    e: String,
    d: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct JClass {
    i: String,
    b: String,
    d: String,
    m: Vec<JMethod>,
    p: Vec<JProp>,
    s: Vec<JSig>,
    k: Vec<JConst>,
    c: Vec<JMethod>,
    o: Vec<JMethod>,
    t: Vec<(String, String)>,
}

fn args(a: Vec<JArg>) -> Vec<Arg> {
    a.into_iter().map(|x| Arg { name: x.0, ty: x.1, default: x.2 }).collect()
}
fn mem(name: String, kind: Kind) -> Member {
    Member {
        name,
        kind,
        args: vec![],
        ret: String::new(),
        ty: String::new(),
        default: String::new(),
        q: String::new(),
        doc: String::new(),
        line: 0,
        group: String::new(),
        deprecated: String::new(),
    }
}

fn godot_classes() -> HashMap<String, ClassDoc> {
    let mut raw = Vec::new();
    let _ =
        flate2::read::GzDecoder::new(&include_bytes!(concat!(env!("OUT_DIR"), "/godot_api/godot_docs.json.gz"))[..]).read_to_end(&mut raw);
    let parsed: HashMap<String, JClass> = serde_json::from_slice(&raw).unwrap_or_default();
    let mut out = HashMap::new();
    for (name, c) in parsed {
        let mut members = vec![];
        for p in c.p {
            let mut m = mem(p.n, Kind::Property);
            m.ty = p.t;
            m.default = p.v;
            m.doc = p.d;
            m.group = p.e;
            m.deprecated = p.x;
            members.push(m);
        }
        for x in c.m {
            let mut m = mem(x.n, Kind::Method);
            m.args = args(x.a);
            m.ret = x.r;
            m.q = x.q;
            m.doc = x.d;
            m.deprecated = x.x;
            members.push(m);
        }
        for x in c.s {
            let mut m = mem(x.n, Kind::Signal);
            m.args = args(x.a);
            m.doc = x.d;
            members.push(m);
        }
        for x in c.k {
            let mut m = mem(x.n, Kind::Constant);
            m.default = x.v;
            m.group = x.e;
            m.doc = x.d;
            members.push(m);
        }
        for x in c.c {
            let mut m = mem(x.n, Kind::Constructor);
            m.args = args(x.a);
            m.ret = name.clone();
            m.doc = x.d;
            members.push(m);
        }
        for x in c.o {
            let mut m = mem(x.n, Kind::Operator);
            m.args = args(x.a);
            m.ret = x.r;
            m.doc = x.d;
            members.push(m);
        }
        out.insert(
            name.clone(),
            ClassDoc { name, inherits: c.i, brief: c.b, desc: c.d, members, tutorials: c.t, origin: Origin::Godot, file: String::new() },
        );
    }
    out
}

pub fn parse_entries(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    let mut cur: Option<Entry> = None;
    let mut in_fence = false;
    for line in text.lines() {
        if !in_fence {
            if let Some(h) = line.strip_prefix("== ") {
                if let Some(e) = cur.take() {
                    out.push(finish(e));
                }
                let parts: Vec<&str> = h.split('|').map(|p| p.trim()).collect();
                cur = Some(Entry {
                    id: parts.first().unwrap_or(&"").to_string(),
                    group: parts.get(1).unwrap_or(&"").to_string(),
                    title: parts.get(2).unwrap_or(&"").to_string(),
                    aliases: parts
                        .get(3)
                        .map(|a| a.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
                        .unwrap_or_default(),
                    ..Default::default()
                });
                continue;
            }
        }
        let Some(e) = cur.as_mut() else { continue };
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence && e.body.is_empty() {
            if let Some(s) = line.strip_prefix("sig: ") {
                e.sig = s.trim().to_string();
                continue;
            }
            if let Some(s) = line.strip_prefix("sum: ") {
                e.summary = s.trim().to_string();
                continue;
            }
            if line.trim().is_empty() {
                continue;
            }
        }
        e.body.push_str(line);
        e.body.push('\n');
    }
    if let Some(e) = cur.take() {
        out.push(finish(e));
    }
    out
}
fn finish(mut e: Entry) -> Entry {
    e.body = e.body.trim().to_string();
    if e.summary.is_empty() {
        e.summary = first_sentence(&e.body);
    }
    e
}

fn first_sentence(s: &str) -> String {
    let p = s.split("\n\n").next().unwrap_or("").replace('\n', " ");
    let p = p.trim();
    match p.find(". ") {
        Some(i) if i < 220 => p[..=i].to_string(),
        _ => p.chars().take(220).collect(),
    }
}

// ---------------------------------------------------------------- GDScript / Ember source docs
fn split_args(s: &str) -> Vec<Arg> {
    let (mut depth, mut cur, mut parts) = (0i32, String::new(), vec![]);
    for c in s.chars() {
        match c {
            '(' | '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    parts
        .into_iter()
        .map(|p| {
            let p = p.trim().to_string();
            let (decl, default) = match p.split_once('=') {
                Some((a, b)) => (a.trim().trim_end_matches(':').to_string(), b.trim().to_string()),
                None => (p.clone(), String::new()),
            };
            let (name, ty) = match decl.split_once(':') {
                Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
                None => (decl.trim().to_string(), String::new()),
            };
            Arg { name, ty, default }
        })
        .filter(|a| !a.name.is_empty())
        .collect()
}

/// One doc comment line without its marker: `## text` (GDScript) or `/// text` (C# style, XML tags tidied).
pub fn doc_line(line: &str) -> Option<String> {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("///") {
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        let mut out = rest
            .replace("<summary>", "")
            .replace("</summary>", "")
            .replace("</param>", "")
            .replace("<returns>", "Returns ")
            .replace("</returns>", "");
        while let Some(at) = out.find("<param name=\"") {
            let tail = &out[at + 13..];
            let Some(end) = tail.find("\">") else { break };
            let name = tail[..end].to_string();
            out = format!("{}[param {name}]: {}", &out[..at], &tail[end + 2..]);
        }
        return Some(out.trim().to_string());
    }
    t.strip_prefix("##").map(|d| d.strip_prefix(' ').unwrap_or(d).to_string())
}

fn doc_text(lines: &[String]) -> String {
    lines.iter().filter_map(|l| doc_line(l)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Reads declarations and their `##` doc comments from a GDScript (or Ember, GDScript style) source. Members whose names start with `_` are skipped.
pub fn from_script(name: &str, src: &str, origin: Origin, file: &str) -> ClassDoc {
    let mut class = ClassDoc {
        name: name.to_string(),
        inherits: String::new(),
        brief: String::new(),
        desc: String::new(),
        members: vec![],
        tutorials: vec![],
        origin,
        file: file.to_string(),
    };
    let mut pending: Vec<String> = vec![];
    let mut header: Vec<String> = vec![];
    let mut seen_decl = false;
    for (n, raw) in src.lines().enumerate() {
        let line = raw.trim_end();
        let t = line.trim_start();
        let top = line.len() == t.len();
        if t.starts_with("##") || t.starts_with("///") {
            pending.push(t.to_string());
            continue;
        }
        if t.starts_with('#') && !seen_decl {
            header.push(t.trim_start_matches('#').strip_prefix(' ').unwrap_or(t.trim_start_matches('#')).to_string());
            continue;
        }
        if t.is_empty() {
            if !pending.is_empty() && !seen_decl && class.desc.is_empty() {
                class.desc = doc_text(&pending);
                pending.clear();
            }
            continue;
        }
        if !top {
            pending.clear();
            continue;
        }
        if let Some(rest) = t.strip_prefix("extends ") {
            class.inherits = rest.split_whitespace().next().unwrap_or("").trim_matches('"').to_string();
            if class.desc.is_empty() && !pending.is_empty() {
                class.desc = doc_text(&pending);
            }
            pending.clear();
            continue;
        }
        if let Some(rest) = t.strip_prefix("class_name ") {
            if class.name.is_empty() {
                class.name = rest.split_whitespace().next().unwrap_or("").trim_end_matches(',').to_string();
            }
            if class.desc.is_empty() && !pending.is_empty() {
                class.desc = doc_text(&pending);
            }
            pending.clear();
            continue;
        }
        let decl =
            t.strip_prefix("@export ").map(|r| r.trim_start()).or_else(|| t.strip_prefix("@onready ").map(|r| r.trim_start())).unwrap_or(t);
        let doc = doc_text(&pending);
        pending.clear();
        let mut m: Option<Member> = None;
        if let Some(rest) = decl.strip_prefix("static func ").or_else(|| decl.strip_prefix("func ")) {
            seen_decl = true;
            if let Some(open) = rest.find('(') {
                let nm = rest[..open].trim().to_string();
                let mut depth = 0;
                let mut close = rest.len();
                for (i, c) in rest.char_indices().skip(open) {
                    if c == '(' {
                        depth += 1;
                    }
                    if c == ')' {
                        depth -= 1;
                        if depth == 0 {
                            close = i;
                            break;
                        }
                    }
                }
                let ret = rest[close.min(rest.len())..]
                    .split("->")
                    .nth(1)
                    .map(|r| r.trim().trim_end_matches(':').trim().to_string())
                    .unwrap_or_default();
                let mut mm = mem(nm, Kind::Method);
                mm.args = split_args(&rest[open + 1..close.max(open + 1)]);
                mm.ret = ret;
                mm.q = if decl.starts_with("static") { "static".into() } else { String::new() };
                m = Some(mm);
            }
        } else if let Some(rest) = decl.strip_prefix("signal ") {
            seen_decl = true;
            let nm = rest.split('(').next().unwrap_or("").trim().to_string();
            let mut mm = mem(nm, Kind::Signal);
            if let (Some(a), Some(b)) = (rest.find('('), rest.rfind(')')) {
                mm.args = split_args(&rest[a + 1..b]);
            }
            m = Some(mm);
        } else if let Some(rest) = decl.strip_prefix("const ") {
            seen_decl = true;
            let nm = rest.split([':', '=', ' ']).next().unwrap_or("").to_string();
            let mut mm = mem(nm, Kind::Constant);
            mm.default = rest.split_once('=').map(|x| x.1.trim().trim_start_matches('=').trim().to_string()).unwrap_or_default();
            mm.default = mm.default.chars().take(60).collect();
            m = Some(mm);
        } else if let Some(rest) = decl.strip_prefix("var ") {
            seen_decl = true;
            let nm = rest.split([':', '=', ' ']).next().unwrap_or("").to_string();
            let mut mm = mem(nm, Kind::Property);
            mm.ty = rest.split_once(':').map(|x| x.1.split('=').next().unwrap_or("").trim().to_string()).unwrap_or_default();
            mm.default = rest.split_once('=').map(|x| x.1.trim().to_string()).unwrap_or_default().chars().take(60).collect();
            m = Some(mm);
        } else if decl.starts_with("enum ") || decl.starts_with("class ") {
            seen_decl = true;
        }
        if let Some(mut m) = m {
            if m.name.starts_with('_') || m.name.is_empty() {
                continue;
            }
            m.doc = doc;
            m.line = n as u32;
            class.members.push(m);
        }
    }
    if class.desc.is_empty() && !header.is_empty() {
        while header.last().is_some_and(|l| l.trim().is_empty()) {
            header.pop();
        }
        class.desc = format!("```\n{}\n```", header.join("\n"));
    }
    class.brief = first_sentence(&class.desc.replace("```\n", ""));
    class
}

/// The `##` comment lines directly above a line (0-based), for hover on your own functions and variables.
pub fn doc_above(src: &str, line: usize) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut out: Vec<String> = vec![];
    let mut i = line;
    while i > 0 {
        let t = lines[i - 1].trim();
        if let Some(d) = doc_line(t) {
            if !d.is_empty() {
                out.push(d);
            }
            i -= 1;
        } else if (t.starts_with('@') || t.starts_with('[')) && i > 0 {
            i -= 1;
        } else {
            break;
        }
    }
    out.reverse();
    out.join("\n")
}

// ---------------------------------------------------------------- rich text
#[derive(Clone, Debug, PartialEq)]
pub enum Span {
    Text(String),
    Bold(String),
    Italic(String),
    Code(String),
    Link(String, Target),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(String),
    Para(Vec<Span>),
    Code(String),
    List(Vec<Vec<Span>>),
}

fn link_for(tag: &str, arg: &str, ctx: &str) -> Target {
    let (class, member) = match arg.split_once('.') {
        Some((c, m)) => (c.to_string(), m.to_string()),
        None => (ctx.to_string(), arg.to_string()),
    };
    match tag {
        "class" | "enum" if !arg.contains('.') => Target::Class(arg.to_string()),
        "annotation" => Target::Entry(format!("annotation:{}", arg.trim_start_matches('@'))),
        _ => Target::Member(class, member),
    }
}

pub fn spans_bbcode(s: &str, ctx: &str) -> Vec<Span> {
    let mut out: Vec<Span> = vec![];
    let mut text = String::new();
    let mut rest = s;
    let flush = |text: &mut String, out: &mut Vec<Span>| {
        if !text.is_empty() {
            out.push(Span::Text(std::mem::take(text)));
        }
    };
    while let Some(a) = rest.find('[') {
        text.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        let Some(b) = after.find(']') else {
            text.push_str(&rest[a..]);
            rest = "";
            break;
        };
        let tag = &after[..b];
        let tail = &after[b + 1..];
        let close = |name: &str, tail: &str| -> Option<(String, usize)> {
            let end = tail.find(&format!("[/{name}]"))?;
            Some((tail[..end].to_string(), end + name.len() + 3))
        };
        let (name, arg) = tag.split_once(' ').map(|(n, a)| (n, a.trim())).unwrap_or((tag, ""));
        match name {
            "b" | "i" | "code" | "kbd" | "u" | "s" | "color" | "font" | "center" => {
                if let Some((inner, used)) = close(name, tail) {
                    flush(&mut text, &mut out);
                    match name {
                        "b" => out.push(Span::Bold(inner)),
                        "i" => out.push(Span::Italic(inner)),
                        "code" | "kbd" => out.push(Span::Code(inner)),
                        _ => out.push(Span::Text(inner)),
                    }
                    rest = &tail[used..];
                    continue;
                }
            }
            n if n.starts_with("color=") || n.starts_with("font=") => {
                if let Some((inner, used)) = close(n.split('=').next().unwrap_or(""), tail) {
                    text.push_str(&inner);
                    rest = &tail[used..];
                    continue;
                }
            }
            "url" | "url=" => {
                if let Some((inner, used)) = close("url", tail) {
                    flush(&mut text, &mut out);
                    out.push(Span::Link(inner.clone(), Target::Url(inner)));
                    rest = &tail[used..];
                    continue;
                }
            }
            n if n.starts_with("url=") => {
                if let Some((inner, used)) = close("url", tail) {
                    flush(&mut text, &mut out);
                    out.push(Span::Link(inner, Target::Url(tag[4..].to_string())));
                    rest = &tail[used..];
                    continue;
                }
            }
            "br" => {
                text.push('\n');
                rest = tail;
                continue;
            }
            "lb" => {
                text.push('[');
                rest = tail;
                continue;
            }
            "rb" => {
                text.push(']');
                rest = tail;
                continue;
            }
            "param" => {
                flush(&mut text, &mut out);
                out.push(Span::Code(arg.to_string()));
                rest = tail;
                continue;
            }
            "method" | "member" | "signal" | "constant" | "enum" | "annotation" | "theme_item" | "constructor" | "operator" | "class"
                if !arg.is_empty() =>
            {
                flush(&mut text, &mut out);
                out.push(Span::Link(arg.trim_start_matches('@').to_string(), link_for(name, arg, ctx)));
                rest = tail;
                continue;
            }
            _ => {}
        }
        if !tag.is_empty()
            && tag.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && tag.chars().all(|c| c.is_alphanumeric() || c == '_')
        {
            flush(&mut text, &mut out);
            out.push(Span::Link(tag.to_string(), Target::Class(tag.to_string())));
            rest = tail;
            continue;
        }
        if tag.starts_with('/') {
            rest = tail;
            continue;
        }
        text.push('[');
        text.push_str(tag);
        text.push(']');
        rest = tail;
    }
    text.push_str(rest);
    flush(&mut text, &mut out);
    out
}

pub fn blocks_bbcode(s: &str, ctx: &str) -> Vec<Block> {
    let mut blocks = vec![];
    let mut text = s.to_string();
    for (open, close) in [("[codeblocks]", "[/codeblocks]")] {
        while let Some(a) = text.find(open) {
            let Some(b) = text[a..].find(close) else { break };
            let inner = &text[a + open.len()..a + b];
            let code = inner
                .split("[gdscript]")
                .nth(1)
                .and_then(|x| x.split("[/gdscript]").next())
                .or_else(|| inner.split("[csharp]").nth(1).and_then(|x| x.split("[/csharp]").next()))
                .unwrap_or(inner)
                .to_string();
            text.replace_range(a..a + b + close.len(), &format!("\n\n\u{1}{}\u{1}\n\n", code.trim_matches('\n')));
        }
    }
    while let Some(a) = text.find("[codeblock") {
        let Some(e) = text[a..].find(']') else { break };
        let Some(b) = text[a..].find("[/codeblock]") else { break };
        let code = text[a + e + 1..a + b].to_string();
        text.replace_range(a..a + b + 12, &format!("\n\n\u{1}{}\u{1}\n\n", code.trim_matches('\n')));
    }
    for para in text.split("\n\n") {
        let para = para.trim_matches('\n');
        if para.trim().is_empty() {
            continue;
        }
        if let Some(code) = para.strip_prefix('\u{1}').and_then(|p| p.strip_suffix('\u{1}')) {
            blocks.push(Block::Code(code.replace('\t', "    ")));
            continue;
        }
        if para.lines().all(|l| l.trim_start().starts_with("- ")) {
            blocks.push(Block::List(para.lines().map(|l| spans_bbcode(l.trim_start().trim_start_matches("- "), ctx)).collect()));
            continue;
        }
        blocks.push(Block::Para(spans_bbcode(&para.replace('\n', " "), ctx)));
    }
    blocks
}

fn spans_md(s: &str) -> Vec<Span> {
    let mut out = vec![];
    let mut text = String::new();
    let mut rest = s;
    let flush = |text: &mut String, out: &mut Vec<Span>| {
        if !text.is_empty() {
            out.push(Span::Text(std::mem::take(text)));
        }
    };
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("[[") {
            if let Some(e) = r.find("]]") {
                let inner = &r[..e];
                flush(&mut text, &mut out);
                let target = if let Some(id) = inner.strip_prefix("entry:") {
                    Target::Entry(id.to_string())
                } else if let Some((c, m)) = inner.split_once('.') {
                    Target::Member(c.to_string(), m.to_string())
                } else {
                    Target::Class(inner.to_string())
                };
                out.push(Span::Link(inner.strip_prefix("entry:").unwrap_or(inner).to_string(), target));
                rest = &r[e + 2..];
                continue;
            }
        }
        if let Some(r) = rest.strip_prefix("**") {
            if let Some(e) = r.find("**") {
                flush(&mut text, &mut out);
                out.push(Span::Bold(r[..e].to_string()));
                rest = &r[e + 2..];
                continue;
            }
        }
        if let Some(r) = rest.strip_prefix('`') {
            if let Some(e) = r.find('`') {
                flush(&mut text, &mut out);
                out.push(Span::Code(r[..e].to_string()));
                rest = &r[e + 1..];
                continue;
            }
        }
        let ch = rest.chars().next().unwrap();
        text.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut text, &mut out);
    out
}

pub fn blocks_md(s: &str) -> Vec<Block> {
    let mut blocks = vec![];
    let mut para: Vec<String> = vec![];
    let mut list: Vec<Vec<Span>> = vec![];
    let mut code: Option<Vec<String>> = None;
    macro_rules! flush {
        () => {
            if !para.is_empty() {
                blocks.push(Block::Para(spans_md(&para.join(" "))));
                para.clear();
            }
            if !list.is_empty() {
                blocks.push(Block::List(std::mem::take(&mut list)));
            }
        };
    }
    for line in s.lines() {
        if line.trim_start().starts_with("```") {
            match code.take() {
                Some(c) => blocks.push(Block::Code(c.join("\n"))),
                None => {
                    flush!();
                    code = Some(vec![]);
                }
            }
            continue;
        }
        if let Some(c) = code.as_mut() {
            c.push(line.to_string());
            continue;
        }
        if line.trim().is_empty() {
            flush!();
            continue;
        }
        if let Some(h) = line.strip_prefix("### ").or_else(|| line.strip_prefix("## ")).or_else(|| line.strip_prefix("# ")) {
            flush!();
            blocks.push(Block::Heading(h.to_string()));
            continue;
        }
        if let Some(item) = line.trim_start().strip_prefix("- ") {
            if !para.is_empty() {
                blocks.push(Block::Para(spans_md(&para.join(" "))));
                para.clear();
            }
            list.push(spans_md(item));
            continue;
        }
        if !list.is_empty() && line.starts_with("  ") {
            if let Some(last) = list.last_mut() {
                last.push(Span::Text(format!(" {}", line.trim())));
            }
            continue;
        }
        if !list.is_empty() {
            blocks.push(Block::List(std::mem::take(&mut list)));
        }
        para.push(line.trim().to_string());
    }
    flush!();
    if let Some(c) = code {
        blocks.push(Block::Code(c.join("\n")));
    }
    blocks
}

pub fn plain(blocks: &[Block]) -> String {
    let sp = |s: &[Span]| {
        s.iter()
            .map(|x| {
                match x {
                    Span::Text(t) | Span::Bold(t) | Span::Italic(t) | Span::Code(t) | Span::Link(t, _) => t.as_str(),
                }
                .to_string()
            })
            .collect::<String>()
    };
    blocks
        .iter()
        .map(|b| match b {
            Block::Heading(h) => h.clone(),
            Block::Para(s) => sp(s),
            Block::Code(c) => c.clone(),
            Block::List(items) => items.iter().map(|i| format!("- {}", sp(i))).collect::<Vec<_>>().join("\n"),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A short plain-text summary for tooltips: the first paragraph, trimmed.
pub fn tooltip(doc: &str, ctx: &str, md: bool) -> String {
    let blocks = if md { blocks_md(doc) } else { blocks_bbcode(doc, ctx) };
    let first = blocks.iter().find(|b| matches!(b, Block::Para(_) | Block::List(_))).cloned();
    let t = first.map(|b| plain(&[b])).unwrap_or_default();
    if t.chars().count() > 420 { format!("{}…", t.chars().take(420).collect::<String>().trim_end()) } else { t }
}

// ---------------------------------------------------------------- store and lookup
static DOCS: OnceLock<Docs> = OnceLock::new();

pub fn get() -> Option<&'static Docs> {
    DOCS.get()
}
pub fn warm() {
    if DOCS.get().is_none() {
        std::thread::spawn(|| {
            let _ = DOCS.set(build());
        });
    }
}
pub fn blocking() -> &'static Docs {
    DOCS.get_or_init(build)
}

fn build() -> Docs {
    let mut classes = godot_classes();
    for (name, file, src) in super::docs_sources() {
        let c = from_script(&name, src, Origin::Kiln, &file);
        if !c.name.is_empty() {
            classes.insert(c.name.clone(), c);
        }
    }
    let mut entries = parse_entries(include_str!("../../../assets/help/ember.txt"));
    entries.extend(super::docs_generated_entries());
    let mut by_id = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        by_id.insert(e.id.clone(), i);
    }
    Docs { classes, entries, by_id }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub label: String,
    pub detail: String,
    pub group: String,
    pub target: Target,
}

impl Docs {
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).map(|i| &self.entries[*i])
    }
    pub fn class(&self, name: &str) -> Option<&ClassDoc> {
        self.classes.get(name)
    }
    pub fn chain(&self, name: &str) -> Vec<&ClassDoc> {
        let mut v = vec![];
        let mut c = name.to_string();
        while let Some(d) = self.classes.get(&c) {
            v.push(d);
            if v.len() > 40 || d.inherits.is_empty() {
                break;
            }
            c = d.inherits.clone();
        }
        v
    }
    pub fn member(&self, class: &str, name: &str) -> Option<(&ClassDoc, &Member)> {
        for c in self.chain(class) {
            if let Some(m) = c.members.iter().find(|m| m.name == name) {
                return Some((c, m));
            }
        }
        None
    }
    pub fn global(&self, name: &str) -> Option<(&ClassDoc, &Member)> {
        for c in ["@GDScript", "@GlobalScope"] {
            if let Some(cl) = self.classes.get(c) {
                if let Some(m) = cl.members.iter().find(|m| m.name == name) {
                    return Some((cl, m));
                }
            }
        }
        None
    }
    pub fn derived(&self, name: &str) -> Vec<&str> {
        let mut v: Vec<&str> = self.classes.values().filter(|c| c.inherits == name).map(|c| c.name.as_str()).collect();
        v.sort();
        v
    }

    pub fn search(&self, q: &str, limit: usize) -> Vec<Hit> {
        let q = q.trim().to_lowercase();
        let mut scored: Vec<(u8, Hit)> = vec![];
        if q.is_empty() {
            return vec![];
        }
        let rank = |s: &str| -> Option<u8> {
            let l = s.to_lowercase();
            if l == q {
                Some(0)
            } else if l.starts_with(&q) {
                Some(1)
            } else if l.contains(&q) {
                Some(2)
            } else {
                None
            }
        };
        for e in &self.entries {
            let best = std::iter::once(e.title.as_str())
                .chain(e.aliases.iter().map(|a| a.as_str()))
                .filter_map(rank)
                .min()
                .or_else(|| if q.len() >= 3 && e.summary.to_lowercase().contains(&q) { Some(3) } else { None });
            if let Some(r) = best {
                scored.push((
                    r,
                    Hit { label: e.title.clone(), detail: e.summary.clone(), group: e.group.clone(), target: Target::Entry(e.id.clone()) },
                ));
            }
        }
        let (qc, qm) = match q.split_once('.') {
            Some((c, m)) => (Some(c.to_string()), m.to_string()),
            None => (None, q.clone()),
        };
        for c in self.classes.values() {
            if qc.is_none() {
                if let Some(r) = rank(&c.name) {
                    scored.push((
                        r,
                        Hit {
                            label: c.name.clone(),
                            detail: c.brief.clone(),
                            group: match c.origin {
                                Origin::Kiln => "Kiln API".into(),
                                _ => "Engine classes".into(),
                            },
                            target: Target::Class(c.name.clone()),
                        },
                    ));
                }
            }
            if q.len() >= 3 || qc.is_some() {
                if qc.as_ref().is_some_and(|x| !c.name.to_lowercase().starts_with(x.as_str())) {
                    continue;
                }
                for m in &c.members {
                    if let Some(r) = if qm.is_empty() {
                        Some(1)
                    } else {
                        let l = m.name.to_lowercase();
                        if l == qm {
                            Some(0)
                        } else if l.starts_with(&qm) {
                            Some(1)
                        } else if l.contains(&qm) {
                            Some(2)
                        } else {
                            None
                        }
                    } {
                        scored.push((
                            r + 3,
                            Hit {
                                label: format!("{}.{}", c.name, m.name),
                                detail: m.signature(),
                                group: match c.origin {
                                    Origin::Kiln => "Kiln API".into(),
                                    _ => "Engine classes".into(),
                                },
                                target: Target::Member(c.name.clone(), m.name.clone()),
                            },
                        ));
                    }
                }
            }
        }
        scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.label.len().cmp(&b.1.label.len())).then(a.1.label.cmp(&b.1.label)));
        scored.into_iter().take(limit).map(|x| x.1).collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/docs/tests.rs"]
mod tests;
