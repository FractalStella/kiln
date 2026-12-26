use super::*;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Rect, Sense, pos2, vec2};

#[test]
fn a_place_for_two_kinds_of_things_gets_the_second_kind() {
    let ctx = egui::Context::default();
    let place = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
    let at = pos2(50.0, 50.0);
    let press = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let mut got = (None, None);
    for events in [vec![Event::PointerMoved(at)], vec![press(true)], vec![press(false)]] {
        let released = events.iter().any(|e| matches!(e, Event::PointerButton { pressed: false, .. }));
        crate::theme::run_headless(&ctx, RawInput { events, ..Default::default() }, |ui| {
            if released {
                egui::DragAndDrop::set_payload(ui.ctx(), "res://a.tscn".to_string());
            }
            let target = ui.interact(place, egui::Id::unique("place"), Sense::hover());
            if released {
                got = (dropped::<u32>(&target), dropped::<String>(&target));
            }
        });
    }
    assert!(got.0.is_none());
    assert_eq!(got.1.as_deref().map(String::as_str), Some("res://a.tscn"));
}
