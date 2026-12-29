//! Flat colours: the rough strokes of one picture fill the shapes that the lines of another draw (`gfx::flats`).
use super::super::ops::Img;
use crate::gfx::flats::{BACKGROUND, Lines, NONE};
use std::collections::HashMap;
use std::sync::Arc;

/// The line art as last read, and the version of the picture it is of.
pub type Read = (u64, Arc<Lines>);

/// The colours that can have a dot of their own.
pub(super) const INKS: usize = 32;

/// Which colour each dot of a node stands for, so a wire stays on its colour: `old` as it was, `had` the colours of the
/// last answer and `found` those of this one. `wired` says whether a wire leaves the dot of a place in the list.
pub(super) fn slots(old: &[[u8; 3]], had: &[[u8; 3]], found: &[[u8; 3]], wired: impl Fn(usize) -> bool) -> Vec<[u8; 3]> {
    let mut table = old.to_vec();
    let mut new: Vec<[u8; 3]> = found.iter().filter(|c| !old.contains(c)).copied().collect();
    // A colour that moved a little is the same one.
    new.retain(|c| match table.iter_mut().find(|o| !found.contains(o) && near(o, c)) {
        Some(o) => {
            *o = *c;
            false
        }
        None => true,
    });
    // One colour gone and one come at once is that colour changed.
    let gone: Vec<usize> = (0..table.len()).filter(|&n| had.contains(&table[n]) && !found.contains(&table[n])).collect();
    if let ([n], [c]) = (gone.as_slice(), new.as_slice()) {
        table[*n] = *c;
        new.clear();
    }
    for c in new {
        match (0..table.len()).find(|&n| !found.contains(&table[n]) && !wired(n)) {
            Some(n) => table[n] = c,
            None if table.len() < INKS => table.push(c),
            None => {}
        }
    }
    while table.last().is_some_and(|c| !found.contains(c) && !wired(table.len() - 1)) {
        table.pop();
    }
    table
}

/// The part of the flat colours that is `colour`, the rest clear.
pub(super) fn only(flat: &Img, [r, g, b]: [u8; 3]) -> Img {
    let own = [r, g, b, u8::MAX];
    let d = flat.d.chunks_exact(4).flat_map(|p| if p == own { own } else { [0; 4] }).collect();
    Img { w: flat.w, h: flat.h, d }
}

fn near(a: &[u8; 3], b: &[u8; 3]) -> bool {
    (0..3).map(|k| u16::from(a[k].abs_diff(b[k]))).sum::<u16>() < NEAR
}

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

/// The flat colours under the lines and the colours used, the most scribbled first. The lines are read again only when
/// they are not those `read` is of.
pub(super) fn flat(lines: &Img, rev: u64, hints: &Img, white_empty: bool, read: Option<&Read>) -> Option<(Img, Read, Vec<[u8; 3]>)> {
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
    Some((Img { w: lines.w, h: lines.h, d: numbers.iter().flat_map(colour).collect() }, read, colours))
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/flats/tests.rs"]
mod tests;
