//! Filters that change each colour by where it is or by which others there are.

use std::collections::HashMap;

use kiln_base::chance::{ordered, scatter};
use kiln_base::colour::main_colours;
use rayon::prelude::*;

use crate::picture::{Picture, Pixel};

/// Grain. Each pixel of the canvas gets the same, whatever part is filtered.
pub(crate) fn noise(picture: &mut Picture, amount: f32, seed: u32) {
    /// Any large odd number: it takes seeds beside each other apart.
    const APART: u32 = 0x9e37_79b9;
    /// The grain at 1: a part of 255.
    const STEP: f32 = 2.55;
    let [left, top] = picture.at;
    picture.each(|[x, y], pixel| {
        let place = scatter((x + left) as u32 ^ scatter((y + top) as u32 ^ seed.wrapping_mul(APART)));
        let grain = (place as f32 / u32::MAX as f32 - 0.5) * amount * STEP;
        pixel[..3].iter_mut().for_each(|v| *v = (f32::from(*v) + grain).round().clamp(0.0, 255.0) as u8);
    });
}

/// So many steps for each channel, and between two steps a pattern of both.
pub(crate) fn dither(picture: &mut Picture, steps: u32) {
    let step = 255.0 / (steps.max(2) - 1) as f32;
    let [left, top] = picture.at;
    picture.each(|[x, y], pixel| {
        let push = ordered(x + left, y + top) - 0.5;
        pixel[..3].iter_mut().for_each(|v| *v = (((f32::from(*v) + push * step) / step).round() * step).clamp(0.0, 255.0) as u8);
    });
}

/// The main colours of some pixels.
pub(crate) fn main(pixels: &[Pixel], most: u32) -> Vec<[u8; 3]> {
    main_colours(bytemuck::cast_slice(pixels), most.max(2) as usize)
}

/// Gives each colour the nearest of the main ones.
pub(crate) fn few_colours(picture: &mut Picture, most: u32) {
    let list = picture.whole.as_ref().map_or_else(|| main(&picture.pixels, most), |whole| whole.colours.clone());
    let far = |a: [u8; 3], b: [u8; 3]| -> i32 { a.iter().zip(b).map(|(a, b)| (i32::from(*a) - i32::from(b)).pow(2)).sum() };
    let nearest = |colour: [u8; 3]| list.iter().copied().min_by_key(|one| far(*one, colour)).unwrap_or(colour);
    /// So many pixels are worked on together, which then look up each colour once.
    const PIECE: usize = 4096;
    picture.pixels.par_chunks_mut(PIECE).for_each(|piece| {
        let mut known: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
        // Pixels beside each other are mostly the same.
        let mut last = None;
        for [r, g, b, _] in piece.iter_mut().filter(|pixel| pixel[3] > 0) {
            let colour = [*r, *g, *b];
            let to = match last {
                Some((from, to)) if from == colour => to,
                _ => *known.entry(colour).or_insert_with(|| nearest(colour)),
            };
            last = Some((colour, to));
            [*r, *g, *b] = to;
        }
    });
}
