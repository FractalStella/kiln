//! Puts a drawing right: the lines of a scan without its paper, and tidy pixel art.

use kiln_base::gradient::smooth;
use rayon::prelude::*;

use crate::picture::{Picture, Pixel, light};

/// How far below white the paper of a scan goes over into its lines, as a part of the way to black.
const INK_FADE: f32 = 0.35;
/// The eight pixels round one, in a circle from the upper left.
const ROUND: [[i32; 2]; 8] = [[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]];
/// A pixel is stray when at least this many of the eight round it have one other colour, and none its own.
const ALIKE: usize = 5;

/// Leaves only the lines of a scan or a photo of a drawing: what is lighter than `white` (0 to 1) is paper and goes. With
/// `drop_colour`, what has a colour goes too, such as blue pencil, and the rest is black.
pub fn lines_only(picture: &mut Picture, white: f32, drop_colour: bool) {
    let black = (white * (1.0 - INK_FADE)).min(white - 0.01);
    picture.pixels.par_iter_mut().for_each(|pixel| {
        let there = f32::from(pixel[3]) / 255.0;
        // On white, where the picture is clear.
        let [r, g, b] = [0, 1, 2].map(|k| f32::from(pixel[k]) / 255.0 * there + 1.0 - there);
        // A coloured line is light in one channel, and grey or black in none.
        let light = if drop_colour { r.max(g).max(b) } else { light([r, g, b, 0.0].map(|v| (v * 255.0) as u8)) };
        let cover = 1.0 - smooth((light - black) / (white - black));
        let own = |v: f32| if drop_colour || cover <= 0.0 { 0.0 } else { ((v - (1.0 - cover)) / cover).clamp(0.0, 1.0) };
        *pixel = [own(r), own(g), own(b), cover].map(|v| (v * 255.0).round() as u8);
    });
}

/// The pixels round one, None past the edge.
fn round(pixels: &[Pixel], [w, h]: [usize; 2], x: usize, y: usize) -> [Option<Pixel>; 8] {
    ROUND.map(|[dx, dy]| {
        let (x, y) = (x.checked_add_signed(dx as isize)?, y.checked_add_signed(dy as isize)?);
        (x < w && y < h).then(|| pixels[y * w + x])
    })
}

/// Takes single pixels out of patches of one colour.
pub fn drop_strays(picture: &mut Picture) {
    let (size, was) = (picture.size, picture.pixels.clone());
    picture.each(|[x, y], pixel| {
        let near = round(&was, size, x as usize, y as usize);
        if near.contains(&Some(*pixel)) {
            return;
        }
        let most = near.iter().flatten().find(|one| near.iter().flatten().filter(|other| other == one).count() >= ALIKE);
        *pixel = most.copied().unwrap_or(*pixel);
    });
}

/// Takes out the corners that make a line of one pixel look two wide.
pub fn drop_corners(picture: &mut Picture) {
    let size = picture.size;
    // One after the other: with a corner gone, the pixels beside it may be needed.
    for n in 0..picture.pixels.len() {
        let near = round(&picture.pixels, size, n % size[0], n / size[0]);
        let is_line = |k: usize| near[k % 8] == Some(picture.pixels[n]);
        // Two sides that meet here have the line; the other two, and the diagonals in and out of the bend, do not.
        let is_corner = |k: &usize| is_line(*k) && is_line(k + 2) && ![1, 4, 5, 6].iter().any(|further| is_line(k + further));
        let corner = [1, 3, 5, 7].into_iter().find(is_corner);
        // The colour from outside the bend, or the line would close up where it turns.
        if let Some(outside) = corner.and_then(|k| near[(k + 5) % 8].or(near[(k + 4) % 8])) {
            picture.pixels[n] = outside;
        }
    }
}
