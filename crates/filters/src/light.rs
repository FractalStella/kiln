//! Filters of light: what shines, darker corners, and the coloured edges of a cheap lens.

use rayon::prelude::*;

use crate::blurs::{Way, motion, radial, soft};
use crate::picture::{Picture, light};

/// Only what is lighter than the threshold, the lighter the more of it.
fn bright(picture: &Picture, threshold: f32) -> Picture {
    let least = threshold / 100.0;
    let mut bright = picture.clone();
    bright.pixels.par_iter_mut().for_each(|pixel| {
        let part = if least >= 1.0 { 0.0 } else { ((light(*pixel) - least) / (1.0 - least)).clamp(0.0, 1.0) };
        pixel[3] = (f32::from(pixel[3]) * part).round() as u8;
    });
    bright
}

/// Lays light over the picture, which only gets lighter. Where the picture is clear, the light shows by itself.
fn shine(picture: &mut Picture, shining: &Picture, amount: f32) {
    let amount = amount / 100.0;
    picture.pixels.par_iter_mut().zip(&shining.pixels).for_each(|(pixel, shining)| {
        let top = (f32::from(shining[3]) / 255.0 * amount).min(1.0);
        let under = f32::from(pixel[3]) / 255.0;
        let all = under + top * (1.0 - under);
        if all <= 0.0 {
            return;
        }
        for k in 0..3 {
            let (own, shining) = (f32::from(pixel[k]) / 255.0, f32::from(shining[k]) / 255.0);
            let both = 1.0 - (1.0 - own) * (1.0 - shining);
            let sum = (1.0 - top) * under * own + top * (1.0 - under) * shining + under * top * both;
            pixel[k] = (sum / all * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        pixel[3] = (all * 255.0).round() as u8;
    });
}

/// The light parts shine softly, also past the edge of a shape.
pub(crate) fn glow(picture: &mut Picture, radius: f32, amount: f32, threshold: f32) {
    let mut shining = bright(picture, threshold);
    soft(&mut shining, radius);
    shine(picture, &shining, amount);
}

/// The light parts streak away from a point.
pub(crate) fn rays(picture: &mut Picture, length: f32, amount: f32, threshold: f32, from: [f32; 2]) {
    let mut shining = bright(picture, threshold);
    radial(&mut shining, Way::Out, length, from.map(|v| v / 100.0));
    shine(picture, &shining, amount);
}

/// Every light spot streaks out to so many sides, as far as half of `size`.
pub(crate) fn stars(picture: &mut Picture, size: f32, points: u32, turn: f32, amount: f32, threshold: f32) {
    /// A spot this wide gives a star of full strength at 100.
    const SPOT: f32 = 4.0;
    let bright = bright(picture, threshold);
    let lines = ((points as f32 / 2.0).round() as usize).max(1);
    for n in 0..lines {
        let mut shining = bright.clone();
        let angle = turn + 180.0 * n as f32 / lines as f32;
        // Twice half as far, so that the ends fade.
        motion(&mut shining, angle, size / 2.0);
        motion(&mut shining, angle, size / 2.0);
        // The blur spreads a spot along the whole line, which makes it that much fainter.
        shine(picture, &shining, amount * (size / SPOT).max(1.0));
    }
}

/// Darker towards the corners, or lighter with an amount below 0.
pub(crate) fn vignette(picture: &mut Picture, amount: f32, reach: f32) {
    let [x0, y0] = picture.size.map(|side| side as f32 / 2.0);
    let far = (x0 * x0 + y0 * y0).sqrt().max(1.0);
    let begins = 1.0 - reach / 100.0;
    let amount = amount / 100.0;
    picture.each(|[x, y], pixel| {
        let (x, y) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
        let out = ((x.powi(2) + y.powi(2)).sqrt() / far).clamp(0.0, 1.0);
        let part = ((out - begins) / (1.0 - begins).max(0.01)).clamp(0.0, 1.0);
        let part = part * part * (3.0 - 2.0 * part);
        for v in &mut pixel[..3] {
            let own = f32::from(*v);
            let new = if amount >= 0.0 { own * (1.0 - amount * part) } else { own + (255.0 - own) * -amount * part };
            *v = new.round().clamp(0.0, 255.0) as u8;
        }
    });
}

/// Red moves out from the middle of the whole picture and blue in. Green and the opacity stay.
pub(crate) fn fringe(picture: &mut Picture, amount: f32) {
    let whole = picture.whole.as_ref().map_or(picture.size.map(|side| side as i32), |whole| whole.size);
    let half = whole.map(|side| side as f32 / 2.0);
    let far = (half[0] * half[0] + half[1] * half[1]).sqrt().max(1.0);
    let [x0, y0] = [half[0] - picture.at[0] as f32, half[1] - picture.at[1] as f32];
    let much = amount / far;
    let was = picture.clone();
    let at = |x: f32, y: f32| was.near(x.round() as i32, y.round() as i32);
    picture.each(|[x, y], pixel| {
        let (x, y) = (x as f32, y as f32);
        let (across, down) = (x + 0.5 - x0, y + 0.5 - y0);
        pixel[0] = at(x - across * much, y - down * much)[0];
        pixel[2] = at(x + across * much, y + down * much)[2];
    });
}
