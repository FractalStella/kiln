//! What is left of the widgets Forge brought along: heat meters, chips, callouts and switches. They are moving into the kit one by one (docs/refactor.md, "One UI kit"): add nothing here.
use crate::theme::{self, ACCENT, ACCENT_FILL, BACKGROUND, a};
use eframe::egui::{self, Color32, Rect, Response, Sense, Stroke, StrokeKind, vec2};

/// Eight small bricks lit from the bottom: how hard something works the machine.
pub fn heat_meter(ui: &mut egui::Ui, level: usize, of: usize, title: &str, body: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(of as f32 * 11.0 + 2.0, 14.0), Sense::hover());
    let p = ui.painter();
    for i in 0..of {
        let c = Rect::from_min_size(r.left_top() + vec2(1.0 + i as f32 * 11.0, 2.0), vec2(9.0, 10.0));
        if i < level {
            let t = i as f32 / (of.max(2) - 1) as f32;
            let col = Color32::from_rgb(
                (ACCENT_FILL.r() as f32 + (ACCENT.r() as f32 - ACCENT_FILL.r() as f32) * t) as u8,
                (ACCENT_FILL.g() as f32 + (ACCENT.g() as f32 - ACCENT_FILL.g() as f32) * t) as u8,
                (ACCENT_FILL.b() as f32 + (ACCENT.b() as f32 - ACCENT_FILL.b() as f32) * t) as u8,
            );
            p.rect_filled(c, 2.0, col);
            p.line_segment(
                [c.left_top() + vec2(2.0, 0.5), c.right_top() + vec2(-2.0, 0.5)],
                Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 60)),
            );
        } else {
            p.rect_filled(c, 2.0, BACKGROUND);
            p.rect_stroke(c, 2.0, Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 120)), StrokeKind::Inside);
        }
    }
    crate::ui::tip::titled(resp, title, body)
}

/// `kit::switch` under its old name, returning whether it changed. New code calls `kit::switch`.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str, tip_body: &str) -> bool {
    theme::kit::switch(ui, on, label, tip_body).changed()
}

#[cfg(test)]
#[path = "../../tests/unit/ui/forge_ui/tests.rs"]
mod tests;
