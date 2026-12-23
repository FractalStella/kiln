//! A person as a small disc with their first letters, the same in every module.
use crate::theme::{self, text};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Response, Sense, Ui, vec2};

/// From this size the letters are as large as a heading.
const LARGE: f32 = 36.0;
/// The disc is a little darker than the person's colour, so the light letters read on it.
const DISC: f32 = 0.85;

/// Up to two first letters of a name.
pub fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

/// The disc `across` wide with its middle at `at`.
pub fn paint(p: &Painter, at: Pos2, across: f32, name: &str, [r, g, b]: [u8; 3]) {
    p.circle_filled(at, across / 2.0, Color32::from_rgb(r, g, b).gamma_multiply(DISC));
    let size = if across >= LARGE { text::HEADING } else { text::SMALL };
    p.text(at, Align2::CENTER_CENTER, initials(name), FontId::new(size, theme::semibold()), theme::TEXT);
}

pub fn show(ui: &mut Ui, across: f32, name: &str, colour: [u8; 3]) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(across, across), Sense::hover());
    paint(ui.painter(), r.center(), across, name, colour);
    resp
}
