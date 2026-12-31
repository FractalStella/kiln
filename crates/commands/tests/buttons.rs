//! Buttons of controllers and tablets run the actions that the user gave them to.
mod common;

use common::*;
use egui::{Event, Key, RawInput};
use kiln_commands::hear::{heard, is_held};
use kiln_commands::keys::record;
use kiln_commands::{Action, Fixed, Keys, buttons, fixed};
use kiln_settings::folders::Folders;

/// Moves buttons at a time and gives the ids of what ran.
fn runs(screen: &mut Screen, time: f64, moved: &[(&str, bool)]) -> Vec<&'static str> {
    let events = give_buttons(&screen.ctx, time, moved);
    screen.draw(events, |ui| heard(ui.ctx(), &[&DRAW]).iter().map(|action| action.id).collect())
}

fn bind(keys: &Keys, id: &str, button: &str) {
    keys.give_button(DRAW.id, DRAW.get(id), Some(button.to_owned())).unwrap();
}

fn bind_own(keys: &Keys, fixed: Fixed, button: &str) {
    keys.give_button(fixed::LIST, fixed.action(), Some(button.to_owned())).unwrap();
}

#[test]
fn a_button_does_nothing_until_it_is_given_and_works_beside_the_keys() {
    let mut screen = Screen::new();
    let keys = in_use(&screen.ctx);
    assert_eq!(runs(&mut screen, 0.0, &[("A", true), ("A", false)]), [""; 0]);
    bind(&keys, "duplicate", "A");
    assert_eq!(runs(&mut screen, 1.0, &[("A", true), ("A", false)]), ["duplicate"], "pressed and let go in one frame");
    assert_eq!(runs(&mut screen, 2.0, &[]), [""; 0], "once");
    let ran = screen.draw(down(CTRL, Key::D), |ui| heard(ui.ctx(), &[&DRAW]).len());
    assert_eq!(ran, 1, "its keys stay");
}

#[test]
fn what_nobody_took_is_gone_in_the_next_frame() {
    let mut screen = Screen::new();
    bind(&in_use(&screen.ctx), "duplicate", "A");
    give_buttons(&screen.ctx, 0.0, &[("A", true)]);
    assert_eq!(runs(&mut screen, 0.1, &[]), [""; 0]);
}

#[test]
fn only_some_actions_go_on_while_the_button_is_down() {
    let mut screen = Screen::new();
    let keys = in_use(&screen.ctx);
    bind(&keys, "bigger", "A");
    bind(&keys, "duplicate", "B");
    assert_eq!(runs(&mut screen, 0.0, &[("A", true), ("B", true)]), ["bigger", "duplicate"]);
    assert_eq!(runs(&mut screen, 0.2, &[]), [""; 0]);
    assert_eq!(runs(&mut screen, 0.5, &[]), ["bigger"]);
    assert_eq!(runs(&mut screen, 0.6, &[]), ["bigger"]);
    assert_eq!(runs(&mut screen, 0.7, &[("A", false)]), [""; 0]);
    assert_eq!(runs(&mut screen, 2.0, &[]), [""; 0]);
}

#[test]
fn a_held_action_goes_on_until_the_button_is_let_go_or_the_user_leaves() {
    let mut screen = Screen::new();
    bind(&in_use(&screen.ctx), "fly", "LT");
    let mut flies = |time, moved: &[(&str, bool)]| {
        give_buttons(&screen.ctx, time, moved);
        screen.draw(vec![], |ui| is_held(ui.ctx(), &DRAW, "fly"))
    };
    assert!(flies(0.0, &[("LT", true)]) && flies(3.0, &[]));
    assert!(!flies(4.0, &[("LT", false)]));
    assert!(flies(5.0, &[("LT", true)]));
    // Nobody says that it goes up while the user is in another program.
    buttons::give(&screen.ctx, &mut RawInput { focused: false, ..RawInput::default() }, []);
    give_buttons(&screen.ctx, 6.0, &[]);
    assert!(!screen.draw(vec![], |ui| is_held(ui.ctx(), &DRAW, "fly")));
}

#[test]
fn a_button_stands_in_for_kilns_own_keys() {
    let mut screen = Screen::new();
    let keys = in_use(&screen.ctx);
    for (fixed, button) in [(Fixed::Undo, "A"), (Fixed::Save, "B"), (Fixed::Copy, "X")] {
        bind_own(&keys, fixed, button);
    }
    let events = give_buttons(&screen.ctx, 0.0, &[("A", true)]);
    assert_eq!(screen.draw(events, |ui| (Fixed::Undo.pressed(ui.ctx()), Fixed::Redo.pressed(ui.ctx()))), (true, false));
    assert_eq!(give_buttons(&screen.ctx, 0.5, &[]).len(), 2, "undo goes on");
    let events = give_buttons(&screen.ctx, 1.0, &[("A", false), ("B", true)]);
    assert!(screen.draw(events, |ui| Fixed::Save.pressed(ui.ctx())));
    assert!(give_buttons(&screen.ctx, 1.5, &[]).is_empty(), "saving does not");
    assert_eq!(give_buttons(&screen.ctx, 2.0, &[("X", true)]), [Event::Copy]);
}

#[test]
fn a_button_runs_nothing_while_new_keys_are_awaited() {
    let mut screen = Screen::new();
    let keys = in_use(&screen.ctx);
    bind(&keys, "duplicate", "A");
    bind_own(&keys, Fixed::Undo, "B");
    screen.draw(vec![], |ui| record(ui.ctx()));
    assert_eq!(runs(&mut screen, 0.0, &[("A", true), ("B", true)]), [""; 0]);
}

#[test]
fn buttons_are_shown_after_the_keys_and_are_there_the_next_time() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    let keys = Keys::open(&folders).unwrap().value;
    let shown = |keys: &Keys, id: &str| keys.shown(DRAW.id, DRAW.get(id));
    bind(&keys, "duplicate", "A");
    bind(&keys, "grid", "12");
    keys.give(DRAW.id, DRAW.get("play"), None).unwrap();
    bind(&keys, "play", "Up");
    let again = Keys::open(&folders).unwrap().value;
    assert_eq!(shown(&again, "duplicate"), "Ctrl+D / Button A");
    assert_eq!((shown(&again, "grid"), shown(&again, "play")), ("Button 12".to_owned(), "Button Up".to_owned()));
    // Other keys leave the button, and putting back takes it away.
    again.give(DRAW.id, DRAW.get("duplicate"), Some(common::keys(CTRL, Key::J))).unwrap();
    assert_eq!(shown(&again, "duplicate"), "Ctrl+J / Button A");
    again.put_back(DRAW.id, DRAW.get("duplicate")).unwrap();
    assert_eq!(shown(&again, "duplicate"), "Ctrl+D");
    again.put_all_back([DRAW.id]).unwrap();
    assert!(!again.any_changed(&DRAW));
}

#[test]
fn a_menu_shows_the_button_of_an_action_without_keys() {
    let screen = Screen::new();
    let keys = in_use(&screen.ctx);
    bind(&keys, "grid", "A");
    bind(&keys, "duplicate", "B");
    assert_eq!((DRAW.keys(&screen.ctx, "grid"), DRAW.keys(&screen.ctx, "duplicate")), ("Button A".into(), "Ctrl+D".into()));
}

#[test]
fn two_actions_with_one_button_are_known() {
    let keys = Keys::default();
    bind(&keys, "grid", "A");
    let clashes: Vec<&str> = keys.button_clashes(&DRAW, DRAW.get("duplicate"), "A").iter().map(|action| action.name).collect();
    assert_eq!(clashes, ["Pixel grid"]);
    assert!(keys.button_clashes(&DRAW, DRAW.get("grid"), "A").is_empty(), "not with itself");
    bind_own(&keys, Fixed::Undo, "B");
    assert_eq!((fixed::of_button(&keys, "B"), fixed::of_button(&keys, "A")), (Some(Fixed::Undo), None));
}

#[test]
fn every_one_of_kilns_own_has_an_id_of_its_own() {
    let mut ids: Vec<&str> = fixed::everywhere().map(|action: &Action| action.id).collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
}
