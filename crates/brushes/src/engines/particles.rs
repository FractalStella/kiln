//! Particles: a swarm of points that chase the pen, each pulled towards it, swept along by its moves and dropped by
//! gravity, and each leaves a thin trail. The brush size is how wide the swarm starts.
use super::lines::{Ctx, Ink, line, samples};
use crate::chance::Rng;
use crate::dab::Dab;
use crate::point::Point;
use crate::settings::key;

/// How strongly a particle is pulled towards the pen, per step, at full weight.
const PULL: f32 = 0.004;
/// How much of its speed a particle keeps from one step to the next.
const KEEP: f32 = 0.92;
/// How hard the edge of its lines is.
const HARD: f32 = 0.6;
/// How far, in brush sizes, the pen moves between two moves of the swarm.
const STEP: f32 = 0.08;

/// One of the swarm: where it is, how fast it moves and how heavily it is pulled.
#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// How strongly it follows the pen, 0.4 to 1: particles that differ spread into strands.
    w: f32,
}

/// The swarm that follows the pen.
#[derive(Clone)]
pub struct Particles {
    rng: Rng,
    list: Vec<Particle>,
    pen: (f32, f32),
    left: f32,
}

impl Particles {
    /// A swarm that gathers where the pen lands.
    pub fn new(rng: Rng) -> Particles {
        Particles { rng, list: vec![], pen: (0.0, 0.0), left: 0.0 }
    }

    /// The lines that the swarm draws while the pen goes from `a` to `z`.
    pub fn walk(&mut self, ctx: &Ctx, a: Point, z: Point, out: &mut Vec<Dab>) {
        let b = ctx.b;
        if self.list.is_empty() {
            let n = b.num(key::PARTICLE_COUNT).round().clamp(1.0, 300.0) as usize;
            let r = ctx.size * 0.5;
            let rng = &mut self.rng;
            self.list = (0..n)
                .map(|_| {
                    let (ang, d) = (rng.f() * std::f32::consts::TAU, rng.f().sqrt() * r);
                    Particle { x: a.x + ang.cos() * d, y: a.y + ang.sin() * d, vx: 0.0, vy: 0.0, w: 0.4 + rng.f() * 0.6 }
                })
                .collect();
            self.pen = (a.x, a.y);
        }
        let pts = if a.x == z.x && a.y == z.y { vec![z] } else { samples(a, z, (ctx.size * STEP).max(1.0), &mut self.left) };
        let iters = b.num(key::PARTICLE_MOVES).round().clamp(1.0, 20.0) as usize;
        let (fx, fy) = (b.num(key::PARTICLE_SIDEWAYS) / 100.0, b.num(key::PARTICLE_UP_DOWN) / 100.0);
        let gravity = b.num(key::PARTICLE_GRAVITY) / 100.0 * 0.05;
        let weight = b.num(key::PARTICLE_WEIGHT) / 100.0;
        let width = b.num(key::PARTICLE_WIDTH) * 0.5;
        let col = ctx.look.main;
        for pt in pts {
            let (dx, dy) = ((pt.x - self.pen.0) / iters as f32, (pt.y - self.pen.1) / iters as f32);
            self.pen = (pt.x, pt.y);
            let (alpha, cap) = ctx.ink(&pt);
            let r = width * ctx.size_k(&pt).max(0.2);
            for p in &mut self.list {
                for _ in 0..iters {
                    let from = (p.x, p.y);
                    p.vx = (p.vx + (pt.x - p.x) * PULL * p.w + dx * fx * p.w) * KEEP;
                    p.vy = (p.vy + (pt.y - p.y) * PULL * p.w + dy * fy * p.w + gravity) * KEEP;
                    p.x += p.vx;
                    p.y += p.vy;
                    line(out, from, (p.x, p.y), Ink { r, alpha: alpha * weight * p.w, cap, col, hard: HARD });
                }
            }
        }
    }
}
