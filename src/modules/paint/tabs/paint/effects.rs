//! Detail and stylize filters: Pixelate, Emboss, Find edges, Vignette, Glow, High pass and Chromatic aberration.
//! Plain functions over `Img` like the rest of `adjust`; alpha is kept (or, for Pixelate and Glow, weighted).
use super::adjust::luma;
use super::ops::{self, Img};
use rayon::prelude::*;

fn luma_at(img: &Img, x: i32, y: i32) -> f32 {
    let (x, y) = (x.clamp(0, img.w - 1) as usize, y.clamp(0, img.h - 1) as usize);
    luma(&img.d[(y * img.w as usize + x) * 4..])
}

/// Blocks of `cell` pixels, each the alpha-weighted mean of its pixels. `at` is where `img` starts on the canvas, so
/// the blocks line up whatever part is filtered.
pub fn pixelate(img: &mut Img, cell: i32, at: [i32; 2]) {
    let cell = cell.max(1);
    if cell == 1 {
        return;
    }
    let key = |x: i32, y: i32| ((x + at[0]).div_euclid(cell), (y + at[1]).div_euclid(cell));
    let mut sums: std::collections::HashMap<(i32, i32), [f64; 5]> = std::collections::HashMap::new();
    for y in 0..img.h {
        for x in 0..img.w {
            let p = &img.d[((y * img.w + x) * 4) as usize..][..4];
            let a = p[3] as f64;
            let s = sums.entry(key(x, y)).or_default();
            for k in 0..3 {
                s[k] += p[k] as f64 * a;
            }
            s[3] += a;
            s[4] += 1.0;
        }
    }
    let w = img.w.max(1) as usize;
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let s = sums[&key(x as i32, y as i32)];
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
            let a = luma_at(&src, x + c.round() as i32, y - s.round() as i32);
            let b = luma_at(&src, x - c.round() as i32, y + s.round() as i32);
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

/// Soft glow: the parts lighter than `threshold` (0 to 100 %) are blurred by `radius` and screened over the picture
/// at `amount` %.
pub fn glow(img: &mut Img, radius: f32, amount: f32, threshold: f32) {
    let t = threshold / 100.0;
    let mut bright = img.clone();
    bright.d.par_chunks_mut(4).for_each(|p| {
        let k = if t >= 1.0 { 0.0 } else { ((luma(p) - t) / (1.0 - t)).clamp(0.0, 1.0) };
        for c in 0..3 {
            p[c] = (p[c] as f32 * k).round() as u8;
        }
    });
    ops::blur(&mut bright, radius);
    let a = amount / 100.0;
    img.d.par_chunks_mut(4).zip(bright.d.par_chunks(4)).for_each(|(p, g)| {
        for c in 0..3 {
            let (d, s) = (p[c] as f32 / 255.0, g[c] as f32 / 255.0 * a);
            p[c] = ((1.0 - (1.0 - d) * (1.0 - s.min(1.0))) * 255.0).round() as u8;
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

/// Colour fringes: red moves out from the centre and blue in, by `amount` pixels at the corners.
pub fn chromatic(img: &mut Img, amount: f32) {
    let (cx, cy) = (img.w as f32 / 2.0, img.h as f32 / 2.0);
    let far = (cx * cx + cy * cy).sqrt().max(1.0);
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
