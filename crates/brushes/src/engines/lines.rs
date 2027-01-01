//! The engines that draw a stroke instead of stamping the tip along the line (Particles, Sketch), written from
//! Krita's manual (its brush engine pages), never from its code.
//! Each turns the pen's path into stamps, which `lay::paint_on` lays like any other.

use super::particles::Particles;
use super::sketch::Sketch;
use crate::brush::Brush;
use crate::chance::Rng;
use crate::dab::{Dab, Look};
use crate::point::{Point, followed};
use crate::settings::key;

/// The engine that draws a stroke in place of the stamps, if the brush picks one.
#[derive(Clone)]
pub enum Other {
    Particles(Particles),
    Sketch(Sketch),
}

impl Other {
    /// The engine of the brush. None when it lays stamps.
    pub fn of(b: &Brush, seed: u32) -> Option<Other> {
        // Its own stream from the stroke's seed: mirrored copies of a stroke share it, so they match.
        let rng = Rng(0x6C8E_9CF5 ^ seed.wrapping_add(7).wrapping_mul(0x9E37_79B9) | 1);
        match super::kind(b) {
            super::PARTICLES => Some(Other::Particles(Particles::new(rng))),
            super::SKETCH => Some(Other::Sketch(Sketch::new(rng))),
            _ => None,
        }
    }

    /// Stamps for the piece of line from `a` to `z` (`a == z` on the stroke's first call, and while the pen rests).
    pub fn walk(&mut self, b: &Brush, look: &Look, a: Point, z: Point, out: &mut Vec<Dab>) {
        let ctx = Ctx { b, look, size: b.num(key::SIZE).max(0.5) };
        let start = out.len();
        match self {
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
    /// The brush size in canvas pixels.
    pub size: f32,
}

impl Ctx<'_> {
    /// The paint at point `pt`: what one stamp lays (flow) and the most the stroke covers (opacity), the way the
    /// stamping engine splits them for the brush's paint mode, both through their pressure and other dynamics.
    pub fn ink(&self, pt: &Point) -> (f32, f32) {
        let b = self.b;
        let fade = b.num(key::FADE_STEPS);
        let flow = b.num(key::FLOW) / 100.0 * followed(b.follow(key::FLOW_BY), pt, 0.5, 0, fade);
        let op = b.num(key::OPACITY) / 100.0 * followed(b.follow(key::OPACITY_BY), pt, 0.5, 0, fade);
        if b.pick(key::PAINT_MODE) == 0 { (flow, op) } else { (flow * op, 1.0) }
    }

    /// The size factor the brush's Size dynamics give at `pt` (pressure, speed...).
    pub fn size_k(&self, pt: &Point) -> f32 {
        let b = self.b;
        followed(b.follow(key::SIZE_BY), pt, 0.5, 0, b.num(key::FADE_STEPS))
    }
}

/// What a thin line is drawn with: its half width `r`, what each stamp lays (`alpha`), the most the line covers (`cap`),
/// its colour and how hard its edge is.
#[derive(Clone, Copy)]
pub struct Ink {
    pub r: f32,
    pub alpha: f32,
    pub cap: f32,
    pub col: [f32; 3],
    pub hard: f32,
}

/// One round stamp of a thin line.
fn dab(x: f32, y: f32, ink: Ink) -> Dab {
    let Ink { r, alpha, cap, col, hard } = ink;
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
        // One colour: these engines draw no gradient tips or colour sources.
        col2: col,
        g: (x, y),
        turn: 0.0,
        depth: 0.0,
        dual: false,
        hard,
        seed: (x.to_bits() ^ y.to_bits().rotate_left(13)).wrapping_mul(0x9E37_79B9),
        back: (0.0, 0.0),
        sharp: 0.0,
        soft: 0.0,
        frame: 0,
    }
}

/// A straight line of round stamps from `a` to `z`; the stamps sit closer than their radius, so
/// the line reads as one mark. Never thinner than a pixel, or a fine line of a small brush would vanish.
pub fn line(out: &mut Vec<Dab>, a: (f32, f32), z: (f32, f32), ink: Ink) {
    let r = ink.r.max(0.5);
    let length = (z.0 - a.0).hypot(z.1 - a.1);
    let step = (r * 0.6).max(0.35);
    let n = (length / step).ceil().max(1.0) as usize;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        out.push(dab(a.0 + (z.0 - a.0) * t, a.1 + (z.1 - a.1) * t, Ink { r, ..ink }));
    }
}

/// Whether the brush draws with one of these engines instead of stamps.
pub fn replaces_stamps(b: &Brush) -> bool {
    matches!(super::kind(b), super::PARTICLES | super::SKETCH)
}

/// Most stamps one piece of line may add, so the largest swarm or the densest sketch cannot stall the pen.
const MOST_PER_PIECE: usize = 60_000;

/// Points spaced `step` apart along `a`..`z`, carrying on from `left`, the distance still to go from the last piece
/// (which is updated). Pressure and the other pen values are blended along the piece.
pub fn samples(a: Point, z: Point, step: f32, left: &mut f32) -> Vec<Point> {
    let length = (z.x - a.x).hypot(z.y - a.y);
    let mut got = vec![];
    let mut at = *left;
    while at <= length {
        let t = if length > 1e-4 { at / length } else { 0.0 };
        let m = |p: f32, q: f32| p + (q - p) * t;
        got.push(Point {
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
