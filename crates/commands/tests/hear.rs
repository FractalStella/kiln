//! Which action runs when a key is pressed, above all for Space and while something else has the keyboard.
mod common;

use common::*;
use egui::{Event, Key, Modifiers, pos2};
use kiln_commands::ActionList;
use kiln_commands::hear::{heard, heard_if, is_held};
use kiln_commands::keys::record;

/// The ids of what ran in a frame with these events.
fn runs(screen: &mut Screen, lists: &[&ActionList], events: Vec<Event>) -> Vec<&'static str> {
    screen.draw(events, |ui| heard(ui.ctx(), lists).iter().map(|action| action.id).collect())
}

#[test]
fn a_key_runs_its_action_and_nothing_else_hears_it() {
    let mut screen = Screen::new();
    let (ran, left) = screen.draw(down(CTRL, Key::D), |ui| (heard(ui.ctx(), &[&DRAW]).len(), ui.input(|i| i.key_pressed(Key::D))));
    assert_eq!((ran, left), (1, false));
    let left = screen.draw(down(NONE, Key::D), |ui| heard(ui.ctx(), &[&DRAW]).is_empty() && ui.input(|i| i.key_pressed(Key::D)));
    assert!(left, "a key that runs nothing stays");
}

#[test]
fn the_first_list_decides() {
    let mut screen = Screen::new();
    assert_eq!(runs(&mut screen, &[&OVER, &DRAW], down(NONE, Key::W)), ["weld"]);
    screen.draw(up(Key::W), |_| ());
    assert_eq!(runs(&mut screen, &[&DRAW], down(NONE, Key::W)), ["wand"], "not the one that is held");
    assert_eq!(runs(&mut screen, &[&OVER, &DRAW], down(CTRL, Key::D)), ["duplicate"]);
}

#[test]
fn keys_the_user_gave_come_before_those_an_action_has() {
    let mut screen = Screen::new();
    in_use(&screen.ctx).give("draw", DRAW.get("wand"), Some(keys(CTRL, Key::D))).unwrap();
    assert_eq!(runs(&mut screen, &[&DRAW], down(CTRL, Key::D)), ["wand"]);
    assert_eq!(runs(&mut screen, &[&DRAW], down(NONE, Key::W)), [""; 0]);
}

#[test]
fn only_some_actions_run_again_while_the_key_is_down() {
    let mut screen = Screen::new();
    // egui itself knows a press from one that goes on.
    for (which, held, twice) in [(Key::CloseBracket, NONE, true), (Key::D, CTRL, false)] {
        assert_eq!(runs(&mut screen, &[&DRAW], down(held, which)).len(), 1);
        assert_eq!(runs(&mut screen, &[&DRAW], down(held, which)).len(), usize::from(twice), "{which:?}");
    }
}

#[test]
fn space_plays_when_it_is_let_go() {
    let mut screen = Screen::new();
    assert_eq!(runs(&mut screen, &[&DRAW], down(NONE, Key::Space)), [""; 0]);
    assert_eq!(runs(&mut screen, &[&DRAW], vec![key(NONE, Key::Space, true, true)]), [""; 0]);
    assert_eq!(runs(&mut screen, &[&DRAW], up(Key::Space)), ["play"]);
    assert_eq!(runs(&mut screen, &[&DRAW], up(Key::Space)), [""; 0], "once");
    let both = [down(NONE, Key::Space), up(Key::Space)].concat();
    assert_eq!(runs(&mut screen, &[&DRAW], both), ["play"], "in one slow frame");
}

#[test]
fn space_with_a_drag_does_not_play() {
    let at = pos2(200.0, 200.0);
    let mut screen = Screen::new();
    runs(&mut screen, &[&DRAW], down(NONE, Key::Space));
    let is_down = screen.draw(vec![button(at, true)], |ui| {
        heard(ui.ctx(), &[&DRAW]);
        ui.input(|i| i.key_down(Key::Space))
    });
    assert!(is_down, "the view sees that Space is down");
    runs(&mut screen, &[&DRAW], vec![button(at, false)]);
    assert_eq!(runs(&mut screen, &[&DRAW], vec![key(NONE, Key::Space, true, true)]), [""; 0]);
    assert_eq!(runs(&mut screen, &[&DRAW], up(Key::Space)), [""; 0]);
    // The mouse first: a stroke that Space joins.
    runs(&mut screen, &[&DRAW], vec![button(at, true)]);
    runs(&mut screen, &[&DRAW], down(NONE, Key::Space));
    assert_eq!(runs(&mut screen, &[&DRAW], up(Key::Space)), [""; 0]);
}

#[test]
fn space_does_not_play_after_the_window_lost_the_keyboard() {
    let mut screen = Screen::new();
    runs(&mut screen, &[&DRAW], down(NONE, Key::Space));
    runs(&mut screen, &[&DRAW], vec![Event::WindowFocused(false)]);
    assert_eq!(runs(&mut screen, &[&DRAW], up(Key::Space)), [""; 0]);
}

#[test]
fn an_action_that_cannot_wait_runs_when_space_goes_down() {
    let mut screen = Screen::new();
    assert_eq!(runs(&mut screen, &[&OVER], down(NONE, Key::Space)), ["now"]);
    assert_eq!(runs(&mut screen, &[&OVER], up(Key::Space)), [""; 0]);
}

#[test]
fn the_mouse_and_space_in_one_slow_frame_are_told_apart_by_their_order() {
    let at = pos2(200.0, 200.0);
    let mut screen = Screen::new();
    runs(&mut screen, &[&DRAW], [vec![button(at, true)], down(NONE, Key::Space)].concat());
    assert_eq!(runs(&mut screen, &[&DRAW], [up(Key::Space), vec![button(at, false)]].concat()), [""; 0]);
    let clicked_before = [vec![button(at, true), button(at, false)], down(NONE, Key::Space)].concat();
    runs(&mut screen, &[&DRAW], clicked_before);
    assert_eq!(runs(&mut screen, &[&DRAW], up(Key::Space)), ["play"]);
}

/// Runs a frame with a text field, or a button, that has the keyboard.
fn beside(text: bool, events: &[Event]) -> Vec<&'static str> {
    let mut screen = Screen::new();
    let mut words = "word".to_owned();
    let mut ran = Vec::new();
    for events in [vec![], vec![], events.to_vec(), up(Key::Space)] {
        ran.extend(screen.draw(events, |ui| {
            let ran: Vec<_> = heard(ui.ctx(), &[&DRAW]).iter().map(|action| action.id).collect();
            if text {
                kiln_controls::Field::line(&mut words, "Name").show(ui).request_focus();
            } else {
                kiln_controls::Button::new("Press").show(ui).request_focus();
            }
            ran
        }));
    }
    ran
}

#[test]
fn typing_runs_nothing_but_ctrl_does() {
    for which in [Key::W, Key::Delete, Key::Backspace, Key::Space] {
        assert_eq!(beside(true, &down(NONE, which)), [""; 0], "{which:?}");
    }
    assert_eq!(beside(true, &down(CTRL, Key::D)), ["duplicate"]);
    let mut screen = Screen::new();
    in_use(&screen.ctx).give("draw", DRAW.get("grid"), Some(keys(CTRL, Key::ArrowLeft))).unwrap();
    assert_eq!(runs(&mut screen, &[&DRAW], down(CTRL, Key::ArrowLeft)), ["grid"]);
    screen.draw(up(Key::ArrowLeft), |_| ());
    let mut words = String::new();
    for _ in 0..3 {
        screen.draw(vec![], |ui| kiln_controls::Field::line(&mut words, "Name").show(ui).request_focus());
    }
    assert_eq!(runs(&mut screen, &[&DRAW], down(CTRL, Key::ArrowLeft)), [""; 0], "the arrows move the caret");
}

#[test]
fn a_control_reached_with_tab_keeps_space() {
    assert_eq!(beside(false, &down(NONE, Key::Space)), [""; 0]);
    assert_eq!(beside(false, &down(NONE, Key::W)), ["wand"]);
}

#[test]
fn nothing_runs_while_new_keys_are_awaited() {
    let mut screen = Screen::new();
    let ran = |screen: &mut Screen, waits: bool| {
        screen.draw(down(CTRL, Key::D), |ui| {
            if waits {
                record(ui.ctx());
            }
            heard(ui.ctx(), &[&DRAW]).len()
        })
    };
    assert_eq!(ran(&mut screen, true), 0);
    screen.draw(up(Key::D), |_| ());
    screen.draw(vec![], |_| ());
    assert_eq!(ran(&mut screen, false), 1, "it ends by itself");
}

#[test]
fn a_held_key_is_known_while_it_is_down() {
    let mut screen = Screen::new();
    let held = |ui: &mut egui::Ui| is_held(ui.ctx(), &DRAW, "fly");
    assert!(screen.draw(down(Modifiers::SHIFT, Key::W), held), "with Shift, which flies faster");
    assert!(screen.draw(vec![], held));
    assert!(!screen.draw(up(Key::W), held));
}

#[test]
fn an_action_that_is_off_leaves_its_key() {
    let mut screen = Screen::new();
    for is_on in [true, false] {
        let (ran, left) = screen.draw(down(CTRL, Key::D), |ui| {
            let ran = heard_if(ui.ctx(), &[&DRAW], |_| is_on).len();
            (ran, ui.input(|i| i.key_pressed(Key::D)))
        });
        assert_eq!((ran, left), (usize::from(is_on), !is_on));
    }
}
