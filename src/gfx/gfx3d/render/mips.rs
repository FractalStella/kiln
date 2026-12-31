//! The smaller and smaller copies of a picture that it is drawn from when it is far away.
use rayon::prelude::*;

/// The copies of a picture, each half as wide and high as the one before, down to a single pixel. Only the copies: the
/// picture itself is not among them.
pub struct Mips(pub Vec<(u32, u32, Vec<u8>)>);

fn half((w, h): (u32, u32)) -> (u32, u32) {
    ((w / 2).max(1), (h / 2).max(1))
}
/// Writes `area` of `out` anew from `from`, which is twice as big.
fn shrink(from: &[u8], (w, h): (u32, u32), out: &mut [u8], area: [u32; 4]) {
    let (row, [x, y, wide, high]) = (half((w, h)).0 as usize * 4, area);
    let rows = &mut out[y as usize * row..(y + high) as usize * row];
    rows.par_chunks_mut(row).zip(y..y + high).for_each(|(out, y)| {
        for x in x..x + wide {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4) as usize;
                sum.iter_mut().zip(&from[i..i + 4]).for_each(|(sum, v)| *sum += u32::from(*v));
            }
            let i = x as usize * 4;
            out[i..i + 4].copy_from_slice(&sum.map(|v| (v / 4) as u8));
        }
    });
}

impl Mips {
    pub fn new(w: u32, h: u32, px: &[u8]) -> Mips {
        let mut mips = Mips(vec![]);
        let (mut size, whole) = ((w, h), [0, 0, w, h]);
        while size != (1, 1) {
            size = half(size);
            mips.0.push((size.0, size.1, vec![0; size.0 as usize * size.1 as usize * 4]));
        }
        mips.patch((w, h), px, whole);
        mips
    }
    /// Makes them anew where `area` (x, y, width, height) of the picture changed, and says where that is in each.
    pub fn patch(&mut self, size: (u32, u32), px: &[u8], area: [u32; 4]) -> Vec<[u32; 4]> {
        let (mut from, mut size, mut area) = (px, size, area);
        let mut changed = Vec::with_capacity(self.0.len());
        for (w, h, out) in &mut self.0 {
            let (x, y) = ((area[0] / 2).min(*w - 1), (area[1] / 2).min(*h - 1));
            let end = |at: u32, long: u32, most: u32| (at + long).div_ceil(2).min(most);
            area = [x, y, end(area[0], area[2], *w).max(x + 1) - x, end(area[1], area[3], *h).max(y + 1) - y];
            shrink(from, size, out, area);
            changed.push(area);
            (from, size) = (&*out, (*w, *h));
        }
        changed
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/render/mips/tests.rs"]
mod tests;
