// Key caps are in crates/look/src/keys.rs. What is left finds a shortcut at the end of a label: the new controls are told
// their shortcut instead. Search and Markdown still ask whether a text is one.
use super::*;

/// Words that name a key.
const MODIFIERS: &[&str] =
    &["Ctrl", "Shift", "Alt", "Cmd", "Esc", "Enter", "Space", "Tab", "Del", "Delete", "Home", "End", "Num", "Numpad"];
/// Stands between shortcuts that do the same: "Delete / Backspace".
pub const OR: &str = " / ";

pub(crate) fn is_function_key(word: &str) -> bool {
    word.strip_prefix('F').is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()))
}

/// Punctuation keys a shortcut can use ("Ctrl+.").
const PUNCTUATION_KEYS: &str = "+.,/;[]-=`'\\:|?!{}";

/// One letter, digit or punctuation key on its own: "Frame it   F", "Ctrl+.".
fn is_single_key(word: &str) -> bool {
    let mut c = word.chars();
    c.next().is_some_and(|k| k.is_ascii_uppercase() || k.is_ascii_digit() || PUNCTUATION_KEYS.contains(k)) && c.next().is_none()
}

/// Splits a label that ends in a shortcut ("Duplicate   Ctrl+D", "Search  Ctrl K") into the label and the keys.
/// The shortcut is what follows the last run of two or more spaces, when every key of it is a modifier or named key,
/// a function key, or one letter or digit.
/// A label without one comes back whole, with empty keys.
pub fn split_keys(text: &str) -> (&str, &str) {
    let text = text.trim_end();
    let Some(at) = text.rfind("  ") else { return (text, "") };
    let keys = text[at..].trim();
    // Every part must be a key, so "3   Delete Sprite2D" or a game named "Space Shooter" stays whole.
    if is_shortcut(keys) { (text[..at].trim_end(), keys) } else { (text, "") }
}

/// Whether every part of `keys` is a key: a modifier or named key, a function key, or one letter or digit.
/// "F12  or  Ctrl+click" is not: "or" and "click" are words.
pub fn is_shortcut(keys: &str) -> bool {
    let is_key = |k: &str| MODIFIERS.contains(&k) || is_function_key(k) || is_single_key(k);
    keys.split(OR).all(|chord| {
        let names = key_names(chord);
        !names.is_empty() && names.iter().all(|k| is_key(k))
    })
}
