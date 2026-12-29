//! What a row, a tile and a button draw in each state.
mod common;

use common::{frame, kiln};
use egui::{Color32, Pos2, Rect, Shape, Ui, pos2, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::SELECTED_EDGE as EDGE;
use kiln_look::states::{self, DropEdge, State};

/// The shapes that `add` draws.
fn shapes(add: impl Fn(&mut Ui)) -> Vec<Shape> {
    frame(&kiln(), add)
}

/// The fill and the outline of every rectangle that `draw` draws.
fn rects(draw: impl Fn(&egui::Painter, Rect)) -> Vec<(Color32, Color32)> {
    let drawn = shapes(|ui| draw(ui.painter(), Rect::from_min_size(Pos2::ZERO, vec2(80.0, 24.0))));
    drawn.iter().filter_map(|shape| if let Shape::Rect(r) = shape { Some((r.fill, r.stroke.color)) } else { None }).collect()
}

#[test]
fn a_row_spans_the_panel_with_its_edge_on_the_left() {
    let row = Rect::from_min_size(pos2(30.0, 10.0), vec2(40.0, 20.0));
    let (fill, edge) = states::row_rects(row, 5.0, 200.0);
    assert_eq!(fill, Rect::from_min_max(pos2(5.0, 10.0), pos2(200.0, 30.0)));
    assert_eq!((edge.min, edge.size()), (fill.min, vec2(EDGE, fill.height())));
    // A panel with no room does not turn it around.
    let (fill, edge) = states::row_rects(row, 8.0, 2.0);
    assert_eq!((fill.width(), edge.width()), (0.0, 0.0));
}

#[test]
fn a_chosen_row_is_quiet_with_a_light_edge() {
    let drawn = rects(|p, rect| states::row(p, rect, State::Selected));
    assert!(drawn.iter().any(|r| r.0 == SELECTED) && drawn.iter().any(|r| r.0 == SELECTED_EDGE), "{drawn:?}");
    let drawn = rects(|p, rect| states::row(p, rect, State::Hover));
    assert!(drawn.iter().any(|r| r.0 == HOVER) && !drawn.iter().any(|r| r.0 == SELECTED_EDGE), "{drawn:?}");
}

#[test]
fn a_row_measured_late_is_painted_across_the_panel() {
    let drawn = shapes(|ui| {
        let slot = states::row_slot(ui);
        states::row_in_slot(ui, slot, Rect::from_min_size(pos2(40.0, 10.0), vec2(20.0, 20.0)), State::Selected);
    });
    let wide = drawn.iter().any(|shape| matches!(shape, Shape::Rect(r) if r.fill == SELECTED && r.rect.width() > 100.0));
    assert!(wide, "{drawn:?}");
}

#[test]
fn every_state_has_its_own_fill() {
    for set in [
        [State::Rest, State::Hover, State::Selected].map(State::fill),
        [State::Rest, State::Hover, State::Selected].map(State::control_fill),
    ] {
        assert!(set[0] != set[1] && set[1] != set[2] && set[0] != set[2], "{set:?}");
    }
    assert_eq!((State::Selected.tool_ink(), State::Hover.tool_ink()), (ACCENT, TEXT));
    assert_eq!(State::row(true, true), State::Selected);
}

#[test]
fn what_can_be_pressed_has_an_edge_unless_it_is_off() {
    let edge = |state| rects(move |p, rect| states::control(p, rect, state)).iter().any(|r| r.1 == CONTROL_EDGE);
    assert!(edge(State::Rest) && !edge(State::Off));
    assert!(rects(|p, rect| states::press_tile(p, rect, State::Rest)).iter().any(|r| r.1 == CONTROL_EDGE));
    assert!(!rects(|p, rect| states::choice(p, rect, State::Hover)).iter().any(|r| r.1 == CONTROL_EDGE));
    assert!(rects(|p, rect| states::control(p, rect, State::Error)).iter().any(|r| r.1 == DANGER));
}

#[test]
fn the_filled_buttons_keep_their_colour_and_are_grey_when_off() {
    for (draw, fill) in [(states::main as fn(&egui::Painter, Rect, State), ACCENT_FILL), (states::danger, DANGER_FILL)] {
        let first = |state| rects(|p, rect| draw(p, rect, state))[0].0;
        assert_eq!((first(State::Rest), first(State::Hover), first(State::Off)), (fill, fill, CONTROL));
        assert_ne!(first(State::Pressed), fill);
    }
}

#[test]
fn a_tile_as_light_as_a_button_gets_lighter_under_the_pointer() {
    assert_eq!(rects(|p, rect| states::tile(p, rect, State::Hover, CONTROL))[0].0, CONTROL_HOVER);
    assert_eq!(rects(|p, rect| states::tile(p, rect, State::Rest, BAR))[0].0, BAR);
}

#[test]
fn a_drop_shows_beside_the_item_it_lands_at() {
    let item = Rect::from_min_size(pos2(10.0, 10.0), vec2(40.0, 20.0));
    for (edge, beside) in [
        (DropEdge::Above, pos2(10.0, 8.0)),
        (DropEdge::Below, pos2(10.0, 32.0)),
        (DropEdge::Left, pos2(8.0, 10.0)),
        (DropEdge::Right, pos2(52.0, 10.0)),
    ] {
        let drawn = shapes(|ui| states::drop_line(ui.painter(), item, edge));
        let found = drawn.iter().any(|shape| matches!(shape, Shape::LineSegment { points, .. } if points[0] == beside));
        assert!(found, "{edge:?}: {drawn:?}");
    }
}

#[test]
fn the_ring_shows_only_around_what_has_the_keyboard() {
    let ring = |focused: bool| {
        shapes(|ui| {
            let resp = ui.allocate_response(vec2(20.0, 20.0), egui::Sense::click());
            if focused {
                resp.request_focus();
            }
            states::focus_ring(ui, &resp);
        })
        .iter()
        .any(|shape| matches!(shape, Shape::Rect(r) if r.stroke.color == TEXT))
    };
    assert!(ring(true) && !ring(false));
}
