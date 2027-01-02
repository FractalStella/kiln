use super::buf::Rect;
use crate::gfx::box_blur;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub d: Vec<u8>,
}
impl Img {
    pub fn new(w: i32, h: i32) -> Self {
        Self { w, h, d: vec![0; (w * h * 4) as usize] }
    }
}

pub use crate::gfx::brush::live::bayer_t;

pub use crate::util::color::parse_rgb as hex2rgb;
pub use crate::util::color::rgb_hex as rgb2hex;

pub fn palette_presets() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        (
            "PS1 16",
            vec![
                "#000000", "#1c1c1c", "#3b3b3b", "#5e5e5e", "#8a8a8a", "#c4c4c4", "#ffffff", "#5a2d12", "#8c4a1e", "#c47a3a", "#e8b86a",
                "#2e4a1e", "#5a8a2e", "#2a3a6a", "#4a6ac4", "#c42e2e",
            ],
        ),
        (
            "DB32",
            vec![
                "#000000", "#222034", "#45283c", "#663931", "#8f563b", "#df7126", "#d9a066", "#eec39a", "#fbf236", "#99e550", "#6abe30",
                "#37946e", "#4b692f", "#524b24", "#323c39", "#3f3f74", "#306082", "#5b6ee1", "#639bff", "#5fcde4", "#cbdbfc", "#ffffff",
                "#9badb7", "#847e87", "#696a6a", "#595652", "#76428a", "#ac3232", "#d95763", "#d77bba", "#8f974a", "#8a6f30",
            ],
        ),
        (
            "Greyscale",
            vec![
                "#000000", "#111111", "#222222", "#333333", "#444444", "#555555", "#666666", "#777777", "#888888", "#999999", "#aaaaaa",
                "#bbbbbb", "#cccccc", "#dddddd", "#eeeeee", "#ffffff",
            ],
        ),
        (
            "Earthy dungeon",
            vec![
                "#0d0b09", "#241c15", "#3b2d20", "#5a4631", "#7d6547", "#a58c66", "#c9b78c", "#3a3d36", "#5c6256", "#80876f", "#4b2a22",
                "#7e3b2c", "#b25a3d", "#2c3a2a", "#46633a", "#a8a090",
            ],
        ),
    ]
}

pub fn bresenham(mut x0: i32, mut y0: i32, x1: i32, y1: i32, mut cb: impl FnMut(i32, i32)) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut e = dx + dy;
    loop {
        cb(x0, y0);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * e;
        if e2 >= dy {
            e += dy;
            x0 += sx;
        }
        if e2 <= dx {
            e += dx;
            y0 += sy;
        }
    }
}
/// The other end of a line at the nearest eighth of a turn, or of a shape with even sides.
pub fn constrain(is_line: bool, from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if is_line {
        let eighth = std::f32::consts::FRAC_PI_4;
        let (turn, long) = ((dy.atan2(dx) / eighth).round() * eighth, dx.hypot(dy));
        (from.0 + turn.cos() * long, from.1 + turn.sin() * long)
    } else {
        let side = dx.abs().max(dy.abs());
        (from.0 + if dx < 0.0 { -side } else { side }, from.1 + if dy < 0.0 { -side } else { side })
    }
}
/// As `constrain`, between whole pixels.
pub fn constrain_pixels(is_line: bool, from: (i32, i32), to: (i32, i32)) -> (i32, i32) {
    let of = |p: (i32, i32)| (p.0 as f32, p.1 as f32);
    let (x, y) = constrain(is_line, of(from), of(to));
    (x.round() as i32, y.round() as i32)
}
/// Pixels of an ellipse in the box, row by row as spans, limited to `clip` (x, y, w, h) so a huge box off the
/// canvas or outside the selection costs nothing.
pub fn ellipse_pixels(x0: i32, y0: i32, x1: i32, y1: i32, filled: bool, t: i32, clip: (i32, i32, i32, i32), mut cb: impl FnMut(i32, i32)) {
    let (ax, bx, ay, by) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
    let cx = (ax + bx + 1) as f32 / 2.0;
    let cy = (ay + by + 1) as f32 / 2.0;
    let rx = (bx - ax + 1) as f32 / 2.0;
    let ry = (by - ay + 1) as f32 / 2.0;
    let t = t as f32;
    let span = |y: i32, a: f32, b: f32| -> Option<(i32, i32)> {
        if a <= 0.0 || b <= 0.0 {
            return None;
        }
        let dy = (y as f32 + 0.5 - cy) / b;
        let k = 1.0 - dy * dy;
        if k < 0.0 {
            return None;
        }
        let half = a * k.sqrt();
        let (l, r) = ((cx - half - 0.5).ceil() as i32, (cx + half - 0.5).floor() as i32);
        (l <= r).then_some((l, r))
    };
    let (cl, ct, cr, cb_) = (clip.0.max(ax), clip.1.max(ay), (clip.0 + clip.2 - 1).min(bx), (clip.1 + clip.3 - 1).min(by));
    for y in ct..=cb_ {
        let Some((l, r)) = span(y, rx, ry) else { continue };
        let mut emit = |from: i32, to: i32| {
            for x in from.max(cl)..=to.min(cr) {
                cb(x, y);
            }
        };
        match if filled { None } else { span(y, rx - t, ry - t) } {
            Some((il, ir)) => {
                emit(l, il - 1);
                emit(ir + 1, r);
            }
            None => emit(l, r),
        }
    }
}

/// Whether the pixel at byte `i` is within `tol` (summed channel difference) of the colour `t`. Colours are weighed
/// by their alpha, so clear pixels match each other whatever colour they still hold.
fn within(px: &[u8], i: usize, t: [i32; 4], tol: i32) -> bool {
    let pre = |c: i32, a: i32| (c * a + 127) / 255;
    let a = px[i + 3] as i32;
    (0..3).map(|k| (pre(px[i + k] as i32, a) - pre(t[k], t[3])).abs()).sum::<i32>() + (a - t[3]).abs() <= tol
}

/// Every pixel of the picture within `tol_pct` of the colour at (x0, y0), wherever it is: the Colour range
/// tool (spans as `flood_spans`, row by row).
pub fn colour_spans(px: &[u8], w: i32, h: i32, x0: i32, y0: i32, tol_pct: f32) -> Vec<(i32, i32, i32)> {
    if x0 < 0 || y0 < 0 || x0 >= w || y0 >= h {
        return vec![];
    }
    let ti = ((y0 * w + x0) * 4) as usize;
    let t = [px[ti] as i32, px[ti + 1] as i32, px[ti + 2] as i32, px[ti + 3] as i32];
    let tol = (tol_pct / 100.0 * 255.0 * 4.0) as i32;
    let mut out = vec![];
    for y in 0..h {
        let mut start = None;
        for x in 0..=w {
            let hit = x < w && within(px, ((y * w + x) * 4) as usize, t, tol);
            match (hit, start) {
                (true, None) => start = Some(x),
                (false, Some(a)) => {
                    out.push((y, a, x - 1));
                    start = None;
                }
                _ => {}
            }
        }
    }
    out
}

pub fn flood_spans(px: &[u8], w: i32, h: i32, x0: i32, y0: i32, tol_pct: f32, sel: Option<Rect>) -> Vec<(i32, i32, i32)> {
    if x0 < 0 || y0 < 0 || x0 >= w || y0 >= h {
        return vec![];
    }
    let ti = ((y0 * w + x0) * 4) as usize;
    let t = [px[ti] as i32, px[ti + 1] as i32, px[ti + 2] as i32, px[ti + 3] as i32];
    let tol = (tol_pct / 100.0 * 255.0 * 4.0) as i32;
    let ok = |x: i32, y: i32| sel.is_none_or(|s| s.contains(x, y));
    // One bit per pixel: a bool per pixel was 64 MB on an 8192 px canvas.
    let mut seen = vec![0u64; ((w as usize) * (h as usize)).div_ceil(64)];
    let inside = |seen: &[u64], x: i32, y: i32| {
        let i = (y * w + x) as usize;
        seen[i / 64] & (1 << (i % 64)) == 0 && within(px, i * 4, t, tol) && ok(x, y)
    };
    // Scanline fill: the stack holds row ranges still to scan, not pixels (one entry per pixel grew to the canvas's
    // size on big fills, B5).
    let mut st = vec![(x0, x0, y0)];
    let mut out = vec![];
    while let Some((a, b, y)) = st.pop() {
        let mut x = a;
        while x <= b {
            if !inside(&seen, x, y) {
                x += 1;
                continue;
            }
            let mut xl = x;
            // Inside the range the pixel left of `x` was looked at already.
            if x == a {
                while xl > 0 && inside(&seen, xl - 1, y) {
                    xl -= 1;
                }
            }
            let mut xr = x;
            while xr < w - 1 && inside(&seen, xr + 1, y) {
                xr += 1;
            }
            for i in (y * w + xl) as usize..=(y * w + xr) as usize {
                seen[i / 64] |= 1 << (i % 64);
            }
            out.push((y, xl, xr));
            if y > 0 {
                st.push((xl, xr, y - 1));
            }
            if y < h - 1 {
                st.push((xl, xr, y + 1));
            }
            x = xr + 2;
        }
    }
    out
}

fn rows_mut(img: &mut Img) -> impl IndexedParallelIterator<Item = &mut [u8]> {
    let n = (img.w * 4).max(4) as usize;
    img.d.par_chunks_mut(n)
}
pub fn psx15(img: &mut Img) {
    img.d.par_chunks_mut(4).for_each(|p| {
        for k in 0..3 {
            let v = p[k] >> 3;
            p[k] = (v << 3) | (v >> 2);
        }
    });
}



pub fn flip_h(img: &mut Img) {
    rows_mut(img).for_each(|row| {
        let n = row.len() / 4;
        for i in 0..n / 2 {
            for c in 0..4 {
                row.swap(i * 4 + c, (n - 1 - i) * 4 + c);
            }
        }
    });
}
pub fn flip_v(img: &Img) -> Img {
    let n = (img.w * 4) as usize;
    let mut o = Img::new(img.w, img.h);
    o.d.par_chunks_mut(n.max(4)).enumerate().for_each(|(y, row)| {
        let sy = img.h as usize - 1 - y;
        row.copy_from_slice(&img.d[sy * n..(sy + 1) * n]);
    });
    o
}
pub fn rot90(img: &Img) -> Img {
    let (w, h) = (img.w, img.h);
    let mut o = Img::new(h, w);
    o.d.par_chunks_mut((h * 4).max(4) as usize).enumerate().for_each(|(x, row)| {
        for y in 0..h {
            let s = ((y * w + x as i32) * 4) as usize;
            let d = ((h - 1 - y) * 4) as usize;
            row[d..d + 4].copy_from_slice(&img.d[s..s + 4]);
        }
    });
    o
}

/// 0 up to `a` and 1 from `b` on, going over softly between them.
pub(super) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn resize_nearest(img: &Img, w: i32, h: i32) -> Img {
    let mut o = Img::new(w, h);
    o.d.par_chunks_mut((w * 4).max(4) as usize).enumerate().for_each(|(y, row)| {
        let sy = ((y as i64 * img.h as i64) / h as i64) as i32;
        for x in 0..w {
            let sx = ((x as i64 * img.w as i64) / w as i64) as i32;
            let s = ((sy * img.w + sx) * 4) as usize;
            row[(x * 4) as usize..(x * 4) as usize + 4].copy_from_slice(&img.d[s..s + 4]);
        }
    });
    o
}
/// The part of `img` under `r` (cut to the picture).
pub fn crop_rect(img: &Img, r: Rect) -> Img {
    let r = r.clip(img.w, img.h);
    let mut o = Img::new(r.w, r.h);
    let n = (r.w * 4) as usize;
    for y in 0..r.h {
        let s = (((r.y + y) * img.w + r.x) * 4) as usize;
        o.d[y as usize * n..(y as usize + 1) * n].copy_from_slice(&img.d[s..s + n]);
    }
    o
}
/// Crops or pads to `w` x `h`. `ax` and `ay` pick where the picture stays: 0 start, 1 middle, 2 end of each side.
pub fn crop_pad(img: &Img, w: i32, h: i32, ax: i32, ay: i32) -> Img {
    let mut o = Img::new(w, h);
    let (ox, oy) = ((w - img.w) * ax / 2, (h - img.h) * ay / 2);
    let (x0, x1) = (ox.max(0), (ox + img.w).min(w));
    if x0 >= x1 {
        return o;
    }
    for y in oy.max(0)..(oy + img.h).min(h) {
        let s = (((y - oy) * img.w + (x0 - ox)) * 4) as usize;
        let d = ((y * w + x0) * 4) as usize;
        let n = ((x1 - x0) * 4) as usize;
        o.d[d..d + n].copy_from_slice(&img.d[s..s + n]);
    }
    o
}
/// Catmull-Rom weight (a = -0.5) for a sample `t` pixels from the one being made.
fn cubic(t: f32) -> f32 {
    let t = t.abs();
    if t <= 1.0 {
        (1.5 * t - 2.5) * t * t + 1.0
    } else if t < 2.0 {
        ((-0.5 * t + 2.5) * t - 4.0) * t + 2.0
    } else {
        0.0
    }
}
/// Smooth resize by bicubic (Catmull-Rom) filtering over premultiplied colour, so transparent edges do not darken.
/// Pixel art wants `resize_nearest`, which keeps the pixels hard.
pub fn resize_bicubic(img: &Img, w: i32, h: i32) -> Img {
    let mut o = Img::new(w, h);
    // Shrinking widens the kernel by the scale, so every source pixel counts and the picture does not alias.
    let (rx, ry) = ((img.w as f32 / w as f32).max(1.0), (img.h as f32 / h as f32).max(1.0));
    let (ex, ey) = ((2.0 * rx).ceil() as i32, (2.0 * ry).ceil() as i32);
    o.d.par_chunks_mut((w * 4).max(4) as usize).enumerate().for_each(|(y, row)| {
        let fy = (y as f32 + 0.5) * img.h as f32 / h as f32 - 0.5;
        let iy = fy.floor() as i32;
        for x in 0..w {
            let fx = (x as f32 + 0.5) * img.w as f32 / w as f32 - 0.5;
            let ix = fx.floor() as i32;
            let (tx, ty) = (fx - ix as f32, fy - iy as f32);
            // [0..3] premultiplied colour sums, [3] alpha sum, weighted by the kernel.
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            for j in (1 - ey)..=ey {
                let wy = cubic((ty - j as f32) / ry);
                let sy = (iy + j).clamp(0, img.h - 1);
                for i in (1 - ex)..=ex {
                    let wgt = cubic((tx - i as f32) / rx) * wy;
                    let sx = (ix + i).clamp(0, img.w - 1);
                    let s = ((sy * img.w + sx) * 4) as usize;
                    let a = img.d[s + 3] as f32;
                    for c in 0..3 {
                        acc[c] += wgt * a * img.d[s + c] as f32;
                    }
                    acc[3] += wgt * a;
                    wsum += wgt;
                }
            }
            let p = (x * 4) as usize;
            if acc[3] > 0.0 {
                for c in 0..3 {
                    row[p + c] = (acc[c] / acc[3]).round().clamp(0.0, 255.0) as u8;
                }
            }
            row[p + 3] = (acc[3] / wsum).round().clamp(0.0, 255.0) as u8;
        }
    });
    o
}
/// Work on colours is shared out in pieces of this many bytes, whole pixels.
const PIECE: usize = 4 * 4096;

/// Gives every pixel that is not clear the colour `f` says, asking once for each colour of a piece.
pub fn map_colours(px: &mut [u8], f: impl Fn([u8; 3]) -> [u8; 3] + Sync) {
    px.par_chunks_mut(PIECE).for_each(|piece| {
        let mut known: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
        // Pixels beside each other are mostly the same.
        let mut last: Option<([u8; 3], [u8; 3])> = None;
        for p in piece.chunks_exact_mut(4).filter(|p| p[3] > 0) {
            let c = [p[0], p[1], p[2]];
            let to = match last {
                Some((from, to)) if from == c => to,
                _ => *known.entry(c).or_insert_with(|| f(c)),
            };
            last = Some((c, to));
            p[..3].copy_from_slice(&to);
        }
    });
}
/// How far two colours are apart, squared.
pub fn apart(a: [u8; 3], b: [u8; 3]) -> i32 {
    a.iter().zip(b).map(|(a, b)| (i32::from(*a) - i32::from(b)).pow(2)).sum()
}
/// The place in `list` of the colour nearest to `c`.
pub fn nearest_of(list: &[[u8; 3]], c: [u8; 3]) -> Option<usize> {
    (0..list.len()).min_by_key(|k| apart(list[*k], c))
}
pub fn quantize_palette(img: &mut Img, pal: &[[u8; 3]]) {
    map_colours(&mut img.d, |c| nearest_of(pal, c).map_or(c, |k| pal[k]));
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/ops/tests.rs"]
mod tests;

/// A small copy of an RGBA picture, at most `max` pixels a side, by nearest pixel (texture and layer previews).
pub fn thumb(w: usize, h: usize, rgba: &[u8], max: usize) -> (usize, usize, Vec<u8>) {
    let s = (max as f32 / w.max(h).max(1) as f32).min(1.0);
    let (tw, th) = (((w as f32 * s) as usize).max(1), ((h as f32 * s) as usize).max(1));
    let mut px = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        let sy = (y * h / th).min(h.saturating_sub(1));
        for x in 0..tw {
            let sx = (x * w / tw).min(w.saturating_sub(1));
            let i = (sy * w + sx) * 4;
            px.extend_from_slice(rgba.get(i..i + 4).unwrap_or(&[0; 4]));
        }
    }
    (tw, th, px)
}
