//! The tips and textures of brushes: masks, and reading them at any size.

pub mod built_in;
mod shapes;

/// The whole number at or below `v`, and what is left. Not `floor`, which calls a function on processors as old as Kiln
/// supports: far too slow for every pixel of a big stamp.
#[inline]
pub fn floor_rest(v: f32) -> (i32, f32) {
    let i = v as i32;
    let i = i - i32::from(i as f32 > v);
    (i, v - i as f32)
}

/// The whole number at or above `v`, without a function call either.
#[inline]
pub fn ceil(v: f32) -> i32 {
    -floor_rest(-v).0
}

/// A picture of how much each pixel covers, 0 to 255.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}
impl Mask {
    /// How much it covers at a place from 0 to 1, between pixels too. `wrap` repeats the picture.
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
    /// Reads a PNG. None when it cannot be read.
    pub fn from_png(b: &[u8]) -> Option<Mask> {
        let (w, h, px) = kiln_pictures::open::decode_rgba(b)?;
        Mask::from_rgba(w as usize, h as usize, &px)
    }
    /// A picture's pixels (RGBA, row by row) as a mask: a picture with see-through parts paints where it has colour, an
    /// opaque one where it is dark.
    pub fn from_rgba(w: usize, h: usize, px: &[u8]) -> Option<Mask> {
        if w == 0 || h == 0 || px.len() != w * h * 4 {
            return None;
        }
        let has_alpha = px.as_chunks::<4>().0.iter().any(|c| c[3] < 250);
        let a = px
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| if has_alpha { c[3] } else { 255 - ((c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) / 10) as u8 })
            .collect();
        Some(Mask { w, h, a })
    }
}

/// A mask with copies of itself at half, quarter... size (a mip chain), so a picture drawn smaller than it is (a 256 px
/// tip as a 20 px stamp, a grain at half scale) is read from a copy of about its drawn size. Reading the full picture
/// at one point per canvas pixel skips most of its detail and leaves hatching and moiré.
#[derive(Clone, Debug, PartialEq)]
pub struct Mips {
    levels: Vec<Mask>,
}
impl Mips {
    /// The picture with its smaller copies.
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
