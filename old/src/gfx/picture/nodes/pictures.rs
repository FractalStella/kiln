//! The nodes that make a picture or put one right: patterns out of nothing, clean lines from a scan, a picture bent by
//! another one, and tidy pixel art. Filling a hole is in repair.rs.
use super::super::adjust::luma;
use super::super::lasso;
use super::super::ops::{Img, smooth};
use crate::gfx::brush::tips::{cells, fbm, hash};
use rayon::prelude::*;
use std::f32::consts::TAU;

/// How far below white the paper of a scan goes over into its lines, as a part of the way to black.
const INK_FADE: f32 = 0.35;

/// The lines of a scan or a photo of a drawing on nothing: what is lighter than `white` (0 to 1) is paper and goes.
/// `drop_colour` leaves out what has a colour, as blue pencil, and makes the rest black.
pub(super) fn clean_lines(img: &mut Img, white: f32, drop_colour: bool) {
    let black = white * (1.0 - INK_FADE);
    img.d.par_chunks_exact_mut(4).with_min_len(PIECE).for_each(|p| {
        let a = f32::from(p[3]) / 255.0;
        // On white, where the picture is clear.
        let on = [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0 * a + 1.0 - a);
        // A coloured line is light in one channel, and grey or black in none.
        let light = if drop_colour { on[0].max(on[1]).max(on[2]) } else { luma(&on.map(|v| (v * 255.0) as u8)) };
        let cover = 1.0 - smooth(black.min(white - 0.01), white, light);
        let own = |v: f32| if drop_colour || cover <= 0.0 { 0.0 } else { ((v - (1.0 - cover)) / cover).clamp(0.0, 1.0) };
        let c = on.map(|v| (own(v) * 255.0).round() as u8);
        p.copy_from_slice(&[c[0], c[1], c[2], (cover * 255.0).round() as u8]);
    });
}

/// The eight pixels round one, in a circle from the upper left.
const ROUND: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
/// A pixel is stray when at least this many of the eight round it have one other colour, and none its own.
const ALIKE: usize = 5;

/// Tidies pixel art: single pixels in a patch of one colour go, and so do the corners that make a one pixel line look
/// two wide.
pub(super) fn tidy_pixels(img: &mut Img, stray: bool, corners: bool) {
    let (w, h) = (img.w, img.h);
    let read = |d: &[u8], x: i32, y: i32| -> Option<[u8; 4]> {
        let on = x >= 0 && y >= 0 && x < w && y < h;
        on.then(|| d[((y * w + x) * 4) as usize..].first_chunk::<4>().copied()).flatten()
    };
    let round = |d: &[u8], x: i32, y: i32| ROUND.map(|(dx, dy)| read(d, x + dx, y + dy));
    if stray {
        let src = img.d.clone();
        img.d.par_chunks_mut(w.max(1) as usize * 4).enumerate().for_each(|(y, row)| {
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let near = round(&src, x as i32, y as i32);
                let own: [u8; 4] = [p[0], p[1], p[2], p[3]];
                if near.contains(&Some(own)) {
                    continue;
                }
                let most = near.iter().flatten().find(|c| near.iter().filter(|n| **n == Some(**c)).count() >= ALIKE);
                if let Some(c) = most {
                    p.copy_from_slice(c);
                }
            }
        });
    }
    if corners {
        // One after the other: with a corner gone, the pixels beside it may be needed.
        for y in 0..h {
            for x in 0..w {
                let Some(own) = read(&img.d, x, y) else { continue };
                let near = round(&img.d, x, y);
                let same = |n: usize| near[n % 8] == Some(own);
                // Two sides that meet here have the line; the other two, and the diagonals in and out of the bend, do not.
                let corner = [1, 3, 5, 7]
                    .into_iter()
                    .find(|n| same(*n) && same(n + 2) && !same(n + 1) && !same(n + 4) && !same(n + 6) && !same(n + 5));
                // The colour from outside the bend, or the line would close up where it turns.
                if let Some(c) = corner.and_then(|n| near[(n + 5) % 8].or(near[(n + 4) % 8])) {
                    let i = ((y * w + x) * 4) as usize;
                    img.d[i..i + 4].copy_from_slice(&c);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/nodes/pictures/tests.rs"]
mod tests;
