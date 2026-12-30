use super::*;
use crate::ui::key_list::Runs;
use egui::{Event, Modifiers};

const TRANSFORM: Action = Action::new("transform", "Transform").keys(Modifiers::COMMAND, Key::T);
const TILE: Action = Action::new("tile", "Tile").keys(Modifiers::NONE, Key::T);

/// What a real keyboard sends for Ctrl+Alt+Shift: ctrl and command both set (`Modifiers::COMMAND` alone is only what
/// code writes).
fn pressed(ctrl: bool, alt: bool, shift: bool) -> Modifiers {
    Modifiers { ctrl, command: ctrl, alt, shift, ..Modifiers::NONE }
}

static RECORDED: KeyList = KeyList::new("shortcuts_record_test", "Test", Runs::ByShell, &[("Test", &[TILE])]);
static MODIFIERS: KeyList = KeyList::new("shortcuts_modifier_test", "Test", Runs::ByShell, &[("Test", &[TILE])]);
static TICKED: KeyList = KeyList::new("shortcuts_tick_test", "Test", Runs::ByShell, &[("Test", &[TILE])]);

fn record(list: &'static KeyList, action: &Action, mods: Modifiers, key: Key) {
    let ctx = egui::Context::default();
    let mut editor = KeyEditor { waiting: Some((list.id, action.id)), refused: None };
    let raw = egui::RawInput {
        // A modifier sends a press of its own before the key.
        events: vec![
            Event::ModifiersChanged(mods),
            Event::Key { key: Key::ControlLeft, physical_key: None, pressed: true, repeat: false, modifiers: mods },
            Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods },
        ],
        ..Default::default()
    };
    let _ = ctx.run_ui(raw, |ui| editor.listen(ui.ctx(), &[list]));
}

#[test]
fn keys_with_ctrl_alt_and_shift_can_be_recorded_and_then_run_the_action() {
    for (ctrl, alt, shift) in [(true, false, false), (true, false, true), (false, true, false), (true, true, false), (false, false, true)] {
        let tab = RECORDED.id;
        let mods = pressed(ctrl, alt, shift);
        record(&RECORDED, &TILE, mods, Key::J);
        let keys = keymap::keys(tab, &TILE).unwrap_or_else(|| panic!("nothing recorded for {mods:?}"));
        assert_eq!(keys.logical_key, Key::J);
        assert!(mods.matches_exact(keys.modifiers), "recorded {keys:?} does not match what was pressed ({mods:?})");
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            events: vec![
                Event::ModifiersChanged(mods),
                Event::Key { key: Key::J, physical_key: Some(Key::J), pressed: true, repeat: false, modifiers: mods },
            ],
            ..Default::default()
        };
        let mut ran = false;
        let _ = ctx.run_ui(raw, |ui| ran = ui.input_mut(|i| TILE.pressed_with(Some(keys), i, false)));
        assert!(ran, "{mods:?} did not run the action");
        keymap::reset_tab(tab);
    }
}

/// The editor takes `events` while it waits for the keys of `action`; what it then has.
fn take(list: &'static KeyList, action: &Action, events: Vec<Event>) -> (Option<String>, bool) {
    let ctx = egui::Context::default();
    let mut editor = KeyEditor { waiting: Some((list.id, action.id)), refused: None };
    let _ = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| editor.take(ui.ctx(), list.id, action));
    (keymap::keys(list.id, action).map(|k| keymap::label(&k)), editor.waiting.is_some())
}

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }
}

#[test]
fn a_modifier_is_waited_past_and_super_is_left_out() {
    let tab = MODIFIERS.id;
    for modifier in [Key::ControlLeft, Key::ShiftRight, Key::AltLeft, Key::SuperLeft] {
        let (keys, waiting) = take(&MODIFIERS, &TILE, vec![press(modifier, Modifiers::NONE)]);
        assert!(waiting && keys.as_deref() == Some("T"), "{modifier:?} was taken: {keys:?}");
    }
    // egui has no Super modifier outside macOS: Super with a letter records the letter.
    let (keys, _) = take(&MODIFIERS, &TILE, vec![press(Key::SuperLeft, Modifiers::NONE), press(Key::J, Modifiers::NONE)]);
    assert_eq!(keys.as_deref(), Some("J"));
    keymap::reset_tab(tab);
}

#[test]
fn a_held_action_takes_a_modifier_and_a_modifier_saved_for_another_is_forgotten() {
    const HOLD: Action = Action::new("hold", "Hold").held(Key::Space);
    static HELD: KeyList = KeyList::new("shortcuts_held_test", "Test", Runs::InTab, &[("Test", &[HOLD])]);
    let (keys, waiting) = take(&HELD, &HOLD, vec![press(Key::AltLeft, Modifiers::ALT)]);
    assert!(!waiting && keys.is_some_and(|k| k.contains("Alt")));
    keymap::reset_tab(HELD.id);
    static OLD: KeyList = KeyList::new("shortcuts_old_test", "Test", Runs::ByShell, &[("Test", &[TILE])]);
    // What beta 44 saved for a combination.
    keymap::set(OLD.id, &TILE, Some(KeyboardShortcut::new(Modifiers::NONE, Key::ControlLeft)));
    assert_eq!(keymap::keys(OLD.id, &TILE), TILE.keys);
    assert!(!keymap::is_changed(OLD.id, &TILE));
    assert!(keymap::from_saved("ControlLeft", false).is_none());
    keymap::reset_tab(OLD.id);
}

#[test]
fn ctrl_t_runs_the_action_that_has_it_and_not_the_one_on_plain_t() {
    let mods = pressed(true, false, false);
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        events: vec![
            Event::ModifiersChanged(mods),
            Event::Key { key: Key::T, physical_key: Some(Key::T), pressed: true, repeat: false, modifiers: mods },
        ],
        ..Default::default()
    };
    let (mut a, mut b) = (false, false);
    let _ = ctx.run_ui(raw, |ui| {
        a = ui.input_mut(|i| TILE.pressed(i, false));
        b = ui.input_mut(|i| TRANSFORM.pressed(i, false));
    });
    assert!(!a && b);
}

#[test]
fn the_tick_boxes_add_modifiers_to_the_key() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let tab = TICKED.id;
    let mut editor = KeyEditor::default();
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 500.0)).build_ui(move |ui| {
        let action = TICKED.find("tile").unwrap();
        editor.row(ui, &TICKED, action);
    });
    h.run_steps(3);
    h.get_by_label("Shift").click();
    h.run_steps(3);
    h.get_by_label("Ctrl").click();
    h.run_steps(3);
    let k = keymap::keys(tab, &TILE).unwrap();
    assert_eq!(k.logical_key, Key::T);
    assert!(k.modifiers.shift && k.modifiers.command && !k.modifiers.alt, "{k:?}");
    keymap::reset_tab(tab);
}

#[test]
fn a_key_kiln_keeps_is_refused_with_the_reason() {
    let ctx = egui::Context::default();
    let mut editor = KeyEditor { waiting: Some((RECORDED.id, "tile")), refused: None };
    let mods = pressed(true, false, false);
    let event = Event::Key { key: Key::S, physical_key: None, pressed: true, repeat: false, modifiers: mods };
    let _ = ctx.run_ui(egui::RawInput { events: vec![event], ..Default::default() }, |ui| editor.listen(ui.ctx(), &[&RECORDED]));
    assert!(editor.refused.as_deref().is_some_and(|why| why.contains("save")), "{:?}", editor.refused);
    assert!(editor.waiting.is_none());
}
