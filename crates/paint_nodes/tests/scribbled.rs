//! The flat colours that strokes make of lines.

mod common;

use std::sync::Arc;

use common::{BLACK, BLUE, CLEAR, RED};
use kiln_layers::flats::{Ink, Scribble, Scribbles};
use kiln_layers::{Area, Pixels};
use kiln_paint_nodes::scribbled::ReadLines;

const SIZE: [u32; 2] = [64, 40];

/// The outlines of two boxes side by side.
fn boxes() -> Pixels {
    let mut pixels = Pixels::new(SIZE);
    for [x, y, w, h] in [[4, 4, 56, 2], [4, 34, 56, 2], [4, 4, 2, 32], [31, 4, 2, 32], [58, 4, 2, 32]] {
        pixels.write(Area::new(x, y, w, h), &vec![BLACK; (w * h) as usize]);
    }
    pixels
}

fn stroke(ink: Ink, from: [f32; 2], to: [f32; 2]) -> Arc<Scribble> {
    Arc::new(Scribble::drawn(ink, 4.0, &[from, to]))
}

fn rgb([r, g, b, _]: [u8; 4]) -> Ink {
    Some([r, g, b])
}

#[test]
fn each_box_fills_with_its_colour_and_what_is_outside_stays_empty() {
    let lines = ReadLines::of(boxes()).unwrap();
    let list = vec![
        stroke(rgb(RED), [12.0, 20.0], [24.0, 20.0]),
        stroke(rgb(BLUE), [40.0, 20.0], [50.0, 20.0]),
        stroke(None, [1.0, 1.0], [62.0, 1.0]),
    ];
    let made = lines.coloured(&Scribbles { list, below: false }).unwrap();
    let at = |x, y| made.read(Area::new(x, y, 1, 1))[0];
    assert_eq!([at(8, 8), at(27, 30), at(36, 8), at(54, 30)], [RED, RED, BLUE, BLUE]);
    assert_eq!([at(1, 20), at(62, 38)], [CLEAR; 2]);
}

#[test]
fn lines_are_read_again_only_when_they_changed() {
    let lines = ReadLines::of(boxes()).unwrap();
    assert!(lines.is_of(&boxes()) && !lines.is_of(&Pixels::new(SIZE)));
}
