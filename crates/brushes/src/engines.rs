//! What fills a tip or takes its place: lines, dots, curves between the stamps, the direction a surface faces.

use crate::brush::Brush;
use crate::chance::dice;
use crate::dab::Dab;
use crate::settings::key;

pub mod bristles;
pub mod lines;
pub mod particles;
pub mod sketch;

pub const HATCHING: usize = 1;

pub const GRID: usize = 2;

pub const CURVE: usize = 3;

pub const NORMAL: usize = 4;

/// Engines that draw the stroke instead of stamps (`stroke::Other`).
pub const PARTICLES: usize = 5;

pub const SKETCH: usize = 6;

/// Which engine the brush uses.
pub fn kind(b: &Brush) -> usize {
    b.pick(key::ENGINE)
}

/// How much of a one-pixel-wide edge a pixel at `dist` from a shape's edge (negative inside) is covered.
fn edge(dist: f32) -> f32 {
    (0.5 - dist).clamp(0.0, 1.0)
}

/// The Hatching engine: the tip is filled with parallel lines (and a second set across them), fixed to the canvas so
/// overlapping stamps draw the same lines.
#[derive(Clone, Copy, Debug)]
pub struct Hatch {
    /// Sine and cosine of the lines' angle and of the lines across them.
    dirs: [(f32, f32); 2],
    gap: f32,
    thick: f32,
    cross: bool,
}

impl Hatch {
    /// The lines of the brush. None when it hatches not.
    pub fn of(b: &Brush) -> Option<Hatch> {
        (kind(b) == HATCHING).then(|| Hatch {
            dirs: {
                let a = b.num(key::HATCH_ANGLE).to_radians();
                [a.sin_cos(), (a + std::f32::consts::FRAC_PI_2).sin_cos()]
            },
            gap: b.num(key::HATCH_GAP) / 100.0,
            thick: b.num(key::HATCH_THICK) / 100.0,
            cross: b.on(key::HATCH_CROSS),
        })
    }

    /// How much of the pixel at canvas point (x, y) a line covers, for a tip of radius `r`: the gap between lines is
    /// a share of the tip's width.
    pub fn at(&self, x: f32, y: f32, r: f32) -> f32 {
        let gap = (2.0 * r * self.gap).max(2.0);
        let width = (gap * self.thick).max(1.0);
        let line = |(s, c): (f32, f32)| {
            let across = (-x * s + y * c) / gap;
            let to_line = (across - across.round()).abs() * gap;
            edge(to_line - width * 0.5)
        };
        let m = line(self.dirs[0]);
        if self.cross { m.max(line(self.dirs[1])) } else { m }
    }
}

/// The Grid engine: the tip is filled with a grid of dots, each its own size, place and strength.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    cells: f32,
    dot: f32,
    jitter: f32,
    rand_op: f32,
}

impl Grid {
    /// The grid of the brush. None when it has none.
    pub fn of(b: &Brush) -> Option<Grid> {
        (kind(b) == GRID).then(|| Grid {
            cells: b.num(key::GRID_CELLS).max(1.0),
            dot: b.num(key::GRID_DOT) / 100.0,
            jitter: b.num(key::GRID_JITTER) / 100.0,
            rand_op: b.num(key::GRID_RANDOM_STRENGTH) / 100.0,
        })
    }

    /// How much of the pixel at canvas point (x, y) a dot covers, for a tip of radius `r`: the tip's width holds
    /// `cells` dots.
    pub fn at(&self, x: f32, y: f32, r: f32) -> f32 {
        let cell = (2.0 * r / self.cells).max(2.0);
        let (ci, cj) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
        // A dot can wander up to half a cell, so the neighbours' dots can reach this pixel too.
        let mut best = 0.0f32;
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                let (jx, jy) = ((dice(i, j, 1) - 0.5) * self.jitter, (dice(i, j, 2) - 0.5) * self.jitter);
                let (cx, cy) = ((i as f32 + 0.5 + jx) * cell, (j as f32 + 0.5 + jy) * cell);
                let radius = (cell * self.dot * 0.5).max(0.5);
                let m = edge((x - cx).hypot(y - cy) - radius) * (1.0 - self.rand_op * dice(i, j, 3));
                best = best.max(m);
            }
        }
        best
    }
}

/// The Curve engine: instead of a tip, each stamp joins the stroke's recent stamps to this one with thin lines.
#[derive(Clone, Copy, Debug)]
pub struct CurveLines {
    /// Line width in pixels, how far a line reaches in brush sizes, how many past stamps it joins, its strength.
    pub width: f32,
    pub reach: f32,
    pub history: usize,
    pub opacity: f32,
}

impl CurveLines {
    /// The curves of the brush. None when it draws none.
    pub fn of(b: &Brush) -> Option<CurveLines> {
        (kind(b) == CURVE).then(|| CurveLines {
            width: b.num(key::CURVE_WIDTH),
            reach: b.num(key::CURVE_REACH) / 100.0,
            history: b.num(key::CURVE_HISTORY).round().max(2.0) as usize,
            opacity: b.num(key::CURVE_OPACITY) / 100.0,
        })
    }

    /// The dabs of the lines from `trail` (earlier stamp places) to `to`, copied from `base`; `size` is the tip's
    /// width, which sets how far a line may reach. Longer lines are fainter.
    pub fn lines(&self, trail: &[(f32, f32)], to: (f32, f32), size: f32, base: &Dab, out: &mut Vec<Dab>) {
        let limit = (size * self.reach).max(1.0);
        let r = (self.width * 0.5).max(0.3);
        for &(px, py) in trail {
            let len = (to.0 - px).hypot(to.1 - py);
            if len < 1.0 || len > limit {
                continue;
            }
            let fade = 1.0 - len / limit;
            let steps = ((len / r).ceil() as i32).clamp(1, 120);
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                out.push(Dab { x: px + (to.0 - px) * t, y: py + (to.1 - py) * t, r, cap: base.cap * self.opacity * fade, ..*base });
            }
        }
    }
}

/// The Tangent normal engine's colour: the direction a surface faces, as a normal-map colour. `from_tilt` reads it
/// from the pen's lean (`tilt` 0 upright to 1 flat, `az` its direction); otherwise from the stroke's direction `dir`,
/// leaning over by `lean` (0 faces straight out, 1 lies along the stroke).
pub fn normal_colour(from_tilt: bool, lean: f32, dir: f32, tilt: f32, az: f32) -> [f32; 3] {
    let (k, a) = if from_tilt { (tilt.clamp(0.0, 1.0), az) } else { (lean.clamp(0.0, 1.0), dir) };
    let (nx, ny) = (a.cos() * k, a.sin() * k);
    let nz = (1.0 - k * k).max(0.0).sqrt();
    [nx * 0.5 + 0.5, ny * 0.5 + 0.5, nz * 0.5 + 0.5]
}
