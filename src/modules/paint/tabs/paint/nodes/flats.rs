//! Flat colours: the rough strokes of one picture fill the shapes that the lines of another draw (`gfx::flats`).
use super::super::ops::Img;
use crate::gfx::flats::{BACKGROUND, Lines, NONE};
use std::collections::HashMap;
use std::sync::Arc;

/// The line art as last read, and the version of the picture it is of.
pub type Read = (u64, Arc<Lines>);

/// Paint thinner than this is the soft rim of a stroke.
const SOLID: u8 = 200;
/// A colour is one of the strokes' from so many pixels on; what is closer to another one than this counts as that.
const PIXELS: usize = 12;
const NEAR: u16 = 40;
/// With no more than this part of the hints clear, their most common colour is the paper.
const CLEAR: f32 = 0.01;

/// The strokes in the hints: a number for each pixel of a picture `w` by `h`, and the colours by number from 1.
fn strokes(hints: &Img, (w, h): (usize, usize), white_empty: bool) -> (Vec<u8>, Vec<[u8; 3]>) {
    let (hw, hh) = (hints.w.max(1) as usize, hints.h.max(1) as usize);
    let read = |i: usize| {
        let (x, y) = (i % w * hw / w, i / w * hh / h);
        hints.d.get((y * hw + x) * 4..).and_then(|p| p.first_chunk::<4>()).filter(|p| p[3] >= SOLID).map(|p| [p[0], p[1], p[2]])
    };
    let all: Vec<Option<[u8; 3]>> = (0..w * h).map(read).collect();
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    all.iter().flatten().for_each(|c| *counts.entry(*c).or_default() += 1);
    let mut counts: Vec<([u8; 3], usize)> = counts.into_iter().filter(|c| c.1 >= PIXELS).collect();
    counts.sort_by_key(|(c, n)| (usize::MAX - n, *c));
    let near = |a: &[u8; 3], b: &[u8; 3]| (0..3).map(|k| u16::from(a[k].abs_diff(b[k]))).sum::<u16>() < NEAR;
    let clear = all.iter().filter(|c| c.is_none()).count();
    let paper = (clear as f32 <= all.len() as f32 * CLEAR).then(|| counts.first().map(|c| c.0)).flatten();
    let mut colours: Vec<[u8; 3]> = vec![];
    for (c, _) in counts {
        let white = white_empty && near(&c, &[u8::MAX; 3]);
        if colours.len() + 1 < usize::from(NONE) && !white && paper.is_none_or(|p| !near(&p, &c)) && !colours.iter().any(|o| near(o, &c)) {
            colours.push(c);
        }
    }
    let number = |c: &Option<[u8; 3]>| {
        let Some(c) = c.filter(|c| paper.is_none_or(|p| !near(&p, c))) else { return NONE };
        if white_empty && near(&c, &[u8::MAX; 3]) {
            return BACKGROUND;
        }
        colours.iter().position(|o| near(o, &c)).map_or(NONE, |n| n as u8 + 1)
    };
    (all.iter().map(number).collect(), colours)
}

/// The flat colours under the lines, which are read again only when they are not those `read` is of.
pub(super) fn flat(lines: &Img, rev: u64, hints: &Img, white_empty: bool, read: Option<&Read>) -> Option<(Img, Read)> {
    let size = (lines.w as usize, lines.h as usize);
    let read = match read.filter(|r| r.0 == rev) {
        Some(r) => r.clone(),
        None => (rev, Arc::new(Lines::read(&lines.d, size.0, size.1, &|| false)?)),
    };
    let (strokes, colours) = strokes(hints, size, white_empty);
    let numbers = read.1.colour(&strokes, &|| false)?;
    let colour = |n: &u8| match usize::from(*n).checked_sub(1).and_then(|n| colours.get(n)) {
        Some([r, g, b]) => [*r, *g, *b, u8::MAX],
        None => [0; 4],
    };
    Some((Img { w: lines.w, h: lines.h, d: numbers.iter().flat_map(colour).collect() }, read))
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/flats/tests.rs"]
mod tests;
