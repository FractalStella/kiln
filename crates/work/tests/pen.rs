//! A pen in the interface.
use egui::{Context, Event, Modifiers, PointerButton, RawInput, TouchDeviceId, TouchId, TouchPhase, ViewportId, pos2};
use kiln_system::pen::{Button, PenFrame};
use kiln_work::pen::{self, Pen, absorb};

fn frame(at: Option<(f32, f32)>, pressure: Option<f32>, touches: Option<bool>) -> PenFrame {
    PenFrame { at, pressure, touches, ..PenFrame::default() }
}

fn clicks(events: &[Event]) -> Vec<(PointerButton, bool)> {
    events
        .iter()
        .filter_map(|event| if let Event::PointerButton { button, pressed, .. } = event { Some((*button, *pressed)) } else { None })
        .collect()
}

fn pressures(events: &[Event]) -> Vec<Option<f32>> {
    events.iter().filter_map(|event| if let Event::Touch { force, .. } = event { Some(*force) } else { None }).collect()
}

fn hear(pen: &mut Pen, frame: PenFrame) -> Vec<Event> {
    pen.events(&frame, 1.0, Modifiers::NONE)
}

#[test]
fn a_pen_over_the_tablet_only_moves_the_pointer() {
    let events = Pen::default().events(&frame(Some((200.0, 100.0)), None, None), 2.0, Modifiers::NONE);
    assert_eq!(events, [Event::PointerMoved(pos2(100.0, 50.0))], "in points of the interface, here twice as large");
}

#[test]
fn a_stroke_is_a_click_that_says_its_pressure() {
    let mut pen = Pen::default();
    let lands = hear(&mut pen, frame(Some((10.0, 10.0)), Some(0.5), Some(true)));
    assert!(matches!(lands[..], [Event::Touch { .. }, Event::PointerMoved(_), Event::PointerButton { .. }]), "the pressure comes first");
    assert_eq!((clicks(&lands), pressures(&lands)), (vec![(PointerButton::Primary, true)], vec![Some(0.5)]));
    let presses = hear(&mut pen, frame(None, Some(7.0), None));
    assert_eq!((presses.len(), pressures(&presses)), (1, vec![Some(1.0)]), "harder without a move");
    let lifts = hear(&mut pen, frame(None, None, Some(false)));
    assert_eq!((lifts.len(), clicks(&lifts)), (1, vec![(PointerButton::Primary, false)]));
}

#[test]
fn a_pen_that_leaves_lets_go_of_everything() {
    let mut pen = Pen::default();
    hear(
        &mut pen,
        PenFrame { buttons: vec![(Button::Lower, true), (Button::Upper, true)], ..frame(Some((1.0, 1.0)), Some(0.3), Some(true)) },
    );
    let gone = hear(&mut pen, PenFrame { gone: true, ..PenFrame::default() });
    assert_eq!(clicks(&gone), [(PointerButton::Primary, false), (PointerButton::Middle, false), (PointerButton::Secondary, false)]);
    assert_eq!(gone.last(), Some(&Event::PointerGone));
    assert!(hear(&mut pen, frame(None, None, Some(false))).is_empty());
}

#[test]
fn the_eraser_does_not_go_on_with_the_stroke_of_the_tip() {
    let mut pen = Pen::default();
    hear(&mut pen, frame(Some((5.0, 5.0)), Some(0.9), Some(true)));
    let eraser = hear(&mut pen, PenFrame { end: 2, ..frame(Some((50.0, 50.0)), None, None) });
    assert_eq!(eraser, [Event::PointerMoved(pos2(50.0, 50.0))]);
    assert_eq!(clicks(&hear(&mut pen, frame(None, None, Some(false)))), [(PointerButton::Primary, false)]);
}

fn touch(device: u64, phase: TouchPhase, force: Option<f32>) -> Event {
    Event::Touch { device_id: TouchDeviceId(device), id: TouchId(0), phase, pos: pos2(1.0, 2.0), force }
}

/// Draws a frame of a window that hears `events`. Gives what egui got, and what a brush gets.
fn draw(ctx: &Context, window: ViewportId, events: Vec<Event>) -> (Vec<Event>, Vec<Event>) {
    let mut raw = RawInput { viewport_id: window, events, ..RawInput::default() };
    raw.viewports.entry(window).or_default();
    absorb(ctx, &mut raw);
    let egui = raw.events.clone();
    let mut brush = vec![];
    ctx.run_ui(raw, |ui| brush = pen::events(ui.ctx())).textures_delta.clear();
    (egui, brush)
}

#[test]
fn egui_never_takes_a_pen_for_a_finger_and_a_brush_gets_its_pressure_in_order() {
    let ctx = Context::default();
    let moved = |x: f32| Event::PointerMoved(pos2(x, 0.0));
    let (egui, brush) = draw(
        &ctx,
        ViewportId::ROOT,
        vec![
            moved(0.0),
            touch(1, TouchPhase::Move, Some(0.5)),
            touch(1, TouchPhase::Move, Some(0.6)),
            moved(1.0),
            touch(1, TouchPhase::End, None),
            touch(2, TouchPhase::Start, None),
        ],
    );
    assert_eq!(egui, [moved(0.0), moved(1.0), touch(2, TouchPhase::Start, None)], "a finger stays");
    assert_eq!(pressures(&brush), [Some(0.5), Some(0.6), None, None]);
    assert!(brush[0] == moved(0.0) && brush[3] == moved(1.0));
    let (_, next) = draw(&ctx, ViewportId::ROOT, vec![]);
    assert!(next.is_empty(), "only for one frame");
}

#[test]
fn each_window_has_its_own_pen() {
    let ctx = Context::default();
    draw(&ctx, ViewportId::ROOT, vec![touch(1, TouchPhase::Move, Some(0.7))]);
    let (_, other) = draw(&ctx, ViewportId::from_hash_of("other"), vec![touch(1, TouchPhase::Move, Some(0.1))]);
    assert_eq!(pressures(&other), [Some(0.1)]);
}
