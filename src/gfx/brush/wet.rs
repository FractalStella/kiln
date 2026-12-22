//! The wet brush: a brush that carries paint. Its bristles hold a colour that is dragged along the stroke, picks up
//! what the brush passes over (from this layer or all of them), is fed by a reservoir of paint that runs out, and
//! can be thinned with water. Smudge and Blur are wet brushes with no paint of their own. One model for every module
//! that paints with a brush (QA-0165).

use super::model::Brush;
use super::settings::KILN;
use crate::gfx::brush::settings::key;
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
    /// How much of the picture's colour this stamp may take up, 0 to 1: the brush's Wetness dynamics (pressure...).
    pickup: f32,
    /// How much fresh paint this stamp takes from the reservoir, 0 to 1: the brush's Paint dynamics. With pressure a
    /// light touch takes none and only blends what is on the canvas, a hard press lays the brush colour (QA-0267).
    feed: f32,
    /// The reservoir never runs dry ("Never runs out").
    endless: bool,
}

/// The most drag a brush can have: at 1 the colour would never change, however far the stroke goes.
const MAX_DRAG: f32 = 0.97;
/// Share of the reservoir's paint the bristles take on per stamp, reached once stamps are a quarter of a width
/// apart; closer stamps take proportionally less, so the feed follows distance, not stamp count.
const FEED: f32 = 1.0;
/// How fast the reservoir empties: it falls by a factor of e every 1 / (2 * USE_UP) = 25 brush widths.
const USE_UP: f32 = 0.02;

impl Wet {
    /// The wet model of `b`, or None when the brush is not a wet brush.
    pub fn of(app: u8, b: &Brush) -> Option<Wet> {
        if app != KILN || !b.on(app, key::WET_ON) {
            return None;
        }
        let pc = |id: super::settings::Key| (b.num(app, id) / 100.0).clamp(0.0, 1.0);
        Some(Wet {
            load: pc(key::WET_LOAD),
            drag: pc(key::WET_DRAG).min(MAX_DRAG),
            dilution: pc(key::WET_DILUTION),
            soften: pc(key::WET_BLUR),
            dry: b.on(app, key::WET_DRY),
            pigment: super::live::pigment_mixing(app, b),
            carry: None,
            resume: None,
            last: 0.0,
            pickup: 1.0,
            feed: 1.0,
            endless: b.on(app, key::WET_ENDLESS),
        })
    }

    /// Starts from the paint a last stroke left on the brush, instead of a clean one.
    pub fn resume(&mut self, c: Carry) {
        self.resume = Some(c);
    }

    /// Sets how much of the picture's colour the next stamps take up (1 all the drag allows, 0 none): a light touch
    /// with Wetness on pressure picks up less.
    pub fn set_pickup(&mut self, k: f32) {
        self.pickup = k.clamp(0.0, 1.0);
    }

    /// Sets how much fresh paint the next stamps take from the reservoir (1 all it gives, 0 none, so the brush only
    /// blends what it carries with the canvas).
    pub fn set_feed(&mut self, k: f32) {
        self.feed = k.clamp(0.0, 1.0);
    }

    /// The paint on the bristles now.
    pub fn carried(&self) -> Option<Carry> {
        self.carry
    }

    fn mix(&self, a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
        if self.pigment {
            pigment::mix_srgb(a, b, t)
        } else {
            // Plain average of the sRGB numbers, as Krita mixes the paint on a brush. Mixing in linear light (the canvas's
            // blending setting) made yellow meeting blue come out a bright, purple-ish grey instead of a dull green.
            let t = t.clamp(0.0, 1.0);
            [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
        }
    }

    /// The colour and coverage under (x, y): that one point, or with Soften also a ring around it as wide as the
    /// setting says, the middle counting triple.
    fn look(&self, under: &Under, x: f32, y: f32, radius: f32) -> ([f32; 3], f32) {
        // The point under the tip counts most. With no Soften only it is read, so the colour the brush drags is the
        // pure colour it touched, not a grey average of two stripes (Krita's smear reads one point too).
        let ring = if self.soften > 0.0 { (0.25 + 0.6 * self.soften) * radius } else { 0.0 };
        let mut pts = vec![(0.0, 0.0, 3.0f32)];
        if self.soften > 0.0 {
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                pts.push((a.cos() * ring, a.sin() * ring, 1.0));
            }
        }
        let (mut sum, mut alpha, mut weight) = ([0.0f32; 3], 0.0f32, 0.0f32);
        for (dx, dy, wt) in &pts {
            let [r, g, b, a] = under(x + dx, y + dy);
            let a = a.clamp(0.0, 1.0);
            // The pixel was given over white paper: take the paper back out to get the colour itself.
            for (k, v) in [r, g, b].into_iter().enumerate() {
                sum[k] += ((v - (1.0 - a)) / a.max(1e-4)).clamp(0.0, 1.0) * a * wt;
            }
            alpha += a * wt;
            weight += wt;
        }
        let cover = alpha / weight;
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
                // A stroke started with a light touch under Paint dynamics starts from the canvas colour, so it
                // blends from its first stamp; bare canvas gives no colour, so there it starts from the paint.
                // A brush loaded with less than a full charge also starts tinted by the wet paint it lands in, and
                // the reservoir brings its own colour back as the stroke goes on (Krita's wet brushes start
                // from the canvas colour the same way).
                let charge = self.feed * self.load;
                let first = if charge >= 1.0 { paint } else { self.mix(seen, paint, 1.0 - (1.0 - charge) * seen_cover) };
                let c = self.resume.take().unwrap_or(if self.load > 0.0 {
                    Carry { colour: first, cover: 1.0, load: self.load }
                } else {
                    Carry { colour: seen, cover: seen_cover, load: 0.0 }
                });
                self.carry = Some(c);
            }
            Some(_) => {
                let c_loaded = self.carry.map_or(false, |c| c.load > 0.0);
                // The more the stroke moves, the more of the picture's colour the bristles take on; water helps it.
                let keep = self.drag.powf((k * if c_loaded { 2.0 } else { 4.0 }).max(0.0));
                let mut refresh = (1.0 - keep) * self.pickup;
                // Water thins the paint as the brush moves, not per stamp, so the spacing does not change the mix.
                refresh += (1.0 - refresh) * self.dilution * 0.5 * (k * 4.0).min(1.0);
                let mut c = self.carry.unwrap_or(Carry { colour: paint, cover: 0.0, load: 0.0 });
                // Bare canvas has no colour to give: only covered canvas mixes in.
                c.colour = self.mix(c.colour, seen, refresh * seen_cover);
                // Paint in the reservoir keeps the bristles covered: only what is not fed from it fades to the canvas.
                c.cover += (seen_cover - c.cover) * refresh * (1.0 - c.load);
                if c.load > 0.0 {
                    // Twice what the canvas gives a loaded brush at full drag, so a loaded brush keeps its own
                    // colour as Krita's and real paint do, and only tints with what it passes over.
                    let feed = c.load * (k * 4.0).min(1.0) * FEED * self.feed;
                    c.colour = self.mix(c.colour, paint, feed);
                    c.cover += (1.0 - c.cover) * feed;
                    if !self.endless {
                        // Paint only leaves the brush as it is laid: a stamp that takes none keeps the reservoir.
                        c.load *= (-k * 2.0 * USE_UP * self.feed).exp();
                    }
                }
                self.carry = Some(c);
            }
        }
        let c = self.carry.unwrap_or(Carry { colour: paint, cover: 1.0, load: 0.0 });
        let used = if self.load > 0.0 { (c.load / self.load).clamp(0.0, 1.0) } else { 0.0 };
        // A brush with no paint of its own (Blender) only moves what is there: over bare canvas it lays nothing.
        let own = if self.load > 0.0 { c.cover } else { c.cover.min(seen_cover) };
        let mut cover = own * (1.0 - 0.6 * self.dilution);
        let mut dry = 0.0;
        if self.dry {
            cover *= 0.3 + 0.7 * used.max(c.cover.min(1.0) * (1.0 - self.load).max(0.0));
            dry = 1.0 - used;
        }
        Out { colour: c.colour, cover: cover.clamp(0.0, 1.0), dry }
    }
}

/// Paper still wet from watercolour strokes that bled (QA-0208), so the next stroke over it runs further (wet on
/// wet). Each bled stroke leaves a spot that dries evenly over its "Stays wet" time. Times are
/// seconds from any fixed start; positions are canvas pixels.
#[derive(Default)]
pub struct Damp {
    spots: Vec<Spot>,
}
struct Spot {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    /// How wet, 0 to 1, per `DAMP_CELL` × `DAMP_CELL` block.
    wet: Vec<f32>,
    at: f64,
    lasts: f32,
}
/// Wetness is kept per block of this many pixels a side: the edge of a run is soft anyway.
const DAMP_CELL: i32 = 4;
/// The oldest spots are dropped past this many.
const DAMP_MOST: usize = 32;

impl Damp {
    /// A stroke covering `a` (`w` × `h`, coverage 0 to 1) at canvas (x, y) wets the paper at time `now` for `lasts`
    /// seconds.
    pub fn add(&mut self, x: i32, y: i32, w: usize, h: usize, a: &[f32], now: f64, lasts: f32) {
        self.spots.retain(|s| now - s.at < s.lasts as f64);
        if lasts <= 0.0 || w == 0 || h == 0 || a.len() < w * h {
            return;
        }
        let cell = DAMP_CELL as usize;
        let (cw, ch) = (w.div_ceil(cell), h.div_ceil(cell));
        let mut wet = vec![0.0f32; cw * ch];
        for py in 0..h {
            for px in 0..w {
                let i = (py / cell) * cw + px / cell;
                wet[i] = wet[i].max(a[py * w + px].clamp(0.0, 1.0));
            }
        }
        self.spots.push(Spot { x, y, w: cw, h: ch, wet, at: now, lasts });
        if self.spots.len() > DAMP_MOST {
            self.spots.remove(0);
        }
    }
    /// How wet the paper is at canvas pixel (x, y) at time `now`, 0 (dry) to 1.
    pub fn wet(&self, x: i32, y: i32, now: f64) -> f32 {
        self.spots.iter().fold(0.0f32, |most, s| {
            let age = (now - s.at) as f32;
            if age < 0.0 || age >= s.lasts {
                return most;
            }
            let (cx, cy) = ((x - s.x).div_euclid(DAMP_CELL), (y - s.y).div_euclid(DAMP_CELL));
            if cx < 0 || cy < 0 || cx as usize >= s.w || cy as usize >= s.h {
                return most;
            }
            most.max(s.wet[cy as usize * s.w + cx as usize] * (1.0 - age / s.lasts))
        })
    }
    /// Dries the paper at once (another canvas).
    pub fn clear(&mut self) {
        self.spots.clear();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/wet/tests.rs"]
mod tests;
