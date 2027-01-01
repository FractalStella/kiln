//! The way from one point of the pen to the next: curves, and the end that is still a guess.

use std::f32::consts::TAU;

use kiln_base::geom::short_turn;
use kiln_layers::Pixels;

use super::Stroke;
use super::cells::Grid;
use super::tiles::size;
use crate::dab::Dab;
use crate::lay::stamp_reach;
use crate::point::Point;
use crate::wet::Under;

/// A curved piece between two pen points is drawn as straight bits about this many pixels long, at most CURVE_PIECES.
const CURVE_STEP: f32 = 2.0;
const CURVE_PIECES: usize = 128;

/// The point at `t` (0 at `p1`, 1 at `p2`) on the centripetal Catmull-Rom curve through p0..p3 (Barry and Goldman's
/// form): each knot step is the square root of the distance between the points.
fn catmull_rom(p0: Point, p1: Point, p2: Point, p3: Point, t: f32) -> (f32, f32) {
    let knot = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y).sqrt().max(1e-3);
    let (t1, t2, t3) = {
        let t1 = knot(p0, p1);
        let t2 = t1 + knot(p1, p2);
        (t1, t2, t2 + knot(p2, p3))
    };
    let u = t1 + (t2 - t1) * t;
    let mix = |a: (f32, f32), b: (f32, f32), ta: f32, tb: f32| {
        let (wa, wb) = ((tb - u) / (tb - ta), (u - ta) / (tb - ta));
        (a.0 * wa + b.0 * wb, a.1 * wa + b.1 * wb)
    };
    let (q0, q1, q2, q3) = ((p0.x, p0.y), (p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
    let a1 = mix(q0, q1, 0.0, t1);
    let a2 = mix(q1, q2, t1, t2);
    let a3 = mix(q2, q3, t2, t3);
    let b1 = mix(a1, a2, 0.0, t2);
    let b2 = mix(a2, a3, t1, t3);
    mix(b1, b2, t1, t2)
}

impl Stroke {
    /// Draws every piece whose next point is known, so it can bend towards it, all in one go: a pen or mouse sends
    /// several points a frame, and each alone is too little work to share between the cores.
    /// Mirrored copies that cross take turns piece by piece, so the paint does not depend on what came in which frame.
    pub(super) fn draw_together(copies: &mut [&mut Stroke], c: &Pixels) {
        let known = |s: &Stroke| s.points.len().saturating_sub(2);
        let mut dabs = vec![];
        if let [s] = copies {
            dabs = s.plan_curves(c, known(s));
        } else {
            while copies.iter().any(|s| s.drawn < known(s)) {
                for s in copies.iter_mut() {
                    dabs.append(&mut s.plan_curves(c, known(s).min(s.drawn + 1)));
                }
            }
        }
        if let Some(s) = copies.first_mut() {
            s.lay(c, &dabs);
        }
    }

    /// Draws the pieces still waiting for a next point, ending them straight towards the pen.
    pub(super) fn flush(&mut self, c: &mut Pixels) {
        self.group.with(|g| g.drop_tail(c));
        let dabs = self.plan_curves(c, self.points.len().saturating_sub(1));
        self.lay(c, &dabs);
    }

    /// Lays what lifting the pen now would add: the piece that waits for its next point, and the way from the steadied
    /// pen to the pointer. Without it the paint trails the pointer with every brush. It is a guess, so the paint under it
    /// is kept and comes back before the next stamp.
    pub(super) fn lay_tail(&mut self, c: &Pixels) {
        let (planner, settled, drawn) = (self.planner.clone(), self.points.len(), self.drawn);
        if self.points.last().is_some_and(|p| (p.x, p.y) != (self.pointer.x, self.pointer.y)) {
            self.points.push(self.pointer);
        }
        let dabs = self.plan_curves(c, self.points.len().saturating_sub(1));
        self.points.truncate(settled);
        self.drawn = drawn;
        self.planner = planner;
        let shown = self.group.with(|g| {
            let (w, h) = size(c);
            g.cells.fit(w, h);
            let reach = stamp_reach(&self.brush);
            g.keep(dabs.iter().flat_map(|d| g.cells.reached(reach(d), d)).collect());
            std::mem::take(&mut g.laid)
        });
        self.lay(c, &dabs);
        self.group.with(|g| {
            if let Some(tail) = &mut g.tail {
                tail.at.extend_from_slice(&g.laid);
            }
            g.laid.extend(shown);
        });
    }

    /// Plans the pieces not drawn yet, up to point `end`, as curves through the points around them (centripetal
    /// Catmull-Rom), not straight lines: a pen sends a point every few milliseconds, so a quick curve would be a
    /// polygon with visible corners. Centripetal knots never loop or overshoot at a sharp turn.
    fn plan_curves(&mut self, c: &Pixels, end: usize) -> Vec<Dab> {
        self.plan(c, |stroke, under, dabs| {
            while stroke.drawn < end {
                stroke.plan_curve(stroke.drawn, under, dabs);
                stroke.drawn += 1;
            }
            stroke.planner.lay_hairs(&stroke.brush, under, dabs);
        })
    }

    /// The piece from point `i` to `i + 1`, but for the hairs of a bristle brush (`Planner::lay_hairs`).
    fn plan_curve(&mut self, i: usize, under: &Under, dabs: &mut Vec<Dab>) {
        let (p1, p2) = (self.points[i], self.points[i + 1]);
        let mirror = |a: Point, b: Point| Point { x: 2.0 * a.x - b.x, y: 2.0 * a.y - b.y, ..a };
        let p0 = if i > self.knot { self.points[i - 1] } else { mirror(p1, p2) };
        let p3 = self.points.get(i + 2).copied().unwrap_or_else(|| mirror(p2, p1));
        let chord = (p2.x - p1.x).hypot(p2.y - p1.y);
        // Pieces of about CURVE_STEP pixels: short enough that the straight bits between them do not show.
        let k = ((chord / CURVE_STEP).ceil() as usize).clamp(1, CURVE_PIECES);
        let mut from = p1;
        for j in 1..=k {
            let t = j as f32 / k as f32;
            let (x, y) = if j == k { (p2.x, p2.y) } else { catmull_rom(p0, p1, p2, p3, t) };
            let m = |a: f32, b: f32| a + (b - a) * t;
            let to = Point {
                x,
                y,
                p: m(p1.p, p2.p),
                tilt: m(p1.tilt, p2.tilt),
                az: p1.az + short_turn(p2.az - p1.az) * t,
                speed: m(p1.speed, p2.speed),
                time: m(p1.time, p2.time),
                rot: (p1.rot + short_turn((p2.rot - p1.rot) * TAU) / TAU * t).rem_euclid(1.0),
                tang: m(p1.tang, p2.tang),
                persp: m(p1.persp, p2.persp),
                ..Point::default()
            };
            self.planner.walk_on(&self.brush, &self.look, from, to, under, dabs);
            from = to;
        }
    }

    /// The pen lifted: a stroke that went nowhere leaves one whole stamp (`Planner::tap`).
    pub(super) fn tap(&mut self, c: &Pixels) {
        let dabs = self.plan(c, |stroke, under, dabs| stroke.planner.tap(&stroke.brush, &stroke.look, under, dabs));
        self.lay(c, &dabs);
    }

    /// Lays the stamps of the straight way from one point to the next.
    pub(super) fn walk(&mut self, c: &Pixels, from: Point, to: Point) {
        let dabs = self.plan(c, |stroke, under, dabs| stroke.planner.walk(&stroke.brush, &stroke.look, from, to, under, dabs));
        self.lay(c, &dabs);
    }

    /// The stamps that `f` adds to a list, with a look at what is under the stroke.
    pub(super) fn plan(&mut self, c: &Pixels, f: impl FnOnce(&mut Stroke, &Under, &mut Vec<Dab>)) -> Vec<Dab> {
        let (group, all) = (self.group.clone(), self.setup.all.clone());
        let mut dabs = vec![];
        group.with(|g| f(self, &|x, y| under_at(&g.cells, c, all.as_ref(), x, y), &mut dabs));
        dabs
    }

    /// The stroke turns sharply at the last point of the pen: the curve does not round it, as at the corner of a rectangle.
    pub fn corner(&mut self, c: &mut Pixels) {
        self.flush(c);
        self.show_laid(c);
        self.knot = self.points.len().saturating_sub(1);
    }
}

/// The colour under a point before the stroke, for brushes that pick paint up: on white paper, and how much was there.
fn under_at(cells: &Grid, c: &Pixels, all: Option<&Pixels>, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = size(c);
    let (x, y) = ((x.floor() as i32).clamp(0, (w - 1).max(0)), (y.floor() as i32).clamp(0, (h - 1).max(0)));
    let pixel = match all {
        Some(all) => all.get([x, y]),
        None => cells.before(c, x, y),
    };
    let a = pixel[3] as f32 / 255.0;
    let [r, g, b] = [0, 1, 2].map(|k| pixel[k] as f32 / 255.0 * a + (1.0 - a));
    [r, g, b, a]
}
