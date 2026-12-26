//! The type test: a line of text drawn in the font being made.
use super::*;
use theme::size;

/// Where each piece of a line goes in `room` of width: its x and its line. `pieces` are `(width, is a space)`. A word
/// that does not fit goes to the next line whole, one longer than a line is cut, and a space never starts a new line. Pure.
pub(super) fn wrap(pieces: &[(f32, bool)], room: f32) -> Vec<(f32, usize)> {
    let mut at: Vec<(f32, usize)> = Vec::with_capacity(pieces.len());
    let (mut x, mut line, mut word) = (0.0, 0, 0);
    for (i, &(w, space)) in pieces.iter().enumerate() {
        if !space && x > 0.0 && x + w > room {
            let start = at.get(word).map_or(x, |a| a.0);
            if start > 0.0 {
                line += 1;
                at[word..].iter_mut().for_each(|a| *a = (a.0 - start, line));
                x -= start;
            }
            // The word fills the line it now stands on: cut it here.
            if x > 0.0 && x + w > room {
                line += 1;
                word = i;
                x = 0.0;
            }
        }
        at.push((x, line));
        x += w;
        if space {
            word = i + 1;
        }
    }
    at
}

impl FontTab {
    pub(super) fn type_test(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // The size slider and its margin keep their room; the field takes the rest.
            let field = (ui.available_width() - 170.0).max(80.0);
            ui.add(theme::kit::TextEdit::singleline(&mut self.preview).hint_text("Type to try the font").desired_width(field));
            ui.add(theme::slider(&mut self.preview_px, 20.0..=120.0).fixed_decimals(0).suffix(" px").text("Size"))
                .on_hover_text("Text size");
        });
        egui::ScrollArea::vertical().id_salt("font_test").auto_shrink([false, false]).show(ui, |ui| self.sample(ui));
    }

    fn sample(&self, ui: &mut egui::Ui) {
        let k = self.preview_px / 400.0;
        let d = &self.doc;
        let line = (d.asc + d.desc + d.line_gap) as f32 / UNIT * k;
        let faint = theme::TEXT_MUTED.gamma_multiply(0.6);
        let text = self.doc.joined(&self.preview, |c| self.covers(c));
        // A character that is not drawn yet shows in the interface font, faint.
        let missing: Vec<_> = text
            .iter()
            .map(|c| {
                (*c != ' ' && !self.thumbs.contains_key(c))
                    .then(|| ui.painter().layout_no_wrap(c.to_string(), egui::FontId::proportional(self.preview_px * 0.72), faint))
            })
            .collect();
        let pieces: Vec<(f32, bool)> = text
            .iter()
            .zip(&missing)
            .zip(kern::after(&d.kern, &text))
            .map(|((c, g), by)| {
                let (wide, space) = match (self.thumbs.get(c), g) {
                    (_, _) if *c == ' ' => ((d.space + d.tracking).max(0) as f32 / UNIT * k, true),
                    (Some(t), _) => (self.doc.spacing(*c, t.ink).1 / UNIT * k, false),
                    (None, g) => (g.as_ref().map_or(0.0, |g| g.size().x) + 1.0, false),
                };
                (wide + by as f32 / UNIT * k, space)
            })
            .collect();
        let width = ui.available_width();
        let at = wrap(&pieces, width);
        let lines = at.last().map_or(1, |a| a.1 + 1);
        let height = size::GAP_M * 2.0 + (d.asc + d.desc) as f32 / UNIT * k + (lines - 1) as f32 * line;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let p = ui.painter_at(rect);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for ((c, g), (x, row)) in text.iter().zip(missing).zip(at) {
            let x = rect.left() + x;
            let base = rect.top() + size::GAP_M + d.asc as f32 / UNIT * k + row as f32 * line;
            if let Some(t) = self.thumbs.get(c) {
                let lsb = self.doc.spacing(*c, t.ink).0;
                let min = pos2(x + (lsb / UNIT - t.ink.0 as f32) * k, base - BASE * k);
                p.image(t.tex.id(), Rect::from_min_size(min, vec2(CELL as f32 * k, CELL as f32 * k)), uv, theme::TEXT);
            } else if let Some(g) = g {
                p.galley(pos2(x, base - g.size().y * 0.8), g, theme::TEXT);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/type_test/tests.rs"]
mod tests;
