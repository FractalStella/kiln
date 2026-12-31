//! Shortcuts as key caps.
mod common;

use common::{frame, kiln};
use egui::{Shape, pos2};
use kiln_look::colours::TEXT_MUTED;
use kiln_look::keys;

#[test]
fn each_key_of_a_shortcut_gets_its_own_cap() {
    assert_eq!(keys::key_names("Ctrl+Shift+G"), ["Ctrl", "Shift", "G"]);
    assert_eq!(keys::key_names("Ctrl K"), ["Ctrl", "K"]);
    assert_eq!(keys::key_names("Ctrl+Num +"), ["Ctrl", "Num", "+"]);
    assert_eq!(keys::key_names("Ctrl++"), ["Ctrl", "+"]);
    assert_eq!(keys::key_names("Button Up"), ["Button Up"], "a button is one key");
    assert!(keys::key_names("").is_empty());
}

#[test]
fn the_caps_end_where_they_are_told_and_take_the_room_they_say() {
    let (mut said, mut used) = (0.0, 0.0);
    let shapes = frame(&kiln(), |ui| {
        said = keys::width(ui.painter(), "Delete / Ctrl+X");
        used = keys::draw(ui.painter(), pos2(200.0, 50.0), "Delete / Ctrl+X", TEXT_MUTED);
    });
    let caps: Vec<_> = shapes.iter().filter_map(|shape| if let Shape::Rect(r) = shape { Some(r.rect) } else { None }).collect();
    // Three keys; the slash between the two shortcuts has no outline.
    assert_eq!(caps.len(), 3);
    assert_eq!(said, used);
    assert!((caps[2].right() - 200.0).abs() < 0.01 && (caps[0].left() - (200.0 - said)).abs() < 0.01, "{caps:?}");
    assert!(caps.windows(2).all(|pair| pair[0].right() < pair[1].left()));
}

#[test]
fn keys_are_told_from_words() {
    for keys in ["Ctrl+D", "Delete / Backspace", "F12", "[ ]", "Ctrl+Num +", "Ctrl+/", "Ctrl+Alt+PageUp", "Ctrl+-", "Ctrl+D / Button 12"] {
        assert!(kiln_look::keys::are_keys(keys), "{keys}");
    }
    for words in ["", "Space+drag", "Middle drag", "Ctrl+click", "Ctrl+D or drag", "F1st"] {
        assert!(!kiln_look::keys::are_keys(words), "{words}");
    }
}
