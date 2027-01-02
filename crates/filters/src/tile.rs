//! Filters that move pixels about: squares, and pictures that are repeated.

use kiln_base::gradient::mix;
use rayon::prelude::*;

use crate::picture::Picture;

/// Squares of one colour: the mean of what is in each, where a colour counts as much as it can be seen.
pub(crate) fn pixelate(picture: &mut Picture, cell: u32) {
    if cell < 2 {
        return;
    }
    let (w, cell) = (picture.size[0], cell as usize);
    // The squares begin in the corner of the canvas, whatever part this is.
    let [left, top] = picture.at.map(|at| at.rem_euclid(cell as i32) as usize);
    let across = (w + left).div_ceil(cell);
    let down = (picture.size[1] + top).div_ceil(cell);
    let square = |x: usize, y: usize| (y + top) / cell * across + (x + left) / cell;
    // Of each: the colours times the opacity, the opacity, and how many pixels it has.
    let mut sums = vec![[0.0_f64; 5]; across * down];
    for (n, pixel) in picture.pixels.iter().enumerate() {
        let [r, g, b, a] = pixel.map(f64::from);
        let sum = &mut sums[square(n % w, n / w)];
        sum.iter_mut().zip([r * a, g * a, b * a, a, 1.0]).for_each(|(sum, v)| *sum += v);
    }
    picture.each(|[x, y], pixel| {
        let [r, g, b, a, count] = sums[square(x as usize, y as usize)];
        let colour = |v: f64| if a > 0.0 { (v / a).round() as u8 } else { 0 };
        *pixel = [colour(r), colour(g), colour(b), (a / count).round() as u8];
    });
}

/// Moves the picture. What goes out on one side comes in on the other.
pub(crate) fn offset(picture: &mut Picture, [across, down]: [i32; 2]) {
    let [w, h] = picture.size.map(|side| side as i32);
    let was = picture.pixels.clone();
    picture.each(|[x, y], pixel| {
        // As wide numbers, because a move can be as far as any number goes.
        let from = |at: i32, by: i32, side: i32| (i64::from(at) - i64::from(by)).rem_euclid(i64::from(side)) as usize;
        *pixel = was[from(y, down, h) * w as usize + from(x, across, w)];
    });
}

/// Lays the picture over itself moved by half, so that its edges are what was in its middle and meet when it is repeated.
/// Towards the middle it goes over to what it was.
pub(crate) fn seamless(picture: &mut Picture, blend: f32) {
    /// Any less and the change would be a line.
    const LEAST: f32 = 0.02;
    let [w, h] = picture.size;
    let mut moved = picture.clone();
    offset(&mut moved, [w / 2, h / 2].map(|by| by as i32));
    let over = blend.max(LEAST);
    // From 0 at the edges to 1 in the middle.
    let inside = |at: i32, side: usize| 1.0 - ((2.0 * (at as f32 + 0.5) / side as f32) - 1.0).abs();
    let rows = picture.pixels.par_chunks_mut(w).zip(moved.pixels.par_chunks(w)).zip(0..h as i32);
    rows.for_each(|((row, moved), y)| {
        for ((pixel, moved), x) in row.iter_mut().zip(moved).zip(0..) {
            let part = (inside(x, w).min(inside(y, h)) / over).clamp(0.0, 1.0);
            *pixel = mix(*moved, *pixel, part * part * (3.0 - 2.0 * part), 0.0);
        }
    });
}
