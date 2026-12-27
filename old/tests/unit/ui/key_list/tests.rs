use super::*;

const NONE: Modifiers = Modifiers::NONE;

macro_rules! list {
    ($name:ident, $id:literal) => {
        static $name: KeyList = KeyList::new(
            $id,
            "Test",
            Runs::InTab,
            &[(
                "Test",
                &[
                    Action::new("fit", "Fit").keys(NONE, Key::F),
                    Action::new("delete", "Delete").keys(NONE, Key::Delete).also(&[KeyboardShortcut::new(NONE, Key::Backspace)]),
                    Action::new("copy", "Duplicate").keys(Modifiers::COMMAND, Key::D),
                    Action::new("fly", "Fly").held(Key::W),
                ],
            )],
        );
    };
}
list!(SWAPPED, "key_list_swap_test");
list!(HELD, "key_list_held_test");
list!(SHOWN, "key_list_shown_test");

/// One of them counts for the whole program: the lists `shown` looks in.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn give(list: &KeyList, id: &str, mods: Modifiers, key: Key) {
    keymap::set(list.id, list.find(id).unwrap(), Some(KeyboardShortcut::new(mods, key)));
}

/// What a tab with `lists` sees when `key` is pressed, and whether it was put back for the shell.
fn seen(lists: &'static [&'static KeyList], mods: Modifiers, key: Key) -> Option<KeyboardShortcut> {
    let ctx = Context::default();
    let mods = as_pressed(mods);
    let event = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods };
    let mut seen = None;
    let _ = ctx.run_ui(egui::RawInput { events: vec![Event::ModifiersChanged(mods), event], ..Default::default() }, |ui| {
        let ctx = ui.ctx();
        let swapped = swap_in(ctx, lists);
        seen = ctx.input(|i| i.events.iter().find_map(press).map(|(k, _)| k));
        if let Some(k) = &seen {
            assert_eq!(modifiers(ctx.input(|i| i.modifiers)), modifiers(k.modifiers), "code that asks for the modifiers agrees");
        }
        swapped.put_back(ctx);
        assert_eq!(ctx.input(|i| i.modifiers), mods);
    });
    seen
}

#[test]
fn chosen_keys_reach_the_code_as_the_keys_it_looks_for() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    static LISTS: &[&KeyList] = &[&SWAPPED];
    let is = |got: Option<KeyboardShortcut>, mods, key| got.is_some_and(|k| same(&k, &KeyboardShortcut::new(mods, key)));
    assert!(is(seen(LISTS, NONE, Key::F), NONE, Key::F), "untouched");
    give(&SWAPPED, "fit", Modifiers::COMMAND, Key::J);
    assert!(is(seen(LISTS, Modifiers::COMMAND, Key::J), NONE, Key::F));
    assert_eq!(seen(LISTS, NONE, Key::F), None, "the old key does nothing now");
    assert!(is(seen(LISTS, NONE, Key::Q), NONE, Key::Q), "a key of no action passes");
    give(&SWAPPED, "copy", NONE, Key::F);
    assert!(is(seen(LISTS, NONE, Key::F), Modifiers::COMMAND, Key::D), "a freed key can be given to another action");
    give(&SWAPPED, "delete", NONE, Key::X);
    assert_eq!(seen(LISTS, NONE, Key::Backspace), None, "the second default goes with the first");
    keymap::reset_tab(SWAPPED.id);
}

#[test]
fn a_held_key_is_held_as_the_one_the_code_looks_for() {
    let down = HashSet::from([Key::I, Key::F]);
    assert_eq!(down_for_code(&[&HELD], &down), down);
    give(&HELD, "fly", NONE, Key::I);
    assert_eq!(down_for_code(&[&HELD], &down), HashSet::from([Key::I, Key::F, Key::W]));
    assert_eq!(down_for_code(&[&HELD], &HashSet::from([Key::W])), HashSet::new());
    keymap::reset_tab(HELD.id);
}

#[test]
fn written_hints_show_the_chosen_keys() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    static LISTS: &[&KeyList] = &[&SHOWN];
    *NOW.lock().unwrap() = LISTS;
    assert_eq!(shown("Del"), None);
    assert_eq!(shown_tip("Remove it (Del)"), "Remove it (Delete / Backspace)", "a tooltip names the second shortcut too");
    give(&SHOWN, "delete", NONE, Key::X);
    keymap::set(SHOWN.id, SHOWN.find("copy").unwrap(), None);
    assert_eq!(shown("Del").as_deref(), Some("X"));
    assert_eq!(shown_tip("Remove it (Delete)"), "Remove it (X)");
    assert_eq!(shown_tip("Duplicate (Ctrl+D)"), "Duplicate");
    assert_eq!(shown_tip("Fit in view (F)"), "Fit in view (F)");
    assert_eq!(shown_tip("Size (in pixels)"), "Size (in pixels)");
    keymap::reset_tab(SHOWN.id);
    *NOW.lock().unwrap() = &[];
}
