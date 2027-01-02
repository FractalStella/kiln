//! Ways to look at a picture that show what is wrong with it, and what can be said of it. They change no picture that is kept.

use std::collections::HashSet;

use kiln_base::blend::BlendSpace;
use kiln_base::colour::{eye_apart, luminance, srgb_to_linear};
use rayon::prelude::*;

use crate::blurs::soft;
use crate::picture::{Picture, Pixel, light};

/// The edges between the three tones, as grey from 0 to 255: a third and two thirds of the way up in lightness (CIELAB L* 33 and
/// 67), which is where the eye puts them.
const TONE_EDGES: [u8; 2] = [79, 162];
/// What the three tones are shown as: dark, middle and light.
pub const TONES: [u8; 3] = [40, 128, 225];
/// The blur of a picture seen through half-closed eyes, as a part of its longer side.
const SQUINT: f32 = 0.02;
/// Colours further apart than this do not match at all.
const FAR: f32 = 0.35;
/// Colours are counted up to this many.
pub const MOST_COLOURS: usize = 100_000;

/// A way to look at a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// How light each colour looks.
    Grey,
    /// Only dark, middle and light.
    Tones,
    Mirrored,
    /// As through half-closed eyes.
    Blurred,
    /// Black, as far as it can be seen, on white.
    Silhouette,
    /// How strong its colours are, strong ones light.
    Saturation,
}

/// Colours that someone tells apart badly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blind {
    /// Weak green.
    RedGreen,
    /// Weak red, so reds are also darker.
    RedGreenDark,
    BlueYellow,
}

impl Blind {
    /// The matrices of Machado, Oliveira and Fernandes, "A Physiologically-based Model for Simulation of Color Vision Deficiency"
    /// (2009), for real light, each at full strength.
    fn matrix(self) -> [[f32; 3]; 3] {
        match self {
            Blind::RedGreen => [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
            Blind::RedGreenDark => [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
            Blind::BlueYellow => [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
        }
    }
}

/// The real light of a colour.
fn lit([r, g, b, _]: Pixel) -> [f32; 3] {
    [r, g, b].map(|v| srgb_to_linear(f32::from(v) / 255.0))
}

/// Shows a picture in another way.
pub fn look(picture: &mut Picture, look: Look) {
    let grey = |pixel: Pixel| BlendSpace::Linear.encode(luminance(lit(pixel)));
    let mut as_grey = |grey: &(dyn Fn(Pixel) -> u8 + Sync)| {
        picture.pixels.par_iter_mut().for_each(|pixel| {
            let grey = grey(*pixel);
            *pixel = [grey, grey, grey, pixel[3]];
        })
    };
    match look {
        Look::Grey => as_grey(&grey),
        Look::Tones => as_grey(&|pixel| TONES[TONE_EDGES.iter().filter(|edge| grey(pixel) >= **edge).count()]),
        // The spread of the channels. The saturation of HSL or HSV calls a nearly black colour as vivid as a bright one.
        Look::Saturation => as_grey(&|[r, g, b, _]| r.max(g).max(b) - r.min(g).min(b)),
        Look::Mirrored => mirror(picture),
        Look::Blurred => soft(picture, picture.size[0].max(picture.size[1]) as f32 * SQUINT),
        Look::Silhouette => picture.pixels.par_iter_mut().for_each(|pixel| {
            let grey = u8::MAX - pixel[3];
            *pixel = [grey, grey, grey, u8::MAX];
        }),
    }
}

/// How much of a picture that was made of [`Look::Tones`] is dark, middle and light, each from 0 to 1.
pub fn tone_shares(picture: &Picture) -> [f32; 3] {
    let count = |tone: u8| picture.pixels.iter().filter(|pixel| pixel[0] == tone && pixel[3] > 0).count() as f32;
    let counts = TONES.map(count);
    counts.map(|count| count / counts.iter().sum::<f32>().max(1.0))
}

/// Turns left and right round.
pub fn mirror(picture: &mut Picture) {
    picture.pixels.par_chunks_mut(picture.size[0].max(1)).for_each(<[Pixel]>::reverse);
}

/// Shows a picture as someone sees it who tells some colours apart badly.
pub fn as_colour_blind(picture: &mut Picture, blind: Blind) {
    let matrix = blind.matrix();
    picture.pixels.par_iter_mut().for_each(|pixel| {
        let [r, g, b] = lit(*pixel);
        let [r, g, b] = matrix.map(|row| BlendSpace::Linear.encode(row[0] * r + row[1] * g + row[2] * b));
        *pixel = [r, g, b, pixel[3]];
    });
}

/// How many colours a picture has, [`MOST_COLOURS`] + 1 when there are more than that, and how many of its pixels are see-through.
pub fn count(pixels: &[Pixel]) -> (usize, usize) {
    let mut colours = HashSet::new();
    for [r, g, b, _] in pixels.iter().filter(|pixel| pixel[3] > 0) {
        if colours.len() > MOST_COLOURS {
            break;
        }
        colours.insert([*r, *g, *b]);
    }
    (colours.len(), pixels.iter().filter(|pixel| pixel[3] < u8::MAX).count())
}

/// How light a picture is where there is paint, and how much of it has paint, both from 0 to 1.
pub fn light_and_paint(pixels: &[Pixel]) -> [f64; 2] {
    let (mut lit, mut painted) = (0.0, 0.0);
    for pixel in pixels {
        let there = f64::from(pixel[3]) / 255.0;
        lit += f64::from(light(*pixel)) * there;
        painted += there;
    }
    [if painted > 0.0 { lit / painted } else { 0.0 }, painted / pixels.len().max(1) as f64]
}

/// Colours, each with the part of a picture that it takes.
type Shares<'a> = &'a [([u8; 3], f32)];

/// How close the colours of two pictures are, from 0 to 1: each colour looks for the nearest one on the other side, and counts for
/// as much of the picture as it takes.
pub fn closeness(a: Shares, b: Shares) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let one_way = |from: Shares, to: Shares| -> f32 {
        let far = |colour: [u8; 3]| to.iter().map(|other| eye_apart(other.0, colour)).fold(f32::MAX, f32::min);
        let close = from.iter().map(|(colour, share)| share * (1.0 - (far(*colour) / FAR).min(1.0))).sum::<f32>();
        close / from.iter().map(|one| one.1).sum::<f32>().max(f32::EPSILON)
    };
    (one_way(a, b) + one_way(b, a)) * 0.5
}
