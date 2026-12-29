//! A value as the engine writes it: `"text"`, `1280`, `Vector2(1, 2)`.

use std::fmt;

/// The engine's text for a value. `From` makes one, the methods read it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Value(pub String);

impl Value {
    /// The engine's type with numbers in it: `Value::of("Color", &[1.0, 0.5, 0.0, 1.0])`.
    pub fn of(kind: &str, numbers: &[f64]) -> Value {
        let numbers: Vec<String> = numbers.iter().map(|n| Value::from(*n).0).collect();
        Value(format!("{kind}({})", numbers.join(", ")))
    }

    /// The text without its quotes. None when the value is not a text.
    pub fn text(&self) -> Option<String> {
        let (text, end) = read_quoted(self.0.trim())?;
        (end == self.0.trim().len()).then_some(text)
    }

    /// Whether it is on. None when the value is neither `true` nor `false`.
    pub fn is_on(&self) -> Option<bool> {
        self.0.trim().parse().ok()
    }

    /// The numbers in it: one for `1280`, two for `Vector2(1, 2)`.
    pub fn numbers(&self) -> Vec<f64> {
        let all = self.0.trim();
        let inside = all.split_once('(').map_or(all, |(_, rest)| rest.trim_end_matches(')'));
        inside.split(',').filter_map(|n| n.trim().parse().ok()).collect()
    }

    /// The texts in it, for a list of texts.
    pub fn texts(&self) -> Vec<String> {
        let mut found = vec![];
        let mut rest = self.0.as_str();
        while let Some(at) = rest.find('"') {
            let Some((text, end)) = read_quoted(&rest[at..]) else { break };
            found.push(text);
            rest = &rest[at + end..];
        }
        found
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value(format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")))
    }
}

impl From<bool> for Value {
    fn from(on: bool) -> Value {
        Value(on.to_string())
    }
}

impl From<i64> for Value {
    fn from(number: i64) -> Value {
        Value(number.to_string())
    }
}

impl From<f64> for Value {
    /// Always with a point, which tells the engine that it is not a whole number.
    fn from(number: f64) -> Value {
        match number {
            n if n.is_nan() => Value("nan".into()),
            n if n.is_infinite() => Value(if n > 0.0 { "inf" } else { "-inf" }.into()),
            n => Value(format!("{n:?}")),
        }
    }
}

impl From<&[String]> for Value {
    fn from(texts: &[String]) -> Value {
        let texts: Vec<String> = texts.iter().map(|text| Value::from(text.as_str()).0).collect();
        Value(format!("PackedStringArray({})", texts.join(", ")))
    }
}

/// Reads the text between the quote that `from` begins with and the one that ends it, and tells where that is.
fn read_quoted(from: &str) -> Option<(String, usize)> {
    let mut chars = from.strip_prefix('"')?.char_indices();
    let mut text = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((text, at + 2)),
            '\\' => match chars.next()?.1 {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                code @ ('u' | 'U') => {
                    let digits: String = chars.by_ref().take(if code == 'u' { 4 } else { 6 }).map(|(_, digit)| digit).collect();
                    text.push(u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                other => text.push(other),
            },
            other => text.push(other),
        }
    }
    None
}
