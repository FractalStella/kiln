//! A picture between four corners: where its points lie, and how it looks there.

use crate::area::Area;
use crate::pixels::Pixels;
use crate::resample::{Rows, straight};

/// A point on the canvas, across and down.
pub type Point = [f32; 2];

/// What takes a point of a square of one by one to the four corners, as numbers of a three by three matrix, row by row. None
/// when they have no room between them.
pub fn to_corners(corners: &[Point; 4]) -> Option<[f64; 9]> {
    /// Nearer to nothing than this is nothing.
    const NONE: f64 = 1e-9;
    let [a, b, c, d] = corners.map(|corner| corner.map(f64::from));
    let (sx, sy) = (a[0] - b[0] + c[0] - d[0], a[1] - b[1] + c[1] - d[1]);
    let (g, h) = if sx.abs() < NONE && sy.abs() < NONE {
        (0.0, 0.0)
    } else {
        let (x1, x2, y1, y2) = (b[0] - c[0], d[0] - c[0], b[1] - c[1], d[1] - c[1]);
        let all = x1 * y2 - x2 * y1;
        if all.abs() < NONE {
            return None;
        }
        ((sx * y2 - x2 * sy) / all, (x1 * sy - sx * y1) / all)
    };
    let row = |n: usize| [b[n] - a[n] + g * b[n], d[n] - a[n] + h * d[n], a[n]];
    let ([xu, xv, x], [yu, yv, y]) = (row(0), row(1));
    Some([xu, xv, x, yu, yv, y, g, h, 1.0])
}

/// The way back. None when there is none.
fn back(m: [f64; 9]) -> Option<[f64; 9]> {
    let c = [
        m[4] * m[8] - m[5] * m[7],
        m[2] * m[7] - m[1] * m[8],
        m[1] * m[5] - m[2] * m[4],
        m[5] * m[6] - m[3] * m[8],
        m[0] * m[8] - m[2] * m[6],
        m[2] * m[3] - m[0] * m[5],
        m[3] * m[7] - m[4] * m[6],
        m[1] * m[6] - m[0] * m[7],
        m[0] * m[4] - m[1] * m[3],
    ];
    let much = m[0] * c[0] + m[1] * c[3] + m[2] * c[6];
    (much.abs() >= 1e-12).then(|| c.map(|v| v / much))
}

/// Where a point of the picture is on the canvas. `u` and `v` go from 0 to 1 over the picture.
pub fn point_in(corners: &[Point; 4], [u, v]: Point) -> Point {
    point_by(to_corners(corners), corners, [u, v])
}

/// The same with what [`to_corners`] gave, for many points.
pub fn point_by(way: Option<[f64; 9]>, corners: &[Point; 4], [u, v]: Point) -> Point {
    if let Some(m) = way {
        let (u, v) = (f64::from(u), f64::from(v));
        let w = m[6] * u + m[7] * v + m[8];
        if w.abs() > 1e-12 {
            return [((m[0] * u + m[1] * v + m[2]) / w) as f32, ((m[3] * u + m[4] * v + m[5]) / w) as f32];
        }
    }
    let between = |a: Point, b: Point, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    between(between(corners[0], corners[1], u), between(corners[3], corners[2], u), v)
}

/// Where a point of the canvas is in the picture, from 0 to 1 over it, or outside of that. None when there is no such place.
pub fn place_in(corners: &[Point; 4], [x, y]: Point) -> Option<Point> {
    let m = to_corners(corners).and_then(back)?;
    let (x, y) = (f64::from(x), f64::from(y));
    let w = m[6] * x + m[7] * y + m[8];
    let place = [(m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w];
    (w.abs() >= 1e-12).then(|| place.map(|v| v as f32))
}

/// How much larger the picture is drawn across and down: the mean of the sides across from each other.
fn scale(corners: &[Point; 4], size: [i32; 2]) -> [f32; 2] {
    let far = |a: usize, b: usize| {
        let ([ax, ay], [bx, by]) = (corners[a], corners[b]);
        ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt()
    };
    [(far(0, 1) + far(3, 2)) / 2.0 / size[0].max(1) as f32, (far(0, 3) + far(1, 2)) / 2.0 / size[1].max(1) as f32]
}

/// The picture stretched between four corners on a clear canvas.
pub fn stretched(source: &Pixels, corners: &[Point; 4], smooth: bool, canvas: [u32; 2]) -> Pixels {
    let mut out = Pixels::new(canvas);
    let end = |pick: fn(f32, f32) -> f32, n: usize| corners.iter().map(|corner| corner[n]).reduce(pick).unwrap_or_default();
    let (left, top) = (end(f32::min, 0).floor() as i32, end(f32::min, 1).floor() as i32);
    let (right, bottom) = (end(f32::max, 0).ceil() as i32, end(f32::max, 1).ceil() as i32);
    let area = Area::new(left, top, right.saturating_sub(left), bottom.saturating_sub(top)).meet(&out.area());
    let Some(m) = to_corners(corners).and_then(back).filter(|_| !area.is_empty()) else { return out };
    let whole = Rows::new(source);
    let steps = scale(corners, whole.size).map(|scale| (1.0 / scale.max(1e-3)).floor().max(1.0) as i32);
    let steps = if smooth { [steps[0].min(whole.size[0]), steps[1].min(whole.size[1])] } else { [1, 1] };
    // The whole picture in pixels of the reduced one: no round number when the last step was cut short at the edge.
    let size = [whole.size[0] as f32 / steps[0] as f32, whole.size[1] as f32 / steps[1] as f32];
    let rows = if steps == [1, 1] { whole } else { whole.reduced(steps) };
    // What is behind the horizon of a picture that leans away is not in it.
    let middle = [0, 1].map(|n| corners.iter().map(|corner| f64::from(corner[n])).sum::<f64>() / 4.0);
    let side = (m[6] * middle[0] + m[7] * middle[1] + m[8]).signum();
    out.change(area, |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let w = m[6] * x + m[7] * y + m[8];
                if w * side <= 1e-12 {
                    continue;
                }
                let u = ((m[0] * x + m[1] * y + m[2]) / w) as f32 * size[0];
                let v = ((m[3] * x + m[4] * y + m[5]) / w) as f32 * size[1];
                let sample = rows.sample(u, v, smooth);
                *pixel = straight(sample, sample[3]);
            }
        }
    });
    out.tidy(area);
    out
}
