//! How one pixel is mixed over another: the blend modes (`MODES`), dissolve, and the working values a canvas mixes in.
use super::{BlendSpace, tinted};

/// `over` faded in over `under` by `a` (0..1): a pass-through folder's opacity and mask fading its contents in.
pub(super) fn fade(under: Working, over: Working, a: f32) -> Working {
    if a >= 1.0 {
        return over;
    }
    if a <= 0.0 {
        return under;
    }
    let (ua, oa) = (under[3], over[3]);
    let out = ua + (oa - ua) * a;
    if out <= 0.0 {
        return CLEAR;
    }
    let c = |k: usize| ((under[k] * ua * (1.0 - a) + over[k] * oa * a) / out).clamp(0.0, 1.0);
    [c(0), c(1), c(2), out]
}

/// One channel of a separable blend mode: `under` is what is below, `top` the layer.
fn separable(mode: u8, under: f32, top: f32) -> f32 {
    let overlay = |b: f32, s: f32| if b < 0.5 { 2.0 * b * s } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - s) };
    match mode {
        1 => under * top,
        2 => 1.0 - (1.0 - under) * (1.0 - top),
        3 => overlay(under, top),
        4 => (under + top).min(1.0),
        5 => under.min(top),
        6 => under.max(top),
        7 => {
            if under <= 0.0 {
                0.0
            } else if top >= 1.0 {
                1.0
            } else {
                (under / (1.0 - top)).min(1.0)
            }
        }
        8 => {
            if under >= 1.0 {
                1.0
            } else if top <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - under) / top).min(1.0)
            }
        }
        9 => (under + top - 1.0).max(0.0),
        10 => {
            if top <= 0.5 {
                under - (1.0 - 2.0 * top) * under * (1.0 - under)
            } else {
                let d = if under <= 0.25 { ((16.0 * under - 12.0) * under + 4.0) * under } else { under.sqrt() };
                under + (2.0 * top - 1.0) * (d - under)
            }
        }
        11 => overlay(top, under),
        12 => {
            if top <= 0.5 {
                separable(8, under, 2.0 * top)
            } else {
                separable(7, under, 2.0 * (top - 0.5))
            }
        }
        13 => (under + 2.0 * top - 1.0).clamp(0.0, 1.0),
        14 => (under - top).abs(),
        15 => under + top - 2.0 * under * top,
        16 => (under - top).max(0.0),
        17 => {
            if top <= 0.0 {
                1.0
            } else {
                (under / top).min(1.0)
            }
        }
        _ => top,
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}
fn sat(c: [f32; 3]) -> f32 {
    c.iter().cloned().fold(f32::MIN, f32::max) - c.iter().cloned().fold(f32::MAX, f32::min)
}
/// Pulls an out-of-range colour back into 0..1 around its luminosity (the W3C compositing formulas).
fn clip_colour(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c.iter().cloned().fold(f32::MAX, f32::min);
    let x = c.iter().cloned().fold(f32::MIN, f32::max);
    let mut o = c;
    if n < 0.0 && l - n > 0.0 {
        o = o.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 && x - l > 0.0 {
        o = o.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    o
}
fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_colour(c.map(|v| v + d))
}
fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let (mx, mn) = (c.iter().cloned().fold(f32::MIN, f32::max), c.iter().cloned().fold(f32::MAX, f32::min));
    if mx > mn { c.map(|v| (v - mn) * s / (mx - mn)) } else { [0.0; 3] }
}

/// The colour a layer `top` makes over `under` (both 0..1 RGB) in `mode`, before it is mixed by alpha.
fn blend_rgb(mode: u8, under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    match mode {
        18 => set_lum(set_sat(top, sat(under)), lum(under)),
        19 => set_lum(set_sat(under, sat(top)), lum(under)),
        20 => set_lum(top, lum(under)),
        21 => set_lum(under, lum(top)),
        22 => {
            if lum(top) < lum(under) {
                top
            } else {
                under
            }
        }
        23 => {
            if lum(top) > lum(under) {
                top
            } else {
                under
            }
        }
        _ => std::array::from_fn(|k| separable(mode, under[k], top[k])),
    }
}
/// Dissolve: the layer's colour, each pixel kept or dropped by chance with the alpha as the odds. The chance comes from
/// the pixel's place, so the same picture always dissolves the same way. `pixel` counts pixels in rows `width` wide.
pub(super) fn mix_at(under: Working, top: Working, opacity: f32, mode: u8, pixel: usize, width: usize) -> Working {
    if mode != 24 {
        return mix_working(under, top, opacity, mode);
    }
    let chance = top[3] * opacity.clamp(0.0, 1.0);
    let (x, y) = (pixel % width.max(1), pixel / width.max(1));
    let keep = dissolve_roll(x as i32, y as i32) < chance;
    mix_working(under, [top[0], top[1], top[2], if keep { 1.0 } else { 0.0 }], 1.0, 0)
}
/// Dissolve's chance for the pixel at (`x`, `y`), in 0..1. Must stay identical to `dissolve_roll` in
/// gfx/gpu/layer.wgsl, so the GPU picture drops the same pixels. x and y are hashed apart (not as one index) so a
/// picture of any width, or a Rig 2D part past the canvas edge, gets no repeats or streaks.
fn dissolve_roll(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    let h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    let h = (h ^ (h >> 15)).wrapping_mul(0x846C_A68B);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65536.0
}
/// `top` over `under` at `opacity` in blend `mode`, the maths done on `space`'s working values.
pub fn mix(under: [u8; 4], top: [u8; 4], opacity: f32, mode: u8, space: BlendSpace) -> [u8; 4] {
    if top[3] == 0 || opacity <= 0.0 {
        return under;
    }
    encoded(mix_working(decoded(under, space), decoded(top, space), opacity, mode), space)
}

/// A pixel while layers are composed: straight colour as working values of the canvas's `BlendSpace`, and alpha, all
/// 0..1. Kept unrounded from layer to layer, as the GPU's float stage is, and rounded to 8 bits once at the end: an
/// 8-bit step after every layer is magnified by blends that end near black in linear light (card 238).
pub(super) type Working = [f32; 4];
pub(super) const CLEAR: Working = [0.0; 4];
pub(super) fn decoded(px: [u8; 4], space: BlendSpace) -> Working {
    [space.decode(px[0]), space.decode(px[1]), space.decode(px[2]), px[3] as f32 / 255.0]
}
pub(super) fn encoded(w: Working, space: BlendSpace) -> [u8; 4] {
    [space.encode(w[0]), space.encode(w[1]), space.encode(w[2]), (w[3] * 255.0).round().clamp(0.0, 255.0) as u8]
}
/// `tinted` on a working pixel.
pub(super) fn tinted_working(w: Working, tint: [u8; 3], space: BlendSpace) -> Working {
    let t = tinted(encoded(w, space), tint);
    [space.decode(t[0]), space.decode(t[1]), space.decode(t[2]), w[3]]
}
/// `mix` on working pixels.
pub(super) fn mix_working(under: Working, top: Working, opacity: f32, mode: u8) -> Working {
    let sa = top[3] * opacity.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return under;
    }
    let da = under[3];
    let out = sa + da * (1.0 - sa);
    let (u, t) = ([under[0], under[1], under[2]], [top[0], top[1], top[2]]);
    let b = blend_rgb(mode, u, t);
    let c = |k: usize| ((((1.0 - da) * t[k] + da * b[k]) * sa + u[k] * da * (1.0 - sa)) / out).clamp(0.0, 1.0);
    [c(0), c(1), c(2), out]
}
