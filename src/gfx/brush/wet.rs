//! The wet brush: a brush that carries paint. Its bristles hold a colour that is dragged along the stroke, picks up
//! what the brush passes over (from this layer or all of them), is fed by a reservoir of paint that runs out, and
//! can be thinned with water. Smudge and Blur are wet brushes with no paint of their own. One model for every module
//! that paints with a brush (QA-0165).

use super::model::Brush;
use super::settings::KILN;
use crate::gfx::pigment;

/// The colour under a point as (r, g, b over white paper, coverage): what `Planner` is given to look at the picture.
pub type Under<'a> = dyn Fn(f32, f32) -> [f32; 4] + 'a;

/// Paint on the bristles. Kept between strokes by a brush that is not cleaned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carry {
    pub colour: [f32; 3],
    /// How much of the tip the paint covers (0 to 1): a smudge over bare canvas carries nothing to lay down.
    pub cover: f32,
    /// Paint left in the reservoir, 0 to 1.
    pub load: f32,
}

/// What one stamp lays down.
#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub colour: [f32; 3],
    /// Multiplies the stamp's opacity.
    pub cover: f32,
    /// 0 to 1: how much the grain should break the stamp up (dry brush).
    pub dry: f32,
}

/// A picture of what is under the stroke, flattened from all layers, for brushes that sample all layers.
pub struct Flat {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

impl Flat {
    pub fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let (x, y) = (x.clamp(0, self.w - 1), y.clamp(0, self.h - 1));
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
}

pub struct Wet {
    load: f32,
    drag: f32,
    dilution: f32,
    soften: f32,
    dry: bool,
    pigment: bool,
    carry: Option<Carry>,
    resume: Option<Carry>,
    last: f32,
}

/// The most drag a brush can have: at 1 the colour would never change, however far the stroke goes.
const MAX_DRAG: f32 = 0.97;
/// How fast the reservoir empties: it falls by a factor of e every 1 / (2 * USE_UP) = 25 brush widths.
const USE_UP: f32 = 0.02;

impl Wet {
    /// The wet model of `b`, or None when the brush is not a wet brush.
    pub fn of(app: u8, b: &Brush) -> Option<Wet> {
        if app != KILN || !b.on(app, "wet_on") {
            return None;
        }
        let pc = |id: &str| (b.num(app, id) / 100.0).clamp(0.0, 1.0);
        Some(Wet {
            load: pc("wet_load"),
            drag: pc("wet_drag").min(MAX_DRAG),
            dilution: pc("wet_dilution"),
            soften: pc("wet_blur"),
            dry: b.on(app, "wet_dry"),
            pigment: super::live::pigment_mixing(app, b),
            carry: None,
            resume: None,
            last: 0.0,
        })
    }

    /// Starts from the paint a last stroke left on the brush, instead of a clean one.
    pub fn resume(&mut self, c: Carry) {
        self.resume = Some(c);
    }

    /// The paint on the bristles now.
    pub fn carried(&self) -> Option<Carry> {
        self.carry
    }

    fn mix(&self, a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
        if self.pigment {
            pigment::mix_srgb(a, b, t)
        } else {
            let t = t.clamp(0.0, 1.0);
            [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
        }
    }

    /// The colour and coverage around (x, y): the average of a few points inside the tip, or a ring as wide as the
    /// Soften setting says.
    fn look(&self, under: &Under, x: f32, y: f32, radius: f32) -> ([f32; 3], f32) {
        let ring = if self.soften > 0.0 { (0.25 + 0.6 * self.soften) * radius } else { 0.3 * radius };
        let mut pts = vec![(0.0, 0.0)];
        let n = if self.soften > 0.0 { 8 } else { 4 };
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            pts.push((a.cos() * ring, a.sin() * ring));
        }
        let (mut sum, mut alpha) = ([0.0f32; 3], 0.0f32);
        for (dx, dy) in &pts {
            let [r, g, b, a] = under(x + dx, y + dy);
            let a = a.clamp(0.0, 1.0);
            // The pixel was given over white paper: take the paper back out to get the colour itself.
            for (k, v) in [r, g, b].into_iter().enumerate() {
                sum[k] += ((v - (1.0 - a)) / a.max(1e-4)).clamp(0.0, 1.0) * a;
            }
            alpha += a;
        }
        let cover = alpha / pts.len() as f32;
        if alpha <= 0.0 {
            return ([1.0; 3], 0.0);
        }
        (sum.map(|v| v / alpha), cover)
    }

    /// One stamp at (x, y) with a tip of `radius`, `moved` pixels after the last one; `paint` is the colour in the
    /// reservoir. Returns what the stamp lays down. `at` is how far along the stroke it is.
    pub fn step(&mut self, paint: [f32; 3], under: &Under, (x, y): (f32, f32), radius: f32, at: f32) -> Out {
        let (seen, seen_cover) = self.look(under, x, y, radius);
        let moved = (at - self.last).max(0.0);
        self.last = at;
        let k = (moved / (radius * 2.0).max(1.0)).clamp(0.0, 1.0);
        match &mut self.carry {
            None => {
                let c = self.resume.take().unwrap_or(if self.load > 0.0 {
                    Carry { colour: paint, cover: 1.0, load: self.load }
                } else {
                    Carry { colour: seen, cover: seen_cover, load: 0.0 }
                });
                self.carry = Some(c);
            }
            Some(_) => {
                let c_loaded = self.carry.map_or(false, |c| c.load > 0.0);
                // The more the stroke moves, the more of the picture's colour the bristles take on; water helps it.
                let keep = self.drag.powf((k * if c_loaded { 2.0 } else { 4.0 }).max(0.0));
                let mut refresh = 1.0 - keep;
                refresh += (1.0 - refresh) * self.dilution * 0.5;
                let mut c = self.carry.unwrap_or(Carry { colour: paint, cover: 0.0, load: 0.0 });
                // Bare canvas has no colour to give: only covered canvas mixes in.
                c.colour = self.mix(c.colour, seen, refresh * seen_cover);
                // Paint in the reservoir keeps the bristles covered: only what is not fed from it fades to the canvas.
                c.cover += (seen_cover - c.cover) * refresh * (1.0 - c.load);
                if c.load > 0.0 {
                    let feed = c.load * (k * 4.0).min(1.0) * 0.5;
                    c.colour = self.mix(c.colour, paint, feed);
                    c.cover += (1.0 - c.cover) * feed;
                    c.load *= (-k * 2.0 * USE_UP).exp();
                }
                self.carry = Some(c);
            }
        }
        let c = self.carry.unwrap_or(Carry { colour: paint, cover: 1.0, load: 0.0 });
        let used = if self.load > 0.0 { (c.load / self.load).clamp(0.0, 1.0) } else { 0.0 };
        let mut cover = c.cover * (1.0 - 0.6 * self.dilution);
        let mut dry = 0.0;
        if self.dry {
            cover *= 0.3 + 0.7 * used.max(c.cover.min(1.0) * (1.0 - self.load).max(0.0));
            dry = 1.0 - used;
        }
        Out { colour: c.colour, cover: cover.clamp(0.0, 1.0), dry }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/wet/tests.rs"]
mod tests;
