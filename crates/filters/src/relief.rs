//! The normal map of a picture: which way its surface leans when light parts are high and dark ones are deep.

use kiln_base::colour::luminance;
use rayon::prelude::*;

use crate::picture::{Picture, Pixel};

/// How steep a relief from black to white is at full depth.
const STEEP: f32 = 8.0;

/// Makes a picture its normal map, `depth` from 0 to 1. It fits itself when it is repeated, and is as clear as the picture.
pub fn normals(picture: &mut Picture, depth: f32) {
    let ([w, h], depth) = (picture.size, depth * STEEP);
    let height = |[r, g, b, _]: Pixel| luminance([r, g, b].map(f32::from)) / 255.0;
    let heights: Vec<f32> = picture.pixels.par_iter().map(|pixel| height(*pixel)).collect();
    picture.each(|[x, y], pixel| {
        let (x, y) = (x as usize, y as usize);
        let rows = [y + h - 1, y, y + 1].map(|y| &heights[y % h * w..][..w]);
        let columns = [x + w - 1, x, x + 1].map(|x| rows.map(|row| row[x % w]));
        // The middle counts twice.
        let sum = |k: usize| columns[k][0] + 2.0 * columns[k][1] + columns[k][2];
        let [left, here, right] = columns;
        let across = (sum(2) - sum(0)) * 0.25;
        let down = (left[2] + 2.0 * here[2] + right[2] - left[0] - 2.0 * here[0] - right[0]) * 0.25;
        let normal = [-across * depth, down * depth, 1.0];
        let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt().recip();
        let [r, g, b] = normal.map(|v| ((v * length * 0.5 + 0.5) * 255.0).round() as u8);
        *pixel = [r, g, b, pixel[3]];
    });
}
