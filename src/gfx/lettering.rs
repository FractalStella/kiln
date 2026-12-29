//! Lettering for pictures: words in any font with outlines, shadows, gradients and warps, speech bubbles with tails, and
//! comic panels. A `Lettering` is what a layer holds; `draw::picture` makes its pixels. Everything is drawn from curves, so
//! it stays sharp at any size, and what did not change is kept between two drawings, so typing redraws one block only.
pub mod bubble;
pub mod draw;
pub mod fonts;
pub mod layout;
pub mod panels;
pub mod path;
pub mod styles;

use serde::{Deserialize, Serialize};

pub type Ink = [u8; 4];
pub type Pt = [f32; 2];

/// The largest letter size in pixels, and the line spacing range (percent of the font's own line height).
pub const MAX_SIZE: f32 = 4096.0;
pub const GAP: std::ops::RangeInclusive<f32> = 40.0..=300.0;

/// How the lines of a text sit against each other. In columns Left is the top and Right the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Left,
    Centre,
    Right,
    /// Every line but the last as wide as the box.
    Justify,
}

/// Where lines end.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Fit {
    /// Only where Enter was pressed.
    #[default]
    Free,
    /// At this many pixels.
    Width(f32),
    /// Where they fill a bubble best: short, long, short.
    Bubble,
}

/// How some letters look. A block has one for each stretch of its words (`Span`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// A font of `fonts`, by its id.
    pub font: String,
    /// The em, in pixels of the picture.
    pub size: f32,
    pub ink: Ink,
    pub bold: bool,
    pub italic: bool,
    /// Extra weight, in percent of the size.
    pub thick: f32,
    /// Room between letters, in thousandths of the size.
    pub track: f32,
    /// How wide the letters are, in percent.
    pub wide: f32,
    /// How far they stand above the line, in percent of the size.
    pub rise: f32,
    pub underline: bool,
    pub strike: bool,
    pub caps: bool,
    /// A dot beside each letter, as Japanese stresses words.
    pub dots: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            font: fonts::DEFAULT.into(),
            size: 48.0,
            ink: [0, 0, 0, 255],
            bold: false,
            italic: false,
            thick: 0.0,
            track: 0.0,
            wide: 100.0,
            rise: 0.0,
            underline: false,
            strike: false,
            caps: false,
            dots: false,
        }
    }
}

/// `len` bytes of a block's words with one look.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Span {
    pub len: usize,
    pub look: Look,
    /// Small letters over them that say how they are read (furigana).
    pub ruby: String,
}

/// What the letters are filled with.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Fill {
    /// Their own colour.
    #[default]
    Ink,
    /// Nothing: only the outlines and effects show.
    Hollow,
    /// A gradient over the whole block, at this angle in degrees.
    Gradient { stops: Vec<crate::ui::gradient::Stop>, angle: f32 },
    /// Their colour with round dots of `ink` that grow downwards, like screentone; `cell` in percent of the size.
    Dots { ink: Ink, cell: f32 },
}

/// One outline around the letters, `width` in percent of the size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub ink: Ink,
    pub width: f32,
}

/// A copy of the letters behind them (or, as an inner shade, the hole they leave), in percent of the size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub ink: Ink,
    pub at: Pt,
    pub blur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glow {
    pub ink: Ink,
    pub size: f32,
}

/// The letters as solid blocks: their sides, `length` in percent of the size towards `angle` in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Depth {
    pub ink: Ink,
    pub angle: f32,
    pub length: f32,
}

/// The most outlines one block has.
pub const MAX_RINGS: usize = 4;

/// The effects of a whole block. Lengths are in percent of the letter size, so they grow with the letters.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub fill: Fill,
    /// The first on the letters' edge, each next one around it.
    pub rings: Vec<Ring>,
    pub shadow: Option<Shadow>,
    pub glow: Option<Glow>,
    pub depth: Option<Depth>,
    pub shade: Option<Shadow>,
    /// How far each letter is thrown about, and how rough its edge is, 0 to 100.
    pub shake: f32,
    pub rough: f32,
    pub seed: u32,
}

/// The shape a block is bent into. `bend` goes from -100 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Warp {
    #[default]
    None,
    /// Round a circle.
    Arc,
    /// Only the top, or the bottom, or both.
    Arch,
    Sag,
    Bulge,
    Wave,
    Rise,
    /// Smaller towards one end.
    Taper,
    /// Along `Block::curve`.
    Curve,
}

/// One block of words, with its bubble if it has one.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub words: String,
    /// The looks of the words in order. Their lengths add up to the words'; the last one is what typing at the end gets, so
    /// there is always one.
    pub spans: Vec<Span>,
    pub align: Align,
    pub fit: Fit,
    /// Line spacing in percent.
    pub gap: f32,
    /// Columns from right to left, as Japanese is set.
    pub column: bool,
    /// Where the block is held on the picture (`layout::hold`), so it grows away from there while it is typed.
    pub at: Pt,
    /// Turned round that point, in degrees.
    pub turn: f32,
    pub warp: Warp,
    pub bend: f32,
    /// The curve the words follow, from `at`: start, two pulls, end.
    pub curve: [Pt; 4],
    pub effects: Effects,
    pub bubble: Option<bubble::Bubble>,
}

/// What a lettering layer holds.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lettering {
    /// Comic panels, under the words.
    pub sheet: Option<panels::Sheet>,
    /// Words and bubbles, the lowest first. Bubbles that touch melt into one.
    pub blocks: Vec<Block>,
    /// The layer's pixels were turned, flipped or resized since they were made from this, so the next edit makes all of them
    /// again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

/// The largest index up to `i` where `s` can be cut.
pub fn cut_at(s: &str, i: usize) -> usize {
    (0..=i.min(s.len())).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(0)
}

impl Block {
    pub fn new(at: Pt, look: Look) -> Block {
        Block { spans: vec![Span { len: 0, look, ruby: String::new() }], gap: 100.0, at, ..Block::default() }
    }
    pub fn blank(&self) -> bool {
        self.words.trim().is_empty()
    }
    /// The look of the first letters, which stands for the block's.
    pub fn look(&self) -> &Look {
        static PLAIN: std::sync::OnceLock<Look> = std::sync::OnceLock::new();
        self.spans.first().map_or_else(|| PLAIN.get_or_init(Look::default), |s| &s.look)
    }
    /// The size of its biggest letters: what the effects' percents are of.
    pub fn size(&self) -> f32 {
        self.spans.iter().map(|s| s.look.size).fold(1.0, f32::max)
    }
    /// The spans with where they start.
    pub fn stretches(&self) -> impl Iterator<Item = (std::ops::Range<usize>, &Span)> {
        let mut at = 0;
        self.spans.iter().map(move |s| {
            let from = at;
            at += s.len;
            (from..at, s)
        })
    }
    /// The span whose look a letter typed at byte `at` takes: the one before it.
    pub fn span_at(&self, at: usize) -> usize {
        self.stretches().position(|(r, _)| at > r.start && at <= r.end).unwrap_or(0)
    }
    /// Puts a saved or hand-made block in order: spans that cover the words, numbers in range.
    pub fn mend(&mut self) {
        self.words.retain(|c| c == '\n' || c == '\t' || !c.is_control());
        let mut left = self.words.len();
        let mut at = 0;
        for s in &mut self.spans {
            let end = cut_at(&self.words, at + s.len.min(left));
            s.len = end - at.min(end);
            at += s.len;
            left = self.words.len() - at;
            let l = &mut s.look;
            l.size = if l.size.is_finite() { l.size.clamp(1.0, MAX_SIZE) } else { 48.0 };
            l.wide = l.wide.clamp(10.0, 400.0);
        }
        match self.spans.last_mut() {
            Some(s) => s.len += left,
            None => self.spans.push(Span { len: left, ..Span::default() }),
        }
        self.gap = self.gap.clamp(*GAP.start(), *GAP.end());
        self.effects.rings.truncate(MAX_RINGS);
        self.tidy();
    }
    /// Joins neighbours that look the same and drops empty ones.
    fn tidy(&mut self) {
        let mut out: Vec<Span> = Vec::with_capacity(self.spans.len());
        for s in std::mem::take(&mut self.spans) {
            match out.last_mut() {
                Some(last) if last.look == s.look && last.ruby.is_empty() && s.ruby.is_empty() => last.len += s.len,
                Some(last) if last.len == 0 => *last = s,
                Some(_) if s.len == 0 => {}
                _ => out.push(s),
            }
        }
        self.spans = out;
    }
    /// Changes the words to `now`, keeping every letter's look; what was typed takes the look before it.
    pub fn rewrite(&mut self, now: &str) {
        let now: String = now.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
        if now == self.words {
            return;
        }
        let same = |a: &mut dyn Iterator<Item = (char, char)>| a.take_while(|(x, y)| x == y).map(|(c, _)| c.len_utf8()).sum::<usize>();
        let head = same(&mut self.words.chars().zip(now.chars()));
        let tail = same(&mut self.words[head..].chars().rev().zip(now[head..].chars().rev()));
        let (from, to, typed) = (head, self.words.len() - tail, now.len() - tail - head);
        let takes = self.span_at(from);
        let mut at = 0;
        for (n, s) in self.spans.iter_mut().enumerate() {
            let end = at + s.len;
            let gone = end.min(to).saturating_sub(at.max(from));
            at = end;
            s.len -= gone;
            if n == takes {
                s.len += typed;
            }
        }
        self.words = now;
        self.tidy();
    }
    /// Changes the look of the letters in `range`, or of all of them when it is empty.
    pub fn restyle(&mut self, range: std::ops::Range<usize>, change: impl Fn(&mut Span)) {
        if range.is_empty() {
            self.spans.iter_mut().for_each(change);
            return self.tidy();
        }
        let mut out = Vec::with_capacity(self.spans.len() + 2);
        let mut at = 0;
        for s in std::mem::take(&mut self.spans) {
            let end = at + s.len;
            let (a, b) = (range.start.clamp(at, end), range.end.clamp(at, end));
            for (len, inside) in [(a - at, false), (b - a, true), (end - b, false)] {
                if len > 0 {
                    let mut part = Span { len, ..s.clone() };
                    if inside {
                        change(&mut part);
                    }
                    out.push(part);
                }
            }
            at = end;
        }
        self.spans = out;
        self.tidy();
    }
    /// Makes everything `k` times as big, round where the block is held.
    pub fn scale(&mut self, k: f32) {
        for s in &mut self.spans {
            s.look.size = (s.look.size * k).clamp(1.0, MAX_SIZE);
        }
        if let Fit::Width(w) = &mut self.fit {
            *w *= k;
        }
        self.curve.iter_mut().flatten().for_each(|v| *v *= k);
        if let Some(b) = &mut self.bubble {
            b.tails.iter_mut().flat_map(|t| &mut t.tip).for_each(|v| *v *= k);
        }
    }
    /// Its name: its first line, cut short.
    pub fn title(&self) -> Option<String> {
        const LETTERS: usize = 24;
        self.words.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(LETTERS).collect())
    }
}

impl Lettering {
    pub fn of(block: Block) -> Lettering {
        Lettering { blocks: vec![block], ..Lettering::default() }
    }
    pub fn blank(&self) -> bool {
        self.sheet.is_none() && self.blocks.iter().all(|b| b.blank() && b.bubble.is_none())
    }
    pub fn mend(&mut self) {
        self.blocks.iter_mut().for_each(Block::mend);
        if let Some(s) = &mut self.sheet {
            s.mend();
        }
    }
    /// The layer's name.
    pub fn title(&self) -> String {
        let words = self.blocks.iter().find_map(Block::title);
        words.unwrap_or_else(|| if self.sheet.is_some() { "Panels".into() } else { "Text".into() })
    }
    /// Every colour in it, to change them all.
    pub fn each_ink(&mut self, mut f: impl FnMut(&mut Ink)) {
        if let Some(s) = &mut self.sheet {
            f(&mut s.ink);
            f(&mut s.paper);
        }
        for b in &mut self.blocks {
            b.spans.iter_mut().for_each(|s| f(&mut s.look.ink));
            let e = &mut b.effects;
            match &mut e.fill {
                Fill::Gradient { stops, .. } => stops.iter_mut().for_each(|s| f(&mut s.col)),
                Fill::Dots { ink, .. } => f(ink),
                Fill::Ink | Fill::Hollow => {}
            }
            e.rings.iter_mut().for_each(|r| f(&mut r.ink));
            e.shadow.iter_mut().chain(&mut e.shade).for_each(|s| f(&mut s.ink));
            e.glow.iter_mut().for_each(|g| f(&mut g.ink));
            e.depth.iter_mut().for_each(|d| f(&mut d.ink));
            if let Some(b) = &mut b.bubble {
                f(&mut b.fill);
                f(&mut b.ink);
            }
        }
    }
    /// Follows the picture when it is scaled by `scale` and then moved by `shift`. Letters stay in shape: they take the mean of
    /// the two scales.
    pub fn reframe(&mut self, scale: Pt, shift: Pt) {
        let mean = (scale[0] * scale[1]).abs().sqrt();
        for b in &mut self.blocks {
            b.at = [b.at[0] * scale[0] + shift[0], b.at[1] * scale[1] + shift[1]];
            if (mean - 1.0).abs() > f32::EPSILON {
                b.scale(mean);
                if let Some(bubble) = &mut b.bubble {
                    bubble.line *= mean;
                }
            }
        }
        if let Some(s) = &mut self.sheet {
            s.reframe(scale, shift, mean);
        }
    }
}

/// What a file would hold stands for it: its numbers have no hash of their own.
impl std::hash::Hash for Lettering {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        serde_json::to_vec(self).unwrap_or_default().hash(h);
    }
}

/// A repeatable random number from 0 to 1 for thing `n` of `seed`.
pub(crate) fn chance(seed: u32, n: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ n.wrapping_mul(0x85EB_CA6B) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    x as f32 / u32::MAX as f32
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/lettering/tests.rs"]
mod tests;
