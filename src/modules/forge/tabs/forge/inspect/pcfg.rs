pub(super) struct Item {
    pub name: String,
    pub value: String,
    pub start: usize,
    pub end: usize,
    pub section: String,
}
pub(super) struct Cfg {
    pub items: Vec<Item>,
    pub heads: Vec<(String, usize)>,
    pub lines: Vec<String>,
}

fn scan(s: &str, depth: &mut i32, in_str: &mut bool) {
    let mut esc = false;
    for c in s.chars() {
        if *in_str {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                *in_str = false;
            }
            continue;
        }
        match c {
            '"' => *in_str = true,
            '{' | '[' | '(' => *depth += 1,
            '}' | ']' | ')' => *depth -= 1,
            _ => {}
        }
    }
}

pub(super) fn parse(text: &str) -> Cfg {
    let lines: Vec<String> = text.lines().map(String::from).collect();
    let mut items = vec![];
    let mut heads = vec![];
    let mut sec = String::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        if t.is_empty() || t.starts_with(';') {
            i += 1;
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') && !t.contains('=') {
            sec = t[1..t.len() - 1].to_string();
            heads.push((sec.clone(), i));
            i += 1;
            continue;
        }
        if let Some((k, v)) = lines[i].split_once('=') {
            let start = i;
            let mut val = v.trim().to_string();
            let (mut depth, mut in_str) = (0, false);
            scan(&val, &mut depth, &mut in_str);
            while (depth > 0 || in_str) && i + 1 < lines.len() {
                i += 1;
                val.push('\n');
                val.push_str(&lines[i]);
                scan(&lines[i], &mut depth, &mut in_str);
            }
            let k = k.trim().to_string();
            let name = if sec.is_empty() { k } else { format!("{sec}/{k}") };
            items.push(Item { name, value: val, start, end: i + 1, section: sec.clone() });
        }
        i += 1;
    }
    Cfg { items, heads, lines }
}

fn join(lines: Vec<String>) -> String {
    if lines.is_empty() { String::new() } else { lines.join("\n") + "\n" }
}
fn split_name(name: &str) -> (&str, &str) {
    match name.split_once('/') {
        Some((s, k)) => (s, k),
        None => ("", name),
    }
}

pub(super) fn get(text: &str, name: &str) -> Option<String> {
    parse(text).items.into_iter().find(|i| i.name == name).map(|i| i.value)
}

pub(super) fn remove(text: &str, name: &str) -> String {
    let c = parse(text);
    let Some(it) = c.items.iter().find(|i| i.name == name) else { return text.to_string() };
    let mut lines = c.lines.clone();
    lines.drain(it.start..it.end);
    join(lines)
}

pub(super) fn set(text: &str, name: &str, val: &str) -> String {
    let c = parse(text);
    let (sec, key) = split_name(name);
    let new = format!("{key}={val}");
    let mut lines = c.lines.clone();
    if let Some(it) = c.items.iter().find(|i| i.name == name) {
        lines.splice(it.start..it.end, [new]);
        return join(lines);
    }
    let last = c.items.iter().filter(|i| i.section == sec).map(|i| i.end).max();
    if let Some(at) = last {
        lines.insert(at, new);
        return join(lines);
    }
    if sec.is_empty() {
        let at = c.heads.first().map(|h| h.1).unwrap_or(lines.len());
        lines.insert(at, new);
        if at < c.lines.len() {
            lines.insert(at + 1, String::new());
        }
        return join(lines);
    }
    if let Some(h) = c.heads.iter().find(|h| h.0 == sec) {
        lines.insert(h.1 + 1, new);
        lines.insert(h.1 + 1, String::new());
        return join(lines);
    }
    if lines.last().is_some_and(|l| !l.trim().is_empty()) {
        lines.push(String::new());
    }
    lines.push(format!("[{sec}]"));
    lines.push(String::new());
    lines.push(new);
    join(lines)
}

pub(super) fn section(text: &str, sec: &str) -> Vec<(String, String)> {
    parse(text).items.into_iter().filter(|i| i.section == sec).map(|i| (i.name[sec.len() + 1..].to_string(), i.value)).collect()
}

pub(super) fn replace_section(text: &str, sec: &str, new: &[String]) -> String {
    let c = parse(text);
    let mut lines = c.lines.clone();
    let spans: Vec<(usize, usize)> = c.items.iter().filter(|i| i.section == sec).map(|i| (i.start, i.end)).collect();
    if spans.is_empty() && !c.heads.iter().any(|h| h.0 == sec) {
        if new.is_empty() {
            return text.to_string();
        }
        if lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(format!("[{sec}]"));
        lines.push(String::new());
        lines.extend(new.iter().cloned());
        return join(lines);
    }
    let at = spans
        .first()
        .map(|s| s.0)
        .unwrap_or_else(|| c.heads.iter().find(|h| h.0 == sec).map(|h| h.1 + 2).unwrap_or(lines.len()).min(lines.len()));
    for (s, e) in spans.iter().rev() {
        lines.drain(*s..*e);
    }
    if spans.is_empty() && at > 0 && at <= lines.len() && lines.get(at - 1).is_some_and(|l| !l.trim().is_empty()) {
        lines.insert(at, String::new());
    }
    for (i, l) in new.iter().enumerate() {
        lines.insert((at + i).min(lines.len()), l.clone());
    }
    join(lines)
}

pub(super) fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}
pub(super) fn unquote(v: &str) -> String {
    let t = v.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        let inner = &t[1..t.len() - 1];
        let mut o = String::new();
        let mut e = false;
        for c in inner.chars() {
            if e {
                o.push(if c == 'n' { '\n' } else { c });
                e = false;
            } else if c == '\\' {
                e = true;
            } else {
                o.push(c);
            }
        }
        o
    } else {
        t.to_string()
    }
}

pub(super) fn psa_parse(v: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut in_str = false;
    let mut esc = false;
    for c in v.chars() {
        if in_str {
            if esc {
                cur.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
                out.push(std::mem::take(&mut cur));
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_str = true;
        }
    }
    out
}
pub(super) fn psa_fmt(items: &[String]) -> String {
    format!("PackedStringArray({})", items.iter().map(|s| quote(s)).collect::<Vec<_>>().join(", "))
}

pub(super) fn nums(v: &str) -> Vec<f64> {
    let Some(a) = v.find('(') else { return vec![] };
    let b = v.rfind(')').unwrap_or(v.len());
    v[a + 1..b].split(',').filter_map(|p| p.trim().parse().ok()).collect()
}
pub(super) fn fnum(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 { format!("{x:.1}") } else { format!("{x}") }
}
pub(super) fn vec_fmt(ty: &str, v: &[f64], int: bool) -> String {
    format!("{ty}({})", v.iter().map(|x| if int { format!("{}", *x as i64) } else { fnum(*x) }).collect::<Vec<_>>().join(", "))
}
pub(super) fn color_parse(v: &str) -> [f32; 4] {
    let n = nums(v);
    if n.len() >= 3 { [n[0] as f32, n[1] as f32, n[2] as f32, n.get(3).copied().unwrap_or(1.0) as f32] } else { [1.0, 1.0, 1.0, 1.0] }
}
pub(super) fn color_fmt(c: [f32; 4]) -> String {
    format!("Color({}, {}, {}, {})", c[0], c[1], c[2], c[3])
}

pub fn version_warning(project: &std::path::Path) -> Option<String> {
    let text: String = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).ok()?;
    let config: u32 = text.lines().find_map(|line| line.trim().strip_prefix("config_version=")?.trim().parse().ok()).unwrap_or(5);
    let made_with: Option<(u32, u32)> = text.lines().find(|line| line.trim_start().starts_with("config/features=")).and_then(|line| {
        line.split('"')
            .filter_map(|part| {
                let (major, minor) = part.split_once('.')?;
                Some((major.parse().ok()?, minor.parse().ok()?))
            })
            .next()
    });
    if config > 5 {
        return Some(format!(
            "This project was made with a newer Godot (config_version {config}). Kiln runs Godot 4.7, so some of it may not load. Back it up before saving."
        ));
    }
    match made_with {
        Some((major, minor)) if (major, minor) > (4, 7) => Some(format!(
            "This project was made with Godot {major}.{minor}, newer than Kiln's 4.7. Some of it may not load; back it up before saving."
        )),
        Some((major, minor)) if (major, minor) < (4, 7) => Some(format!(
            "This project was made with Godot {major}.{minor}. Kiln runs 4.7, so saving scenes can update their files (more changes in git). Commit or back up first."
        )),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/pcfg/tests.rs"]
mod tests;
