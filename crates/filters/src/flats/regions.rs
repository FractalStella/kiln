//! Cuts the picture into small regions: water rises from the middle of every open place and from every stroke, and
//! where two waters meet is a border. They meet at the narrowest part of an opening, or on the darkest part of a line.
use super::NONE;
use super::lines::{Lines, Marks, pieces};
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The regions.
pub(super) struct Cells {
    /// The region of every pixel.
    pub(super) of: Vec<u32>,
    /// The stroke of every region (as in `Marks::at`), `NONE` without one.
    pub(super) mark: Vec<u8>,
    /// Whether most of the region's stroke was drawn on top of a line.
    pub(super) on_line: Vec<bool>,
}

/// Cuts the picture along its lines and round the strokes.
pub(super) fn cut(lines: &Lines, marks: &Marks) -> Cells {
    let (w, h) = (lines.w, lines.h);
    // Only the places a stroke crosses are flooded again, from their middles and the strokes in them.
    let mut crossed = vec![false; lines.middle_count + 1];
    for (m, r) in marks.at.iter().zip(&lines.places).filter(|(m, _)| **m != NONE) {
        crossed[*r as usize] |= *m != NONE;
    }
    let again = lines.places.par_iter().zip(&lines.middles).map(|(r, m)| if crossed[*r as usize] { *m } else { *r });
    let mut seed: Vec<u32> = again.collect();
    let mut mark = vec![NONE; lines.middle_count + 1];
    let first = mark.len();
    let (piece, count) = pieces(&marks.at, NONE, w, h);
    let (mut size, mut inked) = (vec![0u32; count], vec![0u32; count]);
    mark.resize(first + count, NONE);
    for (i, p) in piece.iter().enumerate().filter(|(_, p)| **p > 0) {
        let p = *p as usize - 1;
        seed[i] = (first + p) as u32;
        mark[first + p] = marks.at[i];
        size[p] += 1;
        inked[p] += lines.ink[i] as u32;
    }
    let mut on_line = vec![false; first];
    on_line.extend(size.iter().zip(&inked).map(|(size, inked)| inked * 2 > *size));

    let found: Vec<Vec<(u32, u32)>> = (crossed.par_iter().enumerate().filter(|(_, c)| **c))
        .map(|(r, _)| {
            let (x0, y0, x1, y1) = lines.boxes[r];
            let across = x1 - x0;
            let rows = |all: &[u32]| (y0..y1).flat_map(|y| all[y * w + x0..y * w + x1].to_vec()).collect::<Vec<u32>>();
            let (of, mut part) = (rows(&lines.places), rows(&seed));
            let full = |i: usize| (y0 + i / across) * w + x0 + i % across;
            flood(&mut part, across, y1 - y0, |i| (of[i] as usize == r).then(|| lines.level[full(i)]));
            (0..part.len()).filter(|i| of[*i] as usize == r).map(|i| (full(i) as u32, part[i])).collect()
        })
        .collect();
    found.into_iter().flatten().for_each(|(i, r)| seed[i as usize] = r);

    // Strokes can cover a middle: only regions that are left get a number.
    let mut number = vec![u32::MAX; mark.len()];
    let mut out = Cells { of: seed, mark: vec![], on_line: vec![] };
    for r in out.of.iter_mut() {
        let n = &mut number[*r as usize];
        if *n == u32::MAX {
            *n = out.mark.len() as u32;
            out.mark.push(mark[*r as usize]);
            out.on_line.push(on_line[*r as usize]);
        }
        *r = *n;
    }
    out
}

/// Gives every pixel without a region (0) the one whose water reaches it first, the oldest water first at one height.
/// `level` is the height the water must have to cover a pixel, `None` where it never goes.
pub(super) fn flood(seed: &mut [u32], w: usize, h: usize, level: impl Fn(usize) -> Option<u16>) {
    // The height above the age, so one number holds the order.
    let mut age = 0u64;
    let mut wait = |i: usize, height: u16| {
        age += 1;
        Reverse(((height as u64) << 48 | age, i as u32))
    };
    let starts = seed.iter().enumerate().filter(|(_, s)| **s != 0).filter_map(|(i, _)| Some(wait(i, level(i)?)));
    let mut waiting: BinaryHeap<_> = starts.collect::<Vec<_>>().into();
    while let Some(Reverse((_, i))) = waiting.pop() {
        let i = i as usize;
        let (x, y) = (i % w, i / w);
        let beside = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for n in beside.into_iter().flatten() {
            if seed[n] != 0 {
                continue;
            }
            if let Some(height) = level(n) {
                seed[n] = seed[i];
                waiting.push(wait(n, height));
            }
        }
    }
}
