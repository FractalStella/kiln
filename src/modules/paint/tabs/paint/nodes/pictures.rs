//! The nodes that make a picture or put one right: patterns out of nothing, clean lines from a scan, a picture bent by
//! another one, and tidy pixel art. Filling a hole is in repair.rs.
use super::super::adjust::luma;
use super::super::lasso;
use super::super::ops::{Img, smooth};
use crate::gfx::brush::tips::{cells, fbm, hash};
use rayon::prelude::*;
use std::f32::consts::TAU;

/// What a Generate node draws, in the order its setting lists them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern {
    Clouds,
    Paper,
    Cells,
    Waves,
    SpeedLines,
    FocusLines,
}

pub(super) const PATTERNS: [Pattern; 6] =
    [Pattern::Clouds, Pattern::Paper, Pattern::Cells, Pattern::Waves, Pattern::SpeedLines, Pattern::FocusLines];

/// The noise starts again after so many of its own cells: past the edge of any canvas.
const FAR: i32 = 1 << 14;
/// How far clouds and cells are pulled apart into dark and light.
const CLOUD_CONTRAST: f32 = 2.2;
const CELL_CONTRAST: f32 = 1.6;
/// How light paper is where it is flat, and how much its fibres show.
const PAPER_LIGHT: f32 = 0.92;
const PAPER_ROUGH: f32 = 1.2;
/// Pixels worked on in one go.
const PIECE: usize = 4096;
/// The lines of speed and focus lines are as wide as this part of the size at most, and this share of them is there.
const LINE_PART: f32 = 0.125;
const LINES_THERE: f32 = 0.6;

fn grey(v: f32) -> [u8; 4] {
    let v = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [v, v, v, 255]
}

fn ink(cover: f32) -> [u8; 4] {
    [0, 0, 0, (cover.clamp(0.0, 1.0) * 255.0).round() as u8]
}

/// A pattern `w` by `h` pixels: shades of grey, or for the lines black ink on nothing. `size` is about how large its
/// parts are in pixels, `seed` which one of its kind it is.
pub(super) fn generate(pattern: Pattern, (w, h): (i32, i32), size: f32, seed: u32) -> Img {
    let size = size.max(1.0);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let at = |x: f32, y: f32| -> [u8; 4] {
        let (u, v) = (x / size, y / size);
        match pattern {
            // The noise keeps near its middle, so it is stretched to go from black to white.
            Pattern::Clouds => grey((fbm(u, v, FAR, seed, 6) - 0.5) * CLOUD_CONTRAST + 0.5),
            Pattern::Paper => {
                let rough = |x: f32, y: f32| fbm(x / size * 8.0, y / size * 5.0, FAR, seed, 4);
                // Lit from the upper left.
                grey(PAPER_LIGHT + (rough(x, y) - rough(x + 1.0, y + 1.0)) * PAPER_ROUGH)
            }
            Pattern::Cells => {
                let (near, next, _) = cells(u, v, FAR, seed);
                grey((next - near) * CELL_CONTRAST)
            }
            Pattern::Waves => {
                let bent = (u * 0.4 * TAU).sin() * 0.2 + (fbm(u * 0.5, v * 0.5, FAR, seed, 3) - 0.5) * 0.8;
                grey(0.5 + 0.5 * ((v + bent) * TAU).sin())
            }
            Pattern::SpeedLines => {
                let wide = size * LINE_PART;
                ink(lines([y / wide, x / w.max(1) as f32], wide, 0.95, FAR, seed))
            }
            Pattern::FocusLines => {
                let (dx, dy) = ((x - cx) / cx, (y - cy) / cy);
                let out = dx.hypot(dy);
                let round = TAU * cx.max(cy);
                let count = (round / (size * LINE_PART)).max(8.0).round();
                let turn = (dy.atan2(dx) / TAU + 0.5) * count;
                // From the edge inwards, thinner towards the middle.
                let wide = round * out / count;
                ink(lines([turn, 1.0 - out / 1.42], wide, 0.6, count as i32, seed))
            }
        }
    };
    let mut img = Img::new(w, h);
    img.d.par_chunks_mut(w.max(1) as usize * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&at(x as f32 + 0.5, y as f32 + 0.5));
        }
    });
    img
}

/// How much of a pixel lines cover that lie side by side, one for each whole number of `at`, which are `wide` pixels
/// apart there. Each gets thinner to its end, somewhere between a quarter and `longest` of the way `along` (0 to 1). They
/// repeat after `count`.
fn lines([at, along]: [f32; 2], wide: f32, longest: f32, count: i32, seed: u32) -> f32 {
    let n = (at.floor() as i32).rem_euclid(count);
    if hash(n, 0, seed) > LINES_THERE {
        return 0.0;
    }
    let end = 0.25 + (longest - 0.25) * hash(n, 1, seed);
    let half = 0.5 * hash(n, 2, seed).max(0.2) * (1.0 - along / end);
    let off = (at.fract().abs() - 0.5).abs();
    if half <= 0.0 { 0.0 } else { ((half - off) * wide + 0.5).clamp(0.0, 1.0) }
}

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

/// The picture with every pixel read from up to `most` pixels away, as `by` says there: its red to the right, its green
/// down, middle grey from where it is. `by` is stretched over the picture.
pub(super) fn bend(img: &Img, by: &Img, most: f32) -> Img {
    let mut out = Img::new(img.w, img.h);
    let (sx, sy) = (by.w as f32 / img.w.max(1) as f32, by.h as f32 / img.h.max(1) as f32);
    out.d.par_chunks_mut(img.w.max(1) as usize * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            // Colour times alpha; what is clear moves nothing. At the edge the last pixel goes on.
            let b = lasso::sample(by, (x * sx).max(0.5).min(by.w as f32 - 0.5), (y * sy).max(0.5).min(by.h as f32 - 0.5), true);
            let off = |v: f32| if b[3] > 0.0 { (v / b[3] - 128.0) / 127.0 * b[3] / 255.0 * most } else { 0.0 };
            let s = lasso::sample(img, x + off(b[0]), y + off(b[1]), true);
            if s[3] > 0.0 {
                for k in 0..3 {
                    p[k] = (s[k] / s[3]).round().clamp(0.0, 255.0) as u8;
                }
                p[3] = s[3].round().clamp(0.0, 255.0) as u8;
            }
        }
    });
    out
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
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/pictures/tests.rs"]
mod tests;
