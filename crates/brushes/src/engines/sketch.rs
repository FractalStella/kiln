//! Sketch: as the pen moves, thin lines join it to the earlier points of the stroke that are close by, so going over
//! a shape again fills it with hatching, the way a quick pencil sketch builds up. Reach is how far the joins go
//! (in brush sizes), Density how many are drawn; nearer points can be joined more often and more darkly.
use super::lines::{Ctx, Ink, line, samples};
use crate::chance::Rng;
use crate::dab::Dab;
use crate::point::Point;
use crate::settings::key;

/// How many earlier points a new one may join, newest first: enough for a shape gone over a few times, few enough
/// that a long stroke stays quick.
const MEMORY: usize = 800;
/// How far, in brush sizes, the pen moves between two points of the stroke.
const STEP: f32 = 0.12;
/// How hard the edge of its lines is.
const HARD: f32 = 0.8;
/// The share of a join cut off at each end, so joins float between the lines instead of touching them.
const TRIM: f32 = 0.3;

/// The points of the stroke so far, which new ones are joined to.
#[derive(Clone)]
pub struct Sketch {
    rng: Rng,
    pts: Vec<(f32, f32)>,
    left: f32,
}

impl Sketch {
    /// One without points.
    pub fn new(rng: Rng) -> Sketch {
        Sketch { rng, pts: vec![], left: 0.0 }
    }

    /// The line from `a` to `z`, and its joins with what was drawn before.
    pub fn walk(&mut self, ctx: &Ctx, a: Point, z: Point, out: &mut Vec<Dab>) {
        let b = ctx.b;
        let first = self.pts.is_empty();
        if !first && a.x == z.x && a.y == z.y {
            return;
        }
        let reach = ctx.size * b.num(key::SKETCH_REACH) / 100.0;
        let density = b.num(key::SKETCH_DENSITY) / 100.0;
        let width = b.num(key::SKETCH_WIDTH) * 0.5;
        let main_line = b.on(key::SKETCH_LINE);
        let (near_more, near_darker) = (b.on(key::SKETCH_NEAR_MORE), b.on(key::SKETCH_NEAR_DARKER));
        let (rand_col, rand_op) = (b.on(key::SKETCH_RANDOM_COLOUR), b.on(key::SKETCH_RANDOM_STRENGTH));
        for pt in samples(a, z, (ctx.size * STEP).max(1.0), &mut self.left) {
            let p = (pt.x, pt.y);
            let (alpha, cap) = ctx.ink(&pt);
            let r = width * ctx.size_k(&pt).max(0.2);
            let col = ctx.look.main;
            if main_line && let Some(&q) = self.pts.last() {
                line(out, q, p, Ink { r, alpha, cap, col, hard: HARD });
            }
            for &q in self.pts.iter().rev().take(MEMORY) {
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let d = dx.hypot(dy);
                if d >= reach || d < 1.0 {
                    continue;
                }
                let near = 1.0 - d / reach;
                let chance = density * if near_more { near } else { 1.0 };
                if self.rng.f() >= chance {
                    continue;
                }
                let mut k = alpha * if near_darker { near } else { 1.0 };
                if rand_op {
                    k *= self.rng.f();
                }
                let c = if rand_col { [self.rng.f(), self.rng.f(), self.rng.f()] } else { col };
                let from = (p.0 + dx * TRIM, p.1 + dy * TRIM);
                let to = (q.0 - dx * TRIM, q.1 - dy * TRIM);
                line(out, from, to, Ink { r, alpha: k, cap, col: c, hard: HARD });
            }
            self.pts.push(p);
        }
    }
}
