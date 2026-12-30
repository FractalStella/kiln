use super::*;
use egui::{Modifiers, PointerButton, pos2};

fn moved(x: f32, y: f32) -> Event {
    Event::PointerMoved(pos2(x, y))
}

fn press(pressed: bool) -> Event {
    Event::PointerButton { pos: pos2(10.0, 10.0), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

#[test]
fn a_mouse_is_never_filtered() {
    let mut s = Sample::default();
    let mut evs = vec![moved(10.0, 10.0), moved(11.0, 10.0)];
    s.absorb(&mut evs, 0.0, false);
    assert_eq!(evs.len(), 2);
}

#[test]
fn a_resting_pen_shivering_sends_egui_no_move_but_the_sample_stays_exact() {
    let mut s = Sample::default();
    let mut evs = vec![moved(10.0, 10.0), moved(11.0, 11.0), moved(12.0, 9.0)];
    s.absorb(&mut evs, 0.0, true);
    assert_eq!(evs, vec![moved(10.0, 10.0)]);
    assert_eq!(s.exact, Some(pos2(12.0, 9.0)));
}

#[test]
fn a_pen_that_leaves_its_dwell_zone_moves_and_settles_there() {
    let mut s = Sample::default();
    let mut evs = vec![moved(10.0, 10.0), moved(30.0, 10.0), moved(31.0, 10.0)];
    s.absorb(&mut evs, 0.0, true);
    assert_eq!(evs, vec![moved(10.0, 10.0), moved(30.0, 10.0)]);
}

#[test]
fn nothing_is_filtered_while_a_button_is_down() {
    let mut s = Sample::default();
    let mut evs = vec![moved(10.0, 10.0), press(true), moved(11.0, 10.0), moved(12.0, 10.0), press(false), moved(12.5, 10.0)];
    s.absorb(&mut evs, 0.0, true);
    assert_eq!(evs.len(), 5);
}

#[test]
fn pressure_marks_a_pen_for_a_while_after() {
    let mut s = Sample::default();
    let touch = Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(0),
        phase: egui::TouchPhase::Move,
        pos: pos2(0.0, 0.0),
        force: Some(0.5),
    };
    let mut evs = vec![touch, moved(10.0, 10.0)];
    s.absorb(&mut evs, 1.0, false);
    let mut later = vec![moved(11.0, 10.0)];
    s.absorb(&mut later, 2.0, false);
    assert!(later.is_empty());
    let mut much_later = vec![moved(11.5, 10.0)];
    s.absorb(&mut much_later, 5.0, false);
    assert_eq!(much_later.len(), 1);
}

#[test]
fn leaving_the_window_forgets_the_position() {
    let mut s = Sample::default();
    s.absorb(&mut vec![moved(10.0, 10.0), Event::PointerGone], 0.0, false);
    assert_eq!(s.exact, None);
}

/// How many passes a frame with these events takes when its UI asks to throw its pass away.
fn passes_with(events: Vec<Event>) -> usize {
    let ctx = Context::default();
    let raw = RawInput { events, ..Default::default() };
    ctx.run_ui(raw, |ui| discard_pass(ui.ctx(), "test")).platform_output.num_completed_passes
}

#[test]
fn a_pass_with_only_pointer_moves_is_drawn_again() {
    assert_eq!(passes_with(vec![moved(10.0, 10.0)]), 2);
}

#[test]
fn a_pass_with_a_press_or_release_is_never_thrown_away() {
    // egui gives a frame's input only to its first pass, so throwing it away lost the click (QA-0254).
    assert_eq!(passes_with(vec![press(true)]), 1);
    assert_eq!(passes_with(vec![press(false)]), 1);
}

#[test]
fn a_pass_with_a_button_held_is_drawn_as_it_is() {
    let ctx = Context::default();
    let mut passes = 0;
    for events in [vec![press(true)], vec![moved(12.0, 10.0)]] {
        let raw = RawInput { events, ..Default::default() };
        passes = ctx.run_ui(raw, |ui| discard_pass(ui.ctx(), "test")).platform_output.num_completed_passes;
    }
    assert_eq!(passes, 1);
}

#[test]
fn a_drag_starts_where_the_button_went_down_and_its_steps_add_up() {
    let ctx = Context::default();
    let (mut from, mut way) = (None, Vec2::ZERO);
    let press_at = pos2(20.0, 20.0);
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let frames = [
        vec![moved(20.0, 20.0)],
        vec![button(press_at, true)],
        vec![moved(80.0, 50.0)],
        vec![moved(100.0, 90.0)],
        vec![button(pos2(100.0, 90.0), false)],
    ];
    for (i, events) in frames.into_iter().enumerate() {
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 200.0))),
            time: Some(i as f64 / 8.0),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            let resp = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
            from = from.or(drag_start(&resp));
            way += drag_step(&resp);
        });
    }
    assert_eq!((from, way), (Some(press_at), egui::vec2(80.0, 70.0)));
}
