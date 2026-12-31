//! The blend modes that look at a whole colour, not one channel at a time: Hue, Saturation, Colour and Luminosity (the
//! W3C compositing formulas), for layers and brushes alike. Colours are RGB working values, 0 to 1.

pub fn lum(c: [f32; 3]) -> f32 {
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

/// The hue of `top` with the saturation and lightness of `under`.
pub fn hue(under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    set_lum(set_sat(top, sat(under)), lum(under))
}
/// The saturation of `top` with the hue and lightness of `under`.
pub fn saturation(under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    set_lum(set_sat(under, sat(top)), lum(under))
}
/// The hue and saturation of `top` with the lightness of `under`.
pub fn colour(under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    set_lum(top, lum(under))
}
/// The lightness of `top` with the hue and saturation of `under`.
pub fn luminosity(under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    set_lum(under, lum(top))
}
