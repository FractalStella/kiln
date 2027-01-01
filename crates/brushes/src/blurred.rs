//! Blurs of the picture under a stroke.

use kiln_base::blur::{Edge, blur};

use crate::brush::Brush;
use crate::deform::Deform;
use crate::settings::key;

/// How far the Blur brush reaches, as a fraction of its size at full strength.
const BLUR_REACH: f32 = 0.25;

/// The most pixels a blur reaches.
const BLUR_MOST: usize = 64;

/// Whether the brush lays no paint of its own and only moves or blends what is there: a wet brush with no paint
/// loaded (Blender) or a smearing brush (Smudge, Blur).
pub fn carries_no_paint(b: &Brush) -> bool {
    (b.on(key::WET_ON) && b.num(key::WET_LOAD) <= 0.0) || b.num(key::SMEAR) > 0.0 || Deform::of(b).is_some()
}

/// The Blur brush's radius in pixels, or None for a brush that is not a pure blur (no paint of its own, no drag).
pub fn blur_radius(b: &Brush) -> Option<usize> {
    let pure = b.on(key::WET_ON) && b.num(key::WET_LOAD) <= 0.0 && b.num(key::WET_DRAG) <= 0.0;
    let amount = b.num(key::WET_BLUR) / 100.0;
    (pure && amount > 0.0).then(|| ((b.num(key::SIZE) * BLUR_REACH * amount).round() as usize).clamp(1, BLUR_MOST))
}

/// `px` (straight alpha, `w` × `h`) blurred by radius `r` (two box passes), as premultiplied channels 0 to 1.
pub fn blur_pixels(px: &[[u8; 4]], w: usize, h: usize, r: usize) -> Vec<[f32; 4]> {
    let ch: [Vec<f32>; 4] = std::array::from_fn(|k| {
        let v: Vec<f32> = px.iter().map(|p| if k == 3 { p[3] as f32 / 255.0 } else { p[k] as f32 / 255.0 * p[3] as f32 / 255.0 }).collect();
        box_blur(&box_blur(&v, w, h, r), w, h, r)
    });
    (0..w * h).map(|i| [ch[0][i], ch[1][i], ch[2][i], ch[3][i]]).collect()
}

/// Each value as the average of those up to `r` away in its row, then in its column.
pub fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut out = src.to_vec();
    blur::<1>(&mut out, w, h, &[r], Edge::Repeat);
    out
}
