//! Finding a character by its letter, its name, its set or its code.
use super::names;

/// Hex digits without U+ before them are a code from this many on: fewer are more likely a word, such as "add".
const BARE_CODE: usize = 4;

/// Whether `query` finds `c`, which the grid shows as `label` in the set named `set`. Pure.
pub fn finds(query: &str, c: char, label: &str, set: &str) -> bool {
    let query = query.trim().to_lowercase();
    // One letter means that letter; only longer queries are words. A ligature is found by any of its letters.
    if query.is_empty() || label.to_lowercase().contains(&query) {
        return true;
    }
    if query.chars().count() == 1 {
        return false;
    }
    let wanted = words(&query);
    has_code(&query, c) || names::of(c).is_some_and(|name| covers(&name, &wanted)) || covers(set, &wanted)
}

fn has_code(query: &str, c: char) -> bool {
    let marked = query.strip_prefix("u+").or_else(|| query.strip_prefix("0x"));
    let hex = marked.unwrap_or(query);
    let whole = (marked.is_some() || hex.len() >= BARE_CODE) && u32::from_str_radix(hex, 16) == Ok(c as u32);
    whole || marked.is_some_and(|start| !start.is_empty() && format!("{:04x}", c as u32).starts_with(start))
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// Whether each wanted word starts a word of `text`. A single letter must be a word of its own: "small e" is not eta.
fn covers(text: &str, wanted: &[String]) -> bool {
    let has = words(text);
    !wanted.is_empty() && wanted.iter().all(|w| has.iter().any(|h| if w.chars().count() == 1 { h == w } else { h.starts_with(w.as_str()) }))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/find/tests.rs"]
mod tests;
