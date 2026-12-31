//! The nodes that give a picture other colours: a palette's, in one of several ways, or the mood of another picture.
use super::super::ops::{self, Img, bayer_t};
use super::super::slots::Slots;
use super::masks::Mask;
use super::telling::light;
use crate::util::color::{apart, luma, main_colours_by_share};
use rayon::prelude::*;
use std::sync::Arc;

/// Work is shared out in pieces no smaller than this many pixels.
const PIECE: usize = 4096;
/// The most inks a picture is split into: `specs` has a dot for each.
pub(super) const INKS: usize = 8;
/// Colours that spread less than this are one even colour, which nothing is stretched from.
const EVEN: f32 = 1e-3;

/// How a Recolour node goes from the colours of its picture to those of the palette, as its setting lists them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Nearest,
    ByLight,
    InOrder,
    Mood,
}

pub(super) const WAYS: [Way; 4] = [Way::Nearest, Way::ByLight, Way::InOrder, Way::Mood];

pub(super) fn recolour(img: &mut Img, palette: &[[u8; 3]], way: Way) {
    if palette.is_empty() {
        return;
    }
    match way {
        Way::Nearest => ops::quantize_palette(img, palette),
        Way::ByLight => {
            let mut ordered = palette.to_vec();
            ordered.sort_by(|a, b| light(*a).total_cmp(&light(*b)));
            each(img, |c| {
                let at = (light(c) * ordered.len() as f32) as usize;
                ordered[at.min(ordered.len() - 1)]
            });
        }
        Way::InOrder => {
            // Its first colour becomes the palette's first and so on.
            let own: Vec<[u8; 3]> = main_colours_by_share(&img.d, palette.len()).into_iter().map(|c| c.0).collect();
            swap(img, &own, palette);
        }
        Way::Mood => {
            let to = Mood::of(palette.iter().map(|c| (*c, 1.0)));
            moved(img, &to);
        }
    }
}

/// Each colour of `own` becomes the one at its place in `to`; what a pixel is lighter or darker by stays.
pub(super) fn swap(img: &mut Img, own: &[[u8; 3]], to: &[[u8; 3]]) {
    let places = own.len().min(to.len());
    each(img, |c| {
        let near = (0..places).min_by(|a, b| apart(own[*a], c).total_cmp(&apart(own[*b], c)));
        near.map_or(c, |n| [0, 1, 2].map(|k| (i32::from(c[k]) + i32::from(to[n][k]) - i32::from(own[n][k])).clamp(0, 255) as u8))
    });
}

fn each(img: &mut Img, f: impl Fn([u8; 3]) -> [u8; 3] + Sync) {
    img.d.par_chunks_exact_mut(4).with_min_len(PIECE).for_each(|p| {
        let c = f([p[0], p[1], p[2]]);
        p[..3].copy_from_slice(&c);
    });
}

/// How light the colours of a picture are, which way they lean and how far they spread: the mean and the spread of
/// lightness and of red and blue against it (after Reinhard and others, "Color Transfer between Images", 2001).
#[derive(Clone, Copy, Debug)]
pub(super) struct Mood {
    mean: [f32; 3],
    spread: [f32; 3],
}

/// Lightness, then red and blue against it.
fn leaning(c: [f32; 3]) -> [f32; 3] {
    let l = luma(c);
    [l, c[0] - l, c[2] - l]
}

fn straight([l, r, b]: [f32; 3]) -> [f32; 3] {
    // `luma` is a sum of parts of the three, so green is what is left of it.
    let [pr, pg, pb] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(luma);
    let (r, b) = (r + l, b + l);
    [r, (l - pr * r - pb * b) / pg, b]
}

impl Mood {
    fn of(colours: impl Iterator<Item = ([u8; 3], f32)>) -> Mood {
        let (mut sum, mut squares, mut all) = ([0f64; 3], [0f64; 3], 0f64);
        for (c, share) in colours {
            let v = leaning(c.map(|v| f32::from(v) / 255.0)).map(f64::from);
            let share = f64::from(share);
            for k in 0..3 {
                sum[k] += v[k] * share;
                squares[k] += v[k] * v[k] * share;
            }
            all += share;
        }
        let all = all.max(f64::EPSILON);
        let mean = sum.map(|s| s / all);
        let spread = [0, 1, 2].map(|k| (squares[k] / all - mean[k] * mean[k]).max(0.0).sqrt() as f32);
        Mood { mean: mean.map(|m| m as f32), spread }
    }
    pub(super) fn of_picture(img: &Img) -> Mood {
        Mood::of(img.d.chunks_exact(4).map(|p| ([p[0], p[1], p[2]], f32::from(p[3]) / 255.0)))
    }
}

/// Gives a picture the mood of `other`, unless there is nothing on that.
pub(super) fn mood(img: &mut Img, other: &Img) {
    if other.d.chunks_exact(4).any(|p| p[3] > 0) {
        moved(img, &Mood::of_picture(other));
    }
}
fn moved(img: &mut Img, to: &Mood) {
    let from = Mood::of_picture(img);
    let by = [0, 1, 2].map(|k| if from.spread[k] < EVEN { 1.0 } else { to.spread[k] / from.spread[k] });
    each(img, |c| {
        let v = leaning(c.map(|v| f32::from(v) / 255.0));
        straight([0, 1, 2].map(|k| (v[k] - from.mean[k]) * by[k] + to.mean[k])).map(crate::util::color::to_byte)
    });
}

/// The picture in only the colours of `palette`; `dither` (0 to 1) mixes them in a fine pattern where it has others. Each
/// pixel goes to the slot that began nearest to it, so a slot whose colour is changed takes its pixels along.
pub(super) fn index(img: &mut Img, palette: &Slots, dither: f32) {
    if dither > 0.0 && !palette.colours.is_empty() {
        // As far as two colours of an even palette of this size are from each other.
        let step = 255.0 / (palette.colours.len() as f32).cbrt() * dither;
        let w = img.w.max(1) as usize;
        img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let t = (bayer_t(x as i32, y as i32) - 0.5) * step;
                for v in &mut p[..3] {
                    *v = (f32::from(*v) + t).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    }
    palette.index(img);
}

/// Where each ink prints: every pixel goes to the ink nearest to it.
pub(super) fn split(img: &Img, inks: &[[u8; 3]]) -> Vec<Mask> {
    let mut flat = Img { w: img.w, h: img.h, d: img.d.clone() };
    ops::quantize_palette(&mut flat, inks);
    let of = |ink: &[u8; 3]| {
        let one = |p: &[u8]| if p[..3] == ink[..] { p[3] } else { 0 };
        Mask { w: img.w, h: img.h, d: Arc::new(flat.d.par_chunks_exact(4).with_min_len(PIECE).map(one).collect()) }
    };
    inks.iter().map(of).collect()
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/colours/tests.rs"]
mod tests;
