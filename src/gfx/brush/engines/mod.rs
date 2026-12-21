//! Stroke engines beside stamping the tip along the line, written from Krita's manual (its brush engine pages),
//! never from its code. Bristles is still a stamping brush whose tip is a bundle of hairs; Shape, Particles and
//! Sketch replace the stamps with strokes of their own. Each turns the pen's path into stamps, which the stamp
//! painter (`engine::paint_on`) lays like any other, so Paint, the Brushes previews and the GPU path need nothing new.
pub mod bristle;
pub mod particle;
pub mod shape;
pub mod sketch;

pub use super::engine::Rng;
use super::engine::{Dab, Look, Pt, dynf};
use super::model::Brush;
use super::settings::{KILN, key};

/// The engine that draws a stroke in place of the stamps, if the brush turns one on. One at a time: Shape first,
/// then Particles, then Sketch.
pub enum Other {
    Shape(shape::Shape),
    Particles(particle::Particles),
    Sketch(sketch::Sketch),
}

impl Other {
    pub fn of(app: u8, b: &Brush, seed: u32) -> Option<Other> {
        if app != KILN {
            return None;
        }
        // Its own stream from the stroke's seed: mirrored copies of a stroke share it, so they match.
        let rng = Rng(0x6C8E_9CF5 ^ seed.wrapping_add(7).wrapping_mul(0x9E37_79B9) | 1);
        if b.on(app, key::SHAPE_ON) {
            Some(Other::Shape(shape::Shape::new(rng)))
        } else if b.on(app, key::PARTICLE_ON) {
            Some(Other::Particles(particle::Particles::new(rng)))
        } else if b.on(app, key::SKETCH_ON) {
            Some(Other::Sketch(sketch::Sketch::new(rng)))
        } else {
            None
        }
    }

    /// Stamps for the piece of line from `a` to `z` (`a == z` on the stroke's first call, and while the pen rests).
    pub fn walk(&mut self, b: &Brush, look: &Look, scale: f32, a: Pt, z: Pt, out: &mut Vec<Dab>) {
        let ctx = Ctx { b, look, size: (b.num(KILN, key::SIZE) * scale).max(0.5), scale };
        let start = out.len();
        match self {
            Other::Shape(s) => s.walk(&ctx, a, z, out),
            Other::Particles(p) => p.walk(&ctx, a, z, out),
            Other::Sketch(s) => s.walk(&ctx, a, z, out),
        }
        out.truncate(start + MOST_PER_PIECE);
    }
}

/// What every engine reads for a piece of line.
pub struct Ctx<'a> {
    pub b: &'a Brush,
    pub look: &'a Look,
    /// The brush size in canvas pixels, and the canvas's scale (a preview draws smaller than the canvas).
    pub size: f32,
    pub scale: f32,
}

impl Ctx<'_> {
    /// The paint at point `pt`: what one stamp lays (flow) and the most the stroke covers (opacity), the way the
    /// stamping engine splits them for the brush's paint mode, both through their pressure and other dynamics.
    pub fn ink(&self, pt: &Pt) -> (f32, f32) {
        let (b, app) = (self.b, KILN);
        let fade = b.num(app, key::FADE_STEPS);
        let flow = b.num(app, key::FLOW) / 100.0 * dynf(app, b.dynm(app, key::FLOW_DYN), pt, 0.5, 0, fade);
        let op = b.num(app, key::OPACITY) / 100.0 * dynf(app, b.dynm(app, key::OPACITY_DYN), pt, 0.5, 0, fade);
        if b.pick(app, key::PAINT_MODE) == 0 { (flow, op) } else { (flow * op, 1.0) }
    }

    /// The size factor the brush's Size dynamics give at `pt` (pressure, speed...).
    pub fn size_k(&self, pt: &Pt) -> f32 {
        let b = self.b;
        dynf(KILN, b.dynm(KILN, key::SIZE_DYN), pt, 0.5, 0, b.num(KILN, key::FADE_STEPS))
    }
}

/// A round stamp of colour `col`: `alpha` is what it lays, `cap` the most it covers, `hard` its edge.
pub fn dab(x: f32, y: f32, r: f32, alpha: f32, cap: f32, col: [f32; 3], hard: f32) -> Dab {
    Dab {
        x,
        y,
        r: r.max(0.3),
        alpha,
        cap,
        angle: 0.0,
        round: 1.0,
        fx: false,
        fy: false,
        col,
        g: (x, y),
        turn: 0.0,
        depth: 0.0,
        stroke: 0,
        dual: false,
        hard,
        seed: (x.to_bits() ^ y.to_bits().rotate_left(13)).wrapping_mul(0x9E37_79B9),
        back: (0.0, 0.0),
        sharp: 0.0,
        soft: 0.0,
    }
}

/// A straight line of round stamps from `a` to `z`, `r` wide each side; the stamps sit closer than their radius, so
/// the line reads as one mark. Never thinner than a pixel, or a fine line on a shrunk preview would vanish.
pub fn line(out: &mut Vec<Dab>, a: (f32, f32), z: (f32, f32), r: f32, alpha: f32, cap: f32, col: [f32; 3], hard: f32) {
    let r = r.max(0.5);
    let length = (z.0 - a.0).hypot(z.1 - a.1);
    let step = (r * 0.6).max(0.35);
    let n = (length / step).ceil().max(1.0) as usize;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        out.push(dab(a.0 + (z.0 - a.0) * t, a.1 + (z.1 - a.1) * t, r, alpha, cap, col, hard));
    }
}

/// Whether the brush draws with one of these engines instead of stamps.
pub fn replaces_stamps(app: u8, b: &Brush) -> bool {
    app == KILN && (b.on(app, key::SHAPE_ON) || b.on(app, key::PARTICLE_ON) || b.on(app, key::SKETCH_ON))
}

/// Most stamps one piece of line may add, so the largest swarm or the densest sketch cannot stall the pen.
const MOST_PER_PIECE: usize = 60_000;

/// Points spaced `step` apart along `a`..`z`, carrying on from `left`, the distance still to go from the last piece
/// (which is updated). Pressure and the other pen values are blended along the piece.
pub fn samples(a: Pt, z: Pt, step: f32, left: &mut f32) -> Vec<Pt> {
    let length = (z.x - a.x).hypot(z.y - a.y);
    let mut got = vec![];
    let mut at = *left;
    while at <= length {
        let t = if length > 1e-4 { at / length } else { 0.0 };
        let m = |p: f32, q: f32| p + (q - p) * t;
        got.push(Pt {
            x: m(a.x, z.x),
            y: m(a.y, z.y),
            p: m(a.p, z.p),
            tilt: m(a.tilt, z.tilt),
            speed: m(a.speed, z.speed),
            time: m(a.time, z.time),
            ..a
        });
        at += step.max(0.25);
    }
    *left = at - length;
    got
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/brush/engines/tests.rs"]
mod tests;
