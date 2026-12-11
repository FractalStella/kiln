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
    assert_eq!(touch(&down), vec![(TouchPhase::Start, Some(0.5))]);
    let mv = pen_events(&mut st, &frame(Some((12.0, 10.0)), Some(0.8), None), 1.0, m);
    assert_eq!(touch(&mv), vec![(TouchPhase::Move, Some(0.8))]);
    assert!(clicks(&mv).is_empty());
    let up = pen_events(&mut st, &frame(None, None, Some(false)), 1.0, m);
    assert_eq!(clicks(&up), vec![(PointerButton::Primary, false)]);
    assert_eq!(touch(&up), vec![(TouchPhase::End, Some(0.8))]);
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
fn stylus_buttons_map_to_right_and_middle_click() {
    assert_eq!(stylus_button(0x14b), Some(PointerButton::Secondary));
    assert_eq!(stylus_button(0x14c), Some(PointerButton::Middle));
    assert_eq!(stylus_button(0x140), None);
}
