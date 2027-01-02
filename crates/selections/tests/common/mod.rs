//! Small pictures to select things in.
#![allow(dead_code)] // Each file of tests uses only some of it.

use kiln_layers::{Area, Pixel, Pixels};
use kiln_selections::Selection;

/// Larger than one square on both sides, and no whole number of them.
pub const SIZE: [u32; 2] = [100, 80];
pub const RED: Pixel = [200, 20, 10, 255];
pub const BLUE: Pixel = [10, 40, 220, 255];
pub const CLEAR: Pixel = [0; 4];

/// A picture with a block of red in it and nothing around it.
pub fn block(area: Area) -> Pixels {
    let mut pixels = Pixels::new(SIZE);
    pixels.write(area, &vec![RED; (area.w * area.h) as usize]);
    pixels
}

/// A picture that is other at every pixel.
pub fn busy() -> Pixels {
    let all: Vec<Pixel> = (0..SIZE[0] * SIZE[1]).map(|n| [(n % SIZE[0]) as u8 * 2, (n / SIZE[0]) as u8 * 3, 90, 255]).collect();
    Pixels::from_rows(SIZE, &all).unwrap()
}

pub fn rectangle(x: i32, y: i32, w: i32, h: i32) -> Selection {
    Selection::rectangle(Area::new(x, y, w, h)).unwrap()
}

/// How many pixels are not as they were.
pub fn changed(a: &Pixels, b: &Pixels) -> usize {
    a.read(a.area()).iter().zip(b.read(b.area())).filter(|(a, b)| **a != *b).count()
}
