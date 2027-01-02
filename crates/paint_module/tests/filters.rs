//! Filters on a layer: what shows while one is open, what is kept of it, and the selection that limits it.
mod common;

use common::canvas::*;
use common::layers::*;
use common::*;
use egui::{Key, Modifiers};
use kiln_paint_module::PAINT;

const INVERTED: [u8; 4] = [255 - FIRST[0], 255 - FIRST[1], 255 - FIRST[2], 255];

/// All of Layer 1 is in the first colour, and the left part is selected.
fn filled() -> Kiln {
    let (mut kiln, _) = in_canvas();
    act(&mut kiln, "select_all");
    kiln.key(Modifiers::ALT, Key::Backspace);
    kiln.key(NONE, Key::M);
    drag(&mut kiln, LEFT, NONE, &[[0.0, 0.0], [50.0, 120.0], [100.0, 120.0]]);
    kiln
}

fn halves(kiln: &mut Kiln) -> [[u8; 4]; 2] {
    let now = seen(kiln);
    [50, 150].map(|x| pixel(&now, [x, 60]))
}

#[test]
fn one_without_settings_is_done_at_once_and_only_in_the_selection() {
    let mut kiln = filled();
    act(&mut kiln, "filter_invert");
    assert_eq!(halves(&mut kiln), [INVERTED, FIRST]);
    kiln.ctrl(Key::Z);
    assert_eq!(halves(&mut kiln), [FIRST, FIRST]);
}

#[test]
fn one_with_settings_waits_for_enter_or_escape() {
    for keeps in [true, false] {
        let mut kiln = filled();
        act(&mut kiln, "filter_threshold");
        assert!(kiln.shows("Threshold on Layer 1"));
        kiln.key(NONE, if keeps { Key::Enter } else { Key::Escape });
        assert!(!kiln.shows("Threshold on Layer 1"));
        assert!(kiln.shows("Layer 1"), "the panel that it covered is back");
        // The first colour is light.
        assert_eq!(halves(&mut kiln), [if keeps { [255; 4] } else { FIRST }, FIRST]);
    }
}

#[test]
fn every_filter_opens_and_goes_without_a_trace() {
    let mut kiln = filled();
    let before = layers(&mut kiln);
    let all = PAINT.actions.iter().flat_map(|list| list.groups).flat_map(|(_, actions)| *actions).map(|action| action.id);
    let all: Vec<&str> = all.filter(|id| id.starts_with("filter_") && *id != "filter_invert").collect();
    assert!(all.len() > 25, "{}", all.len());
    for id in all {
        act(&mut kiln, id);
        assert!(kiln.shows("Apply"), "{id} is not open");
        kiln.key(NONE, Key::Escape);
        assert!(layers(&mut kiln) == before, "{id}");
    }
}

#[test]
fn fifteen_bits_cuts_every_colour_that_is_selected() {
    let mut kiln = filled();
    act(&mut kiln, "fifteen_bits");
    let [r, g, b] = [FIRST[0], FIRST[1], FIRST[2]].map(|value| (value >> 3 << 3) | (value >> 5));
    assert_eq!(halves(&mut kiln), [[r, g, b, 255], FIRST]);
}

#[test]
fn a_filter_has_the_icon_of_the_node_that_does_the_same() {
    let all = PAINT.actions.iter().flat_map(|list| list.groups).flat_map(|(_, actions)| *actions);
    for action in all.filter(|action| action.id.starts_with("filter_")) {
        let kind = kiln_paint_nodes::effect(action.id.trim_start_matches("filter_")).unwrap();
        assert!(action.icon.is_some() && action.icon == kiln_look::Icon::named(kind.icon), "{}", action.id);
    }
}

#[test]
fn what_is_done_to_the_layers_drops_the_filter_and_says_so() {
    let mut kiln = filled();
    act(&mut kiln, "filter_threshold");
    by_name::click(&mut kiln, "New layer");
    assert!(!kiln.shows("Threshold on Layer 1"));
    assert!(kiln.said().iter().any(|words| words.contains("Threshold")), "{:?}", kiln.said());
    assert_eq!(halves(&mut kiln), [FIRST, FIRST]);
}
