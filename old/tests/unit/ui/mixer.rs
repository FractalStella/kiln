use super::*;
use crate::theme;
use eframe::egui::{self, Event, Modifiers, PointerButton, RawInput, Rect, pos2};

/// Draws two rows and returns where their names end and what was changed.
fn frame(ctx: &egui::Context, width: f32, events: Vec<Event>) -> (Vec<Rect>, Vec<Change>) {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 100.0))), events, ..Default::default() };
    let (mut after, mut changes) = (vec![], vec![]);
    let _ = theme::run_headless(ctx, input, |ui| {
        after.clear();
        for (index, name) in ["Master", "A bus with a very long name"].into_iter().enumerate() {
            let (mut volume, mut mute, mut solo, mut into) = (0.0, false, false, "Master".to_string());
            let targets = ["Master".to_string()];
            let into = (index > 0).then_some((&mut into, &targets[..]));
            let strip = Strip { name, volume: &mut volume, mute: &mut mute, solo: &mut solo, into };
            let (_, change) = row(ui, strip, |ui| after.push(ui.available_rect_before_wrap()));
            changes.extend(change);
        }
    });
    (after, changes)
}

#[test]
fn the_columns_line_up_and_leave_room_behind_them() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    for width in [600.0, 1000.0, 1600.0] {
        frame(&ctx, width, vec![]);
        let (after, _) = frame(&ctx, width, vec![]);
        assert!((after[0].left() - after[1].left()).abs() < 0.5, "{width}: {after:?}");
        assert!(after[0].width() > 40.0, "{width}: {after:?}");
    }
}

#[test]
fn a_click_on_m_mutes() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    frame(&ctx, 1000.0, vec![]);
    let at = pos2(NAME_W + size::GAP_M + SWITCH.x / 2.0 + 4.0, size::ROW / 2.0);
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&ctx, 1000.0, vec![Event::PointerMoved(at)]);
    frame(&ctx, 1000.0, vec![button(true)]);
    assert_eq!(frame(&ctx, 1000.0, vec![button(false)]).1, vec![Change::Mute]);
}
