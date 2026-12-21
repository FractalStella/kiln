//! Shape: the stroke draws the outline of a shape and fills it as it goes, like drawing a closed lasso in paint.
//! Speed and Wobble push the outline about, Smooth calms it, Hard edge picks a crisp or a soft rim. Overlapping
//! parts fill once: a point inside any part of the outline is painted (Krita's winding fill; an even-odd fill, which
//! leaves crossed-over parts empty, is not built).
use super::{Ctx, Rng, dab, line};
use crate::gfx::brush::engine::{Dab, Pt};
use crate::gfx::brush::settings::{KILN, key};

/// The fill's grid in pixels: one hard stamp per cell, wide enough to cover its cell (radius over half the diagonal).
const CELL: f32 = 2.0;
/// How far, in pixels, the pen moves before the outline takes another point.
const MIN_MOVE: f32 = 1.5;

pub struct Shape {
    rng: Rng,
    /// The outline's first point (every part of the fill fans out from it), the last point taken, and the smoothed
    /// pen.
    first: Option<(f32, f32)>,
    last: (f32, f32),
    pen: (f32, f32),
}

impl Shape {
    pub(super) fn new(rng: Rng) -> Shape {
        Shape { rng, first: None, last: (0.0, 0.0), pen: (0.0, 0.0) }
    }

    pub fn walk(&mut self, ctx: &Ctx, a: Pt, z: Pt, out: &mut Vec<Dab>) {
        let b = ctx.b;
        let Some(first) = self.first else {
            self.first = Some((a.x, a.y));
            (self.last, self.pen) = ((a.x, a.y), (a.x, a.y));
            return;
        };
        if a.x == z.x && a.y == z.y {
            return;
        }
        // Smooth: the outline follows the pen part of the way at each move.
        let k = 1.0 - b.num(KILN, key::SHAPE_SMOOTH) / 100.0 * 0.9;
        self.pen = (self.pen.0 + (z.x - self.pen.0) * k, self.pen.1 + (z.y - self.pen.1) * k);
        let (dx, dy) = (self.pen.0 - self.last.0, self.pen.1 - self.last.1);
        let length = dx.hypot(dy);
        if length < MIN_MOVE {
            return;
        }
        // Speed and Wobble push the new point across the line: a fast stroke or the wobble makes a jagged rim.
        let push = (b.num(KILN, key::SHAPE_SPEED) / 100.0 * z.speed + b.num(KILN, key::SHAPE_WOBBLE) / 100.0 * (self.rng.f() - 0.5) * 2.0)
            * ctx.size
            * 0.5;
        let p = (self.pen.0 - dy / length * push, self.pen.1 + dx / length * push);
        let (alpha, cap) = ctx.ink(&z);
        let col = ctx.look.main;
        fill(out, [first, self.last, p], cap, col);
        // The rim along the outline drawn so far: crisp, or a soft edge a few pixels wide.
        let hard = b.on(KILN, key::SHAPE_HARD);
        let (r, h) = if hard { (0.8, 1.0) } else { (1.5 * ctx.scale.max(1.0), 0.0) };
        line(out, self.last, p, r, alpha.max(0.5), cap, col, h);
        self.last = p;
    }
}

/// Fills triangle `t` with hard stamps on a grid fixed to the canvas, so the overlapping triangles of one shape
/// stamp the same cells and fill once.
fn fill(out: &mut Vec<Dab>, t: [(f32, f32); 3], cap: f32, col: [f32; 3]) {
    let [p, q, r] = t;
    let area = (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    if area.abs() < 0.5 {
        return;
    }
    let side = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)) * area.signum();
    let (x0, x1) = (p.0.min(q.0).min(r.0), p.0.max(q.0).max(r.0));
    let (y0, y1) = (p.1.min(q.1).min(r.1), p.1.max(q.1).max(r.1));
    let radius = CELL * 0.75;
    for gy in (y0 / CELL).floor() as i32..=(y1 / CELL).ceil() as i32 {
        let y = (gy as f32 + 0.5) * CELL;
        for gx in (x0 / CELL).floor() as i32..=(x1 / CELL).ceil() as i32 {
            let x = (gx as f32 + 0.5) * CELL;
            if side(p, q, x, y) >= 0.0 && side(q, r, x, y) >= 0.0 && side(r, p, x, y) >= 0.0 {
                out.push(dab(x, y, radius, 1.0, cap, col, 1.0));
            }
        }
    }
}
