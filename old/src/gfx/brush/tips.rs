mod shapes;
use serde::{Deserialize, Serialize};
pub use shapes::cells;

/// The whole number at or below `v`, and what is left. Not `floor`, which calls a function on processors as old as Kiln
/// supports: far too slow for every pixel of a big stamp.
#[inline]
pub(super) fn floor_rest(v: f32) -> (i32, f32) {
    let i = v as i32;
    let i = i - i32::from(i as f32 > v);
    (i, v - i as f32)
}

/// The whole number at or above `v`, without a function call either.
#[inline]
pub(super) fn ceil(v: f32) -> i32 {
    -floor_rest(-v).0
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}
impl Mask {
    pub fn sample(&self, u: f32, v: f32, wrap: bool) -> f32 {
        let (x, y) = (u * self.w as f32 - 0.5, v * self.h as f32 - 0.5);
        let ((x0, fx), (y0, fy)) = (floor_rest(x), floor_rest(y));
        let (w, h) = (self.w as i32, self.h as i32);
        let at = |xi: i32, yi: i32| -> f32 {
            if xi < 0 || yi < 0 || xi >= w || yi >= h { 0.0 } else { self.a[yi as usize * self.w + xi as usize] as f32 / 255.0 }
        };
        let next = |i: i32, n: i32| if wrap && i + 1 == n { 0 } else { i + 1 };
        let (x0, y0) = if wrap { (x0.rem_euclid(w), y0.rem_euclid(h)) } else { (x0, y0) };
        let (x1, y1) = (next(x0, w), next(y0, h));
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bot = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        top * (1.0 - fy) + bot * fy
    }
    /// Adds `share` of `sample` to each of `out`, evenly from `first` to `last` (u, v); nothing outside the picture.
    fn add_row(&self, first: (f32, f32), last: (f32, f32), share: f32, out: &mut [f32]) {
        let steps = (out.len().max(2) - 1) as f32;
        let (du, dv) = ((last.0 - first.0) / steps, (last.1 - first.1) / steps);
        let (w, h) = (self.w as f32, self.h as f32);
        // Eight pixels at once: only reading the picture goes one by one.
        for (n, out) in out.chunks_mut(8).enumerate() {
            let along: [f32; 8] = std::array::from_fn(|k| (n * 8 + k) as i32 as f32);
            let (u, v) = (along.map(|i| first.0 + du * i), along.map(|i| first.1 + dv * i));
            let (x, y) = (u.map(|u| u * w - 0.5), v.map(|v| v * h - 0.5));
            // Most pixels lie well inside, where nothing needs to be checked for each of the four read.
            let inside = |k: usize| x[k] >= 0.0 && y[k] >= 0.0 && x[k] < w - 1.0 && y[k] < h - 1.0;
            if out.len() == 8 && inside(0) && inside(7) {
                let (ix, iy) = (x.map(|x| x as i32), y.map(|y| y as i32));
                let mut four = [[0.0f32; 8]; 4];
                for k in 0..8 {
                    let at = iy[k] as usize * self.w + ix[k] as usize;
                    if let (Some(&[a, b]), Some(&[c, d])) = (self.a[at..].first_chunk(), self.a[at + self.w..].first_chunk()) {
                        [four[0][k], four[1][k], four[2][k], four[3][k]] = [a, b, c, d].map(|v| i32::from(v) as f32);
                    }
                }
                let [a, b, c, d] = four;
                for k in 0..8 {
                    let (fx, fy) = (x[k] - ix[k] as f32, y[k] - iy[k] as f32);
                    let (top, bottom) = (a[k] + (b[k] - a[k]) * fx, c[k] + (d[k] - c[k]) * fx);
                    out[k] += (top + (bottom - top) * fy) * (share / 255.0);
                }
                continue;
            }
            for (k, out) in out.iter_mut().enumerate() {
                if (0.0..=1.0).contains(&u[k]) && (0.0..=1.0).contains(&v[k]) {
                    *out += self.sample(u[k], v[k], false) * share;
                }
            }
        }
    }
    pub fn from_png(b: &[u8]) -> Option<Mask> {
        let (w, h, px) = crate::imgfmt::decode_rgba(b)?;
        Mask::from_rgba(w as usize, h as usize, &px)
    }
    /// A picture's pixels (RGBA, row by row) as a mask: a picture with see-through parts paints where it has colour, an
    /// opaque one where it is dark.
    pub fn from_rgba(w: usize, h: usize, px: &[u8]) -> Option<Mask> {
        if w == 0 || h == 0 || px.len() != w * h * 4 {
            return None;
        }
        let has_alpha = px.chunks_exact(4).any(|c| c[3] < 250);
        let a = px
            .chunks_exact(4)
            .map(|c| if has_alpha { c[3] } else { 255 - ((c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) / 10) as u8 })
            .collect();
        Some(Mask { w, h, a })
    }
    /// The mask scaled down (box average) so its longer side is at most `max`; a smaller one is returned as it is.
    pub fn shrunk(&self, max: usize) -> Mask {
        let longest = self.w.max(self.h);
        if longest <= max || max == 0 {
            return self.clone();
        }
        let k = longest as f32 / max as f32;
        let (w, h) = (((self.w as f32 / k).round() as usize).max(1), ((self.h as f32 / k).round() as usize).max(1));
        let mut a = vec![0u8; w * h];
        for y in 0..h {
            let (y0, y1) = ((y as f32 * k) as usize, (((y + 1) as f32 * k).ceil() as usize).clamp(1, self.h));
            for x in 0..w {
                let (x0, x1) = ((x as f32 * k) as usize, (((x + 1) as f32 * k).ceil() as usize).clamp(1, self.w));
                let (mut sum, mut n) = (0u32, 0u32);
                for yy in y0.min(y1 - 1)..y1 {
                    for xx in x0.min(x1 - 1)..x1 {
                        sum += self.a[yy * self.w + xx] as u32;
                        n += 1;
                    }
                }
                a[y * w + x] = (sum / n.max(1)) as u8;
            }
        }
        Mask { w, h, a }
    }
    /// A picture as stored in a brush's tip: black with the mask as alpha, at most `TIP_MAX` px a side, so a big photo
    /// does not slow every stamp. Dark or transparent-free pictures paint where they are dark, as `from_png` reads them.
    pub fn tip_png(&self) -> Vec<u8> {
        let m = self.shrunk(TIP_MAX);
        let px: Vec<u8> = m.a.iter().flat_map(|v| [0, 0, 0, *v]).collect();
        crate::imgfmt::png(m.w as u32, m.h as u32, &px, image::ExtendedColorType::Rgba8).unwrap_or_default()
    }
    pub fn png(&self, invert: bool) -> Vec<u8> {
        let px: Vec<u8> = self.a.iter().map(|v| if invert { 255 - v } else { *v }).collect();
        crate::imgfmt::png(self.w as u32, self.h as u32, &px, image::ExtendedColorType::L8).unwrap_or_default()
    }
    pub fn baked(&self, angle: f32, fx: bool, fy: bool) -> Mask {
        if angle.abs() < 0.01 && !fx && !fy {
            return self.clone();
        }
        let n = ((self.w * self.w + self.h * self.h) as f32).sqrt().ceil() as usize;
        let (s, c) = (-angle.to_radians()).sin_cos();
        let mut a = vec![0u8; n * n];
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 + 0.5 - n as f32 * 0.5, y as f32 + 0.5 - n as f32 * 0.5);
                let (mut lx, mut ly) = (dx * c - dy * s, dx * s + dy * c);
                if fx {
                    lx = -lx;
                }
                if fy {
                    ly = -ly;
                }
                a[y * n + x] = (self.sample(lx / self.w as f32 + 0.5, ly / self.h as f32 + 0.5, false) * 255.0) as u8;
            }
        }
        Mask { w: n, h: n, a }
    }
}

/// A mask with copies of itself at half, quarter... size (a mip chain), so a picture drawn smaller than it is (a 256 px
/// tip as a 20 px stamp, a grain at half scale) is read from a copy of about its drawn size. Reading the full picture
/// at one point per canvas pixel skips most of its detail and leaves hatching and moiré (stroke quality, QA-0267 follow-up).
#[derive(Clone, Debug, PartialEq)]
pub struct Mips {
    levels: Vec<Mask>,
}
impl Mips {
    pub fn new(m: Mask) -> Mips {
        let mut levels = vec![m];
        loop {
            let m = levels.last().expect("starts with one level");
            if m.w <= 1 && m.h <= 1 {
                break;
            }
            let (w, h) = (m.w.div_ceil(2), m.h.div_ceil(2));
            let mut a = vec![0u8; w * h];
            for y in 0..h {
                for x in 0..w {
                    let (mut sum, mut n) = (0u32, 0u32);
                    for (xx, yy) in [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)] {
                        if xx < m.w && yy < m.h {
                            sum += m.a[yy * m.w + xx] as u32;
                            n += 1;
                        }
                    }
                    a[y * w + x] = ((sum + n / 2) / n) as u8;
                }
            }
            levels.push(Mask { w, h, a });
        }
        Mips { levels }
    }
    /// The picture at full size.
    pub fn full(&self) -> &Mask {
        &self.levels[0]
    }
    /// `Mask::sample` where one canvas pixel spans `texels` pixels of the full picture.
    pub fn sample(&self, u: f32, v: f32, wrap: bool, texels: f32) -> f32 {
        self.drawn(texels).sample(u, v, wrap)
    }
    /// The picture as read where one canvas pixel spans `texels` pixels of it: between the two copies nearest that size
    /// (trilinear), so it neither aliases when drawn small nor blurs when drawn at its size.
    pub fn drawn(&self, texels: f32) -> Drawn<'_> {
        // Bilinear reading already blends 2 x 2 pixels, so a copy up to twice the drawn size does not alias yet; one
        // level sharper also keeps small sparse tips (splatter dots) from fading to a grey haze under Max blending.
        if texels <= 2.0 {
            return Drawn { near: self.full(), far: None };
        }
        let lod = ((texels.log2() - MIP_BIAS).max(0.0)).min((self.levels.len() - 1) as f32);
        let i = lod.floor() as usize;
        let f = lod - i as f32;
        Drawn { near: &self.levels[i], far: self.levels.get(i + 1).filter(|_| f >= 0.01).map(|m| (m, f)) }
    }
}

/// A picture read at one size (`Mips::drawn`): worked out once for a stamp, then read for each of its pixels.
#[derive(Clone, Copy)]
pub struct Drawn<'a> {
    near: &'a Mask,
    /// The next smaller copy and how much of it to take.
    far: Option<(&'a Mask, f32)>,
}
impl Drawn<'_> {
    pub fn sample(&self, u: f32, v: f32, wrap: bool) -> f32 {
        let a = self.near.sample(u, v, wrap);
        self.far.map_or(a, |(m, f)| a + (m.sample(u, v, wrap) - a) * f)
    }
    /// `sample` for each of `out`, evenly from `first` to `last` (u, v), and 0 outside the picture.
    pub fn sample_row(&self, first: (f32, f32), last: (f32, f32), out: &mut [f32]) {
        out.fill(0.0);
        self.near.add_row(first, last, 1.0 - self.far.map_or(0.0, |(_, f)| f), out);
        if let Some((m, f)) = self.far {
            m.add_row(first, last, f, out);
        }
    }
}

/// How many levels sharper than the drawn size `Mips::sample` reads (`drawn` answers up to 2 to this power at once).
const MIP_BIAS: f32 = 1.0;

/// The longest side of an imported tip picture.
pub const TIP_MAX: usize = 256;

/// An image file (any format Kiln reads) as the bytes to keep in a brush's tip: a transparent picture paints where it
/// has colour, an opaque one where it is dark (white is empty). None if unreadable.
pub fn import_tip(file: &[u8]) -> Option<Vec<u8>> {
    let m = Mask::from_png(file)?;
    let out = m.tip_png();
    (!out.is_empty()).then_some(out)
}

/// An image file as a tip that keeps its colours and transparency (for the Colour image, Lightness map and Gradient map
/// tip modes), shrunk to at most `TIP_MAX` px a side. None if unreadable.
pub fn import_tip_coloured(file: &[u8]) -> Option<Vec<u8>> {
    let (w, h, px) = crate::imgfmt::decode_rgba(file)?;
    let (w, h) = (w as usize, h as usize);
    let k = (w.max(h) as f32 / TIP_MAX as f32).max(1.0);
    let (nw, nh) = (((w as f32 / k).round() as usize).max(1), ((h as f32 / k).round() as usize).max(1));
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        let (y0, y1) = ((y as f32 * k) as usize, (((y + 1) as f32 * k).ceil() as usize).clamp(1, h));
        for x in 0..nw {
            let (x0, x1) = ((x as f32 * k) as usize, (((x + 1) as f32 * k).ceil() as usize).clamp(1, w));
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for yy in y0.min(y1 - 1)..y1 {
                for xx in x0.min(x1 - 1)..x1 {
                    (0..4).for_each(|c| sum[c] += px[(yy * w + xx) * 4 + c] as u32);
                    n += 1;
                }
            }
            out.extend(sum.map(|v| (v / n.max(1)) as u8));
        }
    }
    let png = crate::imgfmt::png(nw as u32, nh as u32, &out, image::ExtendedColorType::Rgba8).unwrap_or_default();
    (!png.is_empty()).then_some(png)
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Pic {
    pub builtin: String,
    #[serde(skip)]
    pub png: Vec<u8>,
    /// An animated tip's frames after the first (`png` is frame 0), each a picture like `png`; empty for a still tip.
    #[serde(skip)]
    pub frames: Vec<Vec<u8>>,
}

pub const TIPS: &[&str] = &[
    "Round",
    "Soft round",
    "Pencil",
    "Chalk",
    "Ink blob",
    "Splatter",
    "Square",
    "Flat bristle",
    "Charcoal",
    "Leaf",
    "Star",
    "Dry bristle",
    "Sponge",
    "Stipple",
    "Pastel",
    "Chalk stick",
    "Rake",
    "Grass",
    "Foliage",
    "Cloud",
    "Graphite",
    "Worn round",
    "Heart",
    "Lace heart",
    "Fern",
    "Ivy leaf",
    "Petal",
    "Bubble",
    "Dotted ring",
    "Sparkle",
    "Ripples",
    "Crackle",
    "Strands",
    "Scratches",
    "Debris",
    "Pitted",
    "Worn square",
    "Broken chalk",
    "Machine parts",
    "Blobs",
    "Claws",
    "Spines",
    "Bloom",
    "Scribble",
    "Drops",
    "Dapples",
    "Hatch lines",
    "Ridge",
];
/// The first tips are 128 × 128; the rest are 256 × 256, because their fine detail (blades, leaves, crumbs) needs it on
/// big stamps.
const SMALL_TIPS: usize = 15;
pub const GRAINS: &[&str] = &[
    "Paper",
    "Canvas",
    "Noise",
    "Sponge",
    "Linen",
    "Rough",
    "Watercolour paper",
    "Charcoal paper",
    "Stipple",
    "Gesso",
    "Hatching",
    "Coarse canvas",
    "Screentone",
    "Halftone",
    "Blotches",
    "Creases",
    "Scale skin",
];

/// 0 to 1 at random, the same each time for the same numbers.
pub fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE35);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 13;
    (v >> 8) as f32 / 16_777_216.0
}
fn vnoise(x: f32, y: f32, per: i32, s: u32) -> f32 {
    let (x0, y0) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: i32, b: i32| hash(a.rem_euclid(per), b.rem_euclid(per), s);
    let t = h(x0, y0) + (h(x0 + 1, y0) - h(x0, y0)) * sx;
    let b = h(x0, y0 + 1) + (h(x0 + 1, y0 + 1) - h(x0, y0 + 1)) * sx;
    t + (b - t) * sy
}
/// Soft noise from 0 to 1 that repeats every `per` cells: `oct` layers of it, each half as large.
pub fn fbm(x: f32, y: f32, per: i32, s: u32, oct: u32) -> f32 {
    let (mut v, mut amp, mut f, mut tot) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..oct {
        v += vnoise(x * f, y * f, per * f as i32, s + o) * amp;
        tot += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    v / tot
}

pub fn builtin_tip(name: &str) -> Mask {
    let n = if TIPS.iter().position(|t| *t == name).is_some_and(|k| k >= SMALL_TIPS) { 256usize } else { 128 };
    let mut a = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            let r = (u * u + v * v).sqrt();
            let (xi, yi) = (x as i32, y as i32);
            let edge = |r: f32, w: f32| (1.0 - (r - (1.0 - w)) / w).clamp(0.0, 1.0);
            let c = match name {
                "Soft round" => (1.0 - r).max(0.0).powf(1.6),
                "Pencil" => edge(r, 0.08) * (0.35 + 0.65 * (hash(xi, yi, 3) > 0.45) as u8 as f32) * (0.6 + 0.4 * hash(xi / 2, yi / 2, 9)),
                "Chalk" => {
                    let rr = r + (fbm(u * 3.0 + 9.0, v * 3.0, 64, 4, 3) - 0.5) * 0.5;
                    edge(rr, 0.1) * (fbm(u * 18.0, v * 18.0, 256, 7, 2) * 1.6 - 0.2).clamp(0.0, 1.0)
                }
                "Ink blob" => {
                    let ang = v.atan2(u);
                    let rr = r / (0.82 + 0.1 * (ang * 3.0).sin() + 0.06 * (ang * 7.0 + 1.0).sin());
                    edge(rr, 0.05)
                }
                "Splatter" => {
                    let mut m: f32 = 0.0;
                    for k in 0..22 {
                        let (cx, cy) = (hash(k, 1, 5) * 1.6 - 0.8, hash(k, 2, 5) * 1.6 - 0.8);
                        let rad = 0.04 + hash(k, 3, 5).powi(3) * 0.28;
                        let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt();
                        m = m.max(edge(d / rad, 0.2));
                    }
                    if r > 1.0 { 0.0 } else { m }
                }
                "Square" => {
                    let d = u.abs().max(v.abs());
                    edge(d, 0.04)
                }
                "Flat bristle" => {
                    let bristle = (hash(((u + 1.0) * 26.0) as i32, 0, 11) * 0.7 + 0.3) * (0.7 + 0.3 * hash(xi / 3, yi, 2));
                    let d = (u.abs() * 1.0).max(v.abs() * 3.2);
                    edge(d, 0.15) * bristle
                }
                "Charcoal" => {
                    let rr = r + (fbm(u * 2.0, v * 2.0 + 4.0, 64, 8, 3) - 0.5) * 0.6;
                    edge(rr, 0.25) * (fbm(u * 30.0, v * 6.0, 512, 1, 2) * 1.8 - 0.4).clamp(0.0, 1.0)
                }
                "Leaf" => {
                    let d = (u * u / 0.9 + (v * 2.4).powi(2)).sqrt() + if u.abs() < 0.03 { 0.4 } else { 0.0 } * (1.0 - u.abs() / 0.03);
                    edge(d, 0.08)
                }
                "Star" => {
                    let ang = v.atan2(u);
                    let e = 0.4 + 0.6 * ((ang * 2.5).cos().abs()).powf(6.0);
                    edge(r / e, 0.06)
                }
                "Dry bristle" => {
                    let lines = (hash(((u + 1.0) * 40.0) as i32, 0, 17) * 1.4 - 0.25).clamp(0.0, 1.0);
                    let streak = 0.55 + 0.45 * hash(((u + 1.0) * 40.0) as i32, yi / 6, 18);
                    edge(u.abs().max(v.abs() * 1.15), 0.12) * lines * streak
                }
                "Sponge" => {
                    let rr = r + (fbm(u * 3.0, v * 3.0 + 2.0, 64, 14, 3) - 0.5) * 0.4;
                    edge(rr, 0.2) * ((fbm(u * 9.0, v * 9.0, 128, 15, 4) - 0.38) * 4.0).clamp(0.0, 1.0)
                }
                "Stipple" => {
                    let cell = 9.0;
                    let (gx, gy) = ((u + 1.0) * cell, (v + 1.0) * cell);
                    let (ci, cj) = (gx.floor() as i32, gy.floor() as i32);
                    let (px, py) = (ci as f32 + 0.2 + 0.6 * hash(ci, cj, 19), cj as f32 + 0.2 + 0.6 * hash(ci, cj, 20));
                    let d = ((gx - px).powi(2) + (gy - py).powi(2)).sqrt();
                    edge(r, 0.1) * (1.0 - d / (0.2 + 0.25 * hash(ci, cj, 21))).clamp(0.0, 1.0).powf(0.6)
                }
                "Pastel" => {
                    let rr = r + (fbm(u * 2.5, v * 2.5 + 7.0, 64, 22, 3) - 0.5) * 0.35;
                    edge(rr, 0.18) * ((fbm(u * 40.0, v * 40.0, 512, 23, 2) - 0.2) * 1.9).clamp(0.0, 1.0)
                }
                _ => fine_tip(name, u, v, r).or_else(|| shapes::tip(name, u, v, r)).unwrap_or_else(|| edge(r, 0.03)),
            };
            a[y * n + x] = (c.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    Mask { w: n, h: n, a }
}

/// The first 256 px tips at (u, v) in -1..1, r from the middle; None for any other name.
fn fine_tip(name: &str, u: f32, v: f32, r: f32) -> Option<f32> {
    let edge = |r: f32, w: f32| (1.0 - (r - (1.0 - w)) / w).clamp(0.0, 1.0);
    Some(match name {
        // A broken stick of chalk laid on its side: a slanted, crumbly-edged slab with pits in it.
        "Chalk stick" => {
            let (p, q) = (u * 0.8 + v * 0.6, -u * 0.6 + v * 0.8);
            let wob = (fbm(p * 3.0 + 5.0, q * 3.0, 64, 101, 3) - 0.5) * 0.35;
            let d = (p.abs() * 1.05).max(q.abs() * 2.6) + wob;
            let pits = ((fbm(u * 20.0, v * 20.0, 256, 102, 3) - 0.28) * 2.6).clamp(0.0, 1.0);
            edge(d, 0.12) * pits
        }
        // Six round prongs in a row, for hair, fur and wood grain in one stroke.
        "Rake" => {
            let mut m: f32 = 0.0;
            for k in 0..6 {
                let cx = -0.78 + k as f32 * 0.312;
                let d = ((u - cx).powi(2) + (v * 0.9).powi(2)).sqrt() / 0.12;
                m = m.max(edge(d, 0.35));
            }
            m
        }
        // Blades of grass fanning up from the bottom, each tapering to a point.
        "Grass" => {
            let mut m: f32 = 0.0;
            for k in 0..22 {
                let root = -0.55 + hash(k, 1, 121) * 1.1;
                let lean = (hash(k, 2, 121) - 0.5) * 0.6;
                let tall = 1.0 + hash(k, 3, 121) * 0.85;
                // How far up the blade (0 at the root at the bottom, 1 at its tip), then its centre line there.
                let t = (0.95 - v) / tall;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let x = root + lean * t * t;
                let w = 0.035 * (1.0 - t).powf(0.7) + 0.003;
                m = m.max(((w - (u - x).abs()) * 200.0).clamp(0.0, 1.0) * (0.75 + 0.25 * hash(k, 4, 121)));
            }
            m
        }
        // A cluster of leaves: soft-edged ovals at random turns, denser in the middle.
        "Foliage" => {
            let mut m: f32 = 0.0;
            for k in 0..24 {
                let (cr, ca) = (hash(k, 1, 131).sqrt() * 0.68, hash(k, 2, 131) * std::f32::consts::TAU);
                let (cx, cy) = (cr * ca.cos(), cr * ca.sin());
                let turn = hash(k, 3, 131) * std::f32::consts::PI;
                let (s, c) = turn.sin_cos();
                let (p, q) = ((u - cx) * c + (v - cy) * s, -(u - cx) * s + (v - cy) * c);
                let size = 0.1 + hash(k, 4, 131) * 0.1;
                let d = ((p / size).powi(2) + (q / (size * 0.5)).powi(2)).sqrt();
                m = m.max(edge(d, 0.25) * (0.7 + 0.3 * hash(k, 5, 131)));
            }
            m
        }
        // A soft billow: lumps of noise inside a round falloff.
        "Cloud" => {
            let f = fbm(u * 2.5 + 3.0, v * 2.5, 64, 141, 5);
            let body = (1.0 - r).max(0.0).powf(0.7);
            ((f * 1.6 - 0.45) * body * 2.2).clamp(0.0, 1.0)
        }
        // A worn pencil lead: an uneven rim and crumbs coarse enough to still show on a stamp a few pixels wide.
        "Graphite" => {
            let rim = r + (fbm(u * 3.0 + 11.0, v * 3.0, 64, 201, 3) - 0.5) * 0.35;
            let crumbs = ((fbm(u * 10.0, v * 10.0, 256, 202, 3) - 0.3) * 2.6).clamp(0.0, 1.0);
            edge(rim, 0.35) * (0.25 + 0.75 * crumbs)
        }
        // Solid in the middle, breaking up into grains towards the edge, like a fingertip or a worn stump.
        "Worn round" => {
            let grains = fbm(u * 14.0 + 5.0, v * 14.0, 256, 211, 3);
            let left = ((1.0 - r) / 0.45).clamp(0.0, 1.0);
            ((left + grains - 0.75) * 4.0).clamp(0.0, 1.0) * left.powf(0.3)
        }
        _ => return None,
    })
}

pub fn builtin_grain(name: &str) -> Mask {
    let n = 256usize;
    let mut a = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let (xi, yi) = (x as i32, y as i32);
            let g = match name {
                "Canvas" => {
                    let wx = ((u * 48.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(0.6);
                    let wy = ((v * 48.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(0.6);
                    (if ((u * 48.0) as i32 + (v * 48.0) as i32) % 2 == 0 { wx } else { wy }) * 0.7 + fbm(u * 16.0, v * 16.0, 16, 2, 2) * 0.3
                }
                // Heavy painting canvas: 24 threads each way, passing over and under one another.
                "Coarse canvas" => {
                    let (tx, ty) = (u * 24.0, v * 24.0);
                    let (i, j) = (tx.floor() as i32, ty.floor() as i32);
                    let over = |f: f32| (f.fract() * std::f32::consts::PI).sin();
                    // How round the thread on top is across itself, how far it bows along itself, and which thread it is.
                    let (across, along, thread) =
                        if (i + j) % 2 == 0 { (over(ty), over(tx), hash(j, 0, 171)) } else { (over(tx), over(ty), hash(i, 1, 171)) };
                    let weave = across.max(0.0).powf(0.6) * (0.7 + 0.3 * along) * (0.8 + 0.2 * thread);
                    weave * 0.85 + fbm(u * 64.0, v * 64.0, 64, 172, 2) * 0.15
                }
                "Noise" => hash(xi, yi, 21) * 0.5 + hash(xi / 2, yi / 2, 22) * 0.5,
                "Sponge" => {
                    let f = fbm(u * 12.0, v * 12.0, 12, 31, 4);
                    ((f - 0.42) * 4.0).clamp(0.0, 1.0)
                }
                "Linen" => {
                    let f = fbm(u * 64.0, v * 4.0, 64, 41, 2) * 0.5 + fbm(u * 4.0, v * 64.0, 4, 43, 2) * 0.5;
                    ((f - 0.3) * 1.8).clamp(0.0, 1.0)
                }
                "Rough" => {
                    let f = fbm(u * 8.0, v * 8.0, 8, 51, 5);
                    ((f - 0.35) * 2.2).clamp(0.0, 1.0) * (0.75 + 0.25 * hash(xi, yi, 52))
                }
                "Watercolour paper" => {
                    let f = fbm(u * 24.0, v * 24.0, 24, 71, 4) * 0.7 + hash(xi, yi, 72) * 0.3;
                    ((f - 0.25) * 1.6).clamp(0.0, 1.0)
                }
                "Charcoal paper" => {
                    let f = fbm(u * 48.0, v * 48.0, 48, 81, 2) * 0.6 + hash(xi, yi, 82) * 0.4;
                    ((f - 0.4) * 3.0).clamp(0.0, 1.0)
                }
                // Brushed primer: long upright streaks over a fine tooth.
                "Gesso" => {
                    // Noise along x alone, so the streaks run the tile's height and it still tiles.
                    let streak = vnoise(u * 96.0, 0.0, 96, 151) * 0.6 + vnoise(u * 192.0, 0.0, 192, 153) * 0.4;
                    let tooth = fbm(u * 48.0, v * 48.0, 48, 152, 2);
                    ((streak * 0.65 + tooth * 0.35 - 0.25) * 1.9).clamp(0.0, 1.0)
                }
                // Diagonal lines 8 texels apart (256 is a multiple, so it tiles), slightly uneven in weight.
                "Hatching" => {
                    let d = ((xi + yi) % 8) as f32 - 3.5;
                    let line = (1.0 - (d.abs() - 0.8).max(0.0) / 1.5).clamp(0.0, 1.0);
                    line * (0.8 + 0.2 * fbm(u * 8.0, v * 8.0, 8, 161, 2))
                }
                "Stipple" => {
                    let (gx, gy) = (u * 64.0, v * 64.0);
                    let (ci, cj) = (gx.floor() as i32, gy.floor() as i32);
                    let (px, py) = (ci as f32 + 0.5 + (hash(ci, cj, 91) - 0.5) * 0.5, cj as f32 + 0.5 + (hash(ci, cj, 92) - 0.5) * 0.5);
                    let d = ((gx - px).powi(2) + (gy - py).powi(2)).sqrt();
                    (1.0 - d / 0.55).clamp(0.0, 1.0)
                }
                _ => shapes::grain(name, u, v).unwrap_or_else(|| {
                    let f = fbm(u * 32.0, v * 32.0, 32, 61, 3);
                    ((f - 0.25) * 1.7).clamp(0.0, 1.0) * (0.8 + 0.2 * hash(xi, yi, 62))
                }),
            };
            a[y * n + x] = (g.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    Mask { w: n, h: n, a }
}

/// Every frame of an animated tip (frame 0 first); empty when the picture is a still one.
pub fn frames_of(p: &Pic) -> Vec<Mask> {
    if p.frames.is_empty() {
        return Vec::new();
    }
    std::iter::once(&p.png).chain(p.frames.iter()).filter_map(|b| Mask::from_png(b)).collect()
}

pub fn resolve(p: &Pic, slot: u8) -> Mask {
    if !p.png.is_empty() {
        if let Some(m) = Mask::from_png(&p.png) {
            return m;
        }
    }
    if slot == 1 {
        builtin_grain(if p.builtin.is_empty() { "Paper" } else { &p.builtin })
    } else {
        builtin_tip(if p.builtin.is_empty() { "Round" } else { &p.builtin })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/tips/tests.rs"]
mod tests;
