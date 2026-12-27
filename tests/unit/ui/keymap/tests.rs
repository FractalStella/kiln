use super::*;

const TRANSFORM: Action = Action::new("transform", "Transform").keys(Modifiers::COMMAND, Key::T);
const GRID: Action = Action::new("grid", "Grid").keys(Modifiers::NONE, Key::H);
const FIT: Action = Action::new("fit", "Fit in view");

#[test]
fn keys_round_trip_as_text() {
    let k = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::C);
    assert_eq!(to_text(&k), "Ctrl+Shift+C");
    assert_eq!(from_text("Ctrl+Shift+C"), Some(k));
    assert_eq!(from_text("OpenBracket").map(|k| k.logical_key), Some(Key::OpenBracket));
    assert_eq!(from_text("Hyper+T"), None);
    assert_eq!(from_text(""), None);
}

#[test]
fn labels_use_symbols_for_punctuation() {
    assert_eq!(label(&KeyboardShortcut::new(Modifiers::NONE, Key::OpenBracket)), "[");
    assert_eq!(label(&KeyboardShortcut::new(Modifiers::COMMAND, Key::T)), "Ctrl+T");
}

#[test]
fn choices_override_defaults_and_reset() {
    let tab = "keymap_test_tab";
    assert_eq!(keys(tab, &TRANSFORM), TRANSFORM.keys);
    set(tab, &TRANSFORM, Some(KeyboardShortcut::new(Modifiers::ALT, Key::T)));
    assert_eq!(keys_label(tab, &TRANSFORM).as_deref(), Some("Alt+T"));
    assert!(is_changed(tab, &TRANSFORM));
    set(tab, &GRID, None);
    assert_eq!(keys(tab, &GRID), None, "a removed key stays removed");
    assert_eq!(tooltip(tab, &GRID), "Grid");
    set(tab, &TRANSFORM, TRANSFORM.keys);
    assert!(!is_changed(tab, &TRANSFORM), "the default again forgets the choice");
    reset_tab(tab);
    assert_eq!(keys(tab, &GRID), GRID.keys);
}

#[test]
fn reserved_keys_and_clashes() {
    let pressed = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    assert_eq!(reserved_for(&KeyboardShortcut::new(pressed, Key::S)), Some("save"));
    assert_eq!(reserved_for(&KeyboardShortcut::new(Modifiers::COMMAND, Key::T)), None);
    let list = [TRANSFORM, GRID, FIT];
    let h = KeyboardShortcut::new(Modifiers::NONE, Key::H);
    assert_eq!(clashes("keymap_clash_tab", list.iter(), &FIT, &h).len(), 1);
    assert!(clashes("keymap_clash_tab", list.iter(), &GRID, &h).is_empty());
}

#[test]
fn reserved_keys_are_shown_from_their_one_list() {
    assert_eq!(reserved_label("undo").as_deref(), Some("Ctrl+Z"));
    assert_eq!(reserved_label("nothing"), None);
}

#[test]
fn every_punctuation_key_shows_as_its_character() {
    let punctuation = [
        Key::Colon,
        Key::Comma,
        Key::Backslash,
        Key::Slash,
        Key::Pipe,
        Key::Questionmark,
        Key::Exclamationmark,
        Key::OpenBracket,
        Key::CloseBracket,
        Key::OpenCurlyBracket,
        Key::CloseCurlyBracket,
        Key::Backtick,
        Key::Minus,
        Key::Period,
        Key::Plus,
        Key::Equals,
        Key::Semicolon,
        Key::Quote,
    ];
    for key in punctuation {
        let text = label(&KeyboardShortcut::new(Modifiers::COMMAND, key));
        assert_eq!(text.chars().count(), "Ctrl+x".len(), "{text}");
        // A menu row draws it as key caps.
        assert_eq!(crate::theme::split_keys(&format!("Rulers  {text}")), ("Rulers", text.as_str()));
        let caps = crate::theme::key_names(&text);
        assert_eq!(caps, ["Ctrl", &text["Ctrl+".len()..]]);
    }
}

#[test]
fn undo_and_redo_are_told_apart() {
    let press = |modifiers: Modifiers, key: Key| {
        let ctx = egui::Context::default();
        let event = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let mut got = None;
        let _ = ctx.run_ui(egui::RawInput { events: vec![event], ..Default::default() }, |ui| {
            got = got.or(undo_pressed(ui.ctx()));
        });
        got
    };
    assert_eq!(press(Modifiers::COMMAND, Key::Z), Some(false));
    assert_eq!(press(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z), Some(true));
    assert_eq!(press(Modifiers::COMMAND, Key::Y), Some(true));
    assert_eq!(press(Modifiers::NONE, Key::Z), None);
}

/// On a slow frame a quick Ctrl+N arrives whole: Ctrl is up again before the frame looks at the keys.
#[test]
fn a_quick_shortcut_counts_after_ctrl_is_let_go() {
    let key = |pressed: bool, modifiers: Modifiers| egui::Event::Key { key: Key::N, physical_key: None, pressed, repeat: false, modifiers };
    let ctx = egui::Context::default();
    let mut raw = egui::RawInput::default();
    raw.events = vec![
        egui::Event::ModifiersChanged(Modifiers::COMMAND),
        key(true, Modifiers::COMMAND),
        key(false, Modifiers::COMMAND),
        egui::Event::ModifiersChanged(Modifiers::NONE),
    ];
    let mut got = None;
    let _ = ctx.run_ui(raw, |ui| {
        let c = ui.ctx();
        got.get_or_insert_with(|| {
            [
                take_key(c, Modifiers::COMMAND | Modifiers::SHIFT, Key::N),
                take_key(c, Modifiers::COMMAND, Key::N),
                take_key(c, Modifiers::COMMAND, Key::N),
            ]
        });
    });
    assert_eq!(got, Some([false, true, false]), "with its own modifiers, and once");
}

#[test]
fn a_tooltip_shows_every_shortcut_and_a_menu_the_first() {
    let tab = "keymap_also_tab";
    const ALSO: &[KeyboardShortcut] = &[KeyboardShortcut::new(Modifiers::NONE, Key::X)];
    let delete = Action::new("delete", "Delete").keys(Modifiers::NONE, Key::Delete).also(ALSO);
    assert_eq!(tooltip(tab, &delete), "Delete (Delete / X)");
    assert_eq!(menu_label(tab, &delete), "Delete  Delete");
    assert_eq!(all_keys_label(tab, &FIT), None);
    set(tab, &delete, Some(KeyboardShortcut::new(Modifiers::ALT, Key::T)));
    assert_eq!(tooltip(tab, &delete), "Delete (Alt+T)", "the others stop working when the keys are changed");
    reset_tab(tab);
}
