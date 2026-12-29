//! Detail and stylize filters: Paint smoothing, Despeckle, Light rays, Star glints, Pixelate, Emboss, Find edges, Vignette, Glow, High pass and Colour fringes.
//! Plain functions over `Img` like the rest of `adjust`; alpha is kept (or, for Pixelate and Glow, weighted).
use super::adjust::luma;
use super::blurs;
use super::ops::{self, Img};
use rayon::prelude::*;

fn luma_at(img: &Img, x: i32, y: i32) -> f32 {
    let (x, y) = (x.clamp(0, img.w - 1) as usize, y.clamp(0, img.h - 1) as usize);
    luma(&img.d[(y * img.w as usize + x) * 4..])
}

fn luma_lerp(img: &Img, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let top = luma_at(img, x0, y0) * (1.0 - tx) + luma_at(img, x0 + 1, y0) * tx;
    let bot = luma_at(img, x0, y0 + 1) * (1.0 - tx) + luma_at(img, x0 + 1, y0 + 1) * tx;
    top * (1.0 - ty) + bot * ty
}

/// Blocks of `cell` pixels: colour is the alpha-weighted mean of the block, alpha its plain mean. `at` is where `img` starts on the canvas, so
/// the blocks line up whatever part is filtered.
pub fn pixelate(img: &mut Img, cell: i32, at: [i32; 2]) {
    let cell = cell.max(1);
    if cell == 1 {
        return;
    }
    let (ox, oy) = (at[0].rem_euclid(cell), at[1].rem_euclid(cell));
    let bw = ((img.w + ox + cell - 1) / cell).max(1) as usize;
    let bh = ((img.h + oy + cell - 1) / cell).max(1) as usize;
    let key = |x: usize, y: usize| ((y + oy as usize) / cell as usize) * bw + (x + ox as usize) / cell as usize;
    let mut sums = vec![[0.0f64; 5]; bw * bh];
    for (i, p) in img.d.chunks_exact(4).enumerate() {
        let a = p[3] as f64;
        let s = &mut sums[key(i % img.w as usize, i / img.w as usize)];
        for k in 0..3 {
            s[k] += p[k] as f64 * a;
        }
        s[3] += a;
        s[4] += 1.0;
    }
    let w = img.w.max(1) as usize;
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let s = sums[key(x, y)];
            if s[3] > 0.0 {
                for k in 0..3 {
                    p[k] = (s[k] / s[3]).round() as u8;
                }
            } else {
                p[..3].fill(0);
            }
            p[3] = (s[3] / s[4]).round() as u8;
        }
    });
}

/// Relief: grey, lit from `angle` degrees, `depth` 0 to 100 %. Alpha is kept.
pub fn emboss(img: &mut Img, angle: f32, depth: f32) {
    let (s, c) = angle.to_radians().sin_cos();
    let k = depth / 100.0 * 4.0;
    let src = img.clone();
    let w = img.w.max(1) as usize;
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let (x, y) = (x as i32, y as i32);
            let a = luma_lerp(&src, x as f32 + c, y as f32 - s);
            let b = luma_lerp(&src, x as f32 - c, y as f32 + s);
            p[..3].fill(((0.5 + (a - b) * k).clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    });
}

/// Edge outline: dark lines where the lightness changes (Sobel), on white. `strength` 0 to 100 %. Alpha is kept.
pub fn find_edges(img: &mut Img, strength: f32) {
    let k = strength / 100.0 * 4.0;
    let src = img.clone();
    let w = img.w.max(1) as usize;
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let (x, y) = (x as i32, y as i32);
            let l = |dx, dy| luma_at(&src, x + dx, y + dy);
            let gx = l(1, -1) + 2.0 * l(1, 0) + l(1, 1) - l(-1, -1) - 2.0 * l(-1, 0) - l(-1, 1);
            let gy = l(-1, 1) + 2.0 * l(0, 1) + l(1, 1) - l(-1, -1) - 2.0 * l(0, -1) - l(1, -1);
            let v = (1.0 - (gx * gx + gy * gy).sqrt() * k).clamp(0.0, 1.0);
            p[..3].fill((v * 255.0).round() as u8);
        }
    });
}

/// Darkens (or, with a negative `amount`, lightens) towards the corners. `amount` -100 to 100 %, `soft` 0 to 100 %
/// is how far in from the corners it reaches. The centre is the picture's.
pub fn vignette(img: &mut Img, amount: f32, soft: f32) {
    let (cx, cy) = (img.w as f32 / 2.0, img.h as f32 / 2.0);
    let far = (cx * cx + cy * cy).sqrt().max(1.0);
    let start = 1.0 - soft / 100.0;
    let amt = amount / 100.0;
    let w = img.w.max(1) as usize;
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let d = (((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / far).clamp(0.0, 1.0);
            let t = ((d - start) / (1.0 - start).max(0.01)).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            for k in 0..3 {
                let v = p[k] as f32;
                p[k] = if amt >= 0.0 { v * (1.0 - amt * t) } else { v + (255.0 - v) * -amt * t }.round().clamp(0.0, 255.0) as u8;
            }
        }
    });
}

/// The parts lighter than `threshold` (0 to 100 %), the lighter the more of them.
fn bright_parts(img: &Img, threshold: f32) -> Img {
    let t = threshold / 100.0;
    let mut bright = img.clone();
    bright.d.par_chunks_mut(4).for_each(|p| {
        let k = if t >= 1.0 { 0.0 } else { ((luma(p) - t) / (1.0 - t)).clamp(0.0, 1.0) };
        p[3] = (p[3] as f32 * k).round() as u8;
    });
    bright
}

/// Screens `light` over the picture at `amount` %. It adds alpha where the picture has none.
fn shine(img: &mut Img, light: &Img, amount: f32) {
    let a = amount / 100.0;
    img.d.par_chunks_mut(4).zip(light.d.par_chunks(4)).for_each(|(p, g)| {
        let ga = (g[3] as f32 / 255.0 * a).min(1.0);
        let pa = p[3] as f32 / 255.0;
        let out = pa + ga * (1.0 - pa);
        if out <= 0.0 {
            return;
        }
        for c in 0..3 {
            let (d, s) = (p[c] as f32 / 255.0, g[c] as f32 / 255.0);
            let screen = 1.0 - (1.0 - d) * (1.0 - s);
            let pm = (1.0 - ga) * pa * d + ga * (1.0 - pa) * s + pa * ga * screen;
            p[c] = (pm / out * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        p[3] = (out * 255.0).round() as u8;
    });
}

/// Soft glow: the parts lighter than `threshold` (0 to 100 %) are blurred by `radius` and screened over the picture
/// at `amount` %. On a transparent layer the glow also spills past the shape (it adds alpha).
pub fn glow(img: &mut Img, radius: f32, amount: f32, threshold: f32) {
    let mut bright = bright_parts(img, threshold);
    ops::blur(&mut bright, radius);
    shine(img, &bright, amount);
}

/// Light rays: the bright parts streaked away from the point `from` (percent of the picture) and screened over it.
pub fn light_rays(img: &mut Img, [length, amount, threshold]: [f32; 3], from: [f32; 2]) {
    let mut rays = bright_parts(img, threshold);
    blurs::radial_blur(&mut rays, blurs::Radial::Zoom, length, from.map(|v| v / 100.0));
    shine(img, &rays, amount);
}

/// Bright spots this wide give a star of full strength at 100 %.
const GLINT: f32 = 4.0;

/// Star glints: every bright spot streaks out to `points` sides, up to half of `size` pixels, turned by `turn` degrees.
pub fn star_glints(img: &mut Img, [size, points, turn, amount, threshold]: [f32; 5]) {
    let bright = bright_parts(img, threshold);
    let lines = (points / 2.0).round().max(1.0) as usize;
    for n in 0..lines {
        let mut line = bright.clone();
        let angle = turn + 180.0 * n as f32 / lines as f32;
        // Twice half as far, so that the ends fade.
        blurs::motion_blur(&mut line, angle, size / 2.0);
        blurs::motion_blur(&mut line, angle, size / 2.0);
        // The blur spreads a spot along the whole line, which makes it that much fainter.
        shine(img, &line, amount * (size / GLINT).max(1.0));
    }
}

/// The rows worked on in one go by `smooth`: their sums stay small.
const BAND: usize = 64;

/// Paint smoothing: every pixel takes the mean of the most even of the four squares of `r` pixels it is a corner of
/// (Kuwahara and others, 1976), so patches get even and edges stay crisp. Alpha is kept.
pub fn smooth(img: &mut Img, r: usize) {
    let (w, h) = (img.w.max(0) as usize, img.h.max(0) as usize);
    if r == 0 || w == 0 {
        return;
    }
    let src = img.d.clone();
    img.d.par_chunks_mut(w * 4 * BAND).enumerate().for_each(|(band, out)| {
        let top = band * BAND;
        let rows = out.len() / (w * 4);
        let (from, to) = (top.saturating_sub(r), (top + rows + r).min(h));
        // Sums over everything above and left of a corner: colour times alpha, lightness, its square, alpha.
        let wide = w + 1;
        let mut sums = vec![[0f64; 6]; wide * (to - from + 1)];
        for y in from..to {
            let mut line = [0f64; 6];
            for x in 0..w {
                let p = &src[(y * w + x) * 4..][..4];
                let (a, l) = (f64::from(p[3]) / 255.0, f64::from(luma(p)));
                let add = [f64::from(p[0]) * a, f64::from(p[1]) * a, f64::from(p[2]) * a, l * a, l * l * a, a];
                let above = sums[(y - from) * wide + x + 1];
                line = std::array::from_fn(|k| line[k] + add[k]);
                sums[(y - from + 1) * wide + x + 1] = std::array::from_fn(|k| above[k] + line[k]);
            }
        }
        let square = |x0: usize, y0: usize, x1: usize, y1: usize| -> [f64; 6] {
            let at = |x: usize, y: usize| sums[(y - from) * wide + x];
            let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
            std::array::from_fn(|k| d[k] - b[k] - c[k] + a[k])
        };
        for (i, p) in out.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % w, top + i / w);
            let (x0, y0, x1, y1) = (x.saturating_sub(r), y.saturating_sub(r), (x + r + 1).min(w), (y + r + 1).min(h));
            let four = [square(x0, y0, x + 1, y + 1), square(x, y0, x1, y + 1), square(x0, y, x + 1, y1), square(x, y, x1, y1)];
            let uneven = |s: &[f64; 6]| s[4] / s[5] - (s[3] / s[5]).powi(2);
            let best = four.iter().filter(|s| s[5] > 1e-6).min_by(|a, b| uneven(a).total_cmp(&uneven(b)));
            if let Some(s) = best.filter(|_| p[3] > 0) {
                for k in 0..3 {
                    p[k] = (s[k] / s[5]).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    });
}

/// How often each value is there, also counted by sixteens so that the middle one is found quickly.
struct Counts {
    each: [u16; 256],
    by_16: [u16; 16],
    all: u16,
}

impl Counts {
    fn add(&mut self, v: u8, by: i16) {
        let add = |n: &mut u16| *n = n.wrapping_add_signed(by);
        add(&mut self.each[v as usize]);
        add(&mut self.by_16[v as usize / 16]);
        add(&mut self.all);
    }
    fn middle(&self) -> Option<u8> {
        let mut left = self.all / 2;
        let block = self.by_16.iter().position(|n| {
            if left < *n {
                true
            } else {
                left -= n;
                false
            }
        })?;
        let v = self.each[block * 16..][..16].iter().position(|n| {
            if left < *n {
                true
            } else {
                left -= n;
                false
            }
        })?;
        Some((block * 16 + v) as u8)
    }
}

/// Despeckle: every pixel takes the middle value of the square round it, `r` pixels to each side.
pub fn despeckle(img: &mut Img, r: usize) {
    let (w, h) = (img.w.max(0) as usize, img.h.max(0) as usize);
    if r == 0 || w == 0 {
        return;
    }
    let src = img.d.clone();
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        let mut counts = [0; 4].map(|_| Counts { each: [0; 256], by_16: [0; 16], all: 0 });
        let mut column = |counts: &mut [Counts; 4], x: usize, by: i16| {
            for yy in y.saturating_sub(r)..(y + r + 1).min(h) {
                let p = &src[(yy * w + x) * 4..][..4];
                counts[3].add(p[3], by);
                // What is clear has no colour to count.
                if p[3] > 0 {
                    (0..3).for_each(|k| counts[k].add(p[k], by));
                }
            }
        };
        (0..r.min(w)).for_each(|x| column(&mut counts, x, 1));
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            if x + r < w {
                column(&mut counts, x + r, 1);
            }
            if x > r {
                column(&mut counts, x - r - 1, -1);
            }
            for (v, c) in p.iter_mut().zip(&counts) {
                *v = c.middle().unwrap_or(*v);
            }
        }
    });
}

/// High pass: what is left once the picture is blurred by `radius` and taken away, round middle grey. Alpha is kept.
pub fn high_pass(img: &mut Img, radius: f32) {
    let mut soft = img.clone();
    ops::blur(&mut soft, radius);
    img.d.par_chunks_mut(4).zip(soft.d.par_chunks(4)).for_each(|(p, s)| {
        for c in 0..3 {
            p[c] = (128.0 + p[c] as f32 - s[c] as f32).round().clamp(0.0, 255.0) as u8;
        }
    });
}

/// Colour fringes (for opaque pictures; alpha is not moved): red moves out from the centre and blue in, by `amount` pixels at the corners.
pub fn chromatic(img: &mut Img, amount: f32) {
    let whole = [img.w, img.h];
    chromatic_part(img, amount, [0, 0], whole);
}
/// `chromatic` for `img`, the part at `at` of a picture `whole` big.
pub fn chromatic_part(img: &mut Img, amount: f32, at: [i32; 2], whole: [i32; 2]) {
    let (hx, hy) = (whole[0] as f32 / 2.0, whole[1] as f32 / 2.0);
    let far = (hx * hx + hy * hy).sqrt().max(1.0);
    let (cx, cy) = (hx - at[0] as f32, hy - at[1] as f32);
    let src = img.clone();
    let w = img.w.max(1) as usize;
    let at = |x: f32, y: f32, k: usize| {
        let (x, y) = ((x.round() as i32).clamp(0, src.w - 1) as usize, (y.round() as i32).clamp(0, src.h - 1) as usize);
        src.d[(y * w + x) * 4 + k] as f32
    };
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let s = amount / far;
            p[0] = at(x as f32 - dx * s, y as f32 - dy * s, 0).round() as u8;
            p[2] = at(x as f32 + dx * s, y as f32 + dy * s, 2).round() as u8;
        }
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/effects/tests.rs"]
mod tests;
