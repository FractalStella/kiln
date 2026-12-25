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

#[test]
fn the_open_folder_picked_again_closes_nothing_and_another_keeps_what_is_known_of_unsaved_files() {
    let root = std::env::temp_dir().join(format!("kiln-code-same-folder-{}", std::process::id()));
    let other = root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let file = root.join("a.txt");
    std::fs::write(&file, "one\n").unwrap();
    let mut code = Code::new();
    code.open_folder(root.clone());
    assert!(code.open_file(&file, None));
    code.leave = Some(Leave::Folder(root.clone(), None));
    code.leave_window(&egui::Context::default());
    assert!(code.leave.is_none());
    assert_eq!(code.docs.len(), 1);
    code.docs[0].text.push_str("two\n");
    code.conflicts.insert(file.clone());
    code.open_folder(other);
    assert!(code.conflicts.contains(&file), "Save all still leaves the other program's text alone");
    let _ = std::fs::remove_dir_all(root);
}
