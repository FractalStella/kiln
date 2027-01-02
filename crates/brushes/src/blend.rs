//! One pixel of a stroke over what was there.

use kiln_base::blend::{Blend, BlendSpace, to_byte};

use crate::lay::Paint;
use crate::pigment::Mixer;

/// One channel of a colour blended by one of the modes: `s` is the stroke's and `d` what is under it.
fn blend(mode: usize, s: f32, d: f32) -> f32 {
    match mode {
        1 => s.min(d),
        2 => s * d,
        3 => {
            if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - d) / s).min(1.0)
            }
        }
        4 => (s + d - 1.0).max(0.0),
        5 => s.max(d),
        6 => 1.0 - (1.0 - s) * (1.0 - d),
        7 => {
            if s >= 1.0 {
                1.0
            } else {
                (d / (1.0 - s)).min(1.0)
            }
        }
        8 => (s + d).min(1.0),
        9 => {
            if d < 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        10 => (1.0 - 2.0 * s) * d * d + 2.0 * s * d,
        11 => {
            if s < 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        12 => (s - d).abs(),
        _ => s,
    }
}

/// The colour stroke `s` makes over `d` (RGB working values) in `mode`.
pub fn blend_rgb(mode: usize, s: [f32; 3], d: [f32; 3]) -> [f32; 3] {
    match mode {
        13 => Blend::Hue.colour(d, s),
        14 => Blend::Saturation.colour(d, s),
        15 => Blend::Colour.colour(d, s),
        16 => Blend::Luminosity.colour(d, s),
        _ => [0, 1, 2].map(|k| blend(mode, s[k], d[k])),
    }
}

/// The blend modes that are not a colour formula: paint goes behind what is there, or clears it.
pub const BEHIND: usize = 17;

/// The blend mode that takes away.
pub const CLEAR: usize = 18;

/// A pixel a smearing brush moved here (premultiplied, 0 to 1), as straight 8-bit colour.
pub fn whole(px: Paint) -> [u8; 4] {
    if px.a <= 0.0 {
        return [0; 4];
    }
    let c = px.c.map(|v| (v / px.a * 255.0).round().clamp(0.0, 255.0) as u8);
    [c[0], c[1], c[2], (px.a * 255.0).round().clamp(0.0, 255.0) as u8]
}

/// `under` moved towards `blurred` (premultiplied, 0 to 1) by `amount`.
pub fn softened(under: [u8; 4], blurred: [f32; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let ua = under[3] as f32 / 255.0;
    let a = ua + (blurred[3] - ua) * t;
    if a <= 0.0 {
        return [0; 4];
    }
    let c: [u8; 3] = std::array::from_fn(|k| {
        let pre = under[k] as f32 / 255.0 * ua;
        ((pre + (blurred[k] - pre) * t) / a * 255.0).round().clamp(0.0, 255.0) as u8
    });
    [c[0], c[1], c[2], (a * 255.0).round() as u8]
}

/// How a stroke meets what is under it. Blending happens in `space`; the pigment mixer keeps its own model.
#[derive(Clone, Copy)]
pub struct Onto {
    /// The brush's blend mode.
    pub blend: usize,
    pub erase: bool,
    /// Every pixel keeps its own opacity.
    pub keep_alpha: bool,
    pub space: BlendSpace,
}

/// One stroke pixel over what was under it: colour `col` at opacity `al`, in the brush's blend mode.
/// With a `mixer` and the Normal blend mode the colour mixes like paint instead of covering by opacity.
pub fn onto(under: [u8; 4], col: [f32; 3], al: f32, how: Onto, mixer: Option<&mut Mixer>) -> [u8; 4] {
    let Onto { blend, erase, keep_alpha, space } = how;
    if al <= 0.0 {
        return under;
    }
    if erase || blend == CLEAR {
        return erased(under, al);
    }
    let rgb = col.map(to_byte);
    if al >= 1.0 && blend == 0 && !keep_alpha {
        return [rgb[0], rgb[1], rgb[2], 255];
    }
    if blend == BEHIND {
        if keep_alpha {
            return under;
        }
        let stroke = [rgb[0], rgb[1], rgb[2], to_byte(al)];
        return over(stroke, [under[0], under[1], under[2]], under[3] as f32 / 255.0, false, space);
    }
    let ua = under[3] as f32 / 255.0;
    if let (Some(mixer), 0) = (mixer, blend) {
        // Over transparent pixels there is nothing to mix with: the paint goes down as it is.
        let m = mixer.over([under[0], under[1], under[2]], col, al);
        let rgb: [u8; 3] = std::array::from_fn(|k| to_byte(col[k] * (1.0 - ua) + m[k] * ua));
        let out = if keep_alpha { under[3] } else { to_byte(al + ua * (1.0 - al)) };
        return [rgb[0], rgb[1], rgb[2], out];
    }
    // Kept as working values until the final encode, so a blend in linear light is rounded to 8 bits only once.
    let (c, ub) = (col.map(|v| space.decode_between(v)), [0, 1, 2].map(|k| space.decode(under[k])));
    let made = blend_rgb(blend, c, ub);
    let mixed = [0, 1, 2].map(|k| c[k] * (1.0 - ua) + made[k] * ua);
    over_working(under, mixed, al, keep_alpha, space)
}

/// `colour` at `alpha` over `under` (straight alpha), blended in `space`. `keep_alpha` keeps the pixel's own alpha.
pub fn over(under: [u8; 4], colour: [u8; 3], alpha: f32, keep_alpha: bool, space: BlendSpace) -> [u8; 4] {
    over_working(under, colour.map(|v| space.decode(v)), alpha, keep_alpha, space)
}

/// `over` with the colour already a working value of `space`.
fn over_working(under: [u8; 4], colour: [f32; 3], alpha: f32, keep_alpha: bool, space: BlendSpace) -> [u8; 4] {
    let da = under[3] as f32 / 255.0;
    let sa = alpha.clamp(0.0, 1.0);
    let u = [0, 1, 2].map(|k| space.decode(under[k]));
    if keep_alpha {
        let c = [0, 1, 2].map(|k| space.encode(u[k] + (colour[k] - u[k]) * sa));
        return [c[0], c[1], c[2], under[3]];
    }
    let out = sa + da * (1.0 - sa);
    if out <= 0.0 {
        return [0; 4];
    }
    let c = [0, 1, 2].map(|k| space.encode((colour[k] * sa + u[k] * da * (1.0 - sa)) / out));
    [c[0], c[1], c[2], to_byte(out)]
}

/// A pixel with a share of its opacity taken away.
pub fn erased(under: [u8; 4], amount: f32) -> [u8; 4] {
    let a = (under[3] as f32 * (1.0 - amount.clamp(0.0, 1.0))).round() as u8;
    if a == 0 { [0; 4] } else { [under[0], under[1], under[2], a] }
}

/// A pixel whose opacity may not change: `made` with the opacity it had, and nothing where nothing was.
pub(crate) fn locked(was: [u8; 4], made: [u8; 4]) -> [u8; 4] {
    if was[3] == 0 { was } else { [made[0], made[1], made[2], was[3]] }
}
