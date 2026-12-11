//! Reading and writing the game-data resources Forge edits as JSON (battle, gacha, cast...): one place for the parts
//! every converter needs, so they do not drift apart. The writer itself is `crate::project::tres::Tres`.

use serde_json::{Value, json};
use std::path::Path;

/// The `key = value` lines of a section's body, with values that Godot spreads over several lines (dictionaries,
/// text with line breaks) joined into one.
pub(super) fn lines(body: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let (mut depth, mut quoted) = (0i32, false);
    for line in body {
        if depth > 0 || quoted {
            if let Some(last) = out.last_mut() {
                last.1.push('\n');
                last.1.push_str(line);
            }
        } else if let Some((k, v)) = line.split_once(" = ") {
            out.push((k.trim().to_string(), v.trim().to_string()));
        } else {
            continue;
        }
        let mut escaped = false;
        for ch in line.chars() {
            match ch {
                _ if escaped => escaped = false,
                '\\' if quoted => escaped = true,
                '"' => quoted = !quoted,
                '{' | '[' | '(' if !quoted => depth += 1,
                '}' | ']' | ')' if !quoted => depth -= 1,
                _ => {}
            }
        }
    }
    out
}

/// The value of `key` in a section's lines.
pub(super) fn get(lines: &[(String, String)], key: &str) -> Option<String> {
    lines.iter().find(|x| x.0 == key).map(|x| x.1.clone())
}

/// The sub-resource ids a list such as `Array[...]([SubResource("a"), SubResource("b")])` points at, in order.
pub(super) fn refs(list: &str) -> Vec<String> {
    list.split("SubResource(").skip(1).filter_map(|p| p.split(')').next()).map(super::parts::unquote).collect()
}

/// The text of a Godot string literal, unescaped in one pass (so `\\n` stays a backslash and an n).
pub(super) fn text(raw: &str) -> String {
    let t = raw.trim();
    let inner = t.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(t);
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Marks a value Forge cannot read as JSON (a dictionary with number keys, a vector...): kept as Godot wrote it.
const KEPT: &str = "$godot";

/// Any property value: text, true/false, a number, a dictionary or list. What is not JSON is kept as written, so
/// saving again does not lose it.
pub(super) fn value(raw: &str) -> Value {
    let t = raw.trim();
    if t.starts_with('"') {
        return json!(text(t));
    }
    if t == "true" || t == "false" {
        return json!(t == "true");
    }
    if t.starts_with('{') || t.starts_with('[') {
        return serde_json::from_str(t).unwrap_or_else(|_| json!({ KEPT: t }));
    }
    // Godot writes a float property with a decimal point, an int without.
    let number =
        if t.contains('.') || t.contains('e') { t.parse::<f64>().ok().map(|f| json!(f)) } else { t.parse::<i64>().ok().map(|i| json!(i)) };
    number.unwrap_or_else(|| json!({ KEPT: t }))
}

/// A value as Godot's text format writes it; the inverse of [`value`].
pub(super) fn literal(v: &Value) -> String {
    if let Some(kept) = v.get(KEPT).and_then(Value::as_str) {
        return kept.to_string();
    }
    match v {
        Value::String(s) => crate::project::tres::text(s),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) if n.is_f64() => crate::project::tres::num(n.as_f64().unwrap_or(0.0) as f32),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Writes `file` (relative to the project) and says what failed and what to do when it cannot.
pub(super) fn save(project: &Path, file: &str, text: &str, what: &str) -> bool {
    let path = project.join(file);
    let wrote = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, text));
    match wrote {
        Ok(()) => true,
        Err(why) => {
            crate::modules::notify(
                crate::modules::Level::Error,
                format!(
                    "{what} not saved to {file}: {why}. Check that the project folder can be written to, then change something again to save."
                ),
            );
            false
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/tres_data/tests.rs"]
mod tests;
