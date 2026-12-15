//! Drawing rulers (QA-0196), the shared maths of the 2D canvas: a line, curve, ellipse or perspective ruler that a
//! freehand stroke follows, as Clip Studio's special rulers and Krita's assistants do. A stroke that starts near a
//! line, curve or ellipse ruler is drawn on it; with a perspective ruler every other stroke runs toward the vanishing
//! point (or along the fixed direction) nearest to the way it first moves. Points are canvas pixels.
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub type P = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Kind {
    #[default]
    Line,
    /// A smooth curve through three points (the middle handle lies on it).
    Curve,
    /// Centre, the end of one axis, and a point that sets the other axis.
    Ellipse,
    /// One, two or three vanishing points.
    Perspective,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct Ruler {
    pub kind: Kind,
    pub pts: Vec<P>,
}

/// Points along the curve and the ellipse.
const SEGS: usize = 96;

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn dot(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn len(a: P) -> f32 {
    a.0.hypot(a.1)
}
fn dist(a: P, b: P) -> f32 {
    len(sub(a, b))
}
fn unit(a: P) -> Option<P> {
    let l = len(a);
    (l > 1e-4).then(|| (a.0 / l, a.1 / l))
}

/// The point of the endless line through `at` along `dir` nearest to `p`.
pub fn on_line(p: P, at: P, dir: P) -> P {
    let Some(u) = unit(dir) else { return at };
    let t = dot(sub(p, at), u);
    (at.0 + u.0 * t, at.1 + u.1 * t)
}

/// The point of the path (a polyline) nearest to `p`.
pub fn on_path(p: P, path: &[P]) -> P {
    let mut best = (f32::MAX, path.first().copied().unwrap_or(p));
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let ab = sub(b, a);
        let l2 = dot(ab, ab);
        let t = if l2 > 0.0 { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let q = (a.0 + ab.0 * t, a.1 + ab.1 * t);
        let d = dist(p, q);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

/// An ellipse: centre, the two half axes and the turn of the first one (radians).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ellipse {
    pub c: P,
    pub a: f32,
    pub b: f32,
    pub turn: f32,
}

impl Ellipse {
    pub fn at(&self, angle: f32) -> P {
        let (s, c) = self.turn.sin_cos();
        let (x, y) = (self.a * angle.cos(), self.b * angle.sin());
        (self.c.0 + x * c - y * s, self.c.1 + x * s + y * c)
    }
    /// The point of the outline in the direction of `p` as seen on the unsquashed circle: steady as the pen moves, and
    /// the nearest point wherever the ellipse is close to round.
    pub fn nearest(&self, p: P) -> P {
        let (s, c) = self.turn.sin_cos();
        let d = sub(p, self.c);
        let (x, y) = (d.0 * c + d.1 * s, -d.0 * s + d.1 * c);
        let angle = (y / self.b.max(1e-3)).atan2(x / self.a.max(1e-3));
        self.at(angle)
    }
}

impl Ruler {
    /// A new ruler laid out on a canvas of `w` x `h`; `vps` (1 to 3) is the perspective's vanishing points.
    pub fn preset(kind: Kind, w: f32, h: f32, vps: usize) -> Ruler {
        let at = |x: f32, y: f32| (w * x, h * y);
        let pts = match kind {
            Kind::Line => vec![at(0.25, 0.5), at(0.75, 0.5)],
            Kind::Curve => vec![at(0.2, 0.6), at(0.5, 0.35), at(0.8, 0.6)],
            Kind::Ellipse => vec![at(0.5, 0.5), at(0.75, 0.5), at(0.5, 0.35)],
            Kind::Perspective => match vps.clamp(1, 3) {
                1 => vec![at(0.5, 0.4)],
                2 => vec![at(0.1, 0.4), at(0.9, 0.4)],
                _ => vec![at(0.1, 0.4), at(0.9, 0.4), at(0.5, 0.95)],
            },
        };
        Ruler { kind, pts }
    }
    fn pt(&self, i: usize) -> P {
        self.pts.get(i).or(self.pts.last()).copied().unwrap_or((0.0, 0.0))
    }
    /// The curve's middle control point, set so the curve passes through the middle handle.
    fn control(&self) -> P {
        let (a, m, b) = (self.pt(0), self.pt(1), self.pt(2));
        (2.0 * m.0 - (a.0 + b.0) * 0.5, 2.0 * m.1 - (a.1 + b.1) * 0.5)
    }
    pub fn ellipse(&self) -> Ellipse {
        let (c, e, o) = (self.pt(0), self.pt(1), self.pt(2));
        let ax = sub(e, c);
        let a = len(ax);
        let turn = ax.1.atan2(ax.0);
        let b = match unit(ax) {
            Some(u) => (sub(o, c).0 * -u.1 + sub(o, c).1 * u.0).abs(),
            None => dist(o, c),
        };
        Ellipse { c, a, b, turn }
    }
    /// The ruler as a line to draw: the line between its ends, the curve, or the ellipse closed. Empty for perspective.
    pub fn outline(&self) -> Vec<P> {
        match self.kind {
            Kind::Line => vec![self.pt(0), self.pt(1)],
            Kind::Curve => {
                let (a, k, b) = (self.pt(0), self.control(), self.pt(2));
                (0..=SEGS)
                    .map(|i| {
                        let t = i as f32 / SEGS as f32;
                        let u = 1.0 - t;
                        (u * u * a.0 + 2.0 * u * t * k.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * k.1 + t * t * b.1)
                    })
                    .collect()
            }
            Kind::Ellipse => {
                let e = self.ellipse();
                (0..=SEGS).map(|i| e.at(TAU * i as f32 / SEGS as f32)).collect()
            }
            Kind::Perspective => vec![],
        }
    }
    /// The point of the ruler nearest to `p` (the line runs on past its ends). None for perspective.
    pub fn nearest(&self, p: P) -> Option<P> {
        match self.kind {
            Kind::Line => Some(on_line(p, self.pt(0), sub(self.pt(1), self.pt(0)))),
            Kind::Curve => Some(on_path(p, &self.outline())),
            Kind::Ellipse => Some(self.ellipse().nearest(p)),
            Kind::Perspective => None,
        }
    }
    /// The track a stroke from `p` follows on this ruler.
    fn track(&self) -> Option<Track> {
        match self.kind {
            Kind::Line => Some(Track::Line { at: self.pt(0), dir: sub(self.pt(1), self.pt(0)) }),
            Kind::Curve => Some(Track::Path(self.outline())),
            Kind::Ellipse => Some(Track::Ellipse(self.ellipse())),
            Kind::Perspective => None,
        }
    }
    /// The fixed directions a perspective offers beside its vanishing points: across and upright with one point,
    /// upright with two, none with three.
    pub fn fixed_dirs(&self) -> Vec<P> {
        match (self.kind, self.pts.len()) {
            (Kind::Perspective, 1) => vec![(1.0, 0.0), (0.0, 1.0)],
            (Kind::Perspective, 2) => vec![(0.0, 1.0)],
            _ => vec![],
        }
    }
    /// The horizon: the line through the first two vanishing points, or across through the only one.
    pub fn horizon(&self) -> Option<(P, P)> {
        match (self.kind, self.pts.len()) {
            (Kind::Perspective, 1) => Some((self.pt(0), (1.0, 0.0))),
            (Kind::Perspective, n) if n >= 2 => Some((self.pt(0), sub(self.pt(1), self.pt(0)))),
            _ => None,
        }
    }
}

/// The handle (ruler, point) within `reach` of `p`, the nearest one; later rulers win a tie, as they draw on top.
pub fn handle_at(rulers: &[Ruler], p: P, reach: f32) -> Option<(usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    for (r, ruler) in rulers.iter().enumerate() {
        for (i, q) in ruler.pts.iter().enumerate() {
            let d = dist(p, *q);
            if d <= reach && best.is_none_or(|b| d <= b.0) {
                best = Some((d, r, i));
            }
        }
    }
    best.map(|(_, r, i)| (r, i))
}

/// What one stroke follows.
#[derive(Clone, PartialEq, Debug)]
pub enum Track {
    Line { at: P, dir: P },
    Path(Vec<P>),
    Ellipse(Ellipse),
    /// A perspective stroke that has not moved far enough to show its way: held at `start` until then.
    Pending { start: P, vps: Vec<P>, fixed: Vec<P> },
}

impl Track {
    /// The track for a stroke that starts at `p`: the nearest line, curve or ellipse ruler within `reach`, else the
    /// perspective rulers' directions. With the point the stroke starts from.
    pub fn begin(rulers: &[Ruler], p: P, reach: f32) -> Option<(Track, P)> {
        let near = rulers
            .iter()
            .filter_map(|r| r.nearest(p).map(|q| (dist(p, q), r)))
            .filter(|(d, _)| *d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(t) = near.and_then(|(_, r)| r.track()) {
            let q = t.clone().follow(p, 0.0);
            return Some((t, q));
        }
        let persp: Vec<&Ruler> = rulers.iter().filter(|r| r.kind == Kind::Perspective && !r.pts.is_empty()).collect();
        if persp.is_empty() {
            return None;
        }
        let vps = persp.iter().flat_map(|r| r.pts.iter().copied()).collect();
        let mut fixed: Vec<P> = vec![];
        for d in persp.iter().flat_map(|r| r.fixed_dirs()) {
            if !fixed.contains(&d) {
                fixed.push(d);
            }
        }
        Some((Track::Pending { start: p, vps, fixed }, p))
    }
    /// Where the stroke goes for the pen at `p`. A pending perspective stroke picks its way once the pen is `lock`
    /// away from where it started.
    pub fn follow(&mut self, p: P, lock: f32) -> P {
        match self {
            Track::Line { at, dir } => on_line(p, *at, *dir),
            Track::Path(path) => on_path(p, path),
            Track::Ellipse(e) => e.nearest(p),
            Track::Pending { start, vps, fixed } => {
                let start = *start;
                let Some(way) = unit(sub(p, start)).filter(|_| dist(p, start) >= lock) else { return start };
                let dirs = vps.iter().filter_map(|v| unit(sub(*v, start))).chain(fixed.iter().copied());
                let Some(dir) = dirs.max_by(|a, b| dot(*a, way).abs().total_cmp(&dot(*b, way).abs())) else { return start };
                *self = Track::Line { at: start, dir };
                on_line(p, start, dir)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/canvas2d/assist/tests.rs"]
mod tests;
