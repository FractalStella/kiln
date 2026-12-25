use super::super::buf::PixBuf;
use super::super::ops::Img;
use super::Stack;
use super::undo::Step;
use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _, point};

/// How the lines of a text layer sit against each other (QA-0192).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// The alignments in button order. A saved alignment is its index here, so new ones go at the end.
const ALIGNS: [Align; 3] = [Align::Left, Align::Centre, Align::Right];

/// The typefaces a text layer can use, as the font picker lists them. A saved font is its index here.
pub const FONTS: [(&str, &[u8]); 5] = [
    ("Inter Medium", include_bytes!("../../../../../../assets/fonts/Inter-Medium.ttf")),
    ("Inter", include_bytes!("../../../../../../assets/fonts/Inter-Regular.ttf")),
    ("Chakra Petch", include_bytes!("../../../../../../assets/fonts/ChakraPetch-Regular.ttf")),
    ("Chakra Petch Semibold", include_bytes!("../../../../../../assets/fonts/ChakraPetch-SemiBold.ttf")),
    ("JetBrains Mono", include_bytes!("../../../../../../assets/fonts/JetBrainsMono.ttf")),
];

/// The largest letter size, and the line spacing range (percent of the font's own line height).
pub const MAX_SIZE: u32 = 1024;
pub const GAP: std::ops::RangeInclusive<u32> = 60..=300;

/// A text layer's settings. Its pixels are made from them and kept like any layer's, until it is rasterized.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextLayer {
    pub words: String,
    pub font: u8,
    /// The letter size in pixels of the picture.
    pub size: u32,
    pub align: Align,
    /// Line spacing in percent of the font's line height.
    pub gap: u32,
    pub ink: [u8; 4],
    /// The top left corner of the text box on the picture.
    pub x: i32,
    pub y: i32,
}

/// The letter size a new text starts with: a sixteenth of the shorter side, so words land readable on a 1K canvas
/// as on a 4K one.
pub fn default_size(w: i32, h: i32) -> u32 {
    ((w.min(h).max(1) / 16) as u32).clamp(12, 512)
}

/// How far a line `line` wide starts from the box's left edge when the widest line is `widest`.
pub fn line_x(widest: f32, line: f32, align: Align) -> f32 {
    let spare = (widest - line).max(0.0);
    match align {
        Align::Left => 0.0,
        Align::Centre => spare / 2.0,
        Align::Right => spare,
    }
}

impl Align {
    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "Left",
            Align::Centre => "Centre",
            Align::Right => "Right",
        }
    }
}

impl TextLayer {
    pub fn new(x: i32, y: i32, size: u32, ink: [u8; 4]) -> TextLayer {
        TextLayer { words: String::new(), font: 0, size, align: Align::Left, gap: 100, ink, x, y }
    }
    pub fn blank(&self) -> bool {
        self.words.trim().is_empty()
    }
    /// The layer's name: its first line, cut short.
    pub fn title(&self) -> String {
        let first = self.words.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Text");
        first.chars().take(24).collect()
    }
    pub fn json(&self) -> serde_json::Value {
        let align = ALIGNS.iter().position(|a| *a == self.align).unwrap_or(0);
        serde_json::json!({ "words": self.words, "font": self.font, "size": self.size, "align": align, "gap": self.gap, "ink": self.ink, "x": self.x, "y": self.y })
    }
    pub fn from_json(v: &serde_json::Value) -> Option<TextLayer> {
        let a = v["ink"].as_array().filter(|a| a.len() == 4)?;
        let mut ink = [0u8; 4];
        for (o, x) in ink.iter_mut().zip(a) {
            *o = u8::try_from(x.as_u64()?).ok()?;
        }
        let font = u8::try_from(v["font"].as_u64()?).ok().filter(|f| usize::from(*f) < FONTS.len())?;
        Some(TextLayer {
            words: v["words"].as_str()?.to_string(),
            font,
            size: u32::try_from(v["size"].as_u64()?).ok()?.clamp(1, MAX_SIZE),
            align: *ALIGNS.get(usize::try_from(v["align"].as_u64()?).ok()?)?,
            gap: u32::try_from(v["gap"].as_u64()?).ok()?.clamp(*GAP.start(), *GAP.end()),
            ink,
            x: i32::try_from(v["x"].as_i64()?).ok()?,
            y: i32::try_from(v["y"].as_i64()?).ok()?,
        })
    }
}

/// The parsed font `n` of `FONTS`, parsed once: parsing on every frame and keystroke made typing lag.
fn font_of(n: u8) -> Option<FontRef<'static>> {
    static PARSED: [std::sync::OnceLock<Option<FontRef<'static>>>; FONTS.len()] = [const { std::sync::OnceLock::new() }; FONTS.len()];
    let n = usize::from(n).min(FONTS.len() - 1);
    PARSED[n].get_or_init(|| FontRef::try_from_slice(FONTS[n].1).ok()).clone()
}

/// What the size of a text box depends on: its words, font, size and line spacing (not its place, colour or alignment).
type MeasureKey = (String, u8, u32, u32);

thread_local! {
    /// The boxes measured last, so the per-frame hit test, typing box and line step do not lay the words out again.
    static MEASURED: std::cell::RefCell<std::collections::HashMap<MeasureKey, (i32, i32)>> = Default::default();
}

/// The glyphs of `t` placed from (0, 0), with the size of the box that holds them.
fn lay_out(t: &TextLayer) -> Option<(FontRef<'static>, Vec<ab_glyph::Glyph>, i32, i32)> {
    let font = font_of(t.font)?;
    let scaled = font.as_scaled(PxScale::from(t.size.clamp(4, MAX_SIZE) as f32));
    let step = line_step(t);
    let lines: Vec<&str> = t.words.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let mut rows: Vec<(Vec<(ab_glyph::GlyphId, f32)>, f32)> = vec![];
    for line in &lines {
        let (mut x, mut prev, mut row) = (0.0f32, None, vec![]);
        for letter in line.chars() {
            let id = font.glyph_id(letter);
            if let Some(p) = prev {
                x += scaled.kern(p, id);
            }
            row.push((id, x));
            x += scaled.h_advance(id);
            prev = Some(id);
        }
        rows.push((row, x));
    }
    let widest = rows.iter().fold(0.0f32, |m, r| m.max(r.1));
    let mut glyphs = vec![];
    for (n, (row, width)) in rows.iter().enumerate() {
        let start = line_x(widest, *width, t.align);
        for (id, x) in row {
            glyphs.push(id.with_scale_and_position(scaled.scale(), point(start + x, scaled.ascent() + n as f32 * step)));
        }
    }
    let w = (widest.ceil() as i32 + 2).min(8192);
    let h = ((scaled.height() + (lines.len().max(1) - 1) as f32 * step).ceil() as i32 + 2).min(8192);
    Some((font, glyphs, w, h))
}

/// How far apart `t`'s lines are, in pixels: the font's line height times the layer's line spacing.
pub fn line_step(t: &TextLayer) -> f32 {
    let Some(font) = font_of(t.font) else { return t.size as f32 };
    let scaled = font.as_scaled(PxScale::from(t.size.clamp(4, MAX_SIZE) as f32));
    (scaled.height() + scaled.line_gap()) * t.gap as f32 / 100.0
}

/// The size of the box around `t`'s words, in pixels.
pub fn measure(t: &TextLayer) -> (i32, i32) {
    let key = (t.words.clone(), t.font, t.size, t.gap);
    if let Some(hit) = MEASURED.with(|m| m.borrow().get(&key).copied()) {
        return hit;
    }
    let size = lay_out(t).map_or((0, 0), |(_, _, w, h)| (w, h));
    MEASURED.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 64 {
            m.clear();
        }
        m.insert(key, size);
    });
    size
}

/// True when the picture point (x, y) is inside the box of `t`.
pub fn covers(t: &TextLayer, x: i32, y: i32) -> bool {
    let (w, h) = measure(t);
    x >= t.x && y >= t.y && x < t.x + w.max(t.size as i32) && y < t.y + h
}

/// The words of `t` as a picture (the box only). None when nothing is inked.
pub fn image(t: &TextLayer, smooth: bool) -> Option<Img> {
    let (font, glyphs, w, h) = lay_out(t)?;
    let mut d = vec![0u8; (w * h * 4) as usize];
    let mut inked = false;
    for glyph in glyphs {
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let at = outline.px_bounds();
        outline.draw(|gx, gy, cover| {
            let (x, y) = (at.min.x as i32 + gx as i32, at.min.y as i32 + gy as i32);
            let cover = if smooth {
                cover
            } else if cover >= 0.5 {
                1.0
            } else {
                0.0
            };
            if x >= 0 && y >= 0 && x < w && y < h && cover > 0.0 {
                let i = ((y * w + x) * 4) as usize;
                let alpha = (cover.min(1.0) * t.ink[3] as f32).round() as u8;
                if alpha > d[i + 3] {
                    d[i..i + 3].copy_from_slice(&t.ink[..3]);
                    d[i + 3] = alpha;
                    inked = true;
                }
            }
        });
    }
    inked.then_some(Img { w, h, d })
}

/// The pixels of a `w` by `h` layer holding `t`: transparent, the words at (x, y), cut off at the picture's edge.
pub fn paint(t: &TextLayer, w: i32, h: i32) -> Vec<u8> {
    let mut out = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
    let Some(img) = image(t, true) else { return out };
    for row in 0..img.h {
        let y = t.y + row;
        if y < 0 || y >= h {
            continue;
        }
        for col in 0..img.w {
            let x = t.x + col;
            if x < 0 || x >= w {
                continue;
            }
            let (s, o) = (((row * img.w + col) * 4) as usize, ((y * w + x) * 4) as usize);
            out[o..o + 4].copy_from_slice(&img.d[s..s + 4]);
        }
    }
    out
}

/// The part of a `w` by `h` layer that changes when the text goes from `old` to `new`: its area, and its pixels with
/// `new` drawn (everything else in it clear).
fn paint_rect(old: &TextLayer, new: &TextLayer, w: i32, h: i32) -> (super::super::buf::Rect, Vec<u8>) {
    use super::super::buf::Rect;
    let area = |t: &TextLayer| {
        let (bw, bh) = measure(t);
        let m = (t.size as i32) / 2 + 4;
        Rect::new(t.x - m, t.y - m, bw.max(t.size as i32) + 2 * m, bh + 2 * m)
    };
    let r = area(old).union(&area(new)).clip(w, h);
    let mut out = vec![0u8; (r.w.max(0) * r.h.max(0) * 4) as usize];
    if let Some(img) = image(new, true) {
        for row in 0..img.h {
            let y = new.y + row - r.y;
            if y < 0 || y >= r.h {
                continue;
            }
            for col in 0..img.w {
                let x = new.x + col - r.x;
                if x < 0 || x >= r.w {
                    continue;
                }
                let (s, o) = (((row * img.w + col) * 4) as usize, ((y * r.w + x) * 4) as usize);
                out[o..o + 4].copy_from_slice(&img.d[s..s + 4]);
            }
        }
    }
    (r, out)
}

impl Stack {
    /// A new text layer above the current one (QA-0192), made from `t`; undo removes it.
    pub fn add_text(&mut self, live: &mut PixBuf, t: TextLayer) {
        let px = paint(&t, live.w, live.h);
        self.add(live, Some(px), Some(t.title()));
        self.list[self.active].text = Some(t);
    }
    /// Gives the current text layer new settings and makes its pixels again. `undo` makes it one undo step; the
    /// keystrokes of one edit pass false after the first so the history keeps one step for the whole edit; when that
    /// step is no longer the last one, a new one starts. Does nothing on a layer that is not a text layer, or whose
    /// pixels are locked.
    pub fn retext(&mut self, live: &mut PixBuf, t: TextLayer, undo: bool) {
        if self.list[self.active].text.is_none() || self.list[self.active].lock_pixels {
            return;
        }
        let uid = self.list[self.active].uid;
        let undo = undo || !matches!(self.history.last(), Some((Step::Text(u, _), _)) if *u == uid);
        // The words are the layer's pixels, never its mask.
        self.edit_mask(live, false);
        if !undo && let Some(old) = self.list[self.active].text.clone() {
            // A keystroke only touches the old and new boxes, so only that part of the layer is made again.
            let (r, px) = paint_rect(&old, &t, live.w, live.h);
            if let Some((Step::Text(u, pair), _)) = self.history.last_mut()
                && *u == uid
            {
                pair.1 = t.clone();
            }
            if !t.blank() {
                self.list[self.active].name = t.title();
            }
            self.list[self.active].text = Some(t);
            live.replace_rect_quiet(r, &px);
            self.resync();
            return;
        }
        let px = paint(&t, live.w, live.h);
        if undo {
            // Settle what came before, so this edit is its own step and Undo puts the old settings back with the
            // old pixels.
            self.track(true);
        }
        if !t.blank() {
            self.list[self.active].name = t.title();
        }
        if undo {
            let before = self.list[self.active].text.replace(t.clone());
            live.replace_all(live.w, live.h, px);
            if let Some(before) = before {
                self.push(Step::Text(uid, Box::new((before, t))));
            }
        } else {
            // The keystrokes after the first belong to that step: its "after" settings follow them.
            if let Some((Step::Text(u, pair), _)) = self.history.last_mut()
                && *u == uid
            {
                pair.1 = t.clone();
            }
            self.list[self.active].text = Some(t);
            live.replace_quiet(px);
        }
        self.resync();
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/text_layer/tests.rs"]
mod tests;
