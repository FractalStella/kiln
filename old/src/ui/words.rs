//! Wording and selection for the interface. They came back from `base/`, and wait here until the interface is rebuilt.

/// The name to show for something its owner has not named yet.
pub fn or_untitled(name: &str) -> &str {
    if name.trim().is_empty() { "Untitled" } else { name }
}

/// What to do about a failed download or web request, from the raw error. The raw text belongs under "Details".
pub fn network_advice(raw: &str) -> &'static str {
    let raw = raw.to_ascii_lowercase();
    if raw.contains("certificate") || raw.contains("unknownissuer") {
        "The secure connection was refused. Check the computer's clock, proxy or antivirus, then try again."
    } else if ["proxy", "dns", "connect", "timed out", "timeout", "resolve", "network"].iter().any(|k| raw.contains(k)) {
        "Check the internet connection, then try again."
    } else {
        "Try again in a while."
    }
}

/// A number as people read it: a value that rounds to zero has no minus sign ("-0.00" is "0.00").
pub fn no_minus_zero(number: String) -> String {
    match number.strip_prefix(['-', '−']) {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.' | ',')) => rest.to_string(),
        _ => number,
    }
}

/// The items from `from` to `to` in list order, both kept, for Shift+click. Only `to` when one of them is not listed.
pub fn range_between<T: PartialEq + Copy>(order: &[T], from: T, to: T) -> Vec<T> {
    let (Some(a), Some(b)) = (order.iter().position(|x| *x == from), order.iter().position(|x| *x == to)) else { return vec![to] };
    order[a.min(b)..=a.max(b)].to_vec()
}

#[cfg(test)]
#[path = "../../tests/unit/ui/words/tests.rs"]
mod tests;
