use super::*;

#[test]
fn every_default_shortcut_parses_and_is_used_once() {
    let mut seen: Vec<Combo> = vec![];
    for (id, _, text) in COMMANDS {
        // No default key: the command is only in the menus and the palette.
        if text.is_empty() {
            continue;
        }
        let combo: Combo = parse(text).unwrap_or_else(|| panic!("{id} uses {text}"));
        assert!(!seen.contains(&combo), "{id} shares {text}");
        seen.push(combo);
    }
}
