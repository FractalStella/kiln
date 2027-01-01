//! What is left of tips: bringing in a picture as a tip (step 7). The rest is in crates/brushes/src/tips.rs.
use super::*;

impl Mask {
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

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/tips/tests.rs"]
mod tests;
