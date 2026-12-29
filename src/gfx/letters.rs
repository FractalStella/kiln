//! Text into pixels without the screen: exports, previews, brush tips, text layers. A letter the first font lacks comes
//! from the fonts the screen falls back to, then from the computer's own, so a picture shows the letters its author saw.
use ab_glyph::{Font, FontArc, FontVec, GlyphId, OutlineCurve, PxScale, ScaleFont, point};
use eframe::egui::epaint::text::{FallbackRequest, FontProvider};
use eframe::egui::{FontData, FontFamily};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use unicode_bidi::BidiClass;

/// One font: `font` draws its letters, `data` and `shaping` choose and place them.
pub struct Face {
    font: FontArc,
    data: FontData,
    shaping: harfrust::ShaperData,
}

impl Face {
    fn new(data: FontData) -> Option<Arc<Face>> {
        let font = FontArc::new(FontVec::try_from_vec_and_index(data.bytes().to_vec(), data.index).ok()?);
        let shaping = harfrust::ShaperData::new(&harfrust::FontRef::from_index(data.bytes(), data.index).ok()?);
        Some(Arc::new(Face { font, data, shaping }))
    }
    fn has(&self, c: char) -> bool {
        self.font.glyph_id(c).0 != 0
    }
    /// Sizes are the em, as on the screen; ab_glyph's are the height of a line.
    fn scale(&self, em: f32) -> PxScale {
        PxScale::from(em * self.font.height_unscaled() / self.font.units_per_em().unwrap_or(1000.0).max(1.0))
    }
    /// The letters of `text`, which this font draws, as it joins and spaces them. `column` sets them one under another
    /// with the font's own forms for that.
    fn shaped(&self, text: &str, rtl: bool, column: bool) -> Vec<Shaped> {
        let Ok(font) = harfrust::FontRef::from_index(self.data.bytes(), self.data.index) else { return vec![] };
        let shaper = self.shaping.shaper(&font).build();
        let mut buffer = harfrust::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        buffer.set_direction(match (column, rtl) {
            (true, _) => harfrust::Direction::TopToBottom,
            (_, true) => harfrust::Direction::RightToLeft,
            _ => harfrust::Direction::LeftToRight,
        });
        let shaped = shaper.shape(buffer, harfrust::ShapeOptions::new());
        let unit = 1.0 / shaper.units_per_em().max(1) as f32;
        let letters = shaped.glyph_infos().iter().zip(shaped.glyph_positions());
        letters
            .filter_map(|(glyph, place)| {
                let id = GlyphId(u16::try_from(glyph.glyph_id).ok()?);
                let ahead = if column { -place.y_advance } else { place.x_advance };
                Some(Shaped {
                    from: glyph.cluster as usize,
                    id,
                    right: place.x_offset as f32 * unit,
                    down: -place.y_offset as f32 * unit,
                    ahead: ahead as f32 * unit,
                })
            })
            .collect()
    }
    /// Calls `at` with each letter of `text` and its place in ems (x to the right, y down), and gives how wide they are.
    fn shape(&self, text: &str, rtl: bool, mut at: impl FnMut(GlyphId, f32, f32)) -> f32 {
        let mut x = 0.0;
        for s in self.shaped(text, rtl, false) {
            at(s.id, x + s.right, s.down);
            x += s.ahead;
        }
        x
    }
    /// The lines and curves of letter `id`, in ems from its start on the baseline, y down. None for a space.
    pub fn outline(&self, id: GlyphId) -> Option<Vec<OutlineCurve>> {
        let unit = 1.0 / self.font.units_per_em().unwrap_or(1000.0).max(1.0);
        let put = |p: ab_glyph::Point| point(p.x * unit, -p.y * unit);
        let curves = self.font.outline(id)?.curves.into_iter();
        Some(
            curves
                .map(|c| match c {
                    OutlineCurve::Line(a, b) => OutlineCurve::Line(put(a), put(b)),
                    OutlineCurve::Quad(a, b, c) => OutlineCurve::Quad(put(a), put(b), put(c)),
                    OutlineCurve::Cubic(a, b, c, d) => OutlineCurve::Cubic(put(a), put(b), put(c), put(d)),
                })
                .collect(),
        )
    }
}

/// A letter as its font shaped it, in ems.
pub struct Shaped {
    /// Where its characters start in the text.
    pub from: usize,
    pub id: GlyphId,
    /// How far it sits from the pen, and how far the pen goes on after it (down, in a column).
    pub right: f32,
    pub down: f32,
    pub ahead: f32,
}

/// Part of a text that one font draws.
pub struct Piece {
    pub face: Arc<Face>,
    /// In the order they are drawn: a right-to-left piece starts with its last letter.
    pub letters: Vec<Shaped>,
}

/// The fonts a letter comes from when none of Kiln's has it. What was found is kept: asking the system is slow.
struct Others {
    from: Box<dyn FontProvider>,
    found: Mutex<Found>,
}

#[derive(Default)]
struct Found {
    letters: HashMap<char, Option<Arc<Face>>>,
    faces: HashMap<String, Option<Arc<Face>>>,
}

impl Others {
    fn new(from: impl FontProvider + 'static) -> Others {
        Others { from: Box::new(from), found: Mutex::default() }
    }
    fn computer() -> Arc<Others> {
        static ALL: OnceLock<Arc<Others>> = OnceLock::new();
        ALL.get_or_init(|| Arc::new(Others::new(egui_system_font_provider::SystemFontProvider::new()))).clone()
    }
    fn face(&self, c: char) -> Option<Arc<Face>> {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = found.letters.get(&c) {
            return known.clone();
        }
        let mut utf8 = [0; 4];
        let request = FallbackRequest { cluster: c.encode_utf8(&mut utf8), family: &FontFamily::Proportional };
        let face = self.from.font_for(&request).and_then(|f| found.faces.entry(f.name).or_insert_with(|| Face::new(f.data)).clone());
        // A colour font may hold only a picture of the letter, which cannot be drawn in one ink.
        let face = face.filter(|f| c.is_whitespace() || f.font.outline(f.font.glyph_id(c)).is_some());
        found.letters.insert(c, face.clone());
        face
    }
}

#[derive(Clone)]
pub struct Letters {
    /// The first is the one asked for; the others only stand in for it.
    faces: Vec<Arc<Face>>,
    others: Arc<Others>,
}

/// The fonts of ordinary text on the screen, in their order, without the icons.
fn screen_faces() -> &'static [Arc<Face>] {
    static FACES: OnceLock<Vec<Arc<Face>>> = OnceLock::new();
    FACES.get_or_init(|| {
        let all = crate::theme::fonts(true);
        let names = all.families.get(&FontFamily::Proportional).map(Vec::as_slice).unwrap_or_default();
        let data = names.iter().filter(|n| *n != "icons").filter_map(|n| all.font_data.get(n));
        data.filter_map(|d| Face::new((**d).clone())).collect()
    })
}

/// Where the direction of `text` (one line) changes: its parts in the order they are drawn, and whether each runs right
/// to left.
fn directions(text: &str) -> Vec<(Range<usize>, bool)> {
    if text.is_empty() {
        return Vec::new();
    }
    let bidi = unicode_bidi::ParagraphBidiInfo::new(text, None);
    let (levels, runs) = bidi.visual_runs(0..text.len());
    runs.into_iter().map(|r| (r.clone(), levels[r.start].is_rtl())).collect()
}

/// The parts of a line that are drawn one by one (each in its own font, say), in the order they stand from left to
/// right: which part, and what of it. Numbers in a right-to-left part stand on their own.
pub fn in_order<'a>(parts: &[&'a str]) -> Vec<(usize, &'a str)> {
    let mut out = Vec::new();
    for (run, rtl) in directions(&parts.concat()) {
        let first = out.len();
        let mut start = 0;
        for (n, part) in parts.iter().enumerate() {
            let (from, to) = (run.start.max(start), run.end.min(start + part.len()));
            if from < to {
                out.push((n, &part[from - start..to - start]));
            }
            start += part.len();
        }
        if rtl {
            out[first..].reverse();
        }
    }
    out
}

impl Letters {
    /// The font of ordinary text on the screen.
    pub fn screen() -> Letters {
        Letters { faces: screen_faces().to_vec(), others: Others::computer() }
    }
    /// `first`, helped by the screen's fonts. None when it is not a font.
    pub fn with(first: FontData) -> Option<Letters> {
        let faces = std::iter::once(Face::new(first)?).chain(screen_faces().iter().cloned()).collect();
        Some(Letters { faces, others: Others::computer() })
    }
    fn find(&self, c: char) -> Option<Arc<Face>> {
        self.faces.iter().find(|f| f.has(c)).cloned().or_else(|| self.others.face(c))
    }
    /// From the top of a line to its baseline.
    pub fn ascent(&self, em: f32) -> f32 {
        self.faces.first().map_or(em, |f| f.font.as_scaled(f.scale(em)).ascent())
    }
    /// The em at which a line of the first font is `height` high.
    pub fn em_for_line(&self, height: f32) -> f32 {
        height / self.line(1.0).max(0.001)
    }
    /// From the top of a line to its bottom, without the gap to the next.
    pub fn line(&self, em: f32) -> f32 {
        self.faces.first().map_or(em, |f| f.font.as_scaled(f.scale(em)).height())
    }
    /// The room the font wants between two lines.
    pub fn gap(&self, em: f32) -> f32 {
        self.faces.first().map_or(0.0, |f| f.font.as_scaled(f.scale(em)).line_gap())
    }
    pub fn has(&self, c: char) -> bool {
        self.find(c).is_some()
    }
    pub fn width(&self, text: &str, em: f32) -> f32 {
        self.walk(text, em, |_, _, _, _| {})
    }
    /// `text` cut into words, and where the font changes: a font shapes one script at a time, and a word has one.
    fn pieces<'a>(&self, text: &'a str) -> Vec<(Arc<Face>, &'a str)> {
        let mut out: Vec<(Arc<Face>, &str)> = Vec::new();
        let (mut from, mut spaced) = (0, false);
        for (at, c) in text.char_indices() {
            let last = out.last().map(|(f, _)| f.clone());
            // Accents and joiners belong to the letter before them.
            let joins = match unicode_bidi::bidi_class(c) {
                BidiClass::BN => true,
                BidiClass::NSM => last.as_ref().is_some_and(|f| f.has(c)),
                _ => false,
            };
            // The first font's box for a letter no font has.
            let face = last.clone().filter(|_| joins).or_else(|| self.find(c)).or_else(|| self.faces.first().cloned());
            let Some(face) = face else { continue };
            let same = last.is_some_and(|f| Arc::ptr_eq(&f, &face));
            if !same || (spaced && !c.is_whitespace()) {
                out.push((face, ""));
                from = at;
            }
            if let Some((_, piece)) = out.last_mut() {
                *piece = &text[from..at + c.len_utf8()];
            }
            spaced = c.is_whitespace();
        }
        out
    }
    /// `text`, which runs one way, as pieces to place one by one: the layout of a text with several looks, columns or
    /// curves. It holds no control characters.
    pub fn shaped(&self, text: &str, rtl: bool, column: bool) -> Vec<Piece> {
        let mut start = 0;
        let mut out = Vec::new();
        for (face, piece) in self.pieces(text) {
            let mut letters = face.shaped(piece, rtl, column);
            letters.iter_mut().for_each(|l| l.from += start);
            start += piece.len();
            out.push(Piece { face, letters });
        }
        out
    }
    /// Calls `at` with each letter's font, number and place from the start of the baseline, and gives the width of them all.
    fn walk(&self, text: &str, em: f32, mut at: impl FnMut(&Face, GlyphId, f32, f32)) -> f32 {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let mut x = 0.0;
        for (part, rtl) in directions(&text) {
            let mut pieces = self.pieces(&text[part]);
            if rtl {
                pieces.reverse();
            }
            for (face, piece) in pieces {
                x += em * face.shape(piece, rtl, |id, right, down| at(&face, id, x + right * em, down * em));
            }
        }
        x
    }
    /// Draws one line from `x` on the baseline `y`: `dot` gets each pixel the letters touch and how much of it (0 to 1).
    /// Gives where the next letter would start.
    pub fn draw(&self, text: &str, (x, y): (f32, f32), em: f32, mut dot: impl FnMut(i32, i32, f32)) -> f32 {
        let wide = self.walk(text, em, |face, id, right, down| {
            let glyph = id.with_scale_and_position(face.scale(em), point(x + right, y + down));
            if let Some(o) = face.font.outline_glyph(glyph) {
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
