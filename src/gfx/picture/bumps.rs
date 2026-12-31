//! Which way a surface leans, from how high it is in each pixel: the normal map of a height map.
use super::buf::Rect;
use glam::Vec3;
use rayon::prelude::*;

/// Writes the normal map of `height` (0 to 1) into `area` of `out`, a picture `w` wide. `height` is asked for the
/// pixels around it too, so also past the picture's edges. `base` is a normal map that the bumps lie on.
pub fn normals(height: impl Fn(i32, i32) -> f32 + Sync, depth: f32, base: Option<&[u8]>, out: &mut [u8], w: i32, area: Rect) {
    if area.is_empty() {
        return;
    }
    let row = w as usize * 4;
    let rows = &mut out[area.y as usize * row..(area.y + area.h) as usize * row];
    rows.par_chunks_mut(row).enumerate().for_each(|(j, out)| {
        let y = area.y + j as i32;
        // One column at a time, the middle row counting twice.
        let column = |x: i32| [height(x, y - 1), height(x, y), height(x, y + 1)];
        let sum = |c: [f32; 3]| c[0] + 2.0 * c[1] + c[2];
        let (mut left, mut here) = (column(area.x - 1), column(area.x));
        for x in area.x..area.x + area.w {
            let right = column(x + 1);
            let across = (sum(right) - sum(left)) * 0.25;
            let down = (left[2] + 2.0 * here[2] + right[2] - left[0] - 2.0 * here[0] - right[0]) * 0.25;
            let mut n = Vec3::new(-across * depth, down * depth, 1.0);
            let i = x as usize * 4;
            if let Some(b) = base.and_then(|b| b.get(y as usize * row + i..)) {
                let under = |k: usize| f32::from(b[k]) / 255.0 * 2.0 - 1.0;
                n += Vec3::new(under(0), under(1), under(2) - 1.0);
            }
            let n = n.normalize_or(Vec3::Z);
            for (k, v) in n.to_array().into_iter().enumerate() {
                out[i + k] = ((v * 0.5 + 0.5) * 255.0).round() as u8;
            }
            out[i + 3] = 255;
            (left, here) = (here, right);
        }
    });
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/bumps/tests.rs"]
mod tests;
