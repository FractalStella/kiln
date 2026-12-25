//! Text into pixels without the screen: exports, previews, brush tips, text layers. A letter the first font lacks comes
//! from the fonts the screen falls back to, so a picture shows the letters its author saw.
use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont, point};
use eframe::egui::{FontData, FontFamily};
use std::{borrow::Cow, sync::OnceLock};

pub struct Letters {
    /// The first is the one asked for; the others only stand in for it.
    faces: Vec<FontArc>,
}

/// The fonts of a family on the screen, in their order, without the icons.
fn family(family: &FontFamily) -> Vec<FontArc> {
    let all = crate::theme::fonts(true);
    let names = all.families.get(family).map(Vec::as_slice).unwrap_or_default();
    names.iter().filter(|n| *n != "icons").filter_map(|n| all.font_data.get(n)).filter_map(|d| face(d)).collect()
}

fn face(data: &FontData) -> Option<FontArc> {
    match &data.font {
        Cow::Borrowed(bytes) => FontArc::try_from_slice(bytes).ok(),
        Cow::Owned(bytes) => FontArc::try_from_vec(bytes.clone()).ok(),
    }
}

/// The fonts of ordinary text, which stand in for any other.
pub fn screen_faces() -> &'static [FontArc] {
    static FACES: OnceLock<Vec<FontArc>> = OnceLock::new();
    FACES.get_or_init(|| family(&FontFamily::Proportional))
}

impl Letters {
    /// The font of ordinary text on the screen.
    pub fn screen() -> Letters {
        Letters { faces: screen_faces().to_vec() }
    }
    pub fn with(first: FontArc) -> Letters {
        Letters { faces: std::iter::once(first).chain(screen_faces().iter().cloned()).collect() }
    }
    fn of(&self, c: char) -> Option<(usize, GlyphId)> {
        let found = self.faces.iter().enumerate().map(|(k, f)| (k, f.glyph_id(c))).find(|(_, id)| id.0 != 0);
        // The first font's box for a letter no font has.
        found.or_else(|| self.faces.first().map(|f| (0, f.glyph_id(c))))
    }
    /// Sizes are the em, as on the screen; ab_glyph's are the height of a line.
    fn scale(&self, k: usize, em: f32) -> PxScale {
        let f = &self.faces[k];
        PxScale::from(em * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0).max(1.0))
    }
    /// The em at which a line of the first font is `height` high.
    pub fn em_for_line(&self, height: f32) -> f32 {
        height / self.line(1.0).max(0.001)
    }
    /// From the top of a line to its baseline.
    pub fn ascent(&self, em: f32) -> f32 {
        self.faces.first().map_or(em, |f| f.as_scaled(self.scale(0, em)).ascent())
    }
    /// From the top of a line to its bottom, without the gap to the next.
    pub fn line(&self, em: f32) -> f32 {
        self.faces.first().map_or(em, |f| f.as_scaled(self.scale(0, em)).height())
    }
    /// The room the font wants between two lines.
    pub fn gap(&self, em: f32) -> f32 {
        self.faces.first().map_or(0.0, |f| f.as_scaled(self.scale(0, em)).line_gap())
    }
    pub fn has(&self, c: char) -> bool {
        self.faces.iter().any(|f| f.glyph_id(c).0 != 0)
    }
    pub fn advance(&self, c: char, em: f32) -> f32 {
        self.of(c).map_or(0.0, |(k, id)| self.faces[k].as_scaled(self.scale(k, em)).h_advance(id))
    }
    pub fn width(&self, text: &str, em: f32) -> f32 {
        self.walk(text, em, |_, _, _| {})
    }
    /// Calls `at` with each letter's font, number and place, and gives the width of them all.
    fn walk(&self, text: &str, em: f32, mut at: impl FnMut(usize, GlyphId, f32)) -> f32 {
        let (mut x, mut last) = (0.0, None);
        for (k, id) in text.chars().filter(|c| !c.is_control()).filter_map(|c| self.of(c)) {
            let f = self.faces[k].as_scaled(self.scale(k, em));
            if let Some((_, before)) = last.filter(|(was, _)| *was == k) {
                x += f.kern(before, id);
            }
            at(k, id, x);
            x += f.h_advance(id);
            last = Some((k, id));
        }
        x
    }
    /// Draws one line from `x` on the baseline `y`: `dot` gets each pixel the letters touch and how much of it (0 to 1).
    /// Gives where the next letter would start.
    pub fn draw(&self, text: &str, (x, y): (f32, f32), em: f32, mut dot: impl FnMut(i32, i32, f32)) -> f32 {
        let wide = self.walk(text, em, |k, id, at| {
            let glyph = id.with_scale_and_position(self.scale(k, em), point(x + at, y));
            if let Some(o) = self.faces[k].outline_glyph(glyph) {
                let from = o.px_bounds().min;
                o.draw(|gx, gy, v| dot(from.x as i32 + gx as i32, from.y as i32 + gy as i32, v.min(1.0)));
            }
        });
        x + wide
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/letters/tests.rs"]
mod tests;
