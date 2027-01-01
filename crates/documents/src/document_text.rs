//! The text of a document, as JSON that git handles well: the same data always gives the same text, so git shows and merges
//! only real changes. `serde_json` reads it; this only decides how it is laid out.

use serde_json::{Map, Value};

/// These keys come first in a file, in this order. They say what the file is.
const FIRST: [&str; 4] = ["kiln", "format", "version", "kiln_version"];

/// Writes a value as text: one value on each line, a row of numbers on one line, and the keys sorted. The data of a module,
/// which is under a `json` key, keeps the order of its keys, because the module may read it in that order.
pub fn to_text(value: &Value) -> String {
    let mut text = String::new();
    write(&mut text, value, 0, false);
    text + "\n"
}

/// Writes one value, whose lines go in by `depth` steps.
fn write(text: &mut String, value: &Value, depth: usize, keep_order: bool) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            let lines = keys(map, depth == 0, keep_order).into_iter();
            wrap(text, ['{', '}'], depth, lines, |text, key| {
                *text += &format!("{}: ", Value::from(key));
                write(text, &map[key], depth + 1, keep_order || key == "json");
            });
        }
        Value::Array(list) if is_row(list) => {
            let row: Vec<_> = list.iter().map(Value::to_string).collect();
            *text += &format!("[{}]", row.join(", "));
        }
        Value::Array(list) if !list.is_empty() => {
            wrap(text, ['[', ']'], depth, list.iter(), |text, item| write(text, item, depth + 1, keep_order));
        }
        other => *text += &other.to_string(),
    }
}

/// Writes items between two brackets, each on its own line.
fn wrap<T>(text: &mut String, brackets: [char; 2], depth: usize, items: impl Iterator<Item = T>, mut write: impl FnMut(&mut String, T)) {
    text.push(brackets[0]);
    for (n, item) in items.enumerate() {
        *text += if n == 0 { "\n" } else { ",\n" };
        *text += &"  ".repeat(depth + 1);
        write(text, item);
    }
    text.push('\n');
    *text += &"  ".repeat(depth);
    text.push(brackets[1]);
}

/// The keys of an object in the order to write them.
fn keys(map: &Map<String, Value>, is_top: bool, keep_order: bool) -> Vec<&str> {
    let mut keys: Vec<_> = map.keys().map(String::as_str).collect();
    if !keep_order {
        let place = |key: &str| FIRST.iter().position(|first| is_top && *first == key).unwrap_or(FIRST.len());
        keys.sort_by_key(|key| (place(key), *key));
    }
    keys
}

/// Whether a list reads best on one line: a colour, a position, a square of a picture. Not a list of names, where two people
/// can each add one.
fn is_row(list: &[Value]) -> bool {
    let is_name = |item: &Value| item.is_string();
    list.iter().all(|item| !item.is_object() && !item.is_array()) && !list.iter().all(is_name)
}
