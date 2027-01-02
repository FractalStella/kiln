//! Runs single nodes, without a board.
#![allow(dead_code)] // Each file of tests uses only some of it.

use std::sync::Arc;

use kiln_layers::{Pixel, Pixels};
use kiln_nodes::board::Node;
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::Asked;
use kiln_nodes::wires::Dot;
use kiln_paint_nodes::forms::Picture;
use kiln_paint_nodes::kinds;
use kiln_paint_nodes::mask::Mask;
use serde_json::Value;

pub const RED: Pixel = [255, 0, 0, 255];
pub const BLUE: Pixel = [0, 0, 255, 255];
pub const WHITE: Pixel = [255; 4];
pub const BLACK: Pixel = [0, 0, 0, 255];
pub const CLEAR: Pixel = [0; 4];

/// What comes in by a dot.
pub type Input = (Dot, Arc<dyn Thing>);

pub fn given(dot: &str, pixels: Pixels) -> Input {
    (Dot::new(dot), Arc::new(Picture(pixels)))
}

pub fn given_mask(dot: &str, mask: &Mask) -> Input {
    (Dot::new(dot), Arc::new(mask.clone()))
}

/// All that a node gives.
pub fn all_of(kind: &str, settings: Value, inputs: Vec<Input>) -> Vec<Option<Arc<dyn Thing>>> {
    let kind = kinds().get(kind).unwrap();
    let node = Node { kind: kind.key.into(), settings: settings.as_object().unwrap().clone(), ..Node::default() };
    (kind.run)(&Asked::new(kind, node, inputs)).unwrap()
}

/// The thing at a dot.
#[track_caller]
pub fn at<T: Thing + Clone>(made: &[Option<Arc<dyn Thing>>], dot: usize) -> T {
    made[dot].as_deref().and_then(is::<T>).expect("something else came").clone()
}

pub fn make(kind: &str, settings: Value, inputs: Vec<Input>) -> Pixels {
    at::<Picture>(&all_of(kind, settings, inputs), 0).0
}

/// Pixels in one row.
pub fn row(pixels: &[Pixel]) -> Pixels {
    Pixels::from_rows([pixels.len() as u32, 1], pixels).unwrap()
}
