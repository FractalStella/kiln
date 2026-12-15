//! Colour management (QA-0209): RGB colour spaces as ICC matrix/shaper profiles, the conversion between two of them,
//! reading the profile embedded in a picture and writing one for an exported picture. No colour library: matrix/TRC
//! profiles (what cameras, phones, common RGB working spaces and screens use) are a 3x3 matrix and three tone
//! curves, so they are done here. LUT-based profiles (A2B0 only, CMYK, Lab) are not read: `Profile::from_icc` gives
//! None and the picture is taken as sRGB, as before.
//! Conversions go through the ICC connection space (XYZ, D50) with clipping, which is the relative colorimetric intent,
//! the usual choice for RGB to RGB.
use super::color::{linear_to_srgb, srgb_to_linear};
use rayon::prelude::*;

pub type M3 = [[f32; 3]; 3];

/// The connection space white (ICC D50), as the ICC header stores it.
pub const D50: [f32; 3] = [0.9642, 1.0, 0.8249];
const D65_XY: (f32, f32) = (0.3127, 0.3290);

/// The RGB spaces Kiln can convert to and embed: sRGB is the working space of every canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Space {
    #[default]
    Srgb,
    DisplayP3,
    AdobeRgb,
    Rec2020,
}
impl Space {
    pub const ALL: [Space; 4] = [Space::Srgb, Space::DisplayP3, Space::AdobeRgb, Space::Rec2020];
    pub fn label(self) -> &'static str {
        match self {
            Space::Srgb => "sRGB",
            Space::DisplayP3 => "Display P3",
            Space::AdobeRgb => "Adobe RGB (1998)",
            Space::Rec2020 => "Rec. 2020",
        }
    }
    /// The primaries' chromaticities (red, green, blue); every space here has a D65 white.
    fn primaries(self) -> [(f32, f32); 3] {
        match self {
            Space::Srgb => [(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)],
            Space::DisplayP3 => [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)],
            Space::AdobeRgb => [(0.64, 0.33), (0.21, 0.71), (0.15, 0.06)],
            Space::Rec2020 => [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)],
        }
    }
    pub fn curve(self) -> Curve {
        match self {
            Space::Srgb | Space::DisplayP3 => Curve::SRGB,
            // 563/256 is the exact gamma of the Adobe RGB (1998) specification and of its u8.8 ICC curve.
            Space::AdobeRgb => Curve::gamma(563.0 / 256.0),
            Space::Rec2020 => Curve::Param { g: 1.0 / 0.45, a: 1.0 / 1.099, b: 0.099 / 1.099, c: 1.0 / 4.5, d: 0.081, e: 0.0, f: 0.0 },
        }
    }
    pub fn profile(self) -> Profile {
        let m = adapt_to_d50(rgb_to_xyz(self.primaries(), D65_XY));
        let c = self.curve();
        Profile { name: self.label().to_string(), m, trc: [c.clone(), c.clone(), c] }
    }
}

/// A tone curve: from the encoded value (0..1) to linear light (0..1).
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// ICC parametric curve type 4: Y = (aX + b)^g + e for X >= d, else cX + f. Types 0 to 3 are special cases.
    Param { g: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32 },
    /// The sRGB curve, from the one transfer function Kiln has (`util::color`).
    Srgb,
    /// Sampled curve, evenly spaced over 0..1, interpolated.
    Table(Vec<f32>),
}
impl Curve {
    pub const SRGB: Curve = Curve::Srgb;
    pub const LINEAR: Curve = Curve::Param { g: 1.0, a: 1.0, b: 0.0, c: 0.0, d: 0.0, e: 0.0, f: 0.0 };
    pub fn gamma(g: f32) -> Curve {
        Curve::Param { g, a: 1.0, b: 0.0, c: 0.0, d: 0.0, e: 0.0, f: 0.0 }
    }
    pub fn eval(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Curve::Srgb => srgb_to_linear(x),
            Curve::Param { g, a, b, c, d, e, f } => {
                if x >= *d {
                    (a * x + b).max(0.0).powf(*g) + e
                } else {
                    c * x + f
                }
            }
            Curve::Table(t) => match t.len() {
                0 => x,
                1 => t[0],
                n => {
                    let at = x * (n - 1) as f32;
                    let i = (at.floor() as usize).min(n - 2);
                    let k = at - i as f32;
                    t[i] + (t[i + 1] - t[i]) * k
                }
            },
        }
    }
    /// From linear light back to the encoded value.
    pub fn invert(&self, y: f32) -> f32 {
        let y = y.clamp(0.0, 1.0);
        let x = match self {
            Curve::Srgb => linear_to_srgb(y),
            Curve::Param { g, a, b, c, d, e, f } => {
                let knee = if *d > 0.0 { (a * d + b).max(0.0).powf(*g) + e } else { f32::NEG_INFINITY };
                if y >= knee && *a != 0.0 && *g != 0.0 {
                    (((y - e).max(0.0)).powf(1.0 / g) - b) / a
                } else if *c != 0.0 {
                    (y - f) / c
                } else {
                    0.0
                }
            }
            Curve::Table(t) if t.len() >= 2 => {
                // Tables go up (tone curves are monotonic); search the segment that holds y.
                let rising = t[t.len() - 1] >= t[0];
                let (mut lo, mut hi) = (0usize, t.len() - 1);
                while hi - lo > 1 {
                    let mid = (lo + hi) / 2;
                    if (t[mid] <= y) == rising {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let span = t[hi] - t[lo];
                let k = if span.abs() > 1e-9 { ((y - t[lo]) / span).clamp(0.0, 1.0) } else { 0.0 };
                (lo as f32 + k) / (t.len() - 1) as f32
            }
            Curve::Table(_) => y,
        };
        x.clamp(0.0, 1.0)
    }
}

/// An RGB matrix/shaper profile: linear RGB to XYZ (D50 connection space) and one tone curve per channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub m: M3,
    pub trc: [Curve; 3],
}
impl Profile {
    /// Close enough to sRGB that converting would change nothing a picture can store (most cameras and phones tag
    /// sRGB pictures with a profile of their own making).
    pub fn is_srgb(&self) -> bool {
        let s = Space::Srgb.profile();
        let same_m = self.m.iter().flatten().zip(s.m.iter().flatten()).all(|(a, b)| (a - b).abs() < 0.003);
        let same_c =
            self.trc.iter().all(|c| [0.02, 0.1, 0.25, 0.5, 0.75, 0.95].iter().all(|&x| (c.eval(x) - Curve::SRGB.eval(x)).abs() < 0.002));
        same_m && same_c
    }

    /// The profile in an ICC file (or embedded in a picture), when it is an RGB matrix/shaper profile.
    pub fn from_icc(b: &[u8]) -> Option<Profile> {
        if b.len() < 132 || &b[36..40] != b"acsp" || &b[16..20] != b"RGB " || &b[20..24] != b"XYZ " {
            return None;
        }
        let count = be32(b, 128)? as usize;
        let mut tags = std::collections::HashMap::new();
        for i in 0..count.min(256) {
            let at = 132 + i * 12;
            let sig: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
            let (off, len) = (be32(b, at + 4)? as usize, be32(b, at + 8)? as usize);
            tags.insert(sig, b.get(off..off.checked_add(len)?)?);
        }
        let xyz = |sig: &[u8; 4]| -> Option<[f32; 3]> {
            let t = tags.get(sig)?;
            (t.get(..4)? == b"XYZ ").then_some(())?;
            Some([s15(t, 8)?, s15(t, 12)?, s15(t, 16)?])
        };
        let (r, g, bl) = (xyz(b"rXYZ")?, xyz(b"gXYZ")?, xyz(b"bXYZ")?);
        let m = [[r[0], g[0], bl[0]], [r[1], g[1], bl[1]], [r[2], g[2], bl[2]]];
        let curve = |sig: &[u8; 4]| tags.get(sig).and_then(|t| read_curve(t));
        let trc = [curve(b"rTRC")?, curve(b"gTRC")?, curve(b"bTRC")?];
        let name = tags.get(b"desc").and_then(|t| read_desc(t)).unwrap_or_else(|| "an embedded profile".to_string());
        Some(Profile { name, m, trc })
    }

    /// This profile as a small ICC v2.1 display profile, to embed in an exported picture.
    pub fn to_icc(&self) -> Vec<u8> {
        let desc = {
            let mut t = b"desc\0\0\0\0".to_vec();
            let ascii: Vec<u8> = self.name.bytes().filter(|c| c.is_ascii() && *c >= 32).chain([0]).collect();
            t.extend((ascii.len() as u32).to_be_bytes());
            t.extend(&ascii);
            t.extend([0u8; 4 + 4 + 2 + 1 + 67]);
            t
        };
        let cprt = b"text\0\0\0\0No copyright, use freely.\0".to_vec();
        let xyz = |v: [f32; 3]| {
            let mut t = b"XYZ \0\0\0\0".to_vec();
            v.iter().for_each(|x| t.extend(fixed(*x)));
            t
        };
        let col = |i: usize| [self.m[0][i], self.m[1][i], self.m[2][i]];
        let trc: Vec<Vec<u8>> = self.trc.iter().map(write_curve).collect();
        let mut body: Vec<([u8; 4], Vec<u8>)> = vec![
            (*b"desc", desc),
            (*b"cprt", cprt),
            (*b"wtpt", xyz(D50)),
            (*b"rXYZ", xyz(col(0))),
            (*b"gXYZ", xyz(col(1))),
            (*b"bXYZ", xyz(col(2))),
        ];
        let shared = trc[0] == trc[1] && trc[1] == trc[2];
        if shared {
            body.push((*b"rTRC", trc[0].clone()));
        } else {
            body.push((*b"rTRC", trc[0].clone()));
            body.push((*b"gTRC", trc[1].clone()));
            body.push((*b"bTRC", trc[2].clone()));
        }
        let entries = if shared { body.len() + 2 } else { body.len() };
        let mut data = vec![];
        let mut table = vec![];
        let start = 128 + 4 + entries * 12;
        for (sig, t) in &body {
            let off = start + data.len();
            table.push((*sig, off, t.len()));
            data.extend(t);
            while data.len() % 4 != 0 {
                data.push(0);
            }
        }
        if shared {
            let (_, off, len) = table[table.len() - 1];
            table.push((*b"gTRC", off, len));
            table.push((*b"bTRC", off, len));
        }
        let size = start + data.len();
        let mut out = vec![0u8; 128];
        out[0..4].copy_from_slice(&(size as u32).to_be_bytes());
        out[8..12].copy_from_slice(&[2, 0x10, 0, 0]);
        out[12..16].copy_from_slice(b"mntr");
        out[16..20].copy_from_slice(b"RGB ");
        out[20..24].copy_from_slice(b"XYZ ");
        out[24..36].copy_from_slice(&[0x07, 0xea, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]);
        out[36..40].copy_from_slice(b"acsp");
        for (i, v) in D50.iter().enumerate() {
            out[68 + i * 4..72 + i * 4].copy_from_slice(&fixed(*v));
        }
        out.extend((table.len() as u32).to_be_bytes());
        for (sig, off, len) in table {
            out.extend(sig);
            out.extend((off as u32).to_be_bytes());
            out.extend((len as u32).to_be_bytes());
        }
        out.extend(data);
        out
    }
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn s15(b: &[u8], at: usize) -> Option<f32> {
    Some(i32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as f32 / 65536.0)
}
fn fixed(v: f32) -> [u8; 4] {
    ((v as f64 * 65536.0).round() as i32).to_be_bytes()
}

fn read_curve(t: &[u8]) -> Option<Curve> {
    match t.get(..4)? {
        b"curv" => {
            let n = be32(t, 8)? as usize;
            let v = |i: usize| -> Option<u16> { Some(u16::from_be_bytes(t.get(12 + i * 2..14 + i * 2)?.try_into().ok()?)) };
            match n {
                0 => Some(Curve::LINEAR),
                1 => Some(Curve::gamma(v(0)? as f32 / 256.0)),
                _ => Some(Curve::Table((0..n).map(|i| v(i).map(|x| x as f32 / 65535.0)).collect::<Option<Vec<_>>>()?)),
            }
        }
        b"para" => {
            let kind = u16::from_be_bytes(t.get(8..10)?.try_into().ok()?);
            let p = |i: usize| s15(t, 12 + i * 4);
            let g = p(0)?;
            Some(match kind {
                0 => Curve::gamma(g),
                1 => {
                    let (a, b) = (p(1)?, p(2)?);
                    Curve::Param { g, a, b, c: 0.0, d: if a != 0.0 { -b / a } else { 0.0 }, e: 0.0, f: 0.0 }
                }
                2 => {
                    let (a, b, c) = (p(1)?, p(2)?, p(3)?);
                    Curve::Param { g, a, b, c: 0.0, d: if a != 0.0 { -b / a } else { 0.0 }, e: c, f: c }
                }
                3 => Curve::Param { g, a: p(1)?, b: p(2)?, c: p(3)?, d: p(4)?, e: 0.0, f: 0.0 },
                4 => Curve::Param { g, a: p(1)?, b: p(2)?, c: p(3)?, d: p(4)?, e: p(5)?, f: p(6)? },
                _ => return None,
            })
        }
        _ => None,
    }
}

// v2 profiles may not hold a parametric curve, so curves other than a plain gamma are written as 1024 samples.
fn write_curve(c: &Curve) -> Vec<u8> {
    let mut t = b"curv\0\0\0\0".to_vec();
    if let Curve::Param { g, a, b, c, d, e, f } = c
        && [*a - 1.0, *b, *c, *d, *e, *f].iter().all(|v| *v == 0.0)
    {
        t.extend(1u32.to_be_bytes());
        t.extend(((g * 256.0).round().clamp(0.0, 65535.0) as u16).to_be_bytes());
        t.extend([0, 0]);
        return t;
    }
    const N: usize = 1024;
    t.extend((N as u32).to_be_bytes());
    for i in 0..N {
        t.extend(((c.eval(i as f32 / (N - 1) as f32) * 65535.0).round().clamp(0.0, 65535.0) as u16).to_be_bytes());
    }
    t
}

fn read_desc(t: &[u8]) -> Option<String> {
    let s = match t.get(..4)? {
        b"desc" => {
            let n = be32(t, 8)? as usize;
            String::from_utf8_lossy(t.get(12..12 + n)?).trim_end_matches('\0').to_string()
        }
        b"mluc" => {
            if be32(t, 8)? == 0 {
                return None;
            }
            let (len, off) = (be32(t, 20)? as usize, be32(t, 24)? as usize);
            let units: Vec<u16> = t.get(off..off + len)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
        }
        b"text" => String::from_utf8_lossy(t.get(8..)?).trim_end_matches('\0').to_string(),
        _ => return None,
    };
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// The RGB to XYZ matrix of a space from its primaries and white point (chromaticities), white Y = 1.
pub fn rgb_to_xyz(p: [(f32, f32); 3], white: (f32, f32)) -> M3 {
    let col = |(x, y): (f32, f32)| [x / y, 1.0, (1.0 - x - y) / y];
    let (r, g, b) = (col(p[0]), col(p[1]), col(p[2]));
    let pm = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
    let s = mul_v(&invert(&pm), col(white));
    [
        [pm[0][0] * s[0], pm[0][1] * s[1], pm[0][2] * s[2]],
        [pm[1][0] * s[0], pm[1][1] * s[1], pm[1][2] * s[2]],
        [pm[2][0] * s[0], pm[2][1] * s[1], pm[2][2] * s[2]],
    ]
}

/// A D65 matrix moved to the D50 connection space with the Bradford transform, as ICC profiles store it.
pub fn adapt_to_d50(m: M3) -> M3 {
    const BRADFORD: M3 = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];
    let w65 = mul_v(&m, [1.0, 1.0, 1.0]);
    let (src, dst) = (mul_v(&BRADFORD, w65), mul_v(&BRADFORD, D50));
    let scale = [[dst[0] / src[0], 0.0, 0.0], [0.0, dst[1] / src[1], 0.0], [0.0, 0.0, dst[2] / src[2]]];
    mul(&mul(&mul(&invert(&BRADFORD), &scale), &BRADFORD), &m)
}

pub fn mul(a: &M3, b: &M3) -> M3 {
    let mut o = [[0.0; 3]; 3];
    for (i, row) in o.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}
pub fn mul_v(a: &M3, v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}
pub fn invert(m: &M3) -> M3 {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    let k = if det.abs() > 1e-12 { 1.0 / det } else { 0.0 };
    [
        [(e * i - f * h) * k, (c * h - b * i) * k, (b * f - c * e) * k],
        [(f * g - d * i) * k, (a * i - c * g) * k, (c * d - a * f) * k],
        [(d * h - e * g) * k, (b * g - a * h) * k, (a * e - b * d) * k],
    ]
}

/// A conversion from one profile to another; alpha is never touched.
pub struct Transform {
    m: M3,
    from: [Curve; 3],
    to: [Curve; 3],
}
const ROWS: usize = 4 * 4096;
impl Transform {
    pub fn new(from: &Profile, to: &Profile) -> Self {
        Self { m: mul(&invert(&to.m), &from.m), from: from.trc.clone(), to: to.trc.clone() }
    }
    /// One colour, each channel 0..1, encoded in the source space; out of gamut is clipped.
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let lin = [self.from[0].eval(c[0]), self.from[1].eval(c[1]), self.from[2].eval(c[2])];
        let o = mul_v(&self.m, lin);
        [self.to[0].invert(o[0]), self.to[1].invert(o[1]), self.to[2].invert(o[2])]
    }
    /// 16-bit RGBA (a picture with deep colour, or 8-bit widened) to 8-bit RGBA, rounded once at the end.
    pub fn rgba16_to8(&self, px: &[u16]) -> Vec<u8> {
        let mut out = vec![0u8; px.len()];
        out.par_chunks_mut(ROWS).zip(px.par_chunks(ROWS)).for_each(|(o, i)| {
            for (o, i) in o.chunks_exact_mut(4).zip(i.chunks_exact(4)) {
                let c = self.apply([i[0] as f32 / 65535.0, i[1] as f32 / 65535.0, i[2] as f32 / 65535.0]);
                for (o, c) in o.iter_mut().zip(c) {
                    *o = (c * 255.0).round() as u8;
                }
                o[3] = (i[3] as u32 * 255 + 32767).div_euclid(65535) as u8;
            }
        });
        out
    }
    /// 8-bit RGBA to 16-bit RGBA, so a conversion between spaces keeps the in-between values.
    pub fn rgba8_to16(&self, px: &[u8]) -> Vec<u16> {
        let lut: [Vec<f32>; 3] = [0, 1, 2].map(|k| (0..256).map(|v| self.from[k].eval(v as f32 / 255.0)).collect());
        let mut out = vec![0u16; px.len()];
        out.par_chunks_mut(ROWS).zip(px.par_chunks(ROWS)).for_each(|(o, i)| {
            for (o, i) in o.chunks_exact_mut(4).zip(i.chunks_exact(4)) {
                let l = mul_v(&self.m, [lut[0][i[0] as usize], lut[1][i[1] as usize], lut[2][i[2] as usize]]);
                for ((o, to), l) in o.iter_mut().zip(&self.to).zip(l) {
                    *o = (to.invert(l) * 65535.0).round() as u16;
                }
                o[3] = i[3] as u16 * 257;
            }
        });
        out
    }
    /// 8-bit RGBA to 8-bit RGBA.
    pub fn rgba8_to8(&self, px: &[u8]) -> Vec<u8> {
        self.rgba8_to16(px).iter().map(|v| ((*v as u32 * 255 + 32767) / 65535) as u8).collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/util/colour_space/tests.rs"]
mod tests;
