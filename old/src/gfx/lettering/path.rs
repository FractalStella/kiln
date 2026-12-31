//! Curves into coverage: how much of each pixel a path covers, and the maps that bend, roughen and move paths.
use super::{Pt, chance};
use rayon::prelude::*;
pub use resvg::tiny_skia::{FillRule, LineCap, LineJoin, Path, PathBuilder, PathSegment, Point, Stroke, StrokeDash, Transform};

/// A part of the picture, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    /// The whole pixels that hold the box from `min` to `max`, `more` further on each side.
    pub fn around(min: Pt, max: Pt, more: f32) -> Area {
        // Far beyond any canvas; keeps wild numbers of a broken file out of the integers.
        const FAR: f32 = 1e6;
        let low = |v: f32| (v - more).floor().clamp(-FAR, FAR) as i32;
        let high = |v: f32| (v + more).ceil().clamp(-FAR, FAR) as i32;
        let (x, y) = (low(min[0]), low(min[1]));
        Area { x, y, w: (high(max[0]) - x).max(0), h: (high(max[1]) - y).max(0) }
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
    pub fn union(self, o: Area) -> Area {
        if self.is_empty() {
            return o;
        }
        if o.is_empty() {
            return self;
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Area { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
    pub fn meet(self, o: Area) -> Area {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Area { x, y, w: ((self.x + self.w).min(o.x + o.w) - x).max(0), h: ((self.y + self.h).min(o.y + o.h) - y).max(0) }
    }
    pub fn moved(self, dx: i32, dy: i32) -> Area {
        Area { x: self.x + dx, y: self.y + dy, ..self }
    }
    pub fn grown(self, by: i32) -> Area {
        Area { x: self.x - by, y: self.y - by, w: self.w + 2 * by, h: self.h + 2 * by }
    }
    pub fn len(&self) -> usize {
        self.w.max(0) as usize * self.h.max(0) as usize
    }
}

/// How much of each pixel of `area` something covers, row by row.
#[derive(Clone, Default)]
pub struct Cover {
    pub area: Area,
    pub px: Vec<u8>,
}

/// Paths are drawn in parts this big at most: rows, to share the work between cores, and columns, as the rasterizer cannot
/// go much wider.
const PART_ROWS: usize = 192;
const PART_COLUMNS: usize = 4096;

impl Cover {
    pub fn empty(area: Area) -> Cover {
        Cover { area, px: vec![0; area.len()] }
    }
    pub fn of(path: &Path, area: Area) -> Cover {
        let mut out = Cover::empty(area);
        out.add(path);
        out
    }
    /// Lays `path` over what is covered already.
    pub fn add(&mut self, path: &Path) {
        let (area, b) = (self.area, path.bounds());
        if area.is_empty() {
            return;
        }
        let w = area.w as usize;
        // Lines before the rasterizer: it cuts a curve where its mask ends and flattens what is left anew, so a part of
        // a picture would not match the whole.
        let Some(flat) = mapped(path, 2.0, |p, _| p) else { return };
        self.px.par_chunks_mut(w * PART_ROWS).enumerate().for_each(|(n, rows)| {
            let (top, high) = (area.y + (n * PART_ROWS) as i32, rows.len() / w);
            if b.bottom() < top as f32 || b.top() > (top + high as i32) as f32 {
                return;
            }
            for from in (0..w).step_by(PART_COLUMNS) {
                let wide = PART_COLUMNS.min(w - from);
                let left = area.x + from as i32;
                if b.right() < left as f32 || b.left() > (left + wide as i32) as f32 {
                    continue;
                }
                let Some(mut mask) = resvg::tiny_skia::Mask::new(wide as u32, high as u32) else { continue };
                mask.fill_path(&flat, FillRule::Winding, true, Transform::from_translate(-left as f32, -top as f32));
                for (row, new) in rows.chunks_exact_mut(w).zip(mask.data().chunks_exact(wide)) {
                    row[from..from + wide].iter_mut().zip(new).for_each(|(a, b)| *a = (*a).max(*b));
                }
            }
        });
    }
    /// The most of both.
    pub fn join(&mut self, other: &Cover) {
        self.px.par_iter_mut().zip(&other.px).for_each(|(a, b)| *a = (*a).max(*b));
    }
    fn at(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x >= self.area.w || y >= self.area.h {
            return 0.0;
        }
        f32::from(self.px[(y * self.area.w + x) as usize])
    }
    /// This, moved by a part of a pixel or many; what comes in from outside is empty.
    pub fn moved(&self, by: Pt) -> Cover {
        let whole = by.map(f32::floor);
        let (fx, fy) = (by[0] - whole[0], by[1] - whole[1]);
        let (dx, dy) = (whole[0] as i32, whole[1] as i32);
        let mut out = Cover::empty(self.area);
        let w = self.area.w.max(1) as usize;
        out.px.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let y = y as i32 - dy;
            for (x, p) in row.iter_mut().enumerate() {
                let x = x as i32 - dx;
                let near = self.at(x, y) * (1.0 - fx) + self.at(x - 1, y) * fx;
                let far = if fy > 0.0 { self.at(x, y - 1) * (1.0 - fx) + self.at(x - 1, y - 1) * fx } else { near };
                *p = (near * (1.0 - fy) + far * fy).round() as u8;
            }
        });
        out
    }
    /// This pulled along `by`: every place it passes on the way.
    pub fn swept(&self, by: Pt) -> Cover {
        let steps = by[0].hypot(by[1]).ceil().max(1.0);
        let one = by.map(|v| v / steps);
        let (mut out, mut done) = (self.clone(), 0.0);
        while done < steps {
            // Twice as far each time: a long pull takes a few passes.
            let next = (done + 1.0).min(steps - done);
            let more = out.moved(one.map(|v| v * next));
            out.join(&more);
            done += next;
        }
        out
    }
    /// This softened over `size` pixels.
    pub fn blurred(&self, size: f32) -> Cover {
        const PASSES: usize = 3;
        let r = (size / PASSES as f32).round().max(0.0) as usize;
        if r == 0 {
            return self.clone();
        }
        let mut px: Vec<f32> = self.px.par_iter().map(|v| f32::from(*v)).collect();
        let (w, h) = (self.area.w as usize, self.area.h as usize);
        crate::gfx::box_blur::blur::<1>(&mut px, w, h, &[r; PASSES], crate::gfx::box_blur::Edge::Empty);
        Cover { area: self.area, px: px.par_iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect() }
    }
}

/// The edge of `path` as a path of its own, `width` across.
pub fn stroked(path: &Path, width: f32) -> Option<Path> {
    path.stroke(&Stroke { width, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Stroke::default() }, 1.0)
}

/// All of `paths` in one.
pub fn joined<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<Path> {
    let mut all = PathBuilder::new();
    paths.into_iter().for_each(|p| all.push_path(p));
    all.finish()
}

pub fn closed(points: &[Pt]) -> Option<Path> {
    let mut b = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    b.move_to(first[0], first[1]);
    rest.iter().for_each(|p| b.line_to(p[0], p[1]));
    b.close();
    b.finish()
}

fn mix(a: Point, b: Point, t: f32) -> Point {
    Point::from_xy(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// `path` as straight pieces about `step` long, each end moved by `map` (which gets its place in the path too).
pub fn mapped(path: &Path, step: f32, mut map: impl FnMut(Pt, u32) -> Pt) -> Option<Path> {
    /// One curve is never cut finer than this.
    const MOST: f32 = 64.0;
    let mut out = PathBuilder::new();
    let (mut last, mut start, mut n) = (Point::default(), Point::default(), 0);
    let mut put = |p: Point| {
        n += 1;
        map([p.x, p.y], n)
    };
    let parts = |len: f32| (len / step.max(0.25)).ceil().clamp(1.0, MOST) as u32;
    for s in path.segments() {
        match s {
            PathSegment::MoveTo(p) => {
                let [x, y] = put(p);
                out.move_to(x, y);
                (last, start) = (p, p);
            }
            PathSegment::Close => {
                let count = parts(last.distance(start));
                // The end is the start, which stands already.
                for k in 1..count {
                    let [x, y] = put(mix(last, start, k as f32 / count as f32));
                    out.line_to(x, y);
                }
                out.close();
                last = start;
            }
            PathSegment::LineTo(p) => {
                let count = parts(last.distance(p));
                for k in 1..=count {
                    let [x, y] = put(mix(last, p, k as f32 / count as f32));
                    out.line_to(x, y);
                }
                last = p;
            }
            PathSegment::QuadTo(c, p) => {
                let count = parts(last.distance(c) + c.distance(p)).max(3);
                for k in 1..=count {
                    let t = k as f32 / count as f32;
                    let [x, y] = put(mix(mix(last, c, t), mix(c, p, t), t));
                    out.line_to(x, y);
                }
                last = p;
            }
            PathSegment::CubicTo(c, d, p) => {
                let count = parts(last.distance(c) + c.distance(d) + d.distance(p)).max(4);
                for k in 1..=count {
                    let t = k as f32 / count as f32;
                    let (a, b, e) = (mix(last, c, t), mix(c, d, t), mix(d, p, t));
                    let [x, y] = put(mix(mix(a, b, t), mix(b, e, t), t));
                    out.line_to(x, y);
                }
                last = p;
            }
        }
    }
    out.finish()
}

/// `path` as a hand with a worn pen would cut it: its edge thrown about by up to `by`.
pub fn roughened(path: &Path, by: f32, seed: u32) -> Option<Path> {
    mapped(path, (by * 2.0).max(1.0), |p, n| {
        let throw = |k: u32| (chance(seed, n * 2 + k) - 0.5) * 2.0 * by;
        [p[0] + throw(0), p[1] + throw(1)]
    })
}

/// `path` as a steady hand draws it: its edge swaying slowly by up to `by`.
pub fn wobbled(path: &Path, by: f32, seed: u32) -> Option<Path> {
    let phase = |n: u32| chance(seed, n) * std::f32::consts::TAU;
    let (a, b, c, d) = (phase(1), phase(2), phase(3), phase(4));
    // Waves some thirty times as long as they are high.
    let k = 0.2 / by.max(0.1);
    mapped(path, (by * 1.5).max(1.5), |p, _| {
        let (u, v) = (p[0] * k, p[1] * k);
        [
            p[0] + by * 0.5 * ((v + a).sin() + (v * 2.3 + u * 0.7 + b).sin()),
            p[1] + by * 0.5 * ((u + c).sin() + (u * 2.1 + v * 0.6 + d).sin()),
        ]
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/path/tests.rs"]
mod tests;
