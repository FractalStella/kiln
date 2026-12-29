//! Lens distortion, and the blur family beyond the Gaussian (`ops::blur`): Lens, Motion and Radial (spin or zoom). Each gathers taps around a
//! pixel from an alpha-weighted copy of the picture, so clear areas do not bleed black into the edges.
use super::ops::Img;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Radial blur kind: turns round the centre, or streaks away from it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Radial {
    Spin,
    Zoom,
    /// Zoom towards the middle only, so what is bright runs away from it.
    Out,
}

/// Lens blur settings: the shape of the opening and how much bright spots bloom.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub radius: f32,
    /// Blades of the iris: under 3 is a round disc.
    pub blades: i32,
    /// Iris turn in degrees.
    pub turn: f32,
    /// Bright spots count for more, 0 to 100 %.
    pub boost: f32,
}

impl Default for Lens {
    fn default() -> Self {
        Self { radius: 8.0, blades: 0, turn: 0.0, boost: 40.0 }
    }
}

/// Picture as f32 premultiplied RGBA.
struct Buf {
    w: usize,
    h: usize,
    d: Vec<f32>,
}

impl Buf {
    fn of(img: &Img) -> Self {
        let d = img
            .d
            .chunks_exact(4)
            .flat_map(|p| {
                let a = p[3] as f32 / 255.0;
                [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
            })
            .collect();
        Self { w: img.w.max(0) as usize, h: img.h.max(0) as usize, d }
    }
    /// Nearest pixel, edges clamped.
    fn at(&self, x: i32, y: i32) -> &[f32] {
        let (x, y) = (x.clamp(0, self.w as i32 - 1) as usize, y.clamp(0, self.h as i32 - 1) as usize);
        &self.d[(y * self.w + x) * 4..][..4]
    }
    /// Bilinear sample at a pixel position, edges clamped, on premultiplied f32 (warp.rs and lasso.rs sample other types).
    fn bilinear(&self, x: f32, y: f32) -> [f32; 4] {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let mut o = [0.0; 4];
        for (dx, dy, w) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
            let p = self.at(x0 + dx, y0 + dy);
            for k in 0..4 {
                o[k] += p[k] * w;
            }
        }
        o
    }
}

/// Writes the f32 results back as straight RGBA, one value per pixel from `f(x, y)`.
fn gather(img: &mut Img, src: &Buf, f: impl Fn(&Buf, i32, i32) -> [f32; 4] + Sync) {
    let w = img.w.max(1) as usize;
    img.d.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let v = f(src, x as i32, y as i32);
            let al = v[3] / 255.0;
            for k in 0..3 {
                p[k] = if al > 0.0 { (v[k] / al).round().clamp(0.0, 255.0) as u8 } else { 0 };
            }
            p[3] = v[3].round().clamp(0.0, 255.0) as u8;
        }
    });
}

fn lum(p: &[f32]) -> f32 {
    if p[3] <= 0.0 {
        return 0.0;
    }
    crate::util::color::luma([p[0], p[1], p[2]]) / p[3]
}

/// Points of the lens opening, spread evenly (a sunflower spiral) over a disc or a regular polygon of unit radius.
pub fn lens_taps(radius: f32, blades: i32, turn: f32) -> Vec<(f32, f32)> {
    let n = ((std::f32::consts::PI * radius * radius).round() as usize).clamp(8, 192);
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    let sector = std::f32::consts::TAU / blades.max(1) as f32;
    (0..n)
        .map(|i| {
            let r = ((i as f32 + 0.5) / n as f32).sqrt();
            let a = i as f32 * golden;
            // A polygon's edge is nearer the centre between its corners: scale the disc point back to it.
            let edge = if blades >= 3 {
                let local = (a - turn.to_radians()).rem_euclid(sector) - sector / 2.0;
                (sector / 2.0).cos() / local.cos()
            } else {
                1.0
            };
            (r * edge * a.cos() * radius, r * edge * a.sin() * radius)
        })
        .collect()
}

/// Lens blur: each pixel is the weighted mean of the picture under the lens opening.
pub fn lens_blur(img: &mut Img, l: &Lens) {
    if l.radius < 0.3 {
        return;
    }
    let taps = lens_taps(l.radius, l.blades, l.turn);
    let boost = l.boost / 100.0 * 8.0;
    let src = Buf::of(img);
    gather(img, &src, |s, x, y| {
        let (mut sum, mut wsum) = ([0.0f32; 4], 0.0f32);
        for &(dx, dy) in &taps {
            let p = s.at(x + dx.round() as i32, y + dy.round() as i32);
            let w = 1.0 + boost * lum(p).powi(2);
            for k in 0..4 {
                sum[k] += p[k] * w;
            }
            wsum += w;
        }
        sum.map(|v| v / wsum)
    });
}

/// How much further in or out the corners are at 100 %.
const BEND: f32 = 0.6;

/// Lens distortion: bulges the picture out from its middle (`amount` above zero) or pulls it in, up to 100 %. The corners stay
/// where they are when it bulges, and the edge goes on where there is no picture when it is pulled in.
pub fn lens_bend(img: &mut Img, amount: f32) {
    let (cx, cy) = (img.w as f32 / 2.0, img.h as f32 / 2.0);
    let far = (cx * cx + cy * cy).max(1.0);
    let k = amount / 100.0 * BEND;
    let src = Buf::of(img);
    gather(img, &src, |b, x, y| {
        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        // From 1 at the corners to 1 - k in the middle: the middle is read from closer by, so it is larger.
        let part = 1.0 - k * (1.0 - (dx * dx + dy * dy) / far);
        b.bilinear(cx + dx * part, cy + dy * part)
    });
}

/// Motion blur: the mean of the picture along a line of `distance` pixels at `angle` degrees, centred on the pixel.
pub fn motion_blur(img: &mut Img, angle: f32, distance: f32) {
    if distance < 0.5 {
        return;
    }
    let (s, c) = angle.to_radians().sin_cos();
    let n = (distance.ceil() as usize + 1).clamp(3, 257);
    let src = Buf::of(img);
    gather(img, &src, |b, x, y| {
        let mut sum = [0.0f32; 4];
        for i in 0..n {
            let t = (i as f32 / (n - 1) as f32 - 0.5) * distance;
            let v = b.bilinear(x as f32 + 0.5 + c * t, y as f32 + 0.5 + s * t);
            for k in 0..4 {
                sum[k] += v[k];
            }
        }
        sum.map(|v| v / n as f32)
    });
}

/// Radial blur about the picture's centre: Spin turns each pixel through `amount` degrees, Zoom streaks it by
/// `amount` percent of its distance from the centre.
pub fn radial_blur(img: &mut Img, kind: Radial, amount: f32, centre: [f32; 2]) {
    if amount.abs() < 0.01 {
        return;
    }
    let (cx, cy) = (centre[0] * img.w as f32, centre[1] * img.h as f32);
    let far = ((img.w.max(img.h)) as f32).max(1.0);
    let n = match kind {
        Radial::Spin => (amount.abs().to_radians() * far * 0.5).ceil() as usize,
        Radial::Zoom | Radial::Out => (amount.abs() / 100.0 * far * 0.5).ceil() as usize,
    }
    .clamp(4, 129);
    let src = Buf::of(img);
    gather(img, &src, |b, x, y| {
        let (px, py) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        let mut sum = [0.0f32; 4];
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32 - 0.5;
            let (qx, qy) = match kind {
                Radial::Spin => {
                    let (s, c) = (t * amount.to_radians()).sin_cos();
                    (px * c - py * s, px * s + py * c)
                }
                Radial::Zoom | Radial::Out => {
                    let t = if kind == Radial::Out { t - 0.5 } else { t };
                    let k = 1.0 + t * amount / 100.0;
                    (px * k, py * k)
                }
            };
            let v = b.bilinear(cx + qx, cy + qy);
            for k in 0..4 {
                sum[k] += v[k];
            }
        }
        sum.map(|v| v / n as f32)
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/blurs/tests.rs"]
mod tests;
