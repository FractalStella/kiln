//! Brush engines beyond the plain pixel brush, and brushes that move the picture instead of laying paint: Hatching,
//! Grid, Curve and Tangent normal engines, Deform, and the options of Smudge (Smearing or Dulling, Smudge radius,
//! Paint thickness). A filter can also be a brush: Paint registers what the Filter menu does (`set_filters`) and the
//! stroke applies it where the stamps cover. Written from Krita's manual (docs.krita.org), never from its code.

pub mod bristle;
pub mod lifted;
pub mod particle;
pub mod sketch;
pub mod stroke;

use super::engine::{Dab, SKIP, Shown, hash01};
use super::model::Brush;
use super::settings::key;
use lifted::{Area, CoverRow, Lifted, Room};

/// The "engine" setting's choices; 0 is the plain pixel brush.
pub const ENGINES: &[&str] = &["Pixel", "Hatching", "Grid", "Curve", "Tangent normal", "Particles", "Sketch"];
pub const HATCHING: usize = 1;
pub const GRID: usize = 2;
pub const CURVE: usize = 3;
pub const NORMAL: usize = 4;
/// Engines that draw the stroke instead of stamps (`stroke::Other`).
pub const PARTICLES: usize = 5;
pub const SKETCH: usize = 6;
/// The "paints" setting's value for a brush that lays two colours in a pattern.
pub const PAINTS_DITHER: usize = 1;
/// The "paints" setting's value for a filter brush.
pub const PAINTS_FILTER: usize = 4;
/// The "deform" setting's values.
pub const GROW: usize = 1;
pub const SHRINK: usize = 2;
pub const SWIRL_CW: usize = 3;
pub const SWIRL_CCW: usize = 4;
pub const MOVE: usize = 5;
pub const LENS_IN: usize = 6;
pub const LENS_OUT: usize = 7;
pub const COLOUR: usize = 8;

/// The filters a brush can apply, in the "filter_kind" setting's order. Paint maps each to its Filter menu entry.
pub const FILTER_NAMES: &[&str] = &[
    "Blur",
    "Lens blur",
    "Motion blur",
    "Sharpen",
    "High pass",
    "Pixelate",
    "Emboss",
    "Find edges",
    "Glow",
    "Add noise",
    "Colour fringe",
    "Halftone",
    "Posterise",
    "Ordered dither",
    "Reduce colours",
];

/// The "deform" setting's choices; 0 is off.
pub const DEFORMS: &[&str] =
    &["Off", "Grow", "Shrink", "Swirl clockwise", "Swirl counter-clockwise", "Move", "Lens zoom in", "Lens zoom out", "Colour deformation"];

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
    pub fn of(b: &Brush) -> Option<Grid> {
        (kind(b) == GRID).then(|| Grid {
            cells: b.num(key::GRID_CELLS).max(1.0),
            dot: b.num(key::GRID_DOT) / 100.0,
            jitter: b.num(key::GRID_JITTER) / 100.0,
            rand_op: b.num(key::GRID_RAND_OP) / 100.0,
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
                let (jx, jy) = ((hash01(i, j, 1) - 0.5) * self.jitter, (hash01(i, j, 2) - 0.5) * self.jitter);
                let (cx, cy) = ((i as f32 + 0.5 + jx) * cell, (j as f32 + 0.5 + jy) * cell);
                let radius = (cell * self.dot * 0.5).max(0.5);
                let m = edge((x - cx).hypot(y - cy) - radius) * (1.0 - self.rand_op * hash01(i, j, 3));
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

/// The picture at a point between pixels (premultiplied, bilinear), as it stands now with the stroke in it.
pub fn bilinear<S: Shown>(buf: &S, fx: f32, fy: f32) -> Option<[f32; 4]> {
    let (w, h) = buf.size();
    let (fx, fy) = ((fx - 0.5).clamp(0.0, (w - 1) as f32), (fy - 0.5).clamp(0.0, (h - 1) as f32));
    // Neither is below 0, so the whole part is the floor (which is a function call on older processors).
    let (ix, iy) = (fx as usize, fy as usize);
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let (jx, jy) = ((ix + 1).min(w - 1), (iy + 1).min(h - 1));
    let (p00, p10, p01, p11) = (buf.shown(ix, iy)?, buf.shown(jx, iy)?, buf.shown(ix, jy)?, buf.shown(jx, jy)?);
    Some(std::array::from_fn(|k| {
        let top = p00[k] + (p10[k] - p00[k]) * tx;
        let bottom = p01[k] + (p11[k] - p01[k]) * tx;
        top + (bottom - top) * ty
    }))
}

/// Reading a stamp's pixels from at least this many places in all is done on every core.
const PARALLEL_READS: usize = 96 * 96;

/// The picture under a stamp, copied out once: a stamp that averages reads each pixel dozens of times, and looking it
/// up in the stroke's tiles every time was most of what the Blur brush cost.
pub struct Copied {
    size: (usize, usize),
    at: (usize, usize),
    across: usize,
    /// Row after row. Below 0 alpha (`GAP`) where the stroke may not paint.
    px: Vec<[f32; 4]>,
    gaps: bool,
}

impl Copied {
    /// A pixel where the stroke may not paint.
    pub const GAP: [f32; 4] = [0.0, 0.0, 0.0, -1.0];

    /// The part of `buf` from `from` to `to`, cut to the picture.
    pub fn of<S: Shown>(buf: &S, from: (f32, f32), to: (f32, f32)) -> Copied {
        let size = buf.size();
        let cut = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
        let (x0, y0, x1, y1) = (cut(from.0, size.0), cut(from.1, size.1), cut(to.0.ceil(), size.0), cut(to.1.ceil(), size.1));
        let across = x1 - x0 + 1;
        let (px, gaps) = by_row(across, y1 - y0 + 1, |row, line| {
            line.fill(Self::GAP);
            !buf.shown_row(x0, y0 + row, line)
        });
        Copied { size, at: (x0, y0), across, px, gaps }
    }

    /// The part from `from` to `to`, each pixel averaged with eight more on a ring `reach` pixels around it (to the
    /// nearest whole pixel).
    pub fn averaged(&self, reach: f32, from: (f32, f32), to: (f32, f32)) -> Copied {
        let ring = (1..=8).map(|k| (k as f32 / 8.0 * std::f32::consts::TAU).sin_cos());
        let points: Vec<(i32, i32)> =
            std::iter::once((0, 0)).chain(ring.map(|(s, c)| ((c * reach).round() as i32, (s * reach).round() as i32))).collect();
        let far = points.iter().map(|p| p.0.abs()).max().unwrap_or(0);
        let (w, h) = (self.across as i32, (self.px.len() / self.across) as i32);
        let cut = |v: f32, at: usize, n: i32| (v as i32 - at as i32).clamp(0, n - 1);
        let (x0, y0) = (cut(from.0, self.at.0, w), cut(from.1, self.at.1, h));
        let (x1, y1) = (cut(to.0.ceil(), self.at.0, w).max(x0), cut(to.1.ceil(), self.at.1, h).max(y0));
        // Away from the sides and gaps every pixel has all its points, so whole rows are added up at once.
        let inner = x0.max(far)..(x1 + 1).min(w - far);
        let inner = if self.gaps || inner.is_empty() { x0..x0 } else { inner };
        let across = (x1 - x0 + 1) as usize;
        let (px, gaps) = by_row(across, (y1 - y0 + 1) as usize, |row, line| {
            let rows = points.iter().map(|(dx, dy)| (*dx, ((y0 + row as i32 + dy).clamp(0, h - 1) * w) as usize));
            let part = &mut line[(inner.start - x0) as usize..(inner.end - x0) as usize];
            part.fill([0.0; 4]);
            for (dx, at) in rows.clone().filter(|_| !inner.is_empty()) {
                let from = &self.px[at + (inner.start + dx) as usize..][..part.len()];
                part.iter_mut().zip(from).for_each(|(sum, p)| (0..4).for_each(|k| sum[k] += p[k]));
            }
            let share = 1.0 / points.len() as f32;
            part.iter_mut().for_each(|p| *p = p.map(|v| v * share));
            for x in (x0..inner.start).chain(inner.end..x1 + 1) {
                let there = rows.clone().map(|(dx, at)| self.px[at + (x + dx).clamp(0, w - 1) as usize]).filter(|p| p[3] >= 0.0);
                let (sum, n) = there.fold(([0.0; 4], 0.0), |(s, n), p| (std::array::from_fn(|k| s[k] + p[k]), n + 1.0));
                line[(x - x0) as usize] = if n > 0.0 { sum.map(|v: f32| v / n) } else { Self::GAP };
            }
            line.iter().any(|p| p[3] < 0.0)
        });
        Copied { size: self.size, at: (self.at.0 + x0 as usize, self.at.1 + y0 as usize), across, px, gaps }
    }

    /// The `n` copied pixels from (`x`, `y`) to the right, which the copy must hold; below 0 alpha in a gap.
    pub fn row(&self, x: usize, y: usize, n: usize) -> &[[f32; 4]] {
        &self.px[(y - self.at.1) * self.across + x - self.at.0..][..n]
    }

    /// The picture at (`fx`, `fy`) and a pixel further right for each of `out`, which stays as it was in a gap.
    pub fn read_row(&self, fx: f32, fy: f32, out: &mut [[f32; 4]]) {
        // Whole steps to the right keep the place between the pixels, so away from the picture's edges and gaps a row
        // is four rows of pixels with the same weights: that is most of what a blur does.
        let (x, y) = (fx - 0.5 - self.at.0 as f32, fy - 0.5 - self.at.1 as f32);
        let down = self.px.len() / self.across;
        if self.gaps || x < 0.0 || y < 0.0 || x as usize + out.len() >= self.across || y as usize + 1 >= down {
            for (i, out) in out.iter_mut().enumerate() {
                if let Some(p) = bilinear(self, fx + i as f32, fy) {
                    *out = p;
                }
            }
            return;
        }
        let (ix, iy) = (x as usize, y as usize);
        let (tx, ty) = (x - ix as f32, y - iy as f32);
        let [a, b, c, d] = [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty];
        let row = |iy: usize| &self.px[iy * self.across + ix..][..out.len() + 1];
        let (top, bottom) = (row(iy), row(iy + 1));
        for ((out, top), bottom) in out.iter_mut().zip(top.windows(2)).zip(bottom.windows(2)) {
            *out = std::array::from_fn(|k| top[0][k] * a + top[1][k] * b + bottom[0][k] * c + bottom[1][k] * d);
        }
    }
}

thread_local! {
    /// The pixels of copies no longer needed, for the stroke's next stamps (`drop_spares`): a big stamp's are megabytes, and getting them fresh from
    /// the system for every stamp took longer than the copying.
    static SPARE: std::cell::RefCell<Vec<Vec<[f32; 4]>>> = const { std::cell::RefCell::new(vec![]) };
}
/// How many are kept: the lifted picture and what a stamp reads of it.
const SPARES: usize = 2;

/// Gives back the memory kept for the next stamps: a stroke is over.
pub fn drop_spares() {
    SPARE.with_borrow_mut(Vec::clear);
}

impl Drop for Copied {
    fn drop(&mut self) {
        let px = std::mem::take(&mut self.px);
        SPARE.with_borrow_mut(|spare| {
            if spare.len() < SPARES {
                spare.push(px)
            }
        });
    }
}

/// `down` rows of `across` pixels made by `fill` (row number, row, which holds anything before), on every core when there
/// are many, and whether any row answered true.
fn by_row(across: usize, down: usize, fill: impl Fn(usize, &mut [[f32; 4]]) -> bool + Sync) -> (Vec<[f32; 4]>, bool) {
    use rayon::prelude::*;
    let mut px = SPARE.with_borrow_mut(Vec::pop).unwrap_or_default();
    px.resize(across * down, Copied::GAP);
    let any = if px.len() < PARALLEL_READS {
        px.chunks_mut(across).enumerate().fold(false, |any, (row, line)| fill(row, line) | any)
    } else {
        px.par_chunks_mut(across).enumerate().map(|(row, line)| fill(row, line)).reduce(|| false, |a, b| a | b)
    };
    (px, any)
}
impl Shown for Copied {
    fn size(&self) -> (usize, usize) {
        self.size
    }
    /// The row must lie inside the copy. Whole rows are copied as they are: a pixel the stroke may not paint becomes a `GAP`.
    fn shown_row(&self, x: usize, y: usize, out: &mut [[f32; 4]]) -> bool {
        out.copy_from_slice(self.row(x, y, out.len()));
        !self.gaps || out.iter().all(|p| p[3] >= 0.0)
    }
    /// A point outside the copy reads the copy's nearest pixel.
    #[inline]
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]> {
        let (x, y) = (x.saturating_sub(self.at.0).min(self.across - 1), y.saturating_sub(self.at.1).min(self.px.len() / self.across - 1));
        Some(self.px[y * self.across + x]).filter(|p| p[3] >= 0.0)
    }
}

/// How a smudge moves the picture (the "Engine" settings of a brush with Smear).
#[derive(Clone, Copy, Debug)]
pub struct Smudge {
    /// The Smear setting, 0 to 1.
    pub amount: f32,
    /// The Soften setting, 0 to 1: blurs the picture as it is pushed.
    pub soften: f32,
    /// Dulling: the stamp pulls every pixel towards the average colour around it, instead of dragging the picture.
    pub dull: bool,
    /// Smudge radius, 0 to 1: how far round the point the colour is read (0 uses Soften's reach).
    pub radius: f32,
    /// Paint thickness: only the lightness moves, the colours stay.
    pub light: bool,
}

impl Smudge {
    pub fn of(b: &Brush) -> Smudge {
        Smudge {
            amount: b.num(key::SMEAR) / 100.0,
            soften: b.num(key::WET_BLUR) / 100.0,
            dull: b.pick(key::SMEAR_MODE) == 1,
            radius: b.num(key::SMEAR_RADIUS) / 100.0,
            light: b.on(key::SMEAR_LIGHT),
        }
    }

    /// How far round a point a smudge reads, in pixels, for a tip of radius `r`. A dulling one reads round the stamp's
    /// middle only, and never less than half the tip.
    pub fn reach(&self, r: f32) -> f32 {
        r * (self.soften * 0.35).max(self.radius * 0.6).max(if self.dull { 0.5 } else { 0.0 })
    }

    /// The average of the picture round (x, y) out to `reach`: the colour a Dulling stamp pulls towards.
    pub fn average<S: Shown>(&self, buf: &S, x: f32, y: f32, reach: f32) -> Option<[f32; 4]> {
        let mut sum = [0.0f32; 4];
        let mut n = 0.0;
        for ring in 0..3 {
            let (count, dist) = if ring == 0 { (1, 0.0) } else { (8, reach * ring as f32 * 0.5) };
            for k in 0..count {
                let a = k as f32 / count as f32 * std::f32::consts::TAU;
                if let Some(p) = bilinear(buf, x + a.cos() * dist, y + a.sin() * dist) {
                    (0..4).for_each(|i| sum[i] += p[i]);
                    n += 1.0;
                }
            }
        }
        (n > 0.0).then(|| sum.map(|v| v / n))
    }

    /// `here` moved a share `t` towards `src` (both premultiplied): all four channels, or with Paint thickness only
    /// the lightness, so the colour stays and a thick stroke's highlights smear.
    pub fn blend(&self, here: [f32; 4], src: [f32; 4], t: f32) -> [f32; 4] {
        if !self.light {
            return std::array::from_fn(|k| here[k] + (src[k] - here[k]) * t);
        }
        let lum = |p: [f32; 4]| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
        let (lh, ls) = (lum(here), lum(src));
        let k = if lh > 1e-4 { (lh + (ls - lh) * t) / lh } else { 1.0 };
        let a = here[3];
        [(here[0] * k).min(a), (here[1] * k).min(a), (here[2] * k).min(a), a]
    }
}

/// The "deform" setting and its strength.
#[derive(Clone, Copy, Debug)]
pub struct Deform {
    pub mode: usize,
    pub amount: f32,
}

impl Deform {
    pub fn of(b: &Brush) -> Option<Deform> {
        let mode = b.pick(key::DEFORM);
        (mode > 0 && mode < DEFORMS.len()).then(|| Deform { mode, amount: b.num(key::DEFORM_AMOUNT) / 100.0 })
    }

    /// How far from a pixel stamp `d` reads, `half` being half the longer side of its box: no mode reads further than
    /// the tip's radius away, or than the last stamp.
    pub fn reach(d: &Dab, half: f32) -> f32 {
        d.r.max(0.5).max(d.back.0.abs()).max(d.back.1.abs()).max(half) + 2.0
    }

    /// Lays one deforming stamp: each pixel the stamp covers (`cover`, over the box `x0..=x1`, `y0..=y1`) takes the
    /// colour of a point displaced from it.
    pub fn stamp(&self, pic: &mut Lifted, d: &Dab, cover: &CoverRow, (x0, y0, x1, y1): Area) {
        let strength = (self.amount * d.alpha.min(1.0) * d.cap).clamp(0.0, 1.0);
        let r = d.r.max(0.5);
        let far = Deform::reach(d, (x1 - x0).max(y1 - y0) as f32 * 0.5);
        let look = Copied::of(pic.now(), (x0 as f32 - far, y0 as f32 - far), (x1 as f32 + far, y1 as f32 + far));
        let row = |y: usize, room: &mut Room, line: &mut [[f32; 4]], moved: &mut [bool]| {
            room.cover.resize(line.len(), SKIP);
            cover(y, &mut room.cover);
            for (((x, p), moved), &m) in (x0..).zip(line).zip(moved).zip(&room.cover) {
                let here = *p;
                if m < 0.0 || here[3] < 0.0 {
                    continue;
                }
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (ox, oy) = (px - d.x, py - d.y);
                let f = m.min(1.0);
                // Where the colour for this pixel is read from.
                let (sx, sy) = match self.mode {
                    // Grow reads nearer the middle, so the picture swells out; Shrink the other way.
                    GROW => (d.x + ox * (1.0 - 0.15 * strength * f), d.y + oy * (1.0 - 0.15 * strength * f)),
                    SHRINK => (d.x + ox * (1.0 + 0.15 * strength * f), d.y + oy * (1.0 + 0.15 * strength * f)),
                    // Swirl turns what is read about the middle, most at the middle and none at the edge.
                    SWIRL_CW | SWIRL_CCW => {
                        let turn = (if self.mode == SWIRL_CW { -1.0 } else { 1.0 }) * 0.35 * strength * f;
                        let (s, c) = turn.sin_cos();
                        (d.x + ox * c - oy * s, d.y + ox * s + oy * c)
                    }
                    // Move drags the picture along the stroke.
                    MOVE => (px + d.back.0 * strength * f, py + d.back.1 * strength * f),
                    // A lens: a bulge with the profile of a ball, strongest at the middle, nothing at the rim.
                    LENS_IN | LENS_OUT => {
                        let rho = (ox.hypot(oy) / r).min(1.0);
                        let bulge = 0.3 * strength * (1.0 - rho * rho) * f;
                        let k = if self.mode == LENS_IN { 1.0 - bulge } else { 1.0 + bulge };
                        (d.x + ox * k, d.y + oy * k)
                    }
                    // Colour deformation: every pixel takes the colour of a random neighbour.
                    _ => {
                        let a = hash01(x as i32, y as i32, d.seed) * std::f32::consts::TAU;
                        let dist = hash01(x as i32, y as i32, d.seed ^ 0x55) * r * 0.5 * strength * f;
                        (px + a.cos() * dist, py + a.sin() * dist)
                    }
                };
                let src = bilinear(&look, sx, sy).unwrap_or(here);
                let t = if self.mode == COLOUR || self.mode == MOVE { 1.0 } else { (f * 2.0).min(1.0) };
                *p = std::array::from_fn(|k| here[k] + (src[k] - here[k]) * t);
                *moved = true;
            }
        };
        pic.move_rows((x0, y0, x1, y1), &row);
    }
}

/// What the Filter menu does, handed over by Paint, which owns the filters: the picture `px` (straight alpha, `w` by
/// `h`, starting at canvas point `at`) filtered by the filter at `kind` in `FILTER_NAMES`, with `amount` 0 to 1.
pub struct Filters {
    pub run: fn(kind: usize, amount: f32, px: &[[u8; 4]], w: usize, h: usize, at: [i32; 2], whole: &Whole) -> Vec<[u8; 4]>,
    /// How many pixels past an area the filter reads.
    pub reach: fn(kind: usize, amount: f32) -> i32,
    /// The colours `run` needs from the whole picture, of which `sample` gives an even share of the pixels.
    pub colours: fn(kind: usize, amount: f32, sample: &dyn Fn() -> Vec<[u8; 4]>) -> Vec<[u8; 3]>,
}

/// What a filter knows of the whole picture while it runs on a part of it, so parts made apart fit together.
#[derive(Clone, Debug, Default)]
pub struct Whole {
    pub size: [i32; 2],
    pub colours: Vec<[u8; 3]>,
}

static FILTERS: std::sync::OnceLock<Filters> = std::sync::OnceLock::new();

/// Paint calls this once; without it a filter brush paints nothing.
pub fn set_filters(f: Filters) {
    let _ = FILTERS.set(f);
}

pub fn filters() -> Option<&'static Filters> {
    FILTERS.get()
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/engines/tests.rs"]
mod tests;
