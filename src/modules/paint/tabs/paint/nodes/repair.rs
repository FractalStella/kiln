//! Fills a hole in a picture with what is around it: every pixel of the hole looks for the place outside it whose
//! surroundings are most like its own (after Barnes and others, "PatchMatch", 2009), first in a small picture and then in
//! larger ones, so that both shapes and grain go on.
use super::super::ops::Img;
use super::masks::Mask;
use crate::gfx::brush::tips::hash;

/// Surroundings are compared this many pixels to each side.
const REACH: i32 = 2;
/// How often each size looks again with what it has filled in.
const ROUNDS: u32 = 4;
/// The smallest picture it starts with, in pixels on the shorter side.
const SMALLEST: i32 = 24;
/// What it costs when a pixel to compare is outside the picture or in the hole, against colours from 0 to 1.
const MISSING: f32 = 2.0;

/// A picture in colours times alpha from 0 to 1, and which of its pixels are missing.
struct Level {
    w: i32,
    h: i32,
    c: Vec<[f32; 4]>,
    hole: Vec<bool>,
}

impl Level {
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }
    /// A place that a pixel can be taken from.
    fn known(&self, (x, y): (i32, i32)) -> bool {
        self.index(x, y).is_some_and(|i| !self.hole[i])
    }
    /// Half as large. A pixel is missing when any that it stands for is, and its colour is that of the others.
    fn half(&self) -> Level {
        let (w, h) = (((self.w + 1) / 2).max(1), ((self.h + 1) / 2).max(1));
        let mut out = Level { w, h, c: vec![[0.0; 4]; (w * h) as usize], hole: vec![false; (w * h) as usize] };
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut count, mut hole) = ([0.0; 4], 0.0f32, false);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let Some(i) = self.index(x * 2 + dx, y * 2 + dy) else { continue };
                    hole |= self.hole[i];
                    if !self.hole[i] {
                        (0..4).for_each(|k| sum[k] += self.c[i][k]);
                        count += 1.0;
                    }
                }
                let i = (y * w + x) as usize;
                (out.c[i], out.hole[i]) = (sum.map(|v: f32| v / count.max(1.0)), hole);
            }
        }
        out
    }
    /// Fills the hole from its edge inwards with the mean of what is beside it.
    fn close(&mut self) {
        let mut open = self.hole.clone();
        let mut edge: Vec<usize> = (0..open.len()).filter(|i| open[*i]).collect();
        while !edge.is_empty() {
            let mut filled = vec![];
            for i in edge {
                let (x, y) = (i as i32 % self.w, i as i32 / self.w);
                let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().filter_map(|(dx, dy)| self.index(x + dx, y + dy));
                let near: Vec<usize> = near.filter(|n| !open[*n]).collect();
                if !near.is_empty() {
                    filled.push((i, [0, 1, 2, 3].map(|k| near.iter().map(|n| self.c[*n][k]).sum::<f32>() / near.len() as f32)));
                }
            }
            // Next come those beside what was filled.
            let mut next = vec![];
            for (i, c) in filled {
                (self.c[i], open[i]) = (c, false);
                let (x, y) = (i as i32 % self.w, i as i32 / self.w);
                next.extend([(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().filter_map(|(dx, dy)| self.index(x + dx, y + dy)));
            }
            next.sort_unstable();
            next.dedup();
            edge = next.into_iter().filter(|i| open[*i]).collect();
        }
    }
    /// How unlike the surroundings of two places are; it stops once that is more than `most`.
    fn unlike(&self, a: (i32, i32), b: (i32, i32), most: f32) -> f32 {
        let mut sum = 0.0;
        for dy in -REACH..=REACH {
            for dx in -REACH..=REACH {
                let Some(i) = self.index(a.0 + dx, a.1 + dy) else { continue };
                sum += match self.index(b.0 + dx, b.1 + dy).filter(|j| !self.hole[*j]) {
                    Some(j) => (0..4).map(|k| (self.c[i][k] - self.c[j][k]).powi(2)).sum::<f32>(),
                    None => MISSING,
                };
            }
            if sum > most {
                break;
            }
        }
        sum
    }
}

/// `img` with what `mask` covers filled from no further than `around` pixels beside it.
pub(super) fn repair(img: &Img, mask: &Mask, around: i32) -> Img {
    let mut out = Img { w: img.w, h: img.h, d: img.d.clone() };
    let mask = mask.fitted(img.w, img.h);
    let on = (0..mask.d.len()).filter(|i| mask.d[*i] > 0).map(|i| (i as i32 % img.w, i as i32 / img.w));
    let Some((x0, y0, x1, y1)) = on.fold(None, |b: Option<(i32, i32, i32, i32)>, (x, y)| {
        Some(b.map_or((x, y, x, y), |b| (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))))
    }) else {
        return out;
    };
    let around = around.max(REACH + 1);
    let (x0, y0) = ((x0 - around).max(0), (y0 - around).max(0));
    let (w, h) = ((x1 + around + 1).min(img.w) - x0, (y1 + around + 1).min(img.h) - y0);
    let from = |i: i32| ((y0 + i / w) * img.w + x0 + i % w) as usize;
    let mut first = Level { w, h, c: vec![], hole: vec![] };
    for i in (0..w * h).map(from) {
        let p = &img.d[i * 4..i * 4 + 4];
        let a = f32::from(p[3]) / 255.0;
        first.c.push([f32::from(p[0]) / 255.0 * a, f32::from(p[1]) / 255.0 * a, f32::from(p[2]) / 255.0 * a, a]);
        first.hole.push(mask.d[i] > 0);
    }
    if first.hole.iter().all(|h| *h) {
        return out;
    }
    let mut levels = vec![first];
    while let Some(last) = levels.last().filter(|l| l.w.min(l.h) > SMALLEST) {
        let next = last.half();
        if next.hole.iter().all(|h| *h) {
            break;
        }
        levels.push(next);
    }
    let mut found: Option<(Level, Vec<(i32, i32)>)> = None;
    while let Some(mut level) = levels.pop() {
        let start: Vec<(i32, i32)> = match &found {
            None => {
                level.close();
                (0..level.w * level.h).map(|i| (i % level.w, i / level.w)).collect()
            }
            Some((small, was)) => {
                let up = |i: i32| {
                    let (x, y) = (i % level.w, i / level.w);
                    (((y / 2) * small.w + x / 2) as usize, x % 2, y % 2)
                };
                let start = (0..level.w * level.h).map(up).map(|(s, x, y)| (was[s].0 * 2 + x, was[s].1 * 2 + y)).collect();
                for i in 0..level.c.len() {
                    if level.hole[i] {
                        level.c[i] = small.c[up(i as i32).0];
                    }
                }
                start
            }
        };
        let sources = search(&mut level, start);
        found = Some((level, sources));
    }
    let Some((level, _)) = found else { return out };
    for i in 0..w * h {
        let to = from(i);
        let cover = f32::from(mask.d[to]) / 255.0;
        if cover > 0.0 {
            let c = level.c[i as usize];
            let p = &mut out.d[to * 4..to * 4 + 4];
            let was = f32::from(p[3]) / 255.0;
            let a = was + (c[3] - was) * cover;
            for k in 0..3 {
                let v = f32::from(p[k]) / 255.0 * was;
                p[k] = if a > 0.0 { ((v + (c[k] - v) * cover) / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            }
            p[3] = (a * 255.0).round() as u8;
        }
    }
    out
}

/// Finds for every missing pixel where to take it from, starting with `at`, and fills it in.
fn search(level: &mut Level, mut at: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    let holes: Vec<usize> = (0..level.hole.len()).filter(|i| level.hole[*i]).collect();
    let known: Vec<usize> = (0..level.hole.len()).filter(|i| !level.hole[*i]).collect();
    let w = level.w;
    let place = |i: usize| (i as i32 % w, i as i32 / w);
    for i in &holes {
        if !level.known(at[*i]) {
            at[*i] = place(known[(hash(*i as i32, 0, 1) * known.len() as f32) as usize % known.len()]);
        }
    }
    for round in 0..ROUNDS {
        let back = round % 2 == 1;
        let step = if back { 1 } else { -1 };
        for n in 0..holes.len() {
            let i = holes[if back { holes.len() - 1 - n } else { n }];
            let p = place(i);
            let (mut best, mut cost) = (at[i], level.unlike(p, at[i], f32::MAX));
            let mut look = |to: (i32, i32), best: &mut (i32, i32)| {
                if level.known(to) {
                    let c = level.unlike(p, to, cost);
                    if c < cost {
                        (*best, cost) = (to, c);
                    }
                }
            };
            // Where the pixel beside it was found, one further.
            for (dx, dy) in [(step, 0), (0, step)] {
                if let Some(j) = level.index(p.0 + dx, p.1 + dy).filter(|j| level.hole[*j]) {
                    look((at[j].0 - dx, at[j].1 - dy), &mut best);
                }
            }
            // Anywhere, then closer and closer to the best place so far.
            let mut far = level.w.max(level.h);
            let mut n = 0;
            while far > 0 {
                let off = |which: u32| ((hash(i as i32, n, round * 2 + which) * 2.0 - 1.0) * far as f32).round() as i32;
                look((best.0 + off(2), best.1 + off(3)), &mut best);
                (far, n) = (far / 2, n + 1);
            }
            at[i] = best;
        }
        // Every pixel becomes the mean of what the places found for it and for those beside it say it is.
        let fill = |i: &usize| {
            let p = place(*i);
            let (mut sum, mut count) = ([0.0f32; 4], 0.0f32);
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
                let Some(j) = level.index(p.0 + dx, p.1 + dy).filter(|j| level.hole[*j]) else { continue };
                let from = (at[j].0 - dx, at[j].1 - dy);
                if let Some(s) = level.index(from.0, from.1).filter(|s| !level.hole[*s]) {
                    // Its own place counts most, which keeps the grain.
                    let part = if (dx, dy) == (0, 0) { 4.0 } else { 1.0 };
                    (0..4).for_each(|k| sum[k] += level.c[s][k] * part);
                    count += part;
                }
            }
            sum.map(|v| v / count.max(1.0))
        };
        let filled: Vec<[f32; 4]> = holes.iter().map(fill).collect();
        for (i, c) in holes.iter().zip(filled) {
            level.c[*i] = c;
        }
    }
    at
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/repair/tests.rs"]
mod tests;
