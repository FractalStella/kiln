use super::*;

#[test]
fn settings_round_trip_and_fill_missing_fields() {
    let s = Settings { font_size: 15.0, jetbrains_keys: true, ..Settings::default() };
    let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(back, s);
    let old: Settings = serde_json::from_str(r#"{"tab_size": 2}"#).unwrap();
    assert_eq!(old.tab_size, 2);
    assert!(old.line_numbers);
    let v = Settings { font_size: 99.0, tab_size: 0, ..Settings::default() }.view();
    assert_eq!(v.font_size, 32.0);
    assert_eq!(v.tab_size, 1);
}

#[test]
fn the_palette_lists_extra_commands() {
    assert!(PALETTE_EXTRA.iter().any(|(id, _)| *id == "code_debug"));
}
