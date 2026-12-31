//! Flat colours: the rough strokes of one picture fill the shapes that the lines of another draw (`gfx::flats`).
use super::super::ops::Img;
use crate::gfx::flats::{BACKGROUND, Lines, NONE};
use std::collections::HashMap;
use std::sync::Arc;

/// The line art as last read, and the version of the picture it is of.
pub type Read = (u64, Arc<Lines>);

/// The colours that can have a dot of their own.
pub(super) const INKS: usize = 32;

/// How many pixels of a colour's strokes are kept to know them again.
const MARKS: usize = 256;

/// The strokes in the hints: a number for each pixel (`BACKGROUND`, `NONE`, or the place of its colour from 1).
pub(super) struct Strokes {
    size: (usize, usize),
    numbers: Vec<u8>,
}

/// Where the strokes of each dot of a node were when its colour was last there: some of their pixels.
#[derive(Clone, Default)]
pub struct Marks {
    size: (usize, usize),
    at: Vec<Vec<u32>>,
}

impl Marks {
    /// The colour that most of the marks of each dot have now.
    pub(super) fn now(&self, strokes: &Strokes, found: &[[u8; 3]]) -> Vec<Option<[u8; 3]>> {
        if self.size != strokes.size {
            return vec![];
        }
        let most = |marks: &Vec<u32>| {
            let mut counts = vec![0; found.len()];
            let numbers = marks.iter().filter_map(|at| strokes.numbers.get(*at as usize));
            numbers.filter_map(|n| usize::from(*n).checked_sub(1)).for_each(|n| {
                if let Some(count) = counts.get_mut(n) {
                    *count += 1;
                }
            });
            counts.iter().position(|count| count * 2 > marks.len()).map(|n| found[n])
        };
        self.at.iter().map(most).collect()
    }
    /// The marks of the colours in `table`. One that is not there keeps those it had, so it is known when it comes back
    /// in another colour.
    pub(super) fn read(&self, table: &[[u8; 3]], strokes: &Strokes, found: &[[u8; 3]]) -> Marks {
        let place = |n: &u8| usize::from(*n).checked_sub(1).filter(|n| *n < found.len());
        let mut counts = vec![0_usize; found.len()];
        strokes.numbers.iter().filter_map(place).for_each(|n| counts[n] += 1);
        let mut seen = vec![0_usize; found.len()];
        let mut marks: Vec<Vec<u32>> = vec![vec![]; found.len()];
        for (at, n) in strokes.numbers.iter().enumerate().filter_map(|(at, n)| Some((at, place(n)?))) {
            if seen[n].is_multiple_of(counts[n].div_ceil(MARKS)) {
                marks[n].push(at as u32);
            }
            seen[n] += 1;
        }
        let had = |n: usize| self.at.get(n).filter(|_| self.size == strokes.size).cloned().unwrap_or_default();
        let of = |(n, c)| found.iter().position(|f| f == c).map_or_else(|| had(n), |f| marks[f].clone());
        Marks { size: strokes.size, at: table.iter().enumerate().map(of).collect() }
    }
}

/// `old` with each colour that was changed in place: the marks of its strokes have another one `now`.
fn changed(old: &[[u8; 3]], now: &[Option<[u8; 3]>], found: &[[u8; 3]], wired: impl Fn(usize) -> bool) -> Vec<[u8; 3]> {
    let all = 0..old.len();
    let other = |n: usize| now.get(n).copied().flatten().filter(|c| *c != old[n]);
    // While a colour is still there it is only painted over in part, unless another dot has become it.
    let goes: Vec<Option<[u8; 3]>> = all
        .clone()
        .map(|n| other(n).filter(|_| !found.contains(&old[n]) || all.clone().any(|m| m != n && other(m) == Some(old[n]))))
        .collect();
    // Two that are one colour now: a dot with a wire has it, then the one that had it before.
    let first = |c: [u8; 3]| {
        let has = all.clone().filter(|m| goes[*m].unwrap_or(old[*m]) == c);
        has.max_by_key(|m| (wired(*m), goes[*m].is_none(), std::cmp::Reverse(*m)))
    };
    let mut table: Vec<Option<[u8; 3]>> = all.clone().map(|n| Some(goes[n].unwrap_or(old[n])).filter(|c| first(*c) == Some(n))).collect();
    // The others wait with a colour nobody has, their own if they can, so no two dots are ever the same one.
    for n in all.clone().filter(|n| table[*n].is_none()).collect::<Vec<_>>() {
        let own = std::iter::once(&old[n]).chain(old);
        table[n] = own.copied().find(|c| !table.contains(&Some(*c)));
    }
    table.into_iter().zip(old).map(|(c, old)| c.unwrap_or(*old)).collect()
}

/// Which colour each dot of a node stands for, so a wire stays on its colour: `old` as it was, `had` the colours of the
/// last answer, `found` those of this one and `now` what the strokes of each dot have become (`Marks::now`). `wired`
/// says whether a wire leaves the dot of a place in the list.
pub(super) fn slots(
    old: &[[u8; 3]],
    had: &[[u8; 3]],
    found: &[[u8; 3]],
    now: &[Option<[u8; 3]>],
    wired: impl Fn(usize) -> bool,
) -> Vec<[u8; 3]> {
    let mut table = changed(old, now, found, &wired);
    let mut new: Vec<[u8; 3]> = found.iter().filter(|c| !table.contains(c)).copied().collect();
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

/// The strokes in the hints for a picture `w` by `h`, and their colours by number from 1.
fn strokes(hints: &Img, (w, h): (usize, usize), white_empty: bool) -> (Strokes, Vec<[u8; 3]>) {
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
    (Strokes { size: (w, h), numbers: all.iter().map(number).collect() }, colours)
}

/// What came out of the lines and the strokes.
pub(super) struct Flat {
    pub img: Img,
    pub read: Read,
    /// The colours used, the most scribbled first.
    pub found: Vec<[u8; 3]>,
    pub strokes: Strokes,
}

/// The flat colours under the lines. The lines are read again only when
/// they are not those `read` is of.
pub(super) fn flat(lines: &Img, rev: u64, hints: &Img, white_empty: bool, read: Option<&Read>) -> Option<Flat> {
    let size = (lines.w as usize, lines.h as usize);
    let read = match read.filter(|r| r.0 == rev) {
        Some(r) => r.clone(),
        None => (rev, Arc::new(Lines::read(&lines.d, size.0, size.1, &|| false)?)),
    };
    let (strokes, found) = strokes(hints, size, white_empty);
    let numbers = read.1.colour(&strokes.numbers, &|| false)?;
    let colour = |n: &u8| match usize::from(*n).checked_sub(1).and_then(|n| found.get(n)) {
        Some([r, g, b]) => [*r, *g, *b, u8::MAX],
        None => [0; 4],
    };
    let img = Img { w: lines.w, h: lines.h, d: numbers.iter().flat_map(colour).collect() };
    Some(Flat { img, read, found, strokes })
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/flats/tests.rs"]
mod tests;
