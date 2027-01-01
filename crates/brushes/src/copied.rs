//! The picture that a stamp reads, copied out of the stroke.

use rayon::prelude::*;

use crate::lay::Shown;

thread_local! {
    static SPARE: std::cell::RefCell<Vec<Vec<[f32; 4]>>> = const { std::cell::RefCell::new(vec![]) };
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
    pub size: (usize, usize),
    pub at: (usize, usize),
    pub across: usize,
    /// Row after row. Below 0 alpha (`GAP`) where the stroke may not paint.
    pub px: Vec<[f32; 4]>,
    pub gaps: bool,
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

/// How many are kept: the lifted picture and what a stamp reads of it.
const SPARES: usize = 2;

/// Gives back the memory kept for the next stamps: a stroke is over.
pub fn drop_spares() {
    SPARE.with_borrow_mut(Vec::clear);
}

/// `down` rows of `across` pixels made by `fill` (row number, row, which holds anything before), on every core when there
/// are many, and whether any row answered true.
fn by_row(across: usize, down: usize, fill: impl Fn(usize, &mut [[f32; 4]]) -> bool + Sync) -> (Vec<[f32; 4]>, bool) {
    let mut px = SPARE.with_borrow_mut(Vec::pop).unwrap_or_default();
    px.resize(across * down, Copied::GAP);
    let any = if px.len() < PARALLEL_READS {
        px.chunks_mut(across).enumerate().fold(false, |any, (row, line)| fill(row, line) | any)
    } else {
        px.par_chunks_mut(across).enumerate().map(|(row, line)| fill(row, line)).reduce(|| false, |a, b| a | b)
    };
    (px, any)
}
