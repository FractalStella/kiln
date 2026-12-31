//! The paint of a sheet as a view shows it, for brushes that work on the paint that is there.
use super::{around, unweighed, weighed};
use glam::Vec2;
use rayon::prelude::*;

/// At most this many samples across a pixel of the view.
const MOST_SAMPLES: f32 = 8.0;
/// Neighbouring pixels further apart on the sheet than this, in texels, lie on both sides of a seam.
const SEAM: f32 = 64.0;

pub struct Seen {
    /// The paint in each pixel. Where the sheet does not show, the paint beside it goes on, so that a brush at the edge
    /// of the model takes up nothing see-through.
    pub px: Vec<u8>,
    /// Whether the sheet shows in each pixel.
    pub shows: Vec<bool>,
}

/// A picture as large as the sheet: its pixels and its size.
pub type Paint<'a> = (&'a [u8], (i32, i32));

/// `places` says which texel shows in each pixel of the view (`Look::places`).
pub fn seen((w, h): (i32, i32), places: &[Vec2], paint: Paint) -> Seen {
    let (w, h) = (w as usize, h as usize);
    let shows: Vec<bool> = places.iter().map(|p| p.is_finite()).collect();
    let mut px = vec![0; w * h * 4];
    px.par_chunks_exact_mut(4).enumerate().filter(|(k, _)| shows[*k]).for_each(|(k, px)| {
        let (x, y) = (k % w, k / w);
        let step = |before: Option<usize>, after: Option<usize>| {
            let steps = [after.map(|n| places[n] - places[k]), before.map(|n| places[k] - places[n])];
            steps.into_iter().flatten().find(|s| s.is_finite() && s.length() < SEAM).unwrap_or(Vec2::ZERO)
        };
        let across = step((x > 0).then(|| k - 1), (x + 1 < w).then(|| k + 1));
        let down = step((y > 0).then(|| k - w), (y + 1 < h).then(|| k + w));
        px.copy_from_slice(&mean(paint, places[k], across, down));
    });
    if shows.contains(&false) {
        go_on(&mut px, &shows, w);
    }
    Seen { px, shows }
}

/// The mean of all that a pixel covers: its middle is at `at`, and the next ones lie `across` and `down` from there.
fn mean((px, (w, h)): Paint, at: Vec2, across: Vec2, down: Vec2) -> [u8; 4] {
    let samples = |step: Vec2| step.abs().max_element().ceil().clamp(1.0, MOST_SAMPLES) as usize;
    let (nx, ny) = (samples(across), samples(down));
    let part = |k: usize, n: usize| (k as f32 + 0.5) / n as f32 - 0.5;
    let mut sum = [0.0; 4];
    for (i, j) in (0..ny).flat_map(|j| (0..nx).map(move |i| (i, j))) {
        for (x, y, share) in around(at + across * part(i, nx) + down * part(j, ny)) {
            let i = (y.rem_euclid(h) * w + x.rem_euclid(w)) as usize * 4;
            let c = weighed([px[i], px[i + 1], px[i + 2], px[i + 3]]);
            (0..4).for_each(|k| sum[k] += c[k] * share);
        }
    }
    unweighed(sum.map(|v| v / (nx * ny) as f32))
}

/// Gives the pixels where nothing shows the mean of the nearest that do, from smaller and smaller copies.
fn go_on(px: &mut [u8], shows: &[bool], w: usize) {
    let first = |k: usize| shows[k].then(|| weighed([px[k * 4], px[k * 4 + 1], px[k * 4 + 2], px[k * 4 + 3]]));
    let mut copies = vec![half(first, (w, shows.len() / w))];
    while let Some((last, size)) = copies.last().filter(|(_, size)| size.0 * size.1 > 1) {
        let next = half(|k| last[k], *size);
        copies.push(next);
    }
    for n in (1..copies.len()).rev() {
        let (finer, coarser) = copies.split_at_mut(n);
        let ((finer, size), (coarser, across)) = (&mut finer[n - 1], (&coarser[0].0, coarser[0].1.0));
        finer.par_iter_mut().enumerate().for_each(|(k, c)| *c = c.or(coarser[k / size.0 / 2 * across + k % size.0 / 2]));
    }
    let (copy, size) = &copies[0];
    px.par_chunks_exact_mut(4).enumerate().filter(|(k, _)| !shows[*k]).for_each(|(k, px)| {
        px.copy_from_slice(&copy[k / w / 2 * size.0 + k % w / 2].map_or([0; 4], unweighed));
    });
}
type Copy = (Vec<Option<[f32; 4]>>, (usize, usize));
fn half(of: impl Fn(usize) -> Option<[f32; 4]> + Sync, (w, h): (usize, usize)) -> Copy {
    let (across, down) = (w.div_ceil(2), h.div_ceil(2));
    let one = |k: usize| {
        let (x, y) = (k % across * 2, k / across * 2);
        let four = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
        let (mut sum, mut met) = ([0.0; 4], 0.0);
        for c in four.into_iter().filter(|(x, y)| *x < w && *y < h).filter_map(|(x, y)| of(y * w + x)) {
            (0..4).for_each(|k| sum[k] += c[k]);
            met += 1.0;
        }
        (met > 0.0).then(|| sum.map(|v| v / met))
    };
    ((0..across * down).into_par_iter().map(one).collect(), (across, down))
}
