//! The box blur by running sums, which costs the same at any radius. Two or three passes come close to a Gaussian.
use rayon::prelude::*;

/// What lies beyond the edge of a picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    /// The last pixel goes on, as for colours.
    Repeat,
    /// Nothing, so what touches the edge fades there, as for a mask.
    Empty,
}

/// Less than this is blurred on one thread: handing it out costs more.
const PARALLEL: usize = 64 * 1024;

/// Blurs `px`, `w` by `h` pixels of `N` numbers each, once in each direction for every radius of `radii`.
pub fn blur<const N: usize>(px: &mut Vec<f32>, w: usize, h: usize, radii: &[usize], edge: Edge) {
    if w * h == 0 || radii.iter().all(|r| *r == 0) {
        return;
    }
    let mut spare = vec![0.0; px.len()];
    for (across, down) in [(w, h), (h, w)] {
        for r in radii.iter().filter(|r| **r > 0) {
            let row = across * N;
            let lines = spare.chunks_mut(row).zip(px.chunks(row));
            if px.len() < PARALLEL {
                lines.for_each(|(out, src)| line::<N>(src, out, *r, edge));
            } else {
                spare.par_chunks_mut(row).zip(px.par_chunks(row)).for_each(|(out, src)| line::<N>(src, out, *r, edge));
            }
            std::mem::swap(px, &mut spare);
        }
        // The columns are blurred as rows of the picture on its side.
        turn::<N>(px, &mut spare, across, down);
        std::mem::swap(px, &mut spare);
    }
}

fn line<const N: usize>(src: &[f32], out: &mut [f32], r: usize, edge: Edge) {
    let (len, share) = (src.len() / N, 1.0 / (2 * r + 1) as f32);
    let at = |i: usize, k: usize| match edge {
        _ if i < len => src[i * N + k],
        Edge::Repeat => src[(len - 1) * N + k],
        Edge::Empty => 0.0,
    };
    let before = |k: usize| if edge == Edge::Repeat { src[k] } else { 0.0 };
    let mut sum: [f32; N] = std::array::from_fn(|k| (0..=r).map(|i| at(i, k)).sum::<f32>() + before(k) * r as f32);
    for x in 0..len {
        for k in 0..N {
            out[x * N + k] = sum[k] * share;
            sum[k] += at(x + r + 1, k) - if x >= r { at(x - r, k) } else { before(k) };
        }
    }
}

/// `src`, `w` by `h`, turned on its side into `out`, `h` by `w`.
fn turn<const N: usize>(src: &[f32], out: &mut [f32], w: usize, h: usize) {
    let column = |(x, out): (usize, &mut [f32])| {
        for y in 0..h {
            let from = (y * w + x) * N;
            out[y * N..(y + 1) * N].copy_from_slice(&src[from..from + N]);
        }
    };
    if src.len() < PARALLEL {
        out.chunks_mut(h * N).enumerate().for_each(column);
    } else {
        out.par_chunks_mut(h * N).enumerate().for_each(column);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/box_blur/tests.rs"]
mod tests;
