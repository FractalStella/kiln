//! Tests of the pen, and of telling a wheel from a touchpad.
mod module;

use egui::{
    Context, Event, MouseWheelSource, MouseWheelUnit, Pos2, RawInput, Rect, Sense, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2, vec2,
};
use kiln_work::Pointer;
use kiln_work::hand::{Scroll, drag_start, drag_step, is_touchpad, rests};
use kiln_work::pointer::steady_hover;
use module::*;

/// One frame through the filter: what egui hears, and what Kiln knows.
fn heard(ctx: &Context, time: f64, events: Vec<Event>, pen: bool) -> (Vec<Event>, Pointer) {
    let mut raw = RawInput { time: Some(time), events, ..Default::default() };
    steady_hover(ctx, &mut raw, pen);
    let events = raw.events.clone();
    let mut pointer = Pointer::default();
    ctx.run_ui(raw, |ui| pointer = Pointer::of(ui.ctx())).textures_delta.clear();
    (events, pointer)
}

fn way(places: &[(f32, f32)]) -> Vec<Event> {
    places.iter().map(|p| Event::PointerMoved(pos2(p.0, p.1))).collect()
}

#[test]
fn a_mouse_is_never_filtered() {
    let events = way(&[(10.0, 10.0), (11.0, 10.0)]);
    assert_eq!(heard(&Context::default(), 0.0, events.clone(), false).0, events);
}

#[test]
fn a_pen_that_trembles_is_still_for_egui_and_exact_for_kiln() {
    let ctx = Context::default();
    let (events, pointer) = heard(&ctx, 0.0, way(&[(10.0, 10.0), (11.0, 11.0), (12.0, 9.0)]), true);
    assert_eq!((events, pointer.pos), (way(&[(10.0, 10.0)]), Some(pos2(12.0, 9.0))));
    let (events, _) = heard(&ctx, 0.1, way(&[(30.0, 10.0), (31.0, 10.0)]), true);
    assert_eq!(events, way(&[(30.0, 10.0)]), "a real move is heard");
    // The pen is remembered for a while, then a mouse is a mouse again.
    assert!(heard(&ctx, 1.0, way(&[(30.5, 10.0)]), false).0.is_empty());
    assert_eq!(heard(&ctx, 5.0, way(&[(30.0, 10.0)]), false).0.len(), 1);
}

#[test]
fn a_stroke_loses_no_move() {
    let mut events = way(&[(10.0, 10.0)]);
    events.extend(left(pos2(10.0, 10.0), true));
    events.extend(way(&[(11.0, 10.0), (12.0, 10.0)]));
    let ctx = Context::default();
    assert_eq!(heard(&ctx, 0.0, events.clone(), true).0, events);
    let touch = Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase: TouchPhase::Move, pos: Pos2::ZERO, force: Some(0.5) };
    // Pressure tells a pen too.
    let ctx = Context::default();
    heard(&ctx, 0.0, vec![touch, Event::PointerMoved(pos2(10.0, 10.0))], false);
    assert!(heard(&ctx, 0.1, way(&[(11.0, 10.0)]), false).0.is_empty());
}

#[test]
fn the_pointer_is_nowhere_once_it_left_the_window() {
    let ctx = Context::default();
    heard(&ctx, 0.0, way(&[(10.0, 10.0)]), false);
    assert_eq!(heard(&ctx, 0.1, vec![Event::PointerGone], false).1, Pointer::default());
}

#[test]
fn speed_follows_the_hand_whatever_the_frames_do() {
    for frame in [1.0 / 120.0, 1.0 / 30.0] {
        let ctx = Context::default();
        let mut time = 0.0;
        let mut speed = 0.0;
        while time < 1.0 {
            // 300 points in a second.
            speed = heard(&ctx, time, way(&[(time as f32 * 300.0, 0.0)]), false).1.speed;
            time += frame;
        }
        assert!((speed - 300.0).abs() < 5.0, "{speed}");
        // It rests.
        for n in 1..60 {
            speed = heard(&ctx, time + n as f64 * frame, vec![], false).1.speed;
        }
        assert!(speed < 10.0, "{speed}");
    }
}

#[test]
fn a_wheel_and_a_touchpad_are_told_apart() {
    use MouseWheelSource::{Momentum, Trackpad, Unknown, Wheel};
    use MouseWheelUnit::{Line, Page, Point};
    for (source, unit, delta) in
        [(Unknown, Line, vec2(0.0, -3.0)), (Unknown, Page, vec2(0.0, 1.0)), (Wheel, Point, vec2(0.0, 0.5)), (Wheel, Line, vec2(1.0, 0.0))]
    {
        assert!(!is_touchpad(source, unit, delta), "{source:?} {unit:?} {delta:?}");
    }
    for (source, unit, delta) in [
        (Unknown, Point, vec2(0.0, 12.0)),
        (Unknown, Line, vec2(0.0, 0.25)),
        (Unknown, Line, vec2(1.0, 1.0)),
        (Trackpad, Line, vec2(0.0, 1.0)),
        (Momentum, Line, vec2(0.0, 1.0)),
    ] {
        assert!(is_touchpad(source, unit, delta), "{source:?} {unit:?} {delta:?}");
    }
}

#[test]
fn a_scroll_that_egui_eases_belongs_to_what_did_it() {
    let mut screen = module::common::Screen::new();
    let mut frames = |events: Vec<Event>| {
        let mut all = vec![screen.draw(events, |ui| Scroll::of(ui.ctx()))];
        all.extend((0..5).map(|_| screen.draw(vec![], |ui| Scroll::of(ui.ctx()))));
        all
    };
    let touchpad = frames(fingers(vec2(3.0, 20.0)));
    assert!(touchpad.iter().all(|s| s.wheel == 0.0) && touchpad.iter().any(|s| s.slide.y > 0.0));
    let turned = frames(wheel(1.0));
    assert!(turned.iter().skip(1).all(|s| s.slide == Vec2::ZERO) && turned.iter().filter(|s| s.wheel > 0.0).count() > 1);
}

#[test]
fn a_drag_starts_where_the_button_went_down_and_its_steps_are_the_whole_way() {
    let ctx = Context::default();
    let (mut from, mut whole, mut resting) = (None, Vec2::ZERO, vec![]);
    let (a, b) = (pos2(20.0, 20.0), pos2(100.0, 90.0));
    for (n, events) in [moved(a), left(a, true), moved(pos2(80.0, 50.0)), moved(b), left(b, false)].into_iter().enumerate() {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0))),
            time: Some(n as f64 / 8.0),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let resp = ui.allocate_response(ui.available_size(), Sense::click_and_drag());
            from = from.or(drag_start(&resp));
            whole += drag_step(&resp);
            resting.push(rests(ui.ctx()));
        });
        out.textures_delta.clear();
    }
    assert_eq!((from, whole), (Some(a), b - a));
    assert_eq!(resting, [true, false, false, false, true]);
}
