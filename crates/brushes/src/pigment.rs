//! Pigment mixing: colours mix the way paint does (blue and yellow make green), not the way light does. A port of
//! spectral.js (MIT, Ronald van Wijnen, https://github.com/rvanwijnen/spectral.js; see crates/kiln/assets/credits.txt),
//! which builds a reflectance spectrum for an sRGB colour and mixes the spectra with Kubelka-Munk theory.
//! A mix that leaves sRGB is gamut mapped as spectral.js does (chroma lost at constant lightness, `gamut`).
//!
//! `Pigment` is one colour as a spectrum; `mix` blends several by amount; `Mixer` is the fast path for painting a
//! stroke colour over many different pixels. Mixing like light is in `blend::onto`.

use std::collections::HashMap;

/// How many wavelengths a pigment is kept in.
pub const BANDS: usize = 38;

mod gamut;
mod tables;
use tables::{BASE, CMF};

/// From CIE XYZ to linear sRGB.
const XYZ_RGB: [[f32; 3]; 3] =
    [[3.240_97, -1.537_383_2, -0.498_610_76], [-0.969_243_65, 1.875_967_5, 0.041_555_06], [0.055_630_08, -0.203_976_96, 1.056_971_5]];

use kiln_base::colour::{linear_to_srgb as to_srgb, srgb_to_linear as to_linear};

/// Kubelka-Munk: the reflectance of paint with this absorption to scattering ratio.
fn km(ks: f32) -> f32 {
    1.0 + ks - (ks * ks + 2.0 * ks).sqrt()
}

/// A colour as paint: its reflectance spectrum, the Kubelka-Munk ratio it mixes by, and its lightness.
#[derive(Clone, Copy, Debug)]
pub struct Pigment {
    ks: [f32; BANDS],
    luminance: f32,
}

impl Pigment {
    /// From an sRGB colour, each channel 0 to 1.
    pub fn from_srgb(rgb: [f32; 3]) -> Pigment {
        let lin = rgb.map(|v| to_linear(v.clamp(0.0, 1.0)));
        let r = reflectance(lin);
        Pigment::from_ks(r.map(|r| (1.0 - r) * (1.0 - r) / (2.0 * r)))
    }
    /// A pigment from how much it absorbs for what it scatters, in each band.
    fn from_ks(ks: [f32; BANDS]) -> Pigment {
        let y: f32 = (0..BANDS).map(|i| CMF[1][i] * km(ks[i])).sum();
        Pigment { ks, luminance: y.max(f32::EPSILON) }
    }
    /// The pigment that looks like an sRGB colour.
    pub fn from_u8(rgb: [u8; 3]) -> Pigment {
        Pigment::from_srgb(rgb.map(|v| v as f32 / 255.0))
    }
    /// The colour as sRGB, each channel 0 to 1 (gamut mapped to the screen's range).
    pub fn to_srgb(&self) -> [f32; 3] {
        let r = self.ks.map(km);
        let xyz: [f32; 3] = std::array::from_fn(|k| (0..BANDS).map(|i| CMF[k][i] * r[i]).sum());
        let lin: [f32; 3] = std::array::from_fn(|k| (0..3).map(|j| XYZ_RGB[k][j] * xyz[j]).sum());
        gamut::map(lin).map(|v| to_srgb(v.clamp(0.0, 1.0)))
    }
}

/// Mixes pigments by amount. An amount is how much paint of that colour is in the mix (0 to 1 each is natural, only
/// the ratio counts). A paler colour is stronger in the mix than a dark one by its lightness, as in spectral.js,
/// but the amount counts directly: spectral.js squares it, which would make a 30% stroke look much weaker than 30%.
pub fn mix(parts: &[(Pigment, f32)]) -> Pigment {
    let mut ks = [0.0f32; BANDS];
    let mut total = 0.0f32;
    for (p, amount) in parts {
        let c = amount.max(0.0) * p.luminance;
        total += c;
        for i in 0..BANDS {
            ks[i] += p.ks[i] * c;
        }
    }
    if total <= 0.0 {
        return parts.first().map_or(Pigment::from_srgb([0.0; 3]), |p| p.0);
    }
    for k in &mut ks {
        *k /= total;
    }
    Pigment::from_ks(ks)
}

/// `a` mixed with `b` at `t` (0 gives `a`, 1 gives `b`), on sRGB colours 0 to 1.
pub fn mix_srgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    mix(&[(Pigment::from_srgb(a), 1.0 - t), (Pigment::from_srgb(b), t)]).to_srgb()
}

/// Paint laid over many pixels. Answers are kept, since a stroke meets the same few colour pairs again and again
/// (flat areas, repeated stamps), and a mix costs a few hundred operations.
#[derive(Default)]
pub struct Mixer {
    kept: HashMap<[u8; 7], [f32; 3]>,
}

/// Answers kept before the memory is cleared.
const KEPT: usize = 1 << 16;

impl Mixer {
    /// The colour `under` (sRGB bytes) becomes with `paint` (sRGB 0 to 1) mixed in at `amount` 0 to 1, as sRGB 0 to 1.
    pub fn over(&mut self, under: [u8; 3], paint: [f32; 3], amount: f32) -> [f32; 3] {
        let q = (amount.clamp(0.0, 1.0) * 255.0).round() as u8;
        if q == 0 {
            return under.map(|v| v as f32 / 255.0);
        }
        if q == 255 {
            return paint;
        }
        let p = paint.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let key = [under[0], under[1], under[2], p[0], p[1], p[2], q];
        if let Some(v) = self.kept.get(&key) {
            return *v;
        }
        let t = q as f32 / 255.0;
        let v = mix(&[(Pigment::from_u8(under), 1.0 - t), (Pigment::from_u8(p), t)]).to_srgb();
        if self.kept.len() >= KEPT {
            self.kept.clear();
        }
        self.kept.insert(key, v);
        v
    }
}

/// The reflectance spectrum of a linear RGB colour: a white, a cyan, magenta or yellow, and a red, green or blue
/// part, each weighted by how much of the colour is that part.
fn reflectance(lin: [f32; 3]) -> [f32; BANDS] {
    let w = lin[0].min(lin[1]).min(lin[2]);
    let l = lin.map(|v| v - w);
    let c = l[1].min(l[2]);
    let m = l[0].min(l[2]);
    let y = l[0].min(l[1]);
    let r = (l[0] - l[2]).min(l[0] - l[1]).max(0.0);
    let g = (l[1] - l[2]).min(l[1] - l[0]).max(0.0);
    let b = (l[2] - l[1]).min(l[2] - l[0]).max(0.0);
    let parts = [w, c, m, y, r, g, b];
    std::array::from_fn(|i| (0..7).map(|k| parts[k] * BASE[k][i]).sum::<f32>().max(f32::EPSILON))
}
