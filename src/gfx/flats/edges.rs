//! From colours at the size of the work to colours at the picture's size, with smooth edges where there is no line.
use super::BACKGROUND;
use super::lines::Lines;
use crate::gfx::box_blur;
use rayon::prelude::*;

/// Three box blurs that come close to a Gaussian of 4 pixels, and how far they reach.
const SOFT: [usize; 3] = [4, 3, 4];
const SOFT_REACH: usize = 12;
/// Edges this close to a line follow the line and are left alone.
const AT_LINE: f32 = 3.0;
/// How far, in pixels of the work, an enlarged edge looks around itself.
const LOOK: isize = 2;

/// Smooths the edges in the open: each pixel there takes the colour that fills most of what is around it.
pub(super) fn smooth(lines: &Lines, small: Vec<u8>, colours: usize) -> Vec<u8> {
    let (w, h) = (lines.w, lines.h);
    // The box around each colour, a blur's reach wider.
    let mut boxes = vec![(w, h, 0, 0); colours + 1];
    for (i, c) in small.iter().enumerate() {
        let b = &mut boxes[*c as usize];
        *b = (b.0.min(i % w), b.1.min(i / w), b.2.max(i % w + 1), b.3.max(i / w + 1));
    }
    let shares: Vec<_> = boxes
        .into_par_iter()
        .enumerate()
        .filter(|(_, b)| b.0 < b.2)
        .map(|(c, b)| {
            let (x0, y0) = (b.0.saturating_sub(SOFT_REACH), b.1.saturating_sub(SOFT_REACH));
            let (x1, y1) = ((b.2 + SOFT_REACH).min(w), (b.3 + SOFT_REACH).min(h));
            let rows = small.chunks(w).skip(y0).take(y1 - y0);
            let mut share: Vec<f32> = rows.flat_map(|r| r[x0..x1].iter().map(|v| (*v as usize == c) as u8 as f32)).collect();
            box_blur::blur::<1>(&mut share, x1 - x0, y1 - y0, &SOFT, box_blur::Edge::Repeat);
            (c as u8, (x0, y0, x1, y1), share)
        })
        .collect();
    let mut out = small.clone();
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let mut best = vec![0.0f32; w];
        for (c, (x0, y0, x1, _), share) in shares.iter().filter(|(_, b, _)| (b.1..b.3).contains(&y)) {
            let from = &share[(y - y0) * (x1 - x0)..][..x1 - x0];
            for (x, s) in (*x0..*x1).zip(from) {
                if lines.room[y * w + x] > AT_LINE && *s > best[x] {
                    best[x] = *s;
                    row[x] = *c;
                }
            }
        }
    });
    out
}

/// The colours at the picture's own size, as the caller's numbers.
pub(super) fn enlarge(lines: &Lines, small: &[u8], colours: &[u8]) -> Vec<u8> {
    let (w, h) = (lines.w, lines.h);
    let name = |c: u8| if c == BACKGROUND { BACKGROUND } else { colours[c as usize - 1] };
    let around = |x: usize, y: usize| {
        let near = |v: usize, max: usize| (-LOOK..=LOOK).map(move |d| (v as isize + d).clamp(0, max as isize - 1) as usize);
        near(y, h).flat_map(move |ny| near(x, w).map(move |nx| (nx, ny)))
    };
    // Far from an edge there is nothing to weigh.
    let mut plain = vec![false; w * h];
    plain.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            *o = around(x, y).all(|(nx, ny)| small[ny * w + nx] == small[y * w + x]);
        }
    });
    let mut out = vec![BACKGROUND; lines.full_w * lines.full_h];
    let (sx, sy) = (w as f32 / lines.full_w as f32, h as f32 / lines.full_h as f32);
    out.par_chunks_mut(lines.full_w).enumerate().for_each(|(fy, row)| {
        let mut weights: Vec<(u8, f32)> = Vec::with_capacity(4);
        let at_y = (fy as f32 + 0.5) * sy - 0.5;
        let y = (at_y.round().max(0.0) as usize).min(h - 1);
        for (fx, o) in row.iter_mut().enumerate() {
            let at_x = (fx as f32 + 0.5) * sx - 0.5;
            let x = (at_x.round().max(0.0) as usize).min(w - 1);
            if plain[y * w + x] {
                *o = name(small[y * w + x]);
                continue;
            }
            // Few colours meet at one place: a short list is quicker than a table.
            weights.clear();
            for (nx, ny) in around(x, y) {
                let (dx, dy) = (nx as f32 - at_x, ny as f32 - at_y);
                let weight = (-(dx * dx + dy * dy) / 2.0).exp();
                let c = small[ny * w + nx];
                match weights.iter_mut().find(|e| e.0 == c) {
                    Some(e) => e.1 += weight,
                    None => weights.push((c, weight)),
                }
            }
            *o = weights.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(BACKGROUND, |e| name(e.0));
        }
    });
    out
}
