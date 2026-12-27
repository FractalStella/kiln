use super::*;

#[test]
fn keys_from_the_old_settings_move_once() {
    let action = KEYS.find("ruler").expect("the ruler");
    let mut saved = serde_json::Map::new();
    saved.insert("cmd:ruler".into(), "Ctrl+Alt+R".into());
    saved.insert("tool_rect".into(), "Not a key".into());
    // The palette's: Kiln keeps it.
    saved.insert("cmd:drawer".into(), "Ctrl+K".into());
    saved.insert("gone".into(), "G".into());
    adopt(&saved);
    assert_eq!(KEYS.label("ruler"), "Ctrl+Alt+R");
    assert_eq!(KEYS.label("tool_rect"), "T");
    assert_eq!(KEYS.label("drawer"), "Ctrl+Space");
    // A choice made since stays.
    saved.insert("cmd:ruler".into(), "U".into());
    adopt(&saved);
    assert_eq!(KEYS.label("ruler"), "Ctrl+Alt+R");
    crate::ui::keymap::set(KEYS.id, action, action.keys);
}

#[test]
fn a_command_runs_on_its_keys_and_redo_on_both() {
    let press = |modifiers: M, key: Key| {
        let ctx = egui::Context::default();
        let event = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let input = egui::RawInput { events: vec![egui::Event::ModifiersChanged(modifiers), event], ..Default::default() };
        let mut hits = vec![];
        let _ = ctx.run_ui(input, |ui| hits = pressed(ui.ctx()));
        hits
    };
    assert_eq!(press(NONE, Key::F5), ["play"]);
    assert_eq!(press(CTRL, Key::Y), ["redo"]);
    assert_eq!(press(CTRL_SHIFT, Key::Z), ["redo"]);
    assert_eq!(press(NONE, Key::Q), [""; 0], "the view looks for its tools itself");
}
