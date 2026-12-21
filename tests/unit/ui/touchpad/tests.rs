use super::*;
use egui::{Modifiers, vec2};

fn wheel(unit: MouseWheelUnit, delta: Vec2, modifiers: Modifiers) -> Event {
    Event::MouseWheel { unit, delta, modifiers, phase: egui::TouchPhase::Move, source: MouseWheelSource::Unknown }
}

#[test]
fn whole_line_notches_are_a_wheel() {
    assert!(!from_touchpad(MouseWheelSource::Unknown, MouseWheelUnit::Line, vec2(0.0, 1.0)));
    assert!(!from_touchpad(MouseWheelSource::Unknown, MouseWheelUnit::Line, vec2(0.0, -3.0)));
    assert!(!from_touchpad(MouseWheelSource::Unknown, MouseWheelUnit::Page, vec2(0.0, 1.0)));
}

#[test]
fn pixels_and_fractional_lines_are_a_touchpad() {
    assert!(from_touchpad(MouseWheelSource::Unknown, MouseWheelUnit::Point, vec2(0.0, 12.0)));
    assert!(from_touchpad(MouseWheelSource::Unknown, MouseWheelUnit::Line, vec2(0.0, 0.25)));
    assert!(from_touchpad(MouseWheelSource::Unknown, MouseWheelUnit::Line, vec2(1.0, 1.0)));
}

#[test]
fn zoom_scrolls_are_not_classified() {
    let pinch = wheel(MouseWheelUnit::Line, vec2(0.0, 0.3), Modifiers::COMMAND);
    assert_eq!(wheel_event(&pinch), None);
    let pad = wheel(MouseWheelUnit::Point, vec2(0.0, 5.0), Modifiers::NONE);
    assert_eq!(wheel_event(&pad), Some(true));
    assert_eq!(wheel_event(&Event::PointerGone), None);
}

#[test]
fn the_last_device_routes_the_eased_scroll() {
    let ctx = Context::default();
    let mut run = |events: Vec<Event>| {
        let mut out = Scroll::default();
        let _ = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| out = Scroll::of(ui.ctx()));
        out
    };
    let a = run(vec![wheel(MouseWheelUnit::Point, vec2(0.0, 20.0), Modifiers::NONE)]);
    assert_eq!(a.wheel, 0.0);
    // No new event: still a touchpad, so the wheel part stays zero.
    assert_eq!(run(vec![]).wheel, 0.0);
    let b = run(vec![wheel(MouseWheelUnit::Line, vec2(0.0, 1.0), Modifiers::NONE)]);
    assert_eq!(b.pan, Vec2::ZERO);
}

#[test]
fn a_known_source_beats_the_guess() {
    assert!(from_touchpad(MouseWheelSource::Trackpad, MouseWheelUnit::Line, vec2(0.0, 1.0)));
    assert!(!from_touchpad(MouseWheelSource::Wheel, MouseWheelUnit::Point, vec2(0.0, 0.5)));
}
