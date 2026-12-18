use super::buf::Rect;
use rayon::prelude::*;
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

pub fn hex2rgb(h: &str) -> Option<[u8; 3]> {
    let h = h.trim().trim_start_matches('#');
    let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(&h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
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
            "Grayscale",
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
pub fn constrain(tool_line: bool, x0: i32, y0: i32, x1: i32, y1: i32) -> (i32, i32) {
    let (dx, dy) = ((x1 - x0) as f32, (y1 - y0) as f32);
    if tool_line {
        let a = dy.atan2(dx);
        let q = (a / (std::f32::consts::PI / 4.0)).round() * std::f32::consts::PI / 4.0;
        let l = dx.hypot(dy);
        (x0 + (q.cos() * l).round() as i32, y0 + (q.sin() * l).round() as i32)
    } else {
        let m = dx.abs().max(dy.abs()) as i32;
        (x0 + if dx < 0.0 { -m } else { m }, y0 + if dy < 0.0 { -m } else { m })
    }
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

/// Every pixel of the picture within `tol_pct` of the colour at (x0, y0), wherever it is: the magic wand with
/// Contiguous off (spans as `flood_spans`, row by row).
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
pub fn invert(img: &mut Img) {
    img.d.par_chunks_mut(4).for_each(|p| {
        p[0] = 255 - p[0];
        p[1] = 255 - p[1];
        p[2] = 255 - p[2];
    });
}
pub fn psx15(img: &mut Img) {
    img.d.par_chunks_mut(4).for_each(|p| {
        for k in 0..3 {
            let v = p[k] >> 3;
            p[k] = (v << 3) | (v >> 2);
        }
    });
}
pub fn posterize(img: &mut Img, levels: i32) {
    let s = 255.0 / (levels.max(2) - 1) as f32;
    img.d.par_chunks_mut(4).for_each(|p| {
        for k in 0..3 {
            p[k] = ((p[k] as f32 / s).round() * s).round().clamp(0.0, 255.0) as u8;
        }
    });
}
/// `at` is where `img` starts on the canvas, so the pattern lines up with the canvas whatever part is dithered.
pub fn ordered_dither(img: &mut Img, levels: i32, at: [i32; 2]) {
    let s = 255.0 / (levels.max(2) - 1) as f32;
    rows_mut(img).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_mut(4).enumerate() {
            let t = bayer_t(x as i32 + at[0], y as i32 + at[1]) - 0.5;
            for k in 0..3 {
                p[k] = (((p[k] as f32 + t * s) / s).round() * s).clamp(0.0, 255.0) as u8;
            }
        }
    });
}
/// The shape a screentone's dots grow in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Round,
    Square,
    Diamond,
    Line,
}

/// What a screentone is printed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToneInk {
    /// Dots in one colour on a clear layer (a manga tone layer).
    Tone,
    /// Black dots on white.
    Mono,
    /// One screen for each of red, green and blue, each at its own angle (a colour halftone print).
    Rgb,
}

/// Halftone and screentone settings (QA-0207).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halftone {
    /// Distance between dot centres, in pixels.
    pub cell: f32,
    /// Screen angle in degrees.
    pub angle: f32,
    pub dot: Dot,
    pub ink: ToneInk,
    /// One even tone at `density` instead of the picture's lightness (a screentone fill).
    pub flat: bool,
    /// Ink share of a flat tone, 0 to 100 %.
    pub density: f32,
    /// The colour of Tone dots.
    pub colour: [u8; 3],
    /// Canvas position of the image's top-left pixel, so screens line up across separate uses.
    pub at: [i32; 2],
}

impl Default for Halftone {
    fn default() -> Self {
        Self { cell: 8.0, angle: 45.0, dot: Dot::Round, ink: ToneInk::Mono, flat: false, density: 30.0, colour: [0, 0, 0], at: [0, 0] }
    }
}

/// The share of a cell a dot covers when its edge reaches (u, v), the offset from the dot's centre in cells (-0.5 to 0.5).
/// A point is inked when this is below the ink share, so the inked area matches the tone.
pub fn dot_area(dot: Dot, u: f32, v: f32) -> f32 {
    use std::f32::consts::PI;
    let (u, v) = (u.abs(), v.abs());
    match dot {
        Dot::Square => (u.max(v) * 2.0).powi(2),
        Dot::Line => v * 2.0,
        Dot::Diamond => {
            let r = u + v;
            if r <= 0.5 { 2.0 * r * r } else { 1.0 - 2.0 * (1.0 - r).powi(2) }
        }
        Dot::Round => {
            let r2 = u * u + v * v;
            let r = r2.sqrt();
            if r <= 0.5 { PI * r2 } else { (PI * r2 - 4.0 * (r2 * (0.5 / r).acos() - 0.5 * (r2 - 0.25).sqrt())).min(1.0) }
        }
    }
}

/// Sub-pixel samples of a pixel (3 x 3): fewer made small cells jagged and moiré-prone.
const SAMPLES: [(f32, f32); 9] = [
    (1.0 / 6.0, 1.0 / 6.0),
    (0.5, 1.0 / 6.0),
    (5.0 / 6.0, 1.0 / 6.0),
    (1.0 / 6.0, 0.5),
    (0.5, 0.5),
    (5.0 / 6.0, 0.5),
    (1.0 / 6.0, 5.0 / 6.0),
    (0.5, 5.0 / 6.0),
    (5.0 / 6.0, 5.0 / 6.0),
];

/// How much of the pixel at (x, y) the screen inks for an ink share `ink` (0 to 1), from 2x2 samples.
pub fn tone_cover(dot: Dot, cell: f32, turn: (f32, f32), x: f32, y: f32, ink: f32) -> f32 {
    if ink <= 0.0 {
        return 0.0;
    }
    if ink >= 1.0 {
        return 1.0;
    }
    let (c, s) = turn;
    let mut n = 0;
    for (dx, dy) in SAMPLES {
        let (px, py) = (x + dx, y + dy);
        let (gx, gy) = ((px * c + py * s) / cell, (py * c - px * s) / cell);
        if dot_area(dot, gx - gx.round(), gy - gy.round()) < ink {
            n += 1;
        }
    }
    n as f32 / SAMPLES.len() as f32
}

/// Turns the picture into a halftone screen: darker parts get bigger dots. With `flat`, fills it with one even screentone.
pub fn halftone(img: &mut Img, h: &Halftone) {
    let cell = h.cell.max(2.0);
    let turn = |deg: f32| {
        let a = deg.to_radians();
        (a.cos(), a.sin())
    };
    let screens = [turn(h.angle - 30.0), turn(h.angle + 30.0), turn(h.angle - 45.0)];
    let main = turn(h.angle);
    let flat = h.flat.then(|| (h.density / 100.0).clamp(0.0, 1.0));
    let (ox, oy) = (h.at[0] as f32, h.at[1] as f32);
    rows_mut(img).enumerate().for_each(|(y, row)| {
        let fy = y as f32 + oy;
        for (x, p) in row.chunks_mut(4).enumerate() {
            let fx = x as f32 + ox;
            match h.ink {
                ToneInk::Rgb => {
                    for k in 0..3 {
                        let ink = flat.unwrap_or(1.0 - p[k] as f32 / 255.0);
                        p[k] = ((1.0 - tone_cover(h.dot, cell, screens[k], fx, fy, ink)) * 255.0).round() as u8;
                    }
                }
                ToneInk::Mono => {
                    let ink = flat.unwrap_or_else(|| 1.0 - super::adjust::luma(p));
                    p[..3].fill(((1.0 - tone_cover(h.dot, cell, main, fx, fy, ink)) * 255.0).round() as u8);
                }
                ToneInk::Tone => {
                    let ink = flat.unwrap_or_else(|| 1.0 - super::adjust::luma(p));
                    let a = if flat.is_some() { 1.0 } else { p[3] as f32 / 255.0 };
                    let c = tone_cover(h.dot, cell, main, fx, fy, ink);
                    p[..3].copy_from_slice(&h.colour);
                    p[3] = (c * a * 255.0).round() as u8;
                }
            }
            if flat.is_some() && h.ink != ToneInk::Tone {
                p[3] = 255;
            }
        }
    });
}
pub fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
/// `at` is where `img` starts on the canvas: each canvas pixel gets the same grain whatever part is filtered.
pub fn add_noise(img: &mut Img, amt: f32, seed: u32, at: [i32; 2]) {
    rows_mut(img).enumerate().for_each(|(y, row)| {
        let cy = (y as i32 + at[1]) as u32;
        for (x, p) in row.chunks_mut(4).enumerate() {
            let cx = (x as i32 + at[0]) as u32;
            let key = hash32(cx ^ hash32(cy ^ seed.wrapping_mul(0x9e3779b9)));
            let n = (key as f32 / u32::MAX as f32 - 0.5) * amt * 2.55;
            for k in 0..3 {
                p[k] = (p[k] as f32 + n).round().clamp(0.0, 255.0) as u8;
            }
        }
    });
}
/// Gaussian blur of `radius` pixels (the standard deviation), edges clamped, colour weighted by alpha so clear
/// pixels do not darken the edges.
pub fn blur(img: &mut Img, radius: f32) {
    let r = radius.clamp(0.1, 100.0);
    let (w, h) = (img.w, img.h);
    let mut a: Vec<f32> = img
        .d
        .chunks_exact(4)
        .flat_map(|p| {
            let al = p[3] as f32 / 255.0;
            [p[0] as f32 * al, p[1] as f32 * al, p[2] as f32 * al, p[3] as f32]
        })
        .collect();
    let mut b = vec![0.0f32; a.len()];
    if r > EXACT_BLUR {
        // Three box blurs by running sums cost the same at any radius; the exact kernel reached 601 taps (B7).
        let (wu, hu) = (w as usize, h as usize);
        let radii = gauss_boxes(r);
        for k in radii {
            box_rows(&a, &mut b, wu, k);
            std::mem::swap(&mut a, &mut b);
        }
        transpose(&a, &mut b, wu, hu);
        std::mem::swap(&mut a, &mut b);
        for k in radii {
            box_rows(&a, &mut b, hu, k);
            std::mem::swap(&mut a, &mut b);
        }
        transpose(&a, &mut b, hu, wu);
        std::mem::swap(&mut a, &mut b);
    } else {
        let reach = (r * 3.0).ceil() as i32;
        let mut k: Vec<f32> = (-reach..=reach).map(|i| (-((i * i) as f32) / (2.0 * r * r)).exp()).collect();
        let sum: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= sum);
        gauss_pass(&mut a, &mut b, w, h, &k, reach);
    }
    img.d.par_chunks_mut(4).zip(a.par_chunks(4)).for_each(|(p, v)| {
        let al = v[3] / 255.0;
        for c in 0..3 {
            p[c] = if al > 0.0 { (v[c] / al).round().clamp(0.0, 255.0) as u8 } else { 0 };
        }
        p[3] = v[3].round().clamp(0.0, 255.0) as u8;
    });
}

/// Up to this radius `blur` uses the exact Gaussian kernel (at most 19 taps): box blurs are coarse when small.
const EXACT_BLUR: f32 = 3.0;

/// The radii of three box blurs that together come close to a Gaussian of standard deviation `sigma`.
fn gauss_boxes(sigma: f32) -> [usize; 3] {
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lo = ideal.floor() as i32;
    if lo % 2 == 0 {
        lo -= 1;
    }
    let m = ((12.0 * sigma * sigma - (3 * lo * lo + 12 * lo + 9) as f32) / (-4 * lo - 4) as f32).round() as i32;
    std::array::from_fn(|i| ((if (i as i32) < m { lo } else { lo + 2 }) as usize - 1) / 2)
}

/// One box blur of radius `r` along every row of `src` (RGBA, rows `w` pixels), edges clamped, by running sums.
fn box_rows(src: &[f32], dst: &mut [f32], w: usize, r: usize) {
    let row = (w * 4).max(4);
    let span = (2 * r + 1) as f32;
    dst.par_chunks_mut(row).zip(src.par_chunks(row)).for_each(|(out, inp)| {
        let px = |i: isize| {
            let i = i.clamp(0, w as isize - 1) as usize * 4;
            [inp[i], inp[i + 1], inp[i + 2], inp[i + 3]]
        };
        let r = r as isize;
        let mut sum = [0.0f32; 4];
        for j in -r..=r {
            let p = px(j);
            for c in 0..4 {
                sum[c] += p[c];
            }
        }
        for x in 0..w {
            for c in 0..4 {
                out[x * 4 + c] = sum[c] / span;
            }
            let (add, sub) = (px(x as isize + r + 1), px(x as isize - r));
            for c in 0..4 {
                sum[c] += add[c] - sub[c];
            }
        }
    });
}

/// `src` (RGBA, `w` by `h`) turned on its side into `dst` (`h` by `w`), so columns can be blurred as rows.
fn transpose(src: &[f32], dst: &mut [f32], w: usize, h: usize) {
    dst.par_chunks_mut((h * 4).max(4)).enumerate().for_each(|(x, out)| {
        for y in 0..h {
            let i = (y * w + x) * 4;
            out[y * 4..y * 4 + 4].copy_from_slice(&src[i..i + 4]);
        }
    });
}

/// The exact Gaussian `k` (half-width `reach`) along rows into `b`, then along columns back into `a`.
fn gauss_pass(a: &mut [f32], b: &mut [f32], w: i32, h: i32, k: &[f32], reach: i32) {
    let row = (w * 4) as usize;
    b.par_chunks_mut(row.max(4)).enumerate().for_each(|(y, out)| {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (j, kv) in k.iter().enumerate() {
                let sx = (x + j as i32 - reach).clamp(0, w - 1);
                let i = y * row + (sx * 4) as usize;
                for c in 0..4 {
                    acc[c] += a[i + c] * kv;
                }
            }
            out[(x * 4) as usize..(x * 4) as usize + 4].copy_from_slice(&acc);
        }
    });
    a.par_chunks_mut(row.max(4)).enumerate().for_each(|(y, out)| {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (j, kv) in k.iter().enumerate() {
                let sy = (y as i32 + j as i32 - reach).clamp(0, h - 1) as usize;
                let i = sy * row + (x * 4) as usize;
                for c in 0..4 {
                    acc[c] += b[i + c] * kv;
                }
            }
            out[(x * 4) as usize..(x * 4) as usize + 4].copy_from_slice(&acc);
        }
    });
}
/// Unsharp mask: the picture plus `amount` (1.0 is 100%) times what a blur of `radius` took out. Alpha is kept.
pub fn sharpen(img: &mut Img, radius: f32, amount: f32) {
    let mut soft = img.clone();
    blur(&mut soft, radius);
    img.d.par_chunks_mut(4).zip(soft.d.par_chunks(4)).for_each(|(p, s)| {
        for c in 0..3 {
            p[c] = (p[c] as f32 + (p[c] as f32 - s[c] as f32) * amount).round().clamp(0.0, 255.0) as u8;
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
pub fn offset_wrap(img: &Img, dx: i32, dy: i32) -> Img {
    let (w, h) = (img.w, img.h);
    let mut o = Img::new(w, h);
    o.d.par_chunks_mut((w * 4).max(4) as usize).enumerate().for_each(|(y, row)| {
        let sy = (y as i32 - dy).rem_euclid(h);
        for x in 0..w {
            let sx = (x - dx).rem_euclid(w);
            let s = ((sy * w + sx) * 4) as usize;
            row[(x * 4) as usize..(x * 4) as usize + 4].copy_from_slice(&img.d[s..s + 4]);
        }
    });
    o
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn make_seamless(img: &Img, blend: f32) -> Img {
    let (w, h) = (img.w, img.h);
    let sh = offset_wrap(img, w >> 1, h >> 1);
    let mut o = Img::new(w, h);
    o.d.par_chunks_mut((w * 4).max(4) as usize).enumerate().for_each(|(y, row)| {
        let ty = 1.0 - ((2.0 * (y as f32 + 0.5) / h as f32) - 1.0).abs();
        for x in 0..w {
            let tx = 1.0 - ((2.0 * (x as f32 + 0.5) / w as f32) - 1.0).abs();
            let a = smooth(0.0, blend.max(0.02), tx.min(ty));
            let i = ((y as i32 * w + x) * 4) as usize;
            for c in 0..4 {
                row[(x * 4) as usize + c] = (img.d[i + c] as f32 * a + sh.d[i + c] as f32 * (1.0 - a)).round() as u8;
            }
        }
    });
    o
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
pub fn hsbc(img: &mut Img, hue: f32, sat: f32, bri: f32, con: f32) {
    let f = (100.0 + con) / 100.0;
    let cf = f * f;
    img.d.par_chunks_mut(4).for_each(|p| {
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let l = (mx + mn) / 2.0;
        let dl = mx - mn;
        let (mut hh, mut s) = (0.0, 0.0);
        if dl > 0.0 {
            s = if l > 0.5 { dl / (2.0 - mx - mn) } else { dl / (mx + mn) };
            hh = if mx == r {
                (g - b) / dl + if g < b { 6.0 } else { 0.0 }
            } else if mx == g {
                (b - r) / dl + 2.0
            } else {
                (r - g) / dl + 4.0
            };
            hh *= 60.0;
        }
        hh = (hh + hue + 360.0).rem_euclid(360.0);
        s = (s * (100.0 + sat) / 100.0).clamp(0.0, 1.0);
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let pp = 2.0 * l - q;
        let hf = |t: f32| {
            let t = (t + 360.0).rem_euclid(360.0);
            if t < 60.0 {
                pp + (q - pp) * t / 60.0
            } else if t < 180.0 {
                q
            } else if t < 240.0 {
                pp + (q - pp) * (240.0 - t) / 60.0
            } else {
                pp
            }
        };
        let o = if s == 0.0 { [l, l, l] } else { [hf(hh + 120.0), hf(hh), hf(hh - 120.0)] };
        for k in 0..3 {
            p[k] = (((o[k] * 255.0 + bri * 2.55) - 128.0) * cf + 128.0).round().clamp(0.0, 255.0) as u8;
        }
    });
}
pub fn extract_palette(img: &Img, n: usize) -> Vec<[u8; 3]> {
    let step = ((img.d.len() / 4) / 20000).max(1);
    let mut px: Vec<[u8; 3]> = vec![];
    for i in (0..img.d.len() / 4).step_by(step) {
        let p = &img.d[i * 4..i * 4 + 4];
        if p[3] > 8 {
            px.push([p[0], p[1], p[2]]);
        }
    }
    if px.is_empty() {
        return vec![];
    }
    let mut boxes = vec![px];
    while boxes.len() < n {
        let Some((bi, _)) = boxes.iter().enumerate().filter(|(_, b)| b.len() > 1).max_by_key(|(_, b)| b.len()) else { break };
        let mut b = boxes.swap_remove(bi);
        let (mut ch, mut rg) = (0, -1i32);
        for c in 0..3 {
            let lo = b.iter().map(|p| p[c]).min().unwrap() as i32;
            let hi = b.iter().map(|p| p[c]).max().unwrap() as i32;
            if hi - lo > rg {
                rg = hi - lo;
                ch = c;
            }
        }
        if rg <= 0 {
            boxes.push(vec![b[0]]);
            continue;
        }
        b.sort_unstable_by_key(|p| p[ch]);
        let mid = b.len() / 2;
        let hi = b.split_off(mid);
        boxes.push(b);
        boxes.push(hi);
    }
    boxes
        .iter()
        .map(|b| {
            let mut s = [0u64; 3];
            for p in b {
                for c in 0..3 {
                    s[c] += p[c] as u64;
                }
            }
            [(s[0] / b.len() as u64) as u8, (s[1] / b.len() as u64) as u8, (s[2] / b.len() as u64) as u8]
        })
        .collect()
}
pub fn quantize_palette(img: &mut Img, pal: &[[u8; 3]]) {
    if pal.is_empty() {
        return;
    }
    img.d.par_chunks_mut(8192).for_each(|chunk| {
        let mut cache: HashMap<u32, [u8; 3]> = HashMap::new();
        for p in chunk.chunks_mut(4) {
            if p[3] == 0 {
                continue;
            }
            let key = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
            let r = *cache.entry(key).or_insert_with(|| {
                *pal.iter()
                    .min_by_key(|c| {
                        (c[0] as i32 - p[0] as i32).pow(2) + (c[1] as i32 - p[1] as i32).pow(2) + (c[2] as i32 - p[2] as i32).pow(2)
                    })
                    .unwrap()
            });
            p[0] = r[0];
            p[1] = r[1];
            p[2] = r[2];
        }
    });
}
pub fn quantize_median(img: &mut Img, n: usize) {
    let p = extract_palette(img, n);
    quantize_palette(img, &p);
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/ops/tests.rs"]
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
