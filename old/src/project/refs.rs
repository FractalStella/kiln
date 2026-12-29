//! What a rename in a script asks before `renamed` of `game/`, for the piece with the script languages.

/// True when the script source declares `old` as an exported variable.
pub fn exports_var(source: &str, name: &str) -> bool {
    let mut exported = false;
    for line in source.lines() {
        let t = line.trim();
        let declares = |rest: &str| {
            let rest = rest.trim_start();
            rest.strip_prefix(name).is_some_and(|after| after.starts_with([' ', ':', '=']) || after.is_empty())
        };
        if t.starts_with("@export") {
            if let Some(at) = t.find("var ") {
                if declares(&t[at + 4..]) {
                    return true;
                }
            }
            exported = true;
            continue;
        }
        if exported && t.strip_prefix("var ").is_some_and(declares) {
            return true;
        }
        exported = false;
    }
    false
}

#[cfg(test)]
#[path = "../../tests/unit/project/refs/tests.rs"]
mod tests;
