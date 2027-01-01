//! What a blurring, filtering or copying brush puts down, and what the second colour of a stroke does.

use kiln_layers::Pixels;

use super::cells::Grid;
use super::tiles::{Span, TILE, cut_out, overlap, size};
use crate::blurred;
use crate::brush::Brush;
use crate::filter::{Filters, Part, Whole};
use crate::settings::{Values, key};

/// What a stroke lays down (the "Paints with" setting): the brush colour, the brush and second colours in a dither
/// pattern, or a copy of another part of the picture (Clone, and Heal, which shifts the copy's colour to match the
/// colour around where it lands). Every kind keeps the engine's tip, grain, pressure and tilt: they shape how much of
/// it goes down at each pixel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paints {
    Colour,
    Dither,
    Clone,
    Heal,
    /// Runs a filter (the "filter_kind" setting) where the stroke passes.
    Filter,
}

impl Paints {
    /// What the brush paints with.
    pub fn of(b: &Brush) -> Paints {
        Paints::with(&b.values)
    }
    /// `of` for a brush's settings alone.
    pub fn with(v: &Values) -> Paints {
        match v.pick(key::PAINTS) {
            1 => Paints::Dither,
            2 => Paints::Clone,
            3 => Paints::Heal,
            4 => Paints::Filter,
            _ => Paints::Colour,
        }
    }
    /// Whether the stroke copies the picture, and so needs a `Source`.
    pub fn copies(self) -> bool {
        matches!(self, Paints::Clone | Paints::Heal)
    }
}

/// Where a Clone or Heal stroke copies from: `off` is added to a pixel's place to find the one copied, and `all` is
/// every layer as it showed when the stroke began (None copies the layer itself as it was then, so a stroke never
/// copies its own paint).
#[derive(Clone)]
pub struct Source {
    pub off: (i32, i32),
    pub all: Option<Pixels>,
}

/// The 4 x 4 ordered-dither matrix, and its threshold (0 to 1) at a pixel.
pub const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

#[inline]
pub fn bayer_t(x: i32, y: i32) -> f32 {
    (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0
}

/// Whether the dither pattern `pat` (the "dither_pat" setting) puts the brush colour at (x, y); the second colour
/// goes everywhere else. `density` (0 to 1) is the Bayer pattern's share of brush colour.
pub fn is_first_colour(pat: usize, density: f32, x: i32, y: i32) -> bool {
    match pat {
        1 => bayer_t(x, y) < density,
        2 => y & 1 == 0,
        3 => x & 1 == 0,
        _ => (x + y) & 1 == 0,
    }
}

/// How far around a pixel the Healing brush looks for the colour to match: a quarter of the tip, so the copy keeps
/// its fine texture while its overall colour follows the place it lands.
fn heal_reach(b: &Brush) -> usize {
    ((b.num(key::SIZE) * 0.25).round() as usize).clamp(2, HEAL_MOST)
}

const HEAL_MOST: usize = 32;

/// The copied pixel `p` with its colour moved by the difference between the colour around where it lands (`here`)
/// and around where it came from (`there`), both blurred and premultiplied (0 to 1).
pub fn healed(p: [u8; 4], here: [f32; 4], there: [f32; 4]) -> [u8; 4] {
    if p[3] == 0 || here[3] < 0.01 || there[3] < 0.01 {
        return p;
    }
    let c: [u8; 3] = std::array::from_fn(|k| {
        let shift = (here[k] / here[3] - there[k] / there[3]) * 255.0;
        (p[k] as f32 + shift).round().clamp(0.0, 255.0) as u8
    });
    [c[0], c[1], c[2], p[3]]
}

/// What a blurring, filtering or copying brush puts down instead of its colour. It only depends on the picture as it was
/// when the stroke began, so each block of it is worked out once a stroke, not again on every pen move.
pub(super) enum Brings<'a> {
    Blur(usize),
    Filter(usize, f32, &'static Filters, &'a Whole),
    Copy(&'a Source, Option<usize>),
}

impl<'a> Brings<'a> {
    /// What the stroke brings. None when it only lays its colour.
    pub(super) fn of(
        b: &Brush,
        paints: Paints,
        source: Option<&'a Source>,
        filter: Option<(&'static Filters, &'a Whole)>,
    ) -> Option<Brings<'a>> {
        if let Some(r) = blurred::blur_radius(b) {
            return Some(Brings::Blur(r));
        }
        match paints {
            Paints::Filter => {
                filter.map(|(f, whole)| Brings::Filter(b.pick(key::FILTER_KIND), b.num(key::FILTER_AMOUNT) / 100.0, f, whole))
            }
            Paints::Clone => source.map(|s| Brings::Copy(s, None)),
            Paints::Heal => source.map(|s| Brings::Copy(s, Some(heal_reach(b)))),
            _ => None,
        }
    }

    /// What it brings to the canvas pixels in `area`.
    pub(super) fn bring(&self, cells: &Grid, c: &Pixels, area: Span) -> Brought {
        let (cw, ch) = size(c);
        // Two box passes reach twice the radius.
        let reach = match self {
            Brings::Blur(r) => *r as i32 * 2,
            Brings::Filter(kind, amount, f, _) => (f.reach)(*kind, *amount) * 2,
            Brings::Copy(_, heal) => heal.map_or(0, |r| r as i32 * 2),
        };
        let r = overlap((area.0 - reach, area.1 - reach, area.2 + reach, area.3 + reach), (0, 0, cw - 1, ch - 1)).unwrap_or(area);
        let (w, h) = ((r.2 - r.0 + 1) as usize, (r.3 - r.1 + 1) as usize);
        let before = |x: i32, y: i32| cells.before(c, x, y);
        let read = |f: &dyn Fn(i32, i32) -> [u8; 4]| -> Vec<[u8; 4]> {
            (0..w * h).map(|i| f(r.0 + (i % w) as i32, r.1 + (i / w) as i32)).collect()
        };
        match self {
            Brings::Blur(radius) => Brought::Towards(cut_out(&blurred::blur_pixels(&read(&before), w, h, *radius), w, r, area)),
            Brings::Filter(kind, amount, f, whole) => {
                let done: Vec<[f32; 4]> = (f.run)(*kind, *amount, &Part { pixels: &read(&before), size: [w, h], at: [r.0, r.1], whole })
                    .iter()
                    .map(|p| {
                        let a = p[3] as f32 / 255.0;
                        [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
                    })
                    .collect();
                Brought::Towards(cut_out(&done, w, r, area))
            }
            Brings::Copy(s, heal) => {
                let seen = |x: i32, y: i32| s.all.as_ref().map_or_else(|| before(x, y), |all| all.get([x, y]));
                let copied = read(&|x, y| {
                    let (x, y) = (x + s.off.0, y + s.off.1);
                    if x < 0 || y < 0 || x >= cw || y >= ch { [0; 4] } else { seen(x, y) }
                });
                let done = match heal {
                    None => copied,
                    Some(radius) => {
                        let here = blurred::blur_pixels(&read(&seen), w, h, *radius);
                        let there = blurred::blur_pixels(&copied, w, h, *radius);
                        copied.iter().enumerate().map(|(i, &p)| healed(p, here[i], there[i])).collect()
                    }
                };
                Brought::Over(cut_out(&done, w, r, area))
            }
        }
    }
}

/// A block's worth of it, in rows of the block's own width.
pub(super) enum Brought {
    /// Premultiplied, 0 to 1; the stroke moves the picture towards it.
    Towards(Vec<[f32; 4]>),
    /// Straight colour, painted over the picture.
    Over(Vec<[u8; 4]>),
}

/// Which `BLOCK` x `BLOCK` block of the canvas, across and down. Bigger than the stroke's tiles, because a blur reads a
/// margin around what it works out, and small pieces would read most of it again and again.
pub(super) type Block = (i32, i32);

/// The side of a block in pixels.
pub(super) const BLOCK: i32 = TILE * 2;

/// The block that the part `r` of one tile lies in.
pub(super) fn block(r: Span) -> Block {
    (r.0 / BLOCK, r.1 / BLOCK)
}

/// The canvas pixels of a block.
pub(super) fn block_area((x, y): Block, (w, h): (i32, i32)) -> Span {
    (x * BLOCK, y * BLOCK, ((x + 1) * BLOCK).min(w) - 1, ((y + 1) * BLOCK).min(h) - 1)
}
