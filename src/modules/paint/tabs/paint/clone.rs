//! The Clone stamp and Healing brush (QA-0188): paint with a copy of another part of the picture. The copy is read
//! from the picture as it was when the stroke began (`PixBuf::before`, or a snapshot of every layer), so a stroke
//! never copies its own paint. The Healing brush keeps the
//! copy's texture but shifts its colour so the edge of the dab matches the colour around where it lands.
use super::buf::{PixBuf, Rect};
use super::ops;

/// Where an annulus for matching tone starts, as a fraction of the dab's radius.
const RING_FROM: f32 = 0.6;

/// One stroke of the Clone stamp or Healing brush.
pub struct Run {
    /// What is copied from when it is every layer as it showed when the stroke began (`w` by `h` RGBA); None copies
    /// from the layer as it was then. The Healing brush matches the colour of that layer either way.
    pub src: Option<Vec<u8>>,
    pub w: i32,
    pub h: i32,
    /// Added to a pixel's place to find the place it is copied from.
    pub off: (i32, i32),
    pub heal: bool,
    /// 0 (all soft) to 1 (hard edge).
    pub hard: f32,
    /// 0 to 1: how much of the copy shows.
    pub alpha: f32,
    /// How strongly each pixel has been stamped so far this stroke (0 to 255; empty until the first dab), so
    /// crossing dabs below full opacity do not build up past it.
    pub reached: Vec<u8>,
}

/// How much of the copy shows at distance `d` from the dab's centre, for a dab of radius `r`: 1 inside the hard
/// core, easing to 0 at the edge.
pub fn falloff(d: f32, r: f32, hard: f32) -> f32 {
    if r <= 0.0 || d >= r {
        return 0.0;
    }
    let f = d / r;
    let hard = hard.clamp(0.0, 0.999);
    if f <= hard {
        return 1.0;
    }
    let t = (f - hard) / (1.0 - hard);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// `s` laid over `dst` with its alpha scaled by `w` (straight alpha, as the layers are kept).
pub fn over(dst: [u8; 4], s: [u8; 4], w: f32) -> [u8; 4] {
    let sa = s[3] as f32 / 255.0 * w.clamp(0.0, 1.0);
    let da = dst[3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return [0; 4];
    }
    let mut out = [0u8; 4];
    for k in 0..3 {
        out[k] = ((s[k] as f32 * sa + dst[k] as f32 * da * (1.0 - sa)) / oa).round().clamp(0.0, 255.0) as u8;
    }
    out[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
    out
}

fn at(px: &[u8], w: i32, h: i32, x: i32, y: i32) -> [u8; 4] {
    if x < 0 || y < 0 || x >= w || y >= h {
        return [0; 4];
    }
    let i = ((y * w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

/// The pixel (x, y) is copied from, as the stroke began.
fn source(run: &Run, b: &PixBuf, x: i32, y: i32) -> [u8; 4] {
    match &run.src {
        Some(px) => at(px, run.w, run.h, x, y),
        None => b.before(x, y),
    }
}

/// The mean colour (weighted by alpha) of the pixels `px` gives whose distance from (cx, cy) is within `from..=to`,
/// or None when none of them has any colour.
fn ring_mean(px: impl Fn(i32, i32) -> [u8; 4], (cx, cy): (i32, i32), from: f32, to: f32) -> Option<[f32; 3]> {
    let ri = to.ceil() as i32;
    let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
    for y in cy - ri..=cy + ri {
        for x in cx - ri..=cx + ri {
            let d = ((x - cx) as f32).hypot((y - cy) as f32);
            if d < from || d > to {
                continue;
            }
            let p = px(x, y);
            let a = p[3] as f32 / 255.0;
            if a <= 0.0 {
                continue;
            }
            for k in 0..3 {
                sum[k] += p[k] as f32 * a;
            }
            weight += a;
        }
    }
    (weight > 0.0).then(|| sum.map(|v| v / weight))
}

/// How much to add to each colour of the copy for a dab at (cx, cy) of radius `r`, so the copy's edge matches the
/// colour around the place it lands. Nothing when either side has no colour to compare.
pub fn tone_shift(run: &Run, b: &PixBuf, cx: i32, cy: i32, r: f32) -> [f32; 3] {
    let from = if r < 3.0 { 0.0 } else { r * RING_FROM };
    let here = ring_mean(|x, y| b.before(x, y), (cx, cy), from, r);
    let there = ring_mean(|x, y| source(run, b, x, y), (cx + run.off.0, cy + run.off.1), from, r);
    match (here, there) {
        (Some(a), Some(b)) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
        _ => [0.0; 3],
    }
}

/// One dab of `size` pixels across at (cx, cy), kept inside `sel`.
pub fn dab(b: &mut PixBuf, run: &mut Run, cx: i32, cy: i32, size: i32, sel: Option<Rect>) {
    let r = size.max(1) as f32 / 2.0;
    let ri = r.ceil() as i32;
    let shift = if run.heal { tone_shift(run, b, cx, cy, r) } else { [0.0; 3] };
    if run.reached.len() != (run.w.max(0) * run.h.max(0)) as usize {
        run.reached = vec![0; (run.w.max(0) * run.h.max(0)) as usize];
    }
    for y in (cy - ri).max(0)..=(cy + ri).min(b.h - 1) {
        for x in (cx - ri).max(0)..=(cx + ri).min(b.w - 1) {
            if sel.is_some_and(|s| !s.contains(x, y)) {
                continue;
            }
            let weight = falloff(((x - cx) as f32).hypot((y - cy) as f32), r, run.hard) * run.alpha;
            if weight <= 0.0 {
                continue;
            }
            let mut s = source(run, b, x + run.off.0, y + run.off.1);
            if s[3] == 0 {
                continue;
            }
            if run.heal {
                for k in 0..3 {
                    s[k] = (s[k] as f32 + shift[k]).round().clamp(0.0, 255.0) as u8;
                }
            }
            // Each pixel is the stroke's start laid over once, at the strongest dab it got.
            let (i, strength) = ((y * run.w + x) as usize, (weight * 255.0).round() as u8);
            if x >= run.w || y >= run.h || strength <= run.reached[i] {
                continue;
            }
            run.reached[i] = strength;
            b.put(x, y, over(b.before(x, y), s, strength as f32 / 255.0));
        }
    }
}

/// Dabs along the line from `from` to `to`, close enough to leave no gaps; `from` itself was dabbed already.
pub fn line(b: &mut PixBuf, run: &mut Run, from: (i32, i32), to: (i32, i32), size: i32, sel: Option<Rect>) {
    let mut pts = vec![];
    ops::bresenham(from.0, from.1, to.0, to.1, |x, y| pts.push((x, y)));
    let step = (size / 5).max(1) as usize;
    let last = pts.len().saturating_sub(1);
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 && pts.len() > 1 {
            continue;
        }
        if i % step != 0 && i != last {
            continue;
        }
        dab(b, run, x, y, size, sel);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/clone/tests.rs"]
mod tests;
