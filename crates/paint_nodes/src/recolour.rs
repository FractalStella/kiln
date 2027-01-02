//! Giving a picture other colours: those of a palette, in one of several ways, or the mood of another picture.

use kiln_base::blend::to_byte;
use kiln_base::colour::{eye_apart, luma};
use kiln_layers::{Pixel, Pixels};

use crate::palette::nearest_of;

/// Colours that spread less than this are one even colour, and there is nothing to stretch.
const EVEN: f32 = 1e-3;

/// How light a colour is, from 0 to 1.
pub(crate) fn light(colour: [u8; 3]) -> f32 {
    luma(colour.map(|v| f32::from(v) / 255.0))
}

fn each(pixels: &Pixels, change: impl Fn([u8; 3]) -> [u8; 3] + Sync) -> Pixels {
    pixels.map(|[r, g, b, a]| {
        // What is clear has no colour.
        let [r, g, b] = if a > 0 { change([r, g, b]) } else { [r, g, b] };
        [r, g, b, a]
    })
}

/// Each pixel in the colour nearest to it.
pub(crate) fn nearest(pixels: &Pixels, palette: &[[u8; 3]]) -> Pixels {
    each(pixels, |colour| nearest_of(palette.iter().copied(), colour).map_or(colour, |n| palette[n]))
}

/// The darkest pixels in the darkest colour, and so on, in even steps.
pub(crate) fn by_light(pixels: &Pixels, palette: &[[u8; 3]]) -> Pixels {
    let mut ordered = palette.to_vec();
    ordered.sort_by(|a, b| light(*a).total_cmp(&light(*b)));
    let Some(last) = ordered.len().checked_sub(1) else { return pixels.clone() };
    each(pixels, |colour| ordered[((light(colour) * ordered.len() as f32) as usize).min(last)])
}

/// Each colour of `own` becomes the one at its place in `to`. What a pixel is lighter or darker than that stays.
pub(crate) fn swap(pixels: &Pixels, own: &[[u8; 3]], to: &[[u8; 3]]) -> Pixels {
    let pairs: Vec<_> = own.iter().zip(to).collect();
    each(pixels, |colour| {
        let near = pairs.iter().min_by(|a, b| eye_apart(*a.0, colour).total_cmp(&eye_apart(*b.0, colour)));
        near.map_or(colour, |(own, to)| {
            [0, 1, 2].map(|n| (i32::from(colour[n]) + i32::from(to[n]) - i32::from(own[n])).clamp(0, 255) as u8)
        })
    })
}

/// How light the colours of a picture are, which way they lean and how far they spread: the mean and the spread of their
/// lightness, and of red and blue against it (after Reinhard and others, "Color Transfer between Images", 2001).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mood {
    mean: [f32; 3],
    spread: [f32; 3],
}

/// Lightness, then red and blue against it.
fn leaning(colour: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = colour.map(|v| f32::from(v) / 255.0);
    let light = luma([r, g, b]);
    [light, r - light, b - light]
}

fn straight([light, r, b]: [f32; 3]) -> [f32; 3] {
    // The lightness is a sum of parts of the three, so green is what is left of it.
    let [red, green, blue] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(luma);
    let (r, b) = (r + light, b + light);
    [r, (light - red * r - blue * b) / green, b]
}

impl Mood {
    /// Of colours that each count for so much. None when nothing does.
    pub fn of(colours: impl Iterator<Item = ([u8; 3], f32)>) -> Option<Mood> {
        let (mut sum, mut squares, mut all) = ([0.0_f64; 3], [0.0_f64; 3], 0.0_f64);
        for (colour, share) in colours {
            let share = f64::from(share);
            for (n, v) in leaning(colour).map(f64::from).into_iter().enumerate() {
                sum[n] += v * share;
                squares[n] += v * v * share;
            }
            all += share;
        }
        let mean = sum.map(|sum| sum / all);
        let spread = [0, 1, 2].map(|n| (squares[n] / all - mean[n] * mean[n]).max(0.0).sqrt() as f32);
        (all > 0.0).then_some(Mood { mean: mean.map(|v| v as f32), spread })
    }

    pub fn of_pixels(pixels: &[Pixel]) -> Option<Mood> {
        Mood::of(pixels.iter().map(|[r, g, b, a]| ([*r, *g, *b], f32::from(*a) / 255.0)))
    }
}

/// A picture in the mood of something else.
pub(crate) fn in_mood(pixels: &Pixels, to: &Mood) -> Pixels {
    let Some(from) = Mood::of_pixels(&pixels.read(pixels.area())) else { return pixels.clone() };
    let by = [0, 1, 2].map(|n| if from.spread[n] < EVEN { 1.0 } else { to.spread[n] / from.spread[n] });
    each(pixels, |colour| {
        let v = leaning(colour);
        straight([0, 1, 2].map(|n| (v[n] - from.mean[n]) * by[n] + to.mean[n])).map(to_byte)
    })
}
