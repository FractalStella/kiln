//! The texture of a brush and the paper of a canvas.

use std::sync::{Arc, Mutex};

use crate::brush::Brush;
use crate::dab::Dab;
use crate::settings::key;
use crate::tips::{Drawn, Mask, Mips, built_in};

/// A paper texture fixed to the canvas that every stroke catches on: the paint settles on the paper's peaks and skips its
/// valleys, the same place for every brush and stroke. `depth` 0 is smooth paper, 1 lets nothing into the deepest valleys.
#[derive(Clone)]
pub struct Paper {
    pub mask: Arc<Mask>,
    /// Texture size, 1 = one texture pixel per canvas pixel.
    pub scale: f32,
    pub depth: f32,
}

impl Paper {
    /// A built-in grain (`tips::GRAINS`) as paper. The grains are generated, so each is made once and kept.
    pub fn builtin(name: &str, scale: f32, depth: f32) -> Paper {
        static MADE: Mutex<Vec<(String, Arc<Mask>)>> = Mutex::new(vec![]);
        let make = || Arc::new(built_in::grain(name));
        let mask = match MADE.lock() {
            Ok(mut made) => match made.iter().find(|(n, _)| n == name) {
                Some((_, m)) => m.clone(),
                None => {
                    let m = make();
                    made.push((name.to_string(), m.clone()));
                    m
                }
            },
            Err(_) => make(),
        };
        Paper { mask, scale, depth }
    }
    /// The paper's height at canvas point (x, y), 0 (valley) to 1 (peak).
    pub fn height(&self, x: f32, y: f32) -> f32 {
        let s = self.scale.max(0.01);
        self.mask.sample(x / (self.mask.w as f32 * s), y / (self.mask.h as f32 * s), true)
    }
    /// How much of coverage `m` stays at (x, y) on this paper.
    pub fn catch(&self, m: f32, x: f32, y: f32) -> f32 {
        paper_catch(m, self.height(x, y), self.depth)
    }
}

/// Coverage `m` on paper of height `h` (0 valley to 1 peak) and `depth`: the valleys take away up to `depth` of the
/// coverage, so a light stroke only touches the peaks and a full one fills in all but the deepest valleys.
pub fn paper_catch(m: f32, h: f32, depth: f32) -> f32 {
    let depth = depth.clamp(0.0, 1.0);
    (m - (1.0 - h.clamp(0.0, 1.0)) * depth).max(0.0)
}

/// The grain settings, read once per batch of stamps rather than for every pixel.
pub struct Grain {
    scale: f32,
    sin: f32,
    cos: f32,
    invert: bool,
    contrast: f32,
    brightness: f32,
    /// Krita's soft texturing: read the texture from a blurrier copy.
    blur: f32,
    /// The texture cut at its low and high points, when the cutoff is set to the texture.
    cut: Option<(f32, f32)>,
}

impl Grain {
    /// The texture of the brush.
    pub fn new(b: &Brush) -> Grain {
        let (sin, cos) = b.num(key::GRAIN_ROTATION).to_radians().sin_cos();
        Grain {
            scale: (b.num(key::GRAIN_SCALE) / 100.0).max(0.01),
            sin,
            cos,
            invert: b.on(key::GRAIN_INVERT),
            contrast: 1.0 + b.num(key::GRAIN_CONTRAST) / 50.0,
            // The neutral point moves the grey that counts as the middle (50 % leaves the texture as it is).
            brightness: b.num(key::GRAIN_BRIGHTNESS) / 300.0 + 0.5 - b.num(key::GRAIN_NEUTRAL) / 100.0,
            blur: if b.on(key::GRAIN_SOFT) { 3.0 } else { 1.0 },
            cut: (b.pick(key::GRAIN_CUTOFF) == 1).then(|| cutoff_range(b)),
        }
    }
    /// The grain's (sin, cos) for stamp `d`: the brush's grain rotation plus the stamp's own turn.
    pub fn turned(&self, d: &Dab) -> (f32, f32) {
        if d.turn == 0.0 {
            return (self.sin, self.cos);
        }
        // The tip's pixels are read through a turn by minus its angle; the grain's through the same, after its own.
        let (s, c) = d.turn.sin_cos();
        (self.sin * c - self.cos * s, self.cos * c + self.sin * s)
    }
    /// The grain picture `g` at this scale, to read with `at`.
    pub fn read<'a>(&self, g: &'a Mips) -> GrainRead<'a> {
        let full = g.full();
        // Below 100 % scale one canvas pixel spans several grain pixels.
        GrainRead { drawn: g.drawn(self.blur / self.scale), size: (full.w as f32 * self.scale, full.h as f32 * self.scale) }
    }
    /// The grain at canvas pixel (x, y) under stamp `d`, with `(sin, cos)` from `turned`.
    pub fn at(&self, g: &GrainRead, x: f32, y: f32, d: &Dab, (sin, cos): (f32, f32)) -> f32 {
        let (px, py) = (x - d.g.0, y - d.g.1);
        let (rx, ry) = (px * cos - py * sin, px * sin + py * cos);
        let mut v = g.drawn.sample(rx / g.size.0, ry / g.size.1, true);
        if self.invert {
            v = 1.0 - v;
        }
        let v = ((v - 0.5) * self.contrast + 0.5 + self.brightness).clamp(0.0, 1.0);
        match self.cut {
            Some(range) => cut(v, range),
            None => v,
        }
    }
}

/// The grain picture at the brush's scale, and its size there in canvas pixels.
pub struct GrainRead<'a> {
    drawn: Drawn<'a>,
    size: (f32, f32),
}

/// The low and high cutoff points, 0 to 1, with the high one kept above the low one.
pub fn cutoff_range(b: &Brush) -> (f32, f32) {
    let lo = b.num(key::GRAIN_CUT_LOW) / 100.0;
    (lo, (b.num(key::GRAIN_CUT_HIGH) / 100.0).max(lo + 0.01))
}

/// `v` stretched so `lo` is 0 and `hi` is 1, clamped.
pub fn cut(v: f32, (lo, hi): (f32, f32)) -> f32 {
    ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
}
