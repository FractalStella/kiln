// Advice on network errors is in crates/controls/src/message.rs, Shift+click in crates/controls/src/list/row.rs.
//! Wording and selection for the interface. They came back from `base/`, and wait here until the interface is rebuilt.

/// The name to show for something its owner has not named yet.
pub fn or_untitled(name: &str) -> &str {
    if name.trim().is_empty() { "Untitled" } else { name }
}

/// A number as people read it: a value that rounds to zero has no minus sign ("-0.00" is "0.00").
pub fn no_minus_zero(number: String) -> String {
    match number.strip_prefix(['-', '−']) {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.' | ',')) => rest.to_string(),
        _ => number,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/words/tests.rs"]
mod tests;
