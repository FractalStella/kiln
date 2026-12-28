//! A small tag: a state, a kind, a count.
use crate::theme::{self, a, look};
use eframe::egui::{self, *};

const HEIGHT: f32 = 18.0;
/// Room between the pill's ends and its text.
const PAD: f32 = 7.0;
/// How strong the ink is in the fill and in the edge, of 255.
const FILL: u8 = 26;
const EDGE: u8 = 90;

/// The size of a chip that says `text`, for one placed by hand with `chip_at`.
pub fn chip_size(p: &Painter, text: &str) -> Vec2 {
    vec2(galley(p, text, theme::TEXT).size().x + 2.0 * PAD, HEIGHT)
}

fn galley(p: &Painter, text: &str, ink: Color32) -> std::sync::Arc<Galley> {
    p.layout_no_wrap(text.to_string(), FontId::new(theme::text::SMALL, theme::medium()), ink)
}

/// The chip without its words.
fn pill(p: &Painter, r: Rect, ink: Color32) {
    p.rect_filled(r, HEIGHT / 2.0, a(ink, FILL));
    p.rect_stroke(r, HEIGHT / 2.0, Stroke::new(theme::BORDER_WIDTH, a(ink, EDGE)), StrokeKind::Inside);
}

/// Paints a chip with its left top corner at `at` and returns its area.
pub fn chip_at(p: &Painter, at: Pos2, text: &str, ink: impl Into<Color32>) -> Rect {
    let ink = ink.into();
    let g = galley(p, text, ink);
    let r = Rect::from_min_size(at, vec2(g.size().x + 2.0 * PAD, HEIGHT));
    pill(p, r, ink);
    p.galley(pos2(r.left() + PAD, r.center().y - g.size().y / 2.0), g, ink);
    r
}

/// A chip with an x at its end that takes away what it says. True when the x was clicked; `tip` says what it
/// does. Text too long for the row is cut with an ellipsis, so that the x stays in sight.
pub fn chip_removable(ui: &mut egui::Ui, text: &str, ink: impl Into<Color32>, tip: &str) -> bool {
    let ink = ink.into();
    let font = FontId::new(theme::text::SMALL, theme::medium());
    let text = &theme::elide(ui.painter(), text, &font, ui.max_rect().width() - PAD - HEIGHT, false);
    let words = chip_size(ui.painter(), text);
    let (r, chip) = ui.allocate_exact_size(vec2(words.x + HEIGHT - PAD, HEIGHT), Sense::hover());
    pill(ui.painter(), r, ink);
    let g = galley(ui.painter(), text, ink);
    ui.painter().galley(pos2(r.left() + PAD, r.center().y - g.size().y / 2.0), g, ink);
    let end = Rect::from_min_max(pos2(r.right() - HEIGHT, r.top()), r.max);
    let x = theme::kit::name(ui, ui.interact(end, chip.id.with("x"), Sense::click()), tip);
    ui.painter().rect_filled(end, HEIGHT / 2.0, look::State::of(&x, false).fill());
    theme::glyph_sized(ui.painter(), "close", end.center(), ink, theme::size::BADGE);
    theme::focus_ring(ui, &x);
    x.on_hover_text(tip).clicked()
}

/// A chip in the colour of what it says (SUCCESS, WARNING, the colour of a kind).
pub fn chip(ui: &mut egui::Ui, text: &str, ink: impl Into<Color32>) -> Response {
    let (r, resp) = ui.allocate_exact_size(chip_size(ui.painter(), text), Sense::hover());
    chip_at(ui.painter(), r.min, text, ink);
    resp
}
