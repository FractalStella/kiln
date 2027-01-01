//! How far each pixel is from the nearest one that is marked: outlines, glows and growing a selection are made from it.

use rayon::prelude::*;

/// The squared distance where no pixel is marked: finite, so the sums below stay exact.
const FAR: f64 = 1e12;

/// The nearest marked pixel to one pixel: where it is and its squared distance (`FAR` when there is none).
#[derive(Clone, Copy, Default)]
pub struct Near {
    pub d: f64,
    pub x: usize,
    pub y: usize,
}

/// The scratch space of one line of the distance transform.
struct Line {
    f: Vec<f64>,
    d: Vec<f64>,
    near: Vec<usize>,
    v: Vec<usize>,
    z: Vec<f64>,
}

impl Line {
    /// For lines of `n` pixels.
    fn new(n: usize) -> Self {
        Line { f: vec![0.0; n], d: vec![0.0; n], near: vec![0; n], v: vec![0; n], z: vec![0.0; n + 1] }
    }
    /// `d` = for each cell, the least (q - p)² + f(p), the lower envelope of parabolas, and `near` that p.
    fn run(&mut self) {
        let Line { f, d, near, v, z } = self;
        let mut k = 0;
        v[0] = 0;
        z[0] = f64::NEG_INFINITY;
        z[1] = f64::INFINITY;
        for q in 1..f.len() {
            let qf = q as f64;
            let mut s;
            loop {
                let p = v[k] as f64;
                s = ((f[q] + qf * qf) - (f[v[k]] + p * p)) / (2.0 * (qf - p));
                if s > z[k] || k == 0 {
                    break;
                }
                k -= 1;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f64::INFINITY;
        }
        k = 0;
        for q in 0..f.len() {
            let qf = q as f64;
            while z[k + 1] < qf {
                k += 1;
            }
            let p = v[k] as f64;
            d[q] = (qf - p) * (qf - p) + f[v[k]];
            near[q] = v[k];
        }
    }
}

/// The exact nearest cell where `mark(x, y)` holds, for every cell of a `w` by `h` grid (Felzenszwalb and
/// Huttenlocher, "Distance Transforms of Sampled Functions": two passes, linear in the cells, run in parallel). Each
/// row goes to `row(y, nearest, out)`, which fills that row of the returned grid.
pub fn nearest<T: Send + Clone + Default>(
    w: usize,
    h: usize,
    mark: impl Fn(usize, usize) -> bool + Sync,
    row: impl Fn(usize, &[Near], &mut [T]) + Sync,
) -> Vec<T> {
    if w == 0 || h == 0 {
        return vec![];
    }
    // For each column, the row of the nearest marked cell in it.
    let cols: Vec<Option<Vec<u32>>> = (0..w)
        .into_par_iter()
        .map_init(
            || Line::new(h),
            |l, x| {
                let mut any = false;
                for (y, f) in l.f.iter_mut().enumerate() {
                    let on = mark(x, y);
                    any |= on;
                    *f = if on { 0.0 } else { FAR };
                }
                any.then(|| {
                    l.run();
                    l.near.iter().map(|y| *y as u32).collect()
                })
            },
        )
        .collect();
    let mut out = vec![T::default(); w * h];
    out.par_chunks_mut(w).enumerate().for_each_init(
        || (Line::new(w), vec![Near::default(); w]),
        |(l, line), (y, o)| {
            for (f, col) in l.f.iter_mut().zip(&cols) {
                *f = col.as_ref().map_or(FAR, |c| (y as f64 - c[y] as f64).powi(2));
            }
            l.run();
            for (x, n) in line.iter_mut().enumerate() {
                let at = l.near[x];
                *n = Near { d: l.d[x].min(FAR), x: at, y: cols[at].as_ref().map_or(0, |c| c[y] as usize) };
            }
            row(y, line, o);
        },
    );
    out
}
