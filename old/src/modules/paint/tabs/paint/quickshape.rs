//! Hold to snap (QA-0203): the shape a freehand stroke was meant to be, read from its path, and the path of that shape.
use std::f32::consts::TAU;

/// What a held stroke becomes. Corners are in texel coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snap {
    Line((f32, f32), (f32, f32)),
    /// The box (left, top, right, bottom) of the ellipse; a circle when it is square.
    Ellipse(f32, f32, f32, f32),
    Rect(f32, f32, f32, f32),
    /// A turned rectangle: its four corners in order.
    Quad([(f32, f32); 4]),
    /// A turned ellipse: its middle, its two radii and how far it is turned, in degrees.
    TurnedEllipse {
        c: (f32, f32),
        r: (f32, f32),
        deg: f32,
    },
}

/// A path shorter than this (in texels) is a dot, not a shape.
const MIN_REACH: f32 = 4.0;
/// A line: the path stays within this share of its length from the straight chord.
const LINE_DEV: f32 = 0.07;
/// A closed stroke: its ends are this close (share of the box's longer side).
const CLOSE_GAP: f32 = 0.35;
/// A rectangle: the mean distance from the box's border, as a share of the box's shorter side. A circle sits at 0.05, so this stays well below it.
const RECT_DEV: f32 = 0.035;
/// An ellipse: the mean distance of the path from the ellipse, in radii.
const ELLIPSE_DEV: f32 = 0.09;
/// An ellipse this near round is made a circle.
const ROUND_SHARE: f32 = 0.12;
/// A rectangle or ellipse this many degrees or less off level is drawn level.
const LEVEL_DEG: f32 = 4.0;
const SAMPLES: usize = 64;
const ARC_STEPS: usize = 72;

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The path walked again in `n` equal steps, so slow parts of the stroke count no more than fast ones.
fn resample(path: &[(f32, f32)], n: usize) -> Vec<(f32, f32)> {
    let total: f32 = path.windows(2).map(|w| dist(w[0], w[1])).sum();
    if path.len() < 2 || total <= 0.0 {
        return path.to_vec();
    }
    let step = total / (n - 1) as f32;
    let mut out = vec![path[0]];
    let (mut seg, mut walked, mut next) = (0, 0.0, step);
    while out.len() < n - 1 && seg + 1 < path.len() {
        let len = dist(path[seg], path[seg + 1]);
        if walked + len >= next && len > 0.0 {
            let t = (next - walked) / len;
            out.push((path[seg].0 + (path[seg + 1].0 - path[seg].0) * t, path[seg].1 + (path[seg + 1].1 - path[seg].1) * t));
            next += step;
        } else {
            walked += len;
            seg += 1;
        }
    }
    out.push(path[path.len() - 1]);
    out
}

/// The shape a stroke was meant to be, if it is one: a straight line, a rectangle or an ellipse (a circle when round).
pub fn recognise(path: &[(f32, f32)]) -> Option<Snap> {
    if path.len() < 2 {
        return None;
    }
    let pts = resample(path, SAMPLES);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &pts {
        x0 = x0.min(p.0);
        y0 = y0.min(p.1);
        x1 = x1.max(p.0);
        y1 = y1.max(p.1);
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let long = w.max(h);
    if long < MIN_REACH {
        return None;
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let chord = dist(a, b);
    if chord >= long * 0.6 {
        let worst = pts.iter().map(|p| ((b.0 - a.0) * (a.1 - p.1) - (a.0 - p.0) * (b.1 - a.1)).abs() / chord).fold(0.0, f32::max);
        return (worst <= chord * LINE_DEV).then_some(Snap::Line(a, b));
    }
    if chord > long * CLOSE_GAP {
        return None;
    }
    let deg = tilt(&pts);
    if deg <= LEVEL_DEG || deg >= 90.0 - LEVEL_DEG {
        return closed_fit(&pts);
    }
    // Fit in the frame the shape is turned by, then turn the result back.
    let n = pts.len() as f32;
    let mid = (pts.iter().map(|p| p.0).sum::<f32>() / n, pts.iter().map(|p| p.1).sum::<f32>() / n);
    let turned: Vec<(f32, f32)> = pts.iter().map(|p| spin((p.0 - mid.0, p.1 - mid.1), -deg)).collect();
    let back = |p: (f32, f32)| {
        let q = spin(p, deg);
        (q.0 + mid.0, q.1 + mid.1)
    };
    Some(match closed_fit(&turned)? {
        Snap::Rect(x0, y0, x1, y1) => Snap::Quad([back((x0, y0)), back((x1, y0)), back((x1, y1)), back((x0, y1))]),
        Snap::Ellipse(x0, y0, x1, y1) => {
            let (c, r) = (back(((x0 + x1) * 0.5, (y0 + y1) * 0.5)), ((x1 - x0) * 0.5, (y1 - y0) * 0.5));
            // A circle has no turn to keep.
            if (r.0 - r.1).abs() <= r.0.max(r.1) * 1e-3 {
                Snap::Ellipse(c.0 - r.0, c.1 - r.1, c.0 + r.0, c.1 + r.1)
            } else {
                Snap::TurnedEllipse { c, r, deg }
            }
        }
        other => other,
    })
}

/// `p` turned by `deg` degrees about the origin.
fn spin(p: (f32, f32), deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

/// How far, in whole degrees from 0 to 89, the points' frame is turned: the turn whose box around them is smallest,
/// which lines a box up with a drawn rectangle's sides and an ellipse's axes.
fn tilt(pts: &[(f32, f32)]) -> f32 {
    let area = |deg: f32| {
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in pts {
            let q = spin(*p, -deg);
            lo = (lo.0.min(q.0), lo.1.min(q.1));
            hi = (hi.0.max(q.0), hi.1.max(q.1));
        }
        (hi.0 - lo.0) * (hi.1 - lo.1)
    };
    (0..90).map(|d| d as f32).min_by(|a, b| area(*a).total_cmp(&area(*b))).unwrap_or(0.0)
}

/// A closed stroke, level: a rectangle or an ellipse (a circle when round) around its box, or nothing.
fn closed_fit(pts: &[(f32, f32)]) -> Option<Snap> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts {
        x0 = x0.min(p.0);
        y0 = y0.min(p.1);
        x1 = x1.max(p.0);
        y1 = y1.max(p.1);
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let long = w.max(h);
    if w.min(h) < MIN_REACH {
        return None;
    }
    let short = w.min(h);
    let edge = pts.iter().map(|p| (p.0 - x0).min(x1 - p.0).min(p.1 - y0).min(y1 - p.1).max(0.0)).sum::<f32>() / pts.len() as f32;
    if edge <= short * RECT_DEV {
        return Some(Snap::Rect(x0, y0, x1, y1));
    }
    let (cx, cy, rx, ry) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5, w * 0.5, h * 0.5);
    let off = pts.iter().map(|p| (((p.0 - cx) / rx).powi(2) + ((p.1 - cy) / ry).powi(2)).sqrt() - 1.0).map(f32::abs).sum::<f32>()
        / pts.len() as f32;
    if off > ELLIPSE_DEV {
        return None;
    }
    if (w - h).abs() <= long * ROUND_SHARE {
        let r = (rx + ry) * 0.5;
        return Some(Snap::Ellipse(cx - r, cy - r, cx + r, cy + r));
    }
    Some(Snap::Ellipse(x0, y0, x1, y1))
}

/// The shape as a path for a smooth brush to draw along: the line's ends, the rectangle's four sides back to its
/// start, the ellipse in small steps back to its start.
pub fn outline(s: &Snap) -> Vec<(f32, f32)> {
    match *s {
        Snap::Line(a, b) => vec![a, b],
        Snap::Rect(x0, y0, x1, y1) => vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)],
        Snap::Quad(q) => vec![q[0], q[1], q[2], q[3], q[0]],
        Snap::TurnedEllipse { c, r, deg } => (0..=ARC_STEPS)
            .map(|i| {
                let t = TAU * i as f32 / ARC_STEPS as f32 - std::f32::consts::FRAC_PI_2;
                let p = spin((r.0 * t.cos(), r.1 * t.sin()), deg);
                (c.0 + p.0, c.1 + p.1)
            })
            .collect(),
        Snap::Ellipse(x0, y0, x1, y1) => {
            let (cx, cy, rx, ry) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (x1 - x0) * 0.5, (y1 - y0) * 0.5);
            (0..=ARC_STEPS)
                .map(|i| {
                    let t = TAU * i as f32 / ARC_STEPS as f32 - std::f32::consts::FRAC_PI_2;
                    (cx + rx * t.cos(), cy + ry * t.sin())
                })
                .collect()
        }
    }
}

/// The shape as the hard-pixel shape tools take it: which outline and its two corners (whole texels), for each piece
/// drawn; a turned shape is drawn as lines along its outline.
pub fn pixel_pieces(s: &Snap) -> Vec<(super::soft::Outline, (i32, i32), (i32, i32))> {
    use super::soft::Outline;
    let t = |p: (f32, f32)| (p.0.floor() as i32, p.1.floor() as i32);
    match *s {
        Snap::Line(a, b) => vec![(Outline::Line, t(a), t(b))],
        Snap::Rect(x0, y0, x1, y1) => vec![(Outline::Rect, t((x0, y0)), t((x1, y1)))],
        Snap::Ellipse(x0, y0, x1, y1) => vec![(Outline::Ellipse, t((x0, y0)), t((x1, y1)))],
        Snap::Quad(..) | Snap::TurnedEllipse { .. } => {
            outline(s).windows(2).map(|w| (Outline::Line, t(w[0]), t(w[1]))).filter(|(_, a, b)| a != b).collect()
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/quickshape/tests.rs"]
mod tests;
