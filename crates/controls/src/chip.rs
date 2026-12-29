//! A small tag: a state, a kind, a count.
use egui::{Color32, FontId, Galley, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_look::colours::{TEXT, faded};
use kiln_look::fonts;
use kiln_look::sizes::{BORDER, text};
use std::sync::Arc;

const HEIGHT: f32 = 18.0;
/// Room between the pill's ends and its text.
const PAD: f32 = 7.0;

/// The size of a chip that says `text`, for one placed by hand with `draw`.
pub fn size(p: &Painter, text: &str) -> Vec2 {
    vec2(galley(p, text, TEXT).size().x + 2.0 * PAD, HEIGHT)
}

/// The words of a chip.
fn galley(p: &Painter, text: &str, ink: Color32) -> Arc<Galley> {
    p.layout_no_wrap(text.to_string(), FontId::new(text::SMALL, fonts::medium()), ink)
}

/// Paints a chip with its left top corner at `at` and returns its area.
pub fn draw(p: &Painter, at: Pos2, text: &str, ink: Color32) -> Rect {
    let g = galley(p, text, ink);
    let r = Rect::from_min_size(at, vec2(g.size().x + 2.0 * PAD, HEIGHT));
    p.rect_filled(r, HEIGHT / 2.0, faded(ink, 26));
    p.rect_stroke(r, HEIGHT / 2.0, Stroke::new(BORDER, faded(ink, 90)), StrokeKind::Inside);
    p.galley(pos2(r.left() + PAD, r.center().y - g.size().y / 2.0), g, ink);
    r
}

/// A chip in the colour of what it says (SUCCESS, WARNING, the colour of a kind).
pub fn show(ui: &mut Ui, text: &str, ink: Color32) -> Response {
    let (r, resp) = ui.allocate_exact_size(size(ui.painter(), text), Sense::hover());
    draw(ui.painter(), r.min, text, ink);
    resp
}
