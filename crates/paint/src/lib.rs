//! A drawing: its canvases with their layers, its file, what happens when two people changed it, and painting on a canvas.
//!
//! - [`Drawing`] is all that is in a file. What stands on its board (names, places, nodes) is kept by `kiln_nodes`, and the
//!   layers of each canvas by `kiln_layers`.
//! - [`file`] opens and saves it. Every field is checked with the lists in `fields`, and what is wrong is told.
//! - [`merge`] makes one drawing of two versions.
//! - [`Painting`] is a canvas that is worked on: strokes, what is selected, the steps of undo, and layers to bring back.
//! - [`Job`] is anything that is done to the pixels of a layer and is no stroke.
//! - [`view::View`] makes its picture for the screen. There is nothing else of an interface here yet.

mod drawing;
mod drawn;
mod fields;
pub mod file;
mod job;
mod layer;
pub mod merge;
mod painting;
mod text;
pub mod view;

pub use drawing::{Drawing, Layout};
pub use drawn::End;
pub use job::Job;
pub use painting::{Held, LostPalette, On, Painting, Step};
