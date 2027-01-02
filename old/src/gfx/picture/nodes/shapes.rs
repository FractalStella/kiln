//! The node that repeats a picture.
use super::super::ops::Img;
use super::specs::MAX_SIDE;

/// The picture so many times across and down, or as often as there is room.
pub(super) fn repeat(img: &Img, times: [i32; 2]) -> Img {
    let fits = |n: i32, side: i32| n.min(MAX_SIDE as i32 / side.max(1)).max(1);
    let (across, down) = (fits(times[0], img.w), fits(times[1], img.h));
    let row = img.w.max(1) as usize * 4;
    let once: Vec<u8> = img.d.chunks_exact(row).flat_map(|r| r.repeat(across as usize)).collect();
    Img { w: img.w * across, h: img.h * down, d: once.repeat(down as usize) }
}
