//! Canonical JSON: the one way Kiln writes JSON into files people keep in git.
//! Keys sorted (the identity keys first), two-space indent, one value per line,
//! arrays of plain numbers on one line, `\n` line ends and a final newline, so
//! the same data always gives the same bytes and a change shows as a line diff.

use serde_json::Value;

/// Keys written first, in this order, before the sorted rest (docs/file-formats.md 2.4).
const FIRST: [&str; 4] = ["kiln", "format", "version", "project"];

/// Canonical text for a value. A document entry's own JSON (the value under a
/// `"json"` key) keeps its key order: the module wrote it that way and may read it
/// back in order. serde_json is built with `preserve_order`, so the
/// sort is done here rather than by the map type.
pub fn to_string(v: &Value) -> String {
    let mut out = String::new();
    write(&mut out, v, 0, true, false);
    out.push('\n');
    out
}

pub fn to_vec(v: &Value) -> Vec<u8> {
    to_string(v).into_bytes()
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn scalar(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Bool(_) | Value::Number(_))
}

fn keys(map: &serde_json::Map<String, Value>, top: bool, kept: bool) -> Vec<&String> {
    let mut k: Vec<&String> = map.keys().collect();
    if kept {
        return k;
    }
    k.sort_by(|a, b| {
        let rank = |s: &str| if top { FIRST.iter().position(|f| *f == s).unwrap_or(FIRST.len()) } else { FIRST.len() };
        rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
    });
    k
}

fn write(out: &mut String, v: &Value, depth: usize, top: bool, kept: bool) {
    match v {
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            out.push_str("{\n");
            let ks = keys(map, top, kept);
            for (i, k) in ks.iter().enumerate() {
                indent(out, depth + 1);
                out.push_str(&Value::String((*k).clone()).to_string());
                out.push_str(": ");
                write(out, &map[k.as_str()], depth + 1, false, kept || k.as_str() == "json");
                if i + 1 < ks.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            indent(out, depth);
            out.push('}');
        }
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        // A row of numbers (a colour, a transform, a curve) reads and diffs best on one line.
        Value::Array(items) if items.iter().all(scalar) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&x.to_string());
            }
            out.push(']');
        }
        Value::Array(items) => {
            out.push_str("[\n");
            for (i, x) in items.iter().enumerate() {
                indent(out, depth + 1);
                write(out, x, depth + 1, false, kept);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            indent(out, depth);
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/project/canonical/tests.rs"]
mod tests;
