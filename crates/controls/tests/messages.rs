//! What Kiln says: tips, empty and broken places, progress.
mod common;

use common::{Screen, button, harness};
use egui::{Shape, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::message::{Card, loading_list, network_advice, progress, terminal};
use kiln_controls::{Button, tip};
use kiln_look::Icon;
use kiln_look::sizes::ROUND;

const ROOM: Vec2 = vec2(600.0, 400.0);

/// More frames than a tip waits.
const REST: usize = 30;

#[test]
fn a_tip_says_what_a_button_does_after_a_moment_and_goes_with_a_press() {
    let mut harness = harness(vec2(300.0, 200.0), (), |ui, _| drop(Button::new("Open").tip("What it opens").show(ui)));
    let over = harness.get_by_label("Open").rect().center();
    let shows = |harness: &egui_kittest::Harness<'_, ()>| harness.query_by_label("What it opens").is_some();
    harness.hover_at(over);
    harness.run_steps(3);
    assert!(!shows(&harness), "not at once");
    harness.run_steps(REST);
    assert!(shows(&harness), "resting on it shows the tip");
    harness.event(button(over, true));
    harness.run_steps(2);
    harness.event(button(over, false));
    harness.run_steps(REST);
    assert!(!shows(&harness), "the press keeps the tip away");
    harness.hover_at(pos2(280.0, 180.0));
    harness.run_steps(REST);
    harness.hover_at(over);
    harness.run_steps(REST);
    assert!(shows(&harness), "leaving and coming back shows it again");
}

#[test]
fn an_icon_that_is_off_says_what_it_does_and_why_it_is_off() {
    let mut harness = harness(vec2(300.0, 200.0), (), |ui, _| {
        Button::icon(Icon::Undo, "Back to the folder before").on_if(false).why_off("Nothing to go back to").show(ui);
    });
    let at = harness.get_by_label("Back to the folder before").rect().center();
    harness.hover_at(at);
    harness.run_steps(REST);
    assert!(harness.query_by_label_contains("Nothing to go back to").is_some());
    // The button has this name itself, so the tip is the second one.
    assert_eq!(harness.query_all_by_label_contains("Back to the folder before").count(), 2);
}

#[test]
fn a_group_that_is_off_says_why() {
    let mut harness = harness(vec2(300.0, 200.0), (), |ui, _| {
        tip::group_on_if(ui, false, "Pick a layer first", |ui| Button::new("Merge").show(ui));
    });
    let at = harness.get_by_label("Merge").rect().center();
    harness.hover_at(at);
    harness.run_steps(REST);
    assert!(harness.query_by_label_contains("Pick a layer first").is_some());
}

#[test]
fn every_card_shows_its_title_and_buttons_inside_its_place() {
    type Make = fn() -> Card<'static>;
    let cards: [(&str, Make); 5] = [
        ("Nothing here", || Card::empty("Nothing here", "Add one to start.")),
        ("It went wrong", || Card::error("It went wrong", "Try again.", "error 5")),
        ("The file is gone", || Card::missing_file("The file is gone", "Level uses it in 3 places.")),
        ("Reading", || Card::loading("Reading", "212 files")),
        ("Plugins", || Card::new(Icon::Plug, kiln_look::colours::INFO, "Plugins", "None yet.")),
    ];
    for (title, card) in cards {
        for size in [ROOM, vec2(260.0, 300.0)] {
            let harness = harness(size, (), move |ui, _| {
                card().action("Add one").action("Not now").small_print("A note").show(ui, ui.max_rect());
            });
            for name in [title, "Add one", "Not now", "A note"] {
                let place = harness.get_by_label(name).rect();
                assert!(egui::Rect::from_min_size(pos2(0.0, 0.0), size).contains_rect(place), "{title}, {size:?}: {name} at {place:?}");
            }
        }
    }
}

#[test]
fn a_card_says_which_button_was_pressed() {
    let mut harness = harness(ROOM, None, |ui, pressed: &mut Option<usize>| {
        *pressed = Card::missing_file("The file is gone", "Level uses it.").show(ui, ui.max_rect()).or(*pressed);
    });
    for (name, want) in [("Find file…", 0), ("Leave blank", 1)] {
        harness.get_by_label(name).click();
        harness.run_steps(3);
        assert_eq!(*harness.state(), Some(want));
    }
}

#[test]
fn loading_can_be_cancelled() {
    let mut harness = harness(ROOM, false, |ui, cancelled: &mut bool| {
        *cancelled |= loading_list(ui, "Reading project", "212 of 340 files", Some(0.6), 6)
    });
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.state());
}

#[test]
fn advice_on_a_network_error_names_the_likely_cause() {
    let connection = network_advice("Dns Failed: resolve host");
    assert!(network_advice("invalid peer certificate: UnknownIssuer").contains("clock"));
    assert!(connection.contains("internet connection"));
    for raw in ["Connection timed out", "bad proxy", "Timeout", "network unreachable"] {
        assert_eq!(network_advice(raw), connection, "{raw}");
    }
    assert_ne!(network_advice("status code 500"), connection);
}

#[test]
fn a_progress_bar_has_the_corners_of_the_other_controls() {
    let shapes = Screen::new().shapes(|ui| drop(progress(ui, 0.6, "Building")));
    let corners: Vec<_> = shapes.iter().filter_map(|s| if let Shape::Rect(r) = s { Some(r.corner_radius) } else { None }).collect();
    assert!(corners.len() >= 2 && corners.iter().all(|c| *c == ROUND.into()), "{corners:?}");
}

#[test]
fn a_terminal_keeps_its_height_and_shows_the_last_lines() {
    let heights: Vec<f32> = [0, 2, 900]
        .map(|count| {
            let mut harness = harness(ROOM, 0.0, move |ui, height| {
                let lines: Vec<_> = (0..count).map(|n| format!("line {n}")).collect();
                let top = ui.cursor().top();
                terminal(ui, "said", &lines, "Nothing yet", 120.0);
                *height = ui.cursor().top() - top;
            });
            harness.run_steps(3);
            assert_eq!(harness.query_by_label("Nothing yet").is_some(), count == 0);
            if count > 0 {
                harness.get_by_label(&format!("line {}", count - 1));
            }
            assert!(harness.query_by_label("line 100").is_none(), "only so many are drawn");
            *harness.state()
        })
        .into();
    assert!(heights.iter().all(|height| *height == heights[0] && *height >= 120.0), "{heights:?}");
}
