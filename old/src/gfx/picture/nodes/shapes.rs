//! The nodes that repeat a picture and take its channels apart.
use super::super::ops::Img;
use super::masks::Mask;
use super::specs::MAX_SIDE;
use std::sync::Arc;

/// The picture so many times across and down, or as often as there is room.
pub(super) fn repeat(img: &Img, times: [i32; 2]) -> Img {
    let fits = |n: i32, side: i32| n.min(MAX_SIDE as i32 / side.max(1)).max(1);
    let (across, down) = (fits(times[0], img.w), fits(times[1], img.h));
    let row = img.w.max(1) as usize * 4;
    let once: Vec<u8> = img.d.chunks_exact(row).flat_map(|r| r.repeat(across as usize)).collect();
    Img { w: img.w * across, h: img.h * down, d: once.repeat(down as usize) }
}

/// Red, green, blue and alpha, each as a mask.
pub(super) fn channels(img: &Img) -> [Mask; 4] {
    [0, 1, 2, 3].map(|k| Mask { w: img.w, h: img.h, d: Arc::new(img.d.iter().skip(k).step_by(4).copied().collect()) })
}

/// A picture of the masks for red, green, blue and alpha, as large as the first there is. A missing colour is black, and
/// without alpha the picture is solid.
pub(super) fn joined(masks: [Option<Mask>; 4]) -> Option<Img> {
    let (w, h) = masks.iter().flatten().next().map(|m| (m.w, m.h))?;
    let fitted = masks.map(|m| m.map(|m| m.fitted(w, h)));
    let of = |k: usize, i: usize| fitted[k].as_ref().map_or(if k == 3 { 255 } else { 0 }, |m| m.d[i]);
    Some(Img { w, h, d: (0..(w * h) as usize).flat_map(|i| [0, 1, 2, 3].map(|k| of(k, i))).collect() })
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/nodes/shapes/tests.rs"]
mod tests;
