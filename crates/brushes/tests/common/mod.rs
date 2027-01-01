//! What several tests of brushes need.
// Each file of tests uses its own share of this.
#![allow(dead_code)]

use kiln_brushes::settings::{Key, ROUND_TIP, key};
use kiln_brushes::{Brush, Damp, Group, Pen, Setup, Stroke};
use kiln_layers::{Area, Pixel, Pixels};

pub const SIZE: [u32; 2] = [200, 120];
pub const CLEAR: Pixel = [0; 4];
pub const WHITE: Pixel = [255; 4];
pub const RED: Pixel = [255, 0, 0, 255];
pub const BLUE: Pixel = [0, 0, 255, 255];
pub const YELLOW: [u8; 3] = [252, 211, 0];

/// A hard round brush that does nothing but paint, with these settings changed.
pub fn round(size: f32, changes: &[(Key, f32)]) -> Brush {
    let mut brush = Brush::default();
    brush.values.set_follow(key::SIZE_BY, Default::default());
    for (id, value) in [(key::TIP_KIND, ROUND_TIP as f32), (key::SIZE, size)].iter().chain(changes) {
        brush.values.set(*id, *value);
    }
    brush
}

/// A setup that paints in this colour.
pub fn paint(colour: [u8; 3]) -> Setup {
    Setup { colour, second: [0, 0, 255], ..Setup::default() }
}

/// A pen that goes straight from one point to another with full pressure.
pub fn way(from: (f32, f32), to: (f32, f32)) -> Vec<Pen> {
    const STEPS: usize = 24;
    let pen = |step: usize| {
        let t = step as f32 / STEPS as f32;
        Pen { speed: 600.0, ..Pen::mouse((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t), f64::from(t)) }
    };
    (0..=STEPS).map(pen).collect()
}

/// The way across the middle of a picture.
pub fn across() -> Vec<Pen> {
    way((30.0, 60.0), (170.0, 60.0))
}

/// Draws one stroke, always with the same chance.
pub fn draw(on: &mut Pixels, brush: &Brush, setup: Setup, pens: &[Pen]) {
    let mut stroke = Stroke::new(brush, setup, &Group::seeded(7));
    for pen in pens {
        stroke.follow(on, pen, true);
        stroke.show(on);
    }
    stroke.finish(on, &mut Damp::default(), 0.0);
}

/// One stroke on a picture of one colour.
pub fn drawn(on: Pixel, brush: &Brush, setup: Setup, pens: &[Pen]) -> Pixels {
    let mut pixels = Pixels::filled(SIZE, on);
    draw(&mut pixels, brush, setup, pens);
    pixels
}

/// Yellow on the left half and blue on the right one.
pub fn halves() -> Pixels {
    let mut pixels = Pixels::filled(SIZE, BLUE);
    let [w, h] = SIZE.map(|v| v as i32);
    pixels.write(Area::new(0, 0, w / 2, h), &vec![[YELLOW[0], YELLOW[1], YELLOW[2], 255]; (w / 2 * h) as usize]);
    pixels
}

/// How many pixels have paint.
pub fn covered(pixels: &Pixels) -> usize {
    pixels.read(pixels.area()).iter().filter(|pixel| pixel[3] > 0).count()
}

/// The sum of the opacity of all pixels.
pub fn ink(pixels: &Pixels) -> u64 {
    pixels.read(pixels.area()).iter().map(|pixel| u64::from(pixel[3])).sum()
}
