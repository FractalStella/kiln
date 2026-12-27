use super::*;

#[test]
fn ids_are_unique_and_keys_do_not_clash() {
    let mut ids: Vec<_> = KEYS.actions().map(|a| a.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), KEYS.actions().count());
    let keyed: Vec<_> = KEYS.actions().filter_map(|a| a.keys.map(|k| (k, a.id))).collect();
    for (n, (k, id)) in keyed.iter().enumerate() {
        assert!(keyed[n + 1..].iter().all(|(o, _)| o != k), "{id} shares its keys");
        assert!(crate::ui::keymap::reserved_for(k).is_none(), "{id} uses a key Kiln keeps");
    }
}

#[test]
fn the_one_key_set_is_the_classic_one() {
    use egui::KeyboardShortcut;
    let want = [
        ("tool_brush", Some(KeyboardShortcut::new(M::NONE, Key::B))),
        ("tool_pencil", Some(KeyboardShortcut::new(M::SHIFT, Key::B))),
        ("tool_line", None),
        ("tool_rect", Some(KeyboardShortcut::new(M::NONE, Key::U))),
        ("shape_form", Some(KeyboardShortcut::new(M::SHIFT, Key::U))),
        ("tool_gradient", Some(KeyboardShortcut::new(M::SHIFT, Key::G))),
        ("tool_lasso", Some(KeyboardShortcut::new(M::NONE, Key::L))),
        ("tool_text", Some(KeyboardShortcut::new(M::NONE, Key::T))),
        ("grid", None),
        ("tile", None),
    ];
    for (id, keys) in want {
        let a = KEYS.find(id).expect("action");
        assert_eq!(a.keys, keys, "{id}");
    }
}

#[test]
fn view_actions_are_real_actions_and_picture_actions_are_not_view_actions() {
    for a in KEYS.actions().filter(|a| view_only(a.id)) {
        assert!(!a.id.starts_with("tool_"), "{}: picking a tool still ends a transform", a.id);
    }
    for id in [
        "zoom_in",
        "zoom_out",
        "fit",
        "actual_size",
        "rotate_left",
        "rotate_right",
        "rotate_reset",
        "brush_bigger",
        "brush_smaller",
        "hard_pixels",
    ] {
        assert!(KEYS.find(id).is_some(), "{id} is an action");
        assert!(view_only(id), "{id} leaves a transform or adjustment open");
    }
    for id in ["select_all", "deselect", "erase_selection", "transform", "copy_canvas", "levels", "next_canvas", "tool_brush"] {
        assert!(!view_only(id), "{id} changes the picture, the selection or the canvas");
    }
}
