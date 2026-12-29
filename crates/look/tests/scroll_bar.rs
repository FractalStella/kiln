//! The repair of egui in `vendor/egui.patch` (`docs/dependencies.md`): without it this closes the program.
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, ScrollArea, pos2, vec2};

#[test]
fn pressing_the_bar_of_a_list_that_just_shrank_is_safe() {
    let ctx = Context::default();
    kiln_look::apply(&ctx);
    // A list whose room is lower than the least handle of its bar, pressed along the whole bar.
    for step in 0..40 {
        let at = pos2(200.0 - 14.0 + (step % 14) as f32, 1.0 + (step / 14) as f32 * 4.0);
        for pressed in [true, false] {
            let press = Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0))),
                events: vec![Event::PointerMoved(at), press],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().max_height(12.0).min_scrolled_height(0.0).auto_shrink(false).show(ui, |ui| {
                    ui.allocate_space(vec2(50.0, 400.0));
                });
            });
            out.textures_delta.clear();
        }
    }
}
