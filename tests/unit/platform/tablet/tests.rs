use super::*;
use egui::{Event, PointerButton, TouchPhase};

fn frame(pos: Option<(f32, f32)>, pressure: Option<f32>, tip: Option<bool>) -> PenFrame {
    PenFrame { pos, pressure, tip, ..Default::default() }
}

fn clicks(evs: &[Event]) -> Vec<(PointerButton, bool)> {
    evs.iter().filter_map(|e| if let Event::PointerButton { button, pressed, .. } = e { Some((*button, *pressed)) } else { None }).collect()
}

fn touch(evs: &[Event]) -> Vec<(TouchPhase, Option<f32>)> {
    evs.iter().filter_map(|e| if let Event::Touch { phase, force, .. } = e { Some((*phase, *force)) } else { None }).collect()
}

#[test]
fn hovering_moves_the_pointer_in_points() {
    let mut st = PenState::default();
    let evs = pen_events(&mut st, &frame(Some((200.0, 100.0)), None, None), 2.0, Default::default());
    assert_eq!(evs, vec![Event::PointerMoved(egui::pos2(100.0, 50.0))]);
}

#[test]
fn a_stroke_clicks_and_carries_pressure() {
    let mut st = PenState::default();
    let m = Default::default();
    let down = pen_events(&mut st, &frame(Some((10.0, 10.0)), Some(0.5), Some(true)), 1.0, m);
    assert_eq!(clicks(&down), vec![(PointerButton::Primary, true)]);
    assert_eq!(touch(&down), vec![(TouchPhase::Move, Some(0.5))]);
    let mv = pen_events(&mut st, &frame(Some((12.0, 10.0)), Some(0.8), None), 1.0, m);
    assert_eq!(touch(&mv), vec![(TouchPhase::Move, Some(0.8))]);
    assert!(clicks(&mv).is_empty());
    let up = pen_events(&mut st, &frame(None, None, Some(false)), 1.0, m);
    assert_eq!(clicks(&up), vec![(PointerButton::Primary, false)]);
    assert!(touch(&up).is_empty());
}

#[test]
fn leaving_mid_stroke_releases_the_tip() {
    let mut st = PenState::default();
    let m = Default::default();
    pen_events(&mut st, &frame(Some((1.0, 1.0)), Some(0.3), Some(true)), 1.0, m);
    let gone = pen_events(&mut st, &PenFrame { gone: true, ..Default::default() }, 1.0, m);
    assert_eq!(clicks(&gone), vec![(PointerButton::Primary, false)]);
    assert_eq!(gone.last(), Some(&Event::PointerGone));
    assert!(pen_events(&mut st, &frame(None, None, Some(false)), 1.0, m).is_empty());
}

#[test]
fn a_pen_on_a_popped_out_window_has_the_keys_held_there() {
    let (tx, frames) = std::sync::mpsc::channel();
    let mut tablet = Tablet {
        frames,
        state: Default::default(),
        pending: Default::default(),
        #[cfg(target_os = "linux")]
        reader: None,
    };
    let ctx = egui::Context::default();
    let popped = egui::ViewportId::from_hash_of("popped");
    let input = |window, events| egui::RawInput {
        viewport_id: window,
        viewports: [egui::ViewportId::ROOT, popped].into_iter().map(|id| (id, egui::ViewportInfo::default())).collect(),
        events,
        ..Default::default()
    };
    _ = crate::theme::run_headless(&ctx, input(egui::ViewportId::ROOT, vec![]), |_| {});
    _ = crate::theme::run_headless(&ctx, input(popped, vec![Event::ModifiersChanged(egui::Modifiers::ALT)]), |_| {});
    tx.send(PenFrame { viewport: popped, ..frame(Some((1.0, 1.0)), Some(0.5), Some(true)) }).unwrap();
    let mut raw = input(popped, vec![]);
    assert!(tablet.feed(&ctx, &mut raw));
    let held = raw.events.iter().find_map(|e| if let Event::PointerButton { modifiers, .. } = e { Some(*modifiers) } else { None });
    assert_eq!(held, Some(egui::Modifiers::ALT));
}

#[test]
fn stylus_buttons_map_to_middle_and_right_click() {
    assert_eq!(stylus_button(0x14b), Some(PointerButton::Middle));
    assert_eq!(stylus_button(0x14c), Some(PointerButton::Secondary));
    assert_eq!(stylus_button(0x140), None);
}

#[test]
fn a_held_stylus_button_is_released_when_the_pen_leaves() {
    let mut st = PenState::default();
    let m = Default::default();
    let press = PenFrame { pos: Some((5.0, 5.0)), buttons: vec![(PointerButton::Middle, true)], ..Default::default() };
    pen_events(&mut st, &press, 1.0, m);
    let gone = pen_events(&mut st, &PenFrame { gone: true, ..Default::default() }, 1.0, m);
    assert_eq!(clicks(&gone), vec![(PointerButton::Middle, false)]);
}

#[test]
fn pressure_alone_still_reaches_the_stroke() {
    let mut st = PenState::default();
    let m = Default::default();
    pen_events(&mut st, &frame(Some((1.0, 1.0)), Some(0.2), Some(true)), 1.0, m);
    let evs = pen_events(&mut st, &frame(None, Some(0.9), None), 1.0, m);
    assert_eq!(touch(&evs), vec![(TouchPhase::Move, Some(0.9))]);
}

#[test]
fn lean_is_upright_with_no_direction_and_flat_at_ninety_degrees() {
    assert_eq!(lean(0.0, 0.0), Lean { tilt: 0.0, az: 0.0 });
    let right = lean(45.0, 0.0);
    assert!((right.tilt - 0.5).abs() < 1e-4 && right.az.abs() < 1e-4);
    let down = lean(0.0, 60.0);
    assert!((down.az - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    assert!(lean(90.0, 0.0).tilt > 0.99);
    assert!(lean(-30.0, -30.0).az < 0.0);
}

#[test]
fn tilt_is_kept_until_the_pen_leaves() {
    set_tilt(30.0, -10.0);
    let (l, want) = (tilt().expect("a reading"), lean(30.0, -10.0));
    assert!((l.tilt - want.tilt).abs() < 1e-5 && (l.az - want.az).abs() < 1e-5, "{l:?} is not {want:?}");
    clear_tilt();
    assert_eq!(tilt(), None);
}

#[test]
fn x11_tilt_ranges_become_degrees() {
    assert_eq!(x11_degrees(32.0, -64.0, 63.0), 32.0);
    assert_eq!(x11_degrees(9000.0, -9000.0, 9000.0), 64.0);
    assert_eq!(x11_degrees(5.0, 0.0, 0.0), 0.0);
}

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn touch_event(device: u64, phase: TouchPhase, force: Option<f32>) -> Event {
    Event::Touch { device_id: egui::TouchDeviceId(device), id: egui::TouchId(0), phase, pos: egui::pos2(1.0, 2.0), force }
}

#[test]
fn a_pens_touches_never_reach_egui_but_come_back_in_order() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut raw = egui::RawInput::default();
    raw.events = vec![
        Event::PointerMoved(egui::pos2(0.0, 0.0)),
        touch_event(0x5e11, TouchPhase::Move, Some(0.5)),
        Event::PointerMoved(egui::pos2(1.0, 1.0)),
    ];
    absorb(&mut raw);
    assert!(raw.events.iter().all(|e| !matches!(e, Event::Touch { .. })));
    let back = merged(egui::ViewportId::ROOT, &raw.events);
    assert_eq!(touch(&back), vec![(TouchPhase::Move, Some(0.5))]);
    assert!(matches!(back[1], Event::Touch { .. }));
    assert_eq!(back.len(), 3);
}

#[test]
fn a_pens_lift_without_force_is_still_the_pens_and_fingers_pass() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut raw = egui::RawInput::default();
    raw.events = vec![
        touch_event(0x5e12, TouchPhase::Move, Some(0.2)),
        touch_event(0x5e12, TouchPhase::End, None),
        touch_event(0x5e13, TouchPhase::Start, None),
    ];
    absorb(&mut raw);
    assert_eq!(touch(&raw.events), vec![(TouchPhase::Start, None)]);
    assert_eq!(touch(&merged(egui::ViewportId::ROOT, &[])), vec![(TouchPhase::Move, Some(0.2)), (TouchPhase::End, None)]);
}

#[test]
fn each_tool_keeps_its_own_pen_state() {
    let mut tip = PenState::default();
    let mut eraser = PenState::default();
    let m = Default::default();
    pen_events(&mut tip, &frame(Some((5.0, 5.0)), Some(0.9), Some(true)), 1.0, m);
    let hover = pen_events(&mut eraser, &frame(Some((50.0, 50.0)), None, None), 1.0, m);
    assert_eq!(hover, vec![Event::PointerMoved(egui::pos2(50.0, 50.0))]);
    assert_eq!(clicks(&pen_events(&mut tip, &frame(None, None, Some(false)), 1.0, m)), vec![(PointerButton::Primary, false)]);
}

#[test]
fn a_secondary_windows_touches_stay_with_that_window() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let other = egui::ViewportId::from_hash_of("popped out");
    let mut main = egui::RawInput::default();
    main.events = vec![touch_event(0x5e14, TouchPhase::Move, Some(0.7))];
    absorb(&mut main);
    let mut second = egui::RawInput { viewport_id: other, ..Default::default() };
    second.events = vec![touch_event(0x5e14, TouchPhase::Move, Some(0.1))];
    absorb(&mut second);
    assert_eq!(touch(&merged(egui::ViewportId::ROOT, &[])), vec![(TouchPhase::Move, Some(0.7))]);
    assert_eq!(touch(&merged(other, &[])), vec![(TouchPhase::Move, Some(0.1))]);
}

/// A stroke that lands without a reading starts light, not as hard as the last one ended (QA-0291).
#[test]
fn a_new_stroke_does_not_start_with_the_last_ones_pressure() {
    let mut st = PenState::default();
    let m = Default::default();
    pen_events(&mut st, &frame(Some((1.0, 1.0)), Some(0.9), Some(true)), 1.0, m);
    pen_events(&mut st, &frame(None, None, Some(false)), 1.0, m);
    let down = pen_events(&mut st, &frame(Some((5.0, 5.0)), None, Some(true)), 1.0, m);
    assert_eq!(touch(&down), vec![(TouchPhase::Move, Some(0.0))]);
    pen_events(&mut st, &PenFrame { gone: true, ..Default::default() }, 1.0, m);
    let back = pen_events(&mut st, &frame(Some((5.0, 5.0)), None, Some(true)), 1.0, m);
    assert_eq!(touch(&back), vec![(TouchPhase::Move, Some(0.0))], "nor after the pen left and came back");
    let mut plain = PenState::default();
    pen_events(&mut plain, &frame(Some((1.0, 1.0)), None, Some(true)), 1.0, m);
    pen_events(&mut plain, &frame(None, None, Some(false)), 1.0, m);
    let down = pen_events(&mut plain, &frame(Some((5.0, 5.0)), None, Some(true)), 1.0, m);
    assert_eq!(touch(&down), vec![(TouchPhase::Move, None)], "a pen without pressure is not one that presses lightly");
}

/// A pen that lands, moves and lifts at a pressure of 0, which Windows gives as no force, never presses fully (QA-0291).
#[test]
fn a_pen_landing_without_force_presses_lightly() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut raw = egui::RawInput::default();
    raw.events = vec![touch_event(0x5e15, TouchPhase::Move, Some(0.6))];
    absorb(&mut raw);
    raw.events = vec![
        touch_event(0x5e15, TouchPhase::Start, None),
        touch_event(0x5e15, TouchPhase::Move, None),
        touch_event(0x5e15, TouchPhase::End, None),
    ];
    absorb(&mut raw);
    let mut held = None;
    for (phase, force) in touch(&merged(egui::ViewportId::ROOT, &raw.events)) {
        held = crate::modules::pen_force(held, phase, force);
        assert_eq!(held, Some(0.0), "{phase:?}");
    }
}
