//! Mesh warp and Liquify for the transform box (QA-0197): a grid of points that bends the piece, and a brush that pushes it about.
//!
//! Warp: a grid of control points over the box. Each point carries an offset from where the box (with its skew,
//! distort or perspective) would put it; between the points the offsets follow a smooth Catmull-Rom surface, which
//! is cut into a fine grid of triangles and drawn.
//!
//! Liquify: a field over the lifted piece saying, for each pixel, where its colour is read from (an offset in the
//! piece's own pixels). Brush dabs reshape the field; the piece is resampled through it before the box draws it.
use super::lasso;
use super::ops::Img;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// The most control points along one side of the warp grid (5 by 5 cells).
pub const MESH_MAX: usize = 6;
pub const MESH_LEN: usize = MESH_MAX * MESH_MAX;
/// Fine grid steps drawn between two control points.
pub const FINE: usize = 8;

/// What a Liquify dab does: Push drags the pixels along the stroke, Twirl turns them about the brush (clockwise;
/// Alt turns the other way), Pinch pulls them towards the middle and Bloat pushes them out (Alt swaps the two),
/// Restore brings back the piece as it was.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Liq {
    #[default]
    Push,
    Twirl,
    Pinch,
    Bloat,
    Restore,
}

/// Rows of a field in one shared band (`Field`).
const BAND: i32 = 64;

/// Where each pixel of the piece reads its colour from, as an offset in the piece's pixels. A copy shares the
/// bands of rows neither changed: undo keeps a copy per stroke, and a whole copy of a big piece's field was 8 bytes
/// a pixel each time (B6).
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub w: i32,
    pub h: i32,
    bands: Vec<Rc<Vec<[f32; 2]>>>,
}

impl Field {
    pub fn new(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let bands = (0..(h + BAND - 1) / BAND).map(|b| Rc::new(vec![[0.0; 2]; (w * BAND.min(h - b * BAND)) as usize])).collect();
        Self { w, h, bands }
    }
    /// The offset of pixel `i` (row by row).
    pub fn get(&self, i: usize) -> [f32; 2] {
        let band = (self.w * BAND) as usize;
        self.bands[i / band][i % band]
    }
    pub fn set(&mut self, i: usize, v: [f32; 2]) {
        let band = (self.w * BAND) as usize;
        Rc::make_mut(&mut self.bands[i / band])[i % band] = v;
    }
    fn at(&self, x: i32, y: i32) -> [f32; 2] {
        let (x, y) = (x.clamp(0, self.w - 1), y.clamp(0, self.h - 1));
        self.get((y * self.w + x) as usize)
    }
    /// The offset at piece point `p` (pixel centres at +0.5), bilinear, held at the edge outside.
    pub fn sample(&self, p: (f32, f32)) -> [f32; 2] {
        let (fx, fy) = (p.0 - 0.5, p.1 - 0.5);
        let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let (a, b, c, d) = (self.at(ix, iy), self.at(ix + 1, iy), self.at(ix, iy + 1), self.at(ix + 1, iy + 1));
        let mix = |k: usize| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty;
        [mix(0), mix(1)]
    }
    /// A copy of the pixels (x0, y0) to (x1, y1), end exclusive.
    fn window(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        let mut out = Self::new(x1 - x0, y1 - y0);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y - y0) * out.w + x - x0) as usize;
                out.set(i, self.at(x, y));
            }
        }
        out
    }
    /// The field of the piece mirrored left to right (`horizontal`) or top to bottom.
    pub fn flipped(&self, horizontal: bool) -> Self {
        let mut out = Self::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let v = self.at(x, y);
                let (tx, ty, v) = if horizontal { (self.w - 1 - x, y, [-v[0], v[1]]) } else { (x, self.h - 1 - y, [v[0], -v[1]]) };
                out.set((ty * self.w + tx) as usize, v);
            }
        }
        out
    }
}

/// How much of a dab reaches a pixel `dist` from its middle, for a brush of radius `r`: 1 in the middle, 0 at the
/// rim, smooth both ends.
pub fn falloff(dist: f32, r: f32) -> f32 {
    if r <= 0.0 || dist >= r {
        return 0.0;
    }
    let t = 1.0 - (dist / r).powi(2);
    t * t
}

/// One Liquify dab at piece point `c` with radius `r` (piece pixels) and `strength` 0 to 1. `push` is how far the
/// brush moved since the last dab (Push only); `reverse` turns Twirl the other way and swaps Pinch and Bloat.
/// Returns the pixels it changed (x0, y0, x1, y1, end exclusive), None when it touched none.
pub fn dab(
    f: &mut Field,
    kind: Liq,
    c: (f32, f32),
    r: f32,
    strength: f32,
    push: (f32, f32),
    reverse: bool,
) -> Option<(i32, i32, i32, i32)> {
    if r < 0.5 || strength <= 0.0 {
        return None;
    }
    if kind == Liq::Push && push.0.abs() + push.1.abs() < 1e-4 {
        return None;
    }
    let x0 = ((c.0 - r).floor() as i32).max(0);
    let y0 = ((c.1 - r).floor() as i32).max(0);
    let x1 = ((c.0 + r).ceil() as i32).min(f.w);
    let y1 = ((c.1 + r).ceil() as i32).min(f.h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let m = (0.1 * r + push.0.abs().max(push.1.abs()) * strength + 2.0).ceil() as i32;
    let (ox, oy) = ((x0 - m).max(0), (y0 - m).max(0));
    let old = f.window(ox, oy, (x1 + m).min(f.w), (y1 + m).min(f.h));
    let read = |p: (f32, f32)| old.sample((p.0 - ox as f32, p.1 - oy as f32));
    let was = |x: i32, y: i32| old.at(x - ox, y - oy);
    let kind = match (kind, reverse) {
        (Liq::Pinch, true) => Liq::Bloat,
        (Liq::Bloat, true) => Liq::Pinch,
        (k, _) => k,
    };
    let spin = if reverse { -1.0 } else { 1.0 } * strength * 0.15;
    let mut touched = false;
    for y in y0..y1 {
        for x in x0..x1 {
            let q = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (q.0 - c.0, q.1 - c.1);
            let w = falloff((dx * dx + dy * dy).sqrt(), r);
            if w <= 0.0 {
                continue;
            }
            let i = (y * f.w + x) as usize;
            let v = match kind {
                Liq::Restore => {
                    let keep = 1.0 - (strength * w * 0.5).min(1.0);
                    let o = was(x, y);
                    f.set(i, [o[0] * keep, o[1] * keep]);
                    touched = true;
                    continue;
                }
                Liq::Push => (q.0 - push.0 * strength * w, q.1 - push.1 * strength * w),
                Liq::Twirl => {
                    let (s, co) = (spin * w).sin_cos();
                    (c.0 + dx * co - dy * s, c.1 + dx * s + dy * co)
                }
                Liq::Pinch => {
                    let k = 1.0 + 0.08 * strength * w;
                    (c.0 + dx * k, c.1 + dy * k)
                }
                Liq::Bloat => {
                    let k = 1.0 - 0.08 * strength * w;
                    (c.0 + dx * k, c.1 + dy * k)
                }
            };
            let s = read(v);
            f.set(i, [s[0] + v.0 - q.0, s[1] + v.1 - q.1]);
            touched = true;
        }
    }
    touched.then_some((x0, y0, x1, y1))
}

fn put(d: &mut [u8], i: usize, s: [f32; 4]) {
    if s[3] > 0.0 {
        for k in 0..3 {
            d[i + k] = (s[k] / s[3]).round().clamp(0.0, 255.0) as u8;
        }
        d[i + 3] = s[3].round().clamp(0.0, 255.0) as u8;
    } else {
        d[i..i + 4].fill(0);
    }
}

/// Redraws the pixels (x0, y0, x1, y1) of `out` (the piece's size) from `src` read through the field.
pub fn liquify_region(src: &Img, f: &Field, smooth: bool, out: &mut Img, b: (i32, i32, i32, i32)) {
    for y in b.1.max(0)..b.3.min(out.h) {
        for x in b.0.max(0)..b.2.min(out.w) {
            let o = f.at(x, y);
            let s = lasso::sample(src, x as f32 + 0.5 + o[0], y as f32 + 0.5 + o[1], smooth);
            put(&mut out.d, ((y * out.w + x) * 4) as usize, s);
        }
    }
}

/// The whole piece read through the field.
pub fn liquify(src: &Img, f: &Field, smooth: bool) -> Img {
    let mut out = Img::new(src.w, src.h);
    liquify_region(src, f, smooth, &mut out, (0, 0, src.w, src.h));
    out
}

fn catmull(p: [f32; 4], t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * p[1]
        + (p[2] - p[0]) * t
        + (2.0 * p[0] - 5.0 * p[1] + 4.0 * p[2] - p[3]) * t2
        + (3.0 * p[1] - p[0] - 3.0 * p[2] + p[3]) * t3)
}

/// The smooth surface through the `n` by `n` grid of offsets `g` (row by row) at (`u`, `v`), each 0 to 1. It passes
/// through every grid point.
pub fn surface(g: &[(f32, f32)], n: usize, u: f32, v: f32) -> (f32, f32) {
    if n < 2 {
        return (0.0, 0.0);
    }
    let cell = |s: f32| {
        let s = s.clamp(0.0, 1.0) * (n - 1) as f32;
        let i = (s.floor() as usize).min(n - 2);
        (i, s - i as f32)
    };
    let ((i, tu), (j, tv)) = (cell(u), cell(v));
    let idx = |k: isize| k.clamp(0, n as isize - 1) as usize;
    let mut out = [0.0f32; 2];
    for (axis, o) in out.iter_mut().enumerate() {
        let mut rows = [0.0; 4];
        for (r, row) in rows.iter_mut().enumerate() {
            let y = idx(j as isize - 1 + r as isize);
            let mut pts = [0.0; 4];
            for (c, pt) in pts.iter_mut().enumerate() {
                let x = idx(i as isize - 1 + c as isize);
                let g = g[y * n + x];
                *pt = if axis == 0 { g.0 } else { g.1 };
            }
            *row = catmull(pts, tu);
        }
        *o = catmull(rows, tv);
    }
    (out[0], out[1])
}

/// The point (`u`, `v`) of the unit square carried onto the quad by the matrix `m` (from `lasso::square_to_quad`),
/// or by plain blending of the corners `c` when the quad has none.
pub fn quad_at(m: Option<[f64; 9]>, c: [(f32, f32); 4], u: f32, v: f32) -> (f32, f32) {
    if let Some(m) = m {
        let (u, v) = (u as f64, v as f64);
        let w = m[6] * u + m[7] * v + m[8];
        if w.abs() > 1e-12 {
            return (((m[0] * u + m[1] * v + m[2]) / w) as f32, ((m[3] * u + m[4] * v + m[5]) / w) as f32);
        }
    }
    let top = (c[0].0 + (c[1].0 - c[0].0) * u, c[0].1 + (c[1].1 - c[0].1) * u);
    let bottom = (c[3].0 + (c[2].0 - c[3].0) * u, c[3].1 + (c[2].1 - c[3].1) * u);
    (top.0 + (bottom.0 - top.0) * v, top.1 + (bottom.1 - top.1) * v)
}

/// The weights of `p` in the triangle `a`, `b`, `c`; None outside it or for a flat triangle.
fn bary(a: (f32, f32), b: (f32, f32), c: (f32, f32), p: (f32, f32)) -> Option<(f32, f32, f32)> {
    let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    if area.abs() < 1e-6 {
        return None;
    }
    let wa = ((b.0 - p.0) * (c.1 - p.1) - (b.1 - p.1) * (c.0 - p.0)) / area;
    let wb = ((c.0 - p.0) * (a.1 - p.1) - (c.1 - p.1) * (a.0 - p.0)) / area;
    let wc = 1.0 - wa - wb;
    const EDGE: f32 = -1e-4;
    (wa >= EDGE && wb >= EDGE && wc >= EDGE).then_some((wa, wb, wc))
}

/// The two triangles of each fine cell of a `side` by `side` grid, as point indices with their (u, v).
fn triangles(side: usize) -> impl Iterator<Item = [(usize, (f32, f32)); 3]> {
    let step = 1.0 / (side - 1).max(1) as f32;
    (0..side.saturating_sub(1)).flat_map(move |j| {
        (0..side - 1).flat_map(move |i| {
            let p = |x: usize, y: usize| (y * side + x, (x as f32 * step, y as f32 * step));
            [[p(i, j), p(i + 1, j), p(i + 1, j + 1)], [p(i, j), p(i + 1, j + 1), p(i, j + 1)]]
        })
    })
}

/// The picture stretched over the `side` by `side` grid of canvas points `pts` (row by row; the grid's (u, v) runs
/// evenly over the picture). Only the part inside a `canvas`-sized area is made; returns it and its top left corner.
/// Where the grid folds over itself the later cells win.
pub fn mesh_render(image: &Img, pts: &[(f32, f32)], side: usize, smooth: bool, canvas: (i32, i32)) -> (Img, i32, i32) {
    let none = || (Img::new(1, 1), 0, 0);
    if side < 2 || pts.len() < side * side || image.w < 1 || image.h < 1 {
        return none();
    }
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for &(x, y) in pts {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let (x0, y0) = ((lo.0.floor().max(0.0)) as i32, (lo.1.floor().max(0.0)) as i32);
    let (x1, y1) = ((hi.0.ceil().min(canvas.0 as f32)) as i32, (hi.1.ceil().min(canvas.1 as f32)) as i32);
    if x1 <= x0 || y1 <= y0 {
        return none();
    }
    let dist = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let path = |at: &dyn Fn(usize) -> usize| (1..side).map(|i| dist(pts[at(i - 1)], pts[at(i)])).sum::<f32>();
    let across = (path(&|i| i) + path(&|i| (side - 1) * side + i)) / 2.0;
    let down = (path(&|j| j * side) + path(&|j| j * side + side - 1)) / 2.0;
    let reduced = if smooth { lasso::prefiltered(image, across / image.w as f32, down / image.h as f32) } else { None };
    let image = reduced.as_ref().map_or(image, |r| &r.0);
    let (w, h) = (x1 - x0, y1 - y0);
    let mut d = vec![0u8; (w * h * 4) as usize];
    for t in triangles(side) {
        let (a, b, c) = (pts[t[0].0], pts[t[1].0], pts[t[2].0]);
        let bx0 = (a.0.min(b.0).min(c.0).floor() as i32).max(x0);
        let by0 = (a.1.min(b.1).min(c.1).floor() as i32).max(y0);
        let bx1 = (a.0.max(b.0).max(c.0).ceil() as i32).min(x1);
        let by1 = (a.1.max(b.1).max(c.1).ceil() as i32).min(y1);
        for y in by0..by1 {
            for x in bx0..bx1 {
                let Some((wa, wb, wc)) = bary(a, b, c, (x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                let (ta, tb, tc) = (t[0].1, t[1].1, t[2].1);
                let u = (ta.0 * wa + tb.0 * wb + tc.0 * wc) * image.w as f32;
                let v = (ta.1 * wa + tb.1 * wb + tc.1 * wc) * image.h as f32;
                put(&mut d, (((y - y0) * w + (x - x0)) * 4) as usize, lasso::sample(image, u, v, smooth));
            }
        }
    }
    (Img { w, h, d }, x0, y0)
}

/// Where canvas point `p` falls on the grid of `mesh_render`, as (u, v) each 0 to 1; the topmost cell when the grid
/// folds, None outside it.
pub fn mesh_locate(pts: &[(f32, f32)], side: usize, p: (f32, f32)) -> Option<(f32, f32)> {
    if side < 2 || pts.len() < side * side {
        return None;
    }
    let all: Vec<_> = triangles(side).collect();
    all.iter().rev().find_map(|t| {
        let (wa, wb, wc) = bary(pts[t[0].0], pts[t[1].0], pts[t[2].0], p)?;
        let (ta, tb, tc) = (t[0].1, t[1].1, t[2].1);
        Some((ta.0 * wa + tb.0 * wb + tc.0 * wc, ta.1 * wa + tb.1 * wb + tc.1 * wc))
    })
}

/// The `n` by `n` offsets of grid `g` (size `old`) read off its surface at a new size `n`, so changing the grid
/// keeps the warp's shape.
pub fn regrid(g: &[(f32, f32)], old: usize, n: usize) -> [(f32, f32); MESH_LEN] {
    let mut out = [(0.0, 0.0); MESH_LEN];
    if old < 2 || n < 2 {
        return out;
    }
    for j in 0..n {
        for i in 0..n {
            out[j * n + i] = surface(g, old, i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32);
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/warp/tests.rs"]
mod tests;
