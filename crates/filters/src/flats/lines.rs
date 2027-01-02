//! What the line art says: where the lines are, how strong each is, and how much room there is beside them.
use super::{BACKGROUND, NONE, Stop, regions};
use crate::{Picture, Pixel};
use kiln_base::blur::{Edge, blur};
use kiln_base::colour::luma;
use kiln_base::nearest;
use rayon::prelude::*;

/// The longest side the work is done at, in pixels. Every distance below is in these pixels.
const SIDE: usize = 1200;
/// Strokes of the pen up to about twice this wide count as lines, wider dark areas only by their edge.
const LINE_REACH: usize = 8;
/// How much darker than its surroundings a line starts to count, and how much more makes it a sure one.
const FAINT: f32 = 0.015;
const SURE: f32 = 0.16;
/// The same for the edge of a dark area: how steep it starts to count, and how much more is a sure edge.
const EDGE_FAINT: f32 = 0.15;
const EDGE_SURE: f32 = 0.15;
/// A pixel is on a line from this strength on.
const INK: f32 = 0.25;
/// Between two colours a line counts in full at this many times the drawing's middle line darkness, so a colour stops at
/// the outline rather than at the shading.
const BOLD: f32 = 2.0;
/// Darker than this, a pixel takes part in the drawing's middle line darkness.
const DRAWN: f32 = 0.055;
/// What a border costs where a line hides it, so a border is never free.
const LEAST: f32 = 0.05;
/// Steps of the rising water (`regions`) in a pixel of room, and from the faintest line to the strongest.
const ROOM_STEPS: f32 = 8.0;
const LINE_STEPS: f32 = 64.0;
/// How far around a stroke the room of its shape is looked for.
const ROOM: usize = 20;

/// Line art, read. It holds for one picture until its lines change.
pub struct Lines {
    pub(super) full_w: usize,
    pub(super) full_h: usize,
    pub(super) w: usize,
    pub(super) h: usize,
    /// On a line.
    pub(super) ink: Vec<bool>,
    /// The distance to the nearest line.
    pub(super) room: Vec<f32>,
    /// How high the water stands when it reaches a pixel: first the middles of wide places, last the darkest lines.
    pub(super) level: Vec<u16>,
    /// The most `room` within `ROOM` pixels.
    pub(super) room_near: Vec<f32>,
    /// What a pixel of border costs between two colours, and between a colour and the background.
    pub(super) cost: Vec<f32>,
    pub(super) cost_out: Vec<f32>,
    /// The middles of the open places: a region number from 1, or 0.
    pub(super) middles: Vec<u32>,
    pub(super) middle_count: usize,
    /// The place every pixel is part of when there is no stroke, by the number of its middle.
    pub(super) places: Vec<u32>,
    /// The box around each place: left, top, and past the right and the bottom.
    pub(super) boxes: Vec<(usize, usize, usize, usize)>,
}

/// The strokes at the size of the work.
pub(super) struct Marks {
    /// 0 = background, 1.. = `colours[n - 1]`, `NONE` = no stroke.
    pub(super) at: Vec<u8>,
    /// The caller's numbers of the colours in use.
    pub(super) colours: Vec<u8>,
}

/// The size of the work for a `w` by `h` picture.
fn work_size(w: usize, h: usize) -> (usize, usize) {
    let long = w.max(h);
    if long <= SIDE {
        return (w, h);
    }
    let fit = |v: usize| ((v * SIDE + long / 2) / long).max(1);
    (fit(w), fit(h))
}

/// The pixels of the full side that pixel `i` of the small side stands for.
fn span(i: usize, small: usize, full: usize) -> std::ops::Range<usize> {
    let from = i * full / small;
    from..((i + 1) * full / small).max(from + 1)
}

/// The brightness of `px` on white paper, 0 to 1, at the size of the work.
fn brightness(px: &[Pixel], full_w: usize, full_h: usize, w: usize, h: usize) -> Vec<f32> {
    let light = |i: usize| {
        let [r, g, b, a] = px[i].map(f32::from);
        1.0 - (a / 255.0) * (1.0 - luma([r, g, b]) / 255.0)
    };
    let mut out = vec![0.0; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let rows = span(y, h, full_h);
        for (x, o) in row.iter_mut().enumerate() {
            let cols = span(x, w, full_w);
            let count = (rows.len() * cols.len()) as f32;
            *o = rows.clone().map(|fy| cols.clone().map(|fx| light(fy * full_w + fx)).sum::<f32>()).sum::<f32>() / count;
        }
    });
    out
}

/// The value `share` of the way through the sorted `values`.
fn middle(mut values: Vec<f32>, share: f32) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    let at = ((values.len() - 1) as f32 * share) as usize;
    Some(*values.select_nth_unstable_by(at, f32::total_cmp).1)
}

/// The greatest value within a disc of radius `r` around every pixel.
pub(super) fn disc_max(a: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let half = |dy: usize| ((r * r - dy * dy) as f32).sqrt().round() as usize;
    // One picture for every width of the disc's rows: the greatest value that far to either side.
    let mut widths: Vec<usize> = (0..=r).map(half).collect();
    widths.sort_unstable();
    widths.dedup();
    let wide: Vec<Vec<f32>> = widths
        .par_iter()
        .map(|k| {
            let mut out = a.to_vec();
            for (o, src) in out.chunks_mut(w).zip(a.chunks(w)) {
                for d in 1..=(*k).min(w - 1) {
                    o[d..].iter_mut().zip(src).for_each(|(o, s)| *o = o.max(*s));
                    o[..w - d].iter_mut().zip(&src[d..]).for_each(|(o, s)| *o = o.max(*s));
                }
            }
            out
        })
        .collect();
    let mut out = vec![f32::NEG_INFINITY; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
        for from in y.saturating_sub(r)..(y + r + 1).min(h) {
            let k = widths.binary_search(&half(from.abs_diff(y))).unwrap_or(0);
            o.iter_mut().zip(&wide[k][from * w..(from + 1) * w]).for_each(|(o, s)| *o = o.max(*s));
        }
    });
    out
}

/// A light blur, a pixel or so.
fn soften(a: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = a.to_vec();
    blur::<1>(&mut out, w, h, &[1, 1], Edge::Repeat);
    out
}

/// How steep `a` is at every pixel (Sobel).
fn steepness(a: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let rows = [y.saturating_sub(1), y, (y + 1).min(h - 1)].map(|y| &a[y * w..(y + 1) * w]);
        for (x, o) in row.iter_mut().enumerate() {
            let cols = [x.saturating_sub(1), x, (x + 1).min(w - 1)];
            let down = |c: usize| rows[2][cols[c]] - rows[0][cols[c]];
            let across = |r: usize| rows[r][cols[2]] - rows[r][cols[0]];
            *o = (down(0) + 2.0 * down(1) + down(2)).hypot(across(0) + 2.0 * across(1) + across(2)) / 4.0;
        }
    });
    out
}

/// Numbers the pieces of equal value in `of` from 1, corners touching, and says how many there are. `skip` is no piece.
pub(super) fn pieces(of: &[u8], skip: u8, w: usize, h: usize) -> (Vec<u32>, usize) {
    let mut out = vec![0; w * h];
    let (mut count, mut open) = (0, vec![]);
    for (start, value) in of.iter().enumerate().filter(|(_, v)| **v != skip) {
        if out[start] != 0 {
            continue;
        }
        count += 1;
        out[start] = count;
        open.push(start);
        while let Some(i) = open.pop() {
            let (x, y) = (i % w, i / w);
            for ny in y.saturating_sub(1)..(y + 2).min(h) {
                for nx in x.saturating_sub(1)..(x + 2).min(w) {
                    let n = ny * w + nx;
                    if out[n] == 0 && of[n] == *value {
                        out[n] = count;
                        open.push(n);
                    }
                }
            }
        }
    }
    (out, count as usize)
}

impl Lines {
    /// Reads the lines of a picture: anything darker than its paper, transparent pixels being white paper. `None` for an empty picture, or when `stop` said so.
    pub fn read(picture: &Picture, stop: Stop) -> Option<Lines> {
        let [w, h] = picture.size;
        if w == 0 || h == 0 || picture.pixels.len() < w * h {
            return None;
        }
        let (full_w, full_h) = (w, h);
        let (w, h) = work_size(w, h);
        let mut light = brightness(&picture.pixels, full_w, full_h, w, h);
        let paper = middle(light.clone(), 0.5)?.max(f32::EPSILON);
        light.iter_mut().for_each(|v| *v = (*v / paper).min(1.0));

        // How much darker a pixel is than the lightest it would be with thin lines taken away.
        let opened = disc_max(&light, w, h, LINE_REACH);
        let closed = disc_max(&opened.iter().map(|v| -v).collect::<Vec<_>>(), w, h, LINE_REACH);
        let dark: Vec<f32> = closed.iter().zip(&light).map(|(c, v)| -c - v).collect();
        if stop() {
            return None;
        }
        let steep = steepness(&soften(&light, w, h), w, h);
        let edge = |i: usize| ((steep[i] - EDGE_FAINT) / EDGE_SURE).clamp(0.0, 1.0);
        let strength: Vec<f32> = (0..w * h).map(|i| ((dark[i] - FAINT) / SURE).clamp(0.0, 1.0).max(edge(i))).collect();
        let usual = middle(dark.iter().copied().filter(|v| *v > DRAWN).collect(), 0.5).unwrap_or(SURE);
        let bold: Vec<f32> = (0..w * h).map(|i| (dark[i] / (BOLD * usual)).clamp(0.0, 1.0).max(edge(i))).collect();
        // A line hides a border beside it as well as on it.
        let price = |s: &[f32]| disc_max(s, w, h, 1).iter().map(|s| (1.0 - s).powi(2) + LEAST).collect::<Vec<f32>>();
        let (cost, cost_out) = (price(&bold), price(&strength));

        let ink: Vec<bool> = strength.iter().map(|s| *s > INK).collect();
        let farthest = (w + h) as f64;
        let room = nearest::nearest(
            w,
            h,
            |x, y| ink[y * w + x],
            |_, near, row: &mut [f32]| {
                near.iter().zip(row).for_each(|(n, o)| *o = n.d.sqrt().min(farthest) as f32);
            },
        );
        if stop() {
            return None;
        }
        let soft_room = soften(&room, w, h);
        let top = disc_max(&soft_room, w, h, 3);
        let tops: Vec<u8> = (0..w * h).map(|i| (!ink[i] && soft_room[i] + 1e-4 >= top[i]) as u8).collect();
        let (middles, middle_count) = pieces(&tops, 0, w, h);
        let deepest = soft_room.iter().copied().fold(0.0, f32::max);
        let shore = (deepest * ROOM_STEPS) as u16 + 1;
        let level = |i: usize| match ink[i] {
            true => shore + (strength[i] * LINE_STEPS) as u16,
            false => ((deepest - soft_room[i]) * ROOM_STEPS) as u16,
        };
        let level: Vec<u16> = (0..w * h).map(level).collect();
        let mut places = middles.clone();
        regions::flood(&mut places, w, h, |i| Some(level[i]));
        let mut boxes = vec![(w, h, 0, 0); middle_count + 1];
        for (i, r) in places.iter().enumerate() {
            let b = &mut boxes[*r as usize];
            *b = (b.0.min(i % w), b.1.min(i / w), b.2.max(i % w + 1), b.3.max(i / w + 1));
        }
        let room_near = disc_max(&room, w, h, ROOM);
        Some(Lines { full_w, full_h, w, h, ink, room, level, room_near, cost, cost_out, middles, middle_count, places, boxes })
    }

    /// The strokes at the size of the work: a stroke stays unbroken however thin it is.
    pub(super) fn marks(&self, strokes: &[u8]) -> Marks {
        let mut used = [false; 256];
        strokes.iter().for_each(|s| used[*s as usize] = true);
        let colours: Vec<u8> = (0..NONE).filter(|c| *c != BACKGROUND && used[*c as usize]).collect();
        let mut number = [NONE; 256];
        number[BACKGROUND as usize] = 0;
        colours.iter().enumerate().for_each(|(i, c)| number[*c as usize] = i as u8 + 1);
        let mut at = vec![NONE; self.w * self.h];
        if strokes.len() >= self.full_w * self.full_h {
            at.par_chunks_mut(self.w).enumerate().for_each(|(y, row)| {
                for (x, o) in row.iter_mut().enumerate() {
                    let cols = span(x, self.w, self.full_w);
                    *o = span(y, self.h, self.full_h)
                        .flat_map(|fy| cols.clone().map(move |fx| fy * self.full_w + fx))
                        .find_map(|i| Some(number[strokes[i] as usize]).filter(|n| *n != NONE))
                        .unwrap_or(NONE);
                }
            });
        }
        Marks { at, colours }
    }
}
