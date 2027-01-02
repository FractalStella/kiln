//! A part of a canvas: how it is selected, filled, lifted from its layer, bent, and laid down again. It has no controls and
//! reads no files.

pub mod bend;
mod carry;
pub mod fill;
pub mod find;
pub mod gradient;
mod keep;
pub mod liquify;
pub mod loops;
mod piece;
mod selection;
pub mod transform;

pub use carry::Carried;
pub use keep::Keeper;
pub use piece::{Piece, clear, clear_in, fill, lay, lay_in, put, recolour};
pub use selection::{Join, Line, Selection};
