//! A small tag: a state, a kind, a count.
use crate::theme::{self, a};
use eframe::egui::{self, *};

const HEIGHT: f32 = 18.0;
/// Room between the pill's ends and its text.
const PAD: f32 = 7.0;

/// The size of a chip that says `text`, for one placed by hand with `chip_at`.
pub fn chip_size(p: &Painter, text: &str) -> Vec2 {
    vec2(galley(p, text, theme::TEXT).size().x + 2.0 * PAD, HEIGHT)
}

fn galley(p: &Painter, text: &str, ink: Color32) -> std::sync::Arc<Galley> {
    p.layout_no_wrap(text.to_string(), FontId::new(theme::text::SMALL, theme::medium()), ink)
}

/// Paints a chip with its left top corner at `at` and returns its area.
pub fn chip_at(p: &Painter, at: Pos2, text: &str, ink: impl Into<Color32>) -> Rect {
    let ink = ink.into();
    let g = galley(p, text, ink);
    let r = Rect::from_min_size(at, vec2(g.size().x + 2.0 * PAD, HEIGHT));
    p.rect_filled(r, HEIGHT / 2.0, a(ink, 26));
    p.rect_stroke(r, HEIGHT / 2.0, Stroke::new(theme::BORDER_WIDTH, a(ink, 90)), StrokeKind::Inside);
    p.galley(pos2(r.left() + PAD, r.center().y - g.size().y / 2.0), g, ink);
    r
}

/// A chip in the colour of what it says (SUCCESS, WARNING, the colour of a kind).
pub fn chip(ui: &mut egui::Ui, text: &str, ink: impl Into<Color32>) -> Response {
    let (r, resp) = ui.allocate_exact_size(chip_size(ui.painter(), text), Sense::hover());
    chip_at(ui.painter(), r.min, text, ink);
    resp
}
