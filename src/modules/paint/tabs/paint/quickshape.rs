//! Hold to snap (QA-0203): the shape a freehand stroke was meant to be, read from its path, and the path of that shape.
use std::f32::consts::TAU;

/// What a held stroke becomes. Corners are in texel coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snap {
    Line((f32, f32), (f32, f32)),
    /// The box (left, top, right, bottom) of the ellipse; a circle when it is square.
    Ellipse(f32, f32, f32, f32),
    Rect(f32, f32, f32, f32),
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
    if chord > long * CLOSE_GAP || w.min(h) < MIN_REACH {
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

/// The shape as the hard-pixel shape tools take it: which tool, and its two corners (whole texels).
pub fn corners(s: &Snap) -> (super::Tool, (i32, i32), (i32, i32)) {
    let t = |p: (f32, f32)| (p.0.floor() as i32, p.1.floor() as i32);
    match *s {
        Snap::Line(a, b) => (super::Tool::Line, t(a), t(b)),
        Snap::Rect(x0, y0, x1, y1) => (super::Tool::Rect, t((x0, y0)), t((x1, y1))),
        Snap::Ellipse(x0, y0, x1, y1) => (super::Tool::Ellipse, t((x0, y0)), t((x1, y1))),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/quickshape/tests.rs"]
mod tests;
