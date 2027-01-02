//! The regions as a net: which touch, what a border between two of them costs, how wide the opening between them is,
//! and how much each region looks like background.
use super::lines::{Lines, Marks};
use super::regions::Cells;
use super::{BACKGROUND, NONE};
use kiln_base::nearest;
use rayon::prelude::*;
use std::collections::HashMap;

/// A stroke on top of a line also speaks for what lies this near beside it, but softly: as if through an opening this
/// share of the place's room, and with this much pull.
const BESIDE: f64 = 9.0;
const BESIDE_OPENING: f32 = 0.4;
const BESIDE_PULL: f64 = 0.15;
/// Openings wider than this are all the same.
const WIDE: f64 = 200.0;
/// Keeps the weighing of two narrow openings from swinging.
const STEADY: f64 = 4.0;
/// Nobody leaves the widest part of a shape without a stroke. From this share of the scribbled shape's room on, an
/// unmarked place starts to look like background, and by how much.
const AS_WIDE: f64 = 0.75;
const TOO_WIDE: f64 = 3.0;
/// No shape counts as narrower than this share of the widest scribbled one.
const NARROWEST: f64 = 0.6;

/// Borders are measured this many rows at a time.
const BAND: usize = 64;

/// Two regions that touch.
#[derive(Clone, Copy)]
pub(super) struct Border {
    pub(super) a: usize,
    pub(super) b: usize,
    /// Its length in pixels.
    pub(super) length: f64,
    /// What it costs between two colours, and between a colour and the background.
    pub(super) cost: f64,
    pub(super) cost_out: f64,
    /// The room at its widest opening.
    pub(super) opening: f32,
}

impl Border {
    /// Takes in another stretch of the same border.
    fn add(&mut self, more: Border) {
        self.length += more.length;
        self.cost += more.cost;
        self.cost_out += more.cost_out;
        self.opening = self.opening.max(more.opening);
    }
}

/// The net itself.
pub(super) struct Graph {
    /// The number of the last region + 1; it also stands for what is outside the picture in `rims`.
    pub(super) count: usize,
    pub(super) colours: usize,
    pub(super) borders: Vec<Border>,
    /// The regions at the picture's edge, with the room there.
    pub(super) rims: Vec<(usize, f32)>,
    /// Extra pulls: a region, the region of a stroke, and how strong.
    pub(super) pulls: Vec<(usize, usize, f64)>,
    pub(super) mark: Vec<u8>,
    pub(super) room: Vec<f32>,
    /// The room of each colour's scribbled shapes (0 = the background).
    pub(super) shape: Vec<f64>,
    /// What it costs each region to be a colour, and to be background.
    pub(super) as_colour: Vec<f64>,
    pub(super) as_background: Vec<f64>,
}

/// An opening between two places, for `reach`.
type Opening = (usize, usize, f32);

/// The widest opening on the way from a seed to every place, and the seed it came from. The widest openings are joined
/// first, so when a place first meets a seed, that opening is the narrowest on its widest way.
fn reach(count: usize, openings: &[Opening], seed: &[bool]) -> Vec<(f64, usize)> {
    let mut order: Vec<&Opening> = openings.iter().collect();
    order.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut head: Vec<usize> = (0..count).collect();
    let mut found: Vec<Option<usize>> = (0..count).map(|i| seed[i].then_some(i)).collect();
    let mut out: Vec<(f64, usize)> = (0..count).map(|i| (if seed[i] { WIDE } else { 0.0 }, i)).collect();
    let mut group: Vec<Vec<usize>> = (0..count).map(|i| vec![i]).collect();
    /// The place that stands for the whole group of `i`.
    fn top(head: &mut [usize], mut i: usize) -> usize {
        while head[i] != i {
            head[i] = head[head[i]];
            i = head[i];
        }
        i
    }
    for (a, b, width) in order {
        let (mut a, mut b) = (top(&mut head, *a), top(&mut head, *b));
        if a == b {
            continue;
        }
        if group[a].len() < group[b].len() {
            std::mem::swap(&mut a, &mut b);
        }
        match (found[a], found[b]) {
            (Some(s), None) => group[b].iter().for_each(|i| out[*i] = ((*width as f64).min(WIDE), s)),
            (None, Some(s)) => group[a].iter().for_each(|i| out[*i] = ((*width as f64).min(WIDE), s)),
            _ => {}
        }
        found[a] = found[a].or(found[b]);
        head[b] = a;
        let moved = std::mem::take(&mut group[b]);
        group[a].extend(moved);
    }
    out
}

/// All borders, in the order of their regions.
fn borders(lines: &Lines, cells: &Cells) -> Vec<Border> {
    let (w, h) = (lines.w, lines.h);
    type Found = HashMap<(u32, u32), Border>;
    let row = |mut found: Found, y: usize| {
        for i in y * w..(y + 1) * w {
            for n in [(i % w + 1 < w).then_some(i + 1), (i + w < w * h).then_some(i + w)].into_iter().flatten() {
                let (a, b) = (cells.of[i].min(cells.of[n]), cells.of[i].max(cells.of[n]));
                if a == b {
                    continue;
                }
                let none = Border { a: a as usize, b: b as usize, length: 0.0, cost: 0.0, cost_out: 0.0, opening: 0.0 };
                found.entry((a, b)).or_insert(none).add(Border {
                    length: 1.0,
                    cost: (lines.cost[i] + lines.cost[n]) as f64 / 2.0,
                    cost_out: (lines.cost_out[i] + lines.cost_out[n]) as f64 / 2.0,
                    opening: lines.room[i].min(lines.room[n]),
                    ..none
                });
            }
        }
        found
    };
    // Bands of a fixed height, joined in order: the sums come out the same whatever the number of threads.
    let bands: Vec<usize> = (0..h).step_by(BAND).collect();
    let bands: Vec<Found> = bands.into_par_iter().map(|y| (y..(y + BAND).min(h)).fold(Found::new(), row)).collect();
    let mut found = Found::new();
    for (key, part) in bands.into_iter().flatten() {
        found.entry(key).and_modify(|b| b.add(part)).or_insert(part);
    }
    let mut out: Vec<Border> = found.into_values().collect();
    // A map's order changes from run to run, and equal choices must not.
    out.sort_unstable_by_key(|b| (b.a, b.b));
    out
}

/// The regions beside strokes that were drawn on top of a line: the region and the stroke's.
fn beside_strokes(lines: &Lines, marks: &Marks, cells: &Cells) -> Vec<(usize, usize)> {
    let (w, h) = (lines.w, lines.h);
    let on = |i: usize| {
        let r = cells.of[i] as usize;
        lines.ink[i] && marks.at[i] != NONE && cells.on_line[r] && cells.mark[r] != BACKGROUND
    };
    if !(0..w * h).any(on) {
        return vec![];
    }
    let stroke = nearest::nearest(
        w,
        h,
        |x, y| on(y * w + x),
        |_, near, row: &mut [Option<u32>]| {
            near.iter().zip(row).for_each(|(n, o)| *o = (n.d < BESIDE * BESIDE).then(|| cells.of[n.y * w + n.x]));
        },
    );
    let mut out: Vec<(usize, usize)> = (0..w * h)
        .filter(|i| !lines.ink[*i] && cells.mark[cells.of[*i] as usize] == NONE)
        .filter_map(|i| Some((cells.of[i] as usize, stroke[i]? as usize)))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

impl Graph {
    /// Weighs all regions against the strokes.
    pub(super) fn new(lines: &Lines, marks: &Marks, cells: &Cells) -> Graph {
        let (w, h) = (lines.w, lines.h);
        let (count, colours) = (cells.mark.len(), marks.colours.len());
        let mut room = vec![0.0f32; count];
        cells.of.iter().zip(&lines.room).for_each(|(r, d)| room[*r as usize] = room[*r as usize].max(*d));
        let borders = borders(lines, cells);

        let mut at_edge = vec![None; count];
        for i in (0..w).chain((h - 1) * w..h * w).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])) {
            let e: &mut Option<f32> = &mut at_edge[cells.of[i] as usize];
            *e = Some(e.unwrap_or(0.0).max(lines.room[i]));
        }
        let rims: Vec<(usize, f32)> = at_edge.iter().enumerate().filter_map(|(r, e)| Some((r, (*e)?))).collect();

        let mut shape = vec![1.0f64; colours + 1];
        for (m, d) in marks.at.iter().zip(&lines.room_near).filter(|(m, _)| **m != NONE && **m != BACKGROUND) {
            shape[*m as usize] = shape[*m as usize].max(*d as f64);
        }
        let widest = shape.iter().copied().fold(1.0, f64::max);
        shape.iter_mut().for_each(|s| *s = s.max(widest * NARROWEST));

        let beside = beside_strokes(lines, marks, cells);
        let mut openings: Vec<Opening> = borders.iter().map(|b| (b.a, b.b, b.opening)).collect();
        openings.extend(rims.iter().map(|(r, d)| (*r, count, *d)));
        let is = |want: fn(u8) -> bool, outside: bool| -> Vec<bool> {
            cells.mark.iter().map(|m| want(*m)).chain(std::iter::once(outside)).collect()
        };
        let from_outside = reach(count + 1, &openings, &is(|m| m == BACKGROUND, true));
        openings.extend(beside.iter().map(|(r, s)| (*r, *s, BESIDE_OPENING * room[*r])));
        let from_stroke = reach(count + 1, &openings, &is(|m| m != BACKGROUND && m != NONE, false));

        let (mut as_colour, mut as_background) = (vec![0.0; count], vec![0.0; count]);
        for r in 0..count {
            let ((outside, _), (stroke, from)) = (from_outside[r], from_stroke[r]);
            // From -1 (only the strokes reach it) to 1 (only the background does).
            let lean = (outside - stroke) / (outside + stroke + STEADY);
            let across = 2.0 * room[r] as f64;
            let colour = cells.mark.get(from).copied().filter(|m| *m != NONE).unwrap_or(BACKGROUND);
            let too_wide = (room[r] as f64 / shape[colour as usize] - AS_WIDE).clamp(0.0, 1.0);
            as_colour[r] = across * (lean.max(0.0) + TOO_WIDE * too_wide);
            as_background[r] = across * (-lean).max(0.0);
        }
        let pulls = beside.iter().map(|(r, s)| (*r, *s, BESIDE_PULL * room[*r] as f64)).collect();
        Graph { count, colours, borders, rims, pulls, mark: cells.mark.clone(), room, shape, as_colour, as_background }
    }
}
