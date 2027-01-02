//! The layers of a canvas: their pixels, how they are mixed, and every change to them. It reads no files and has no controls.
//!
//! [`Layers`] can be copied at any time for almost nothing. That is how undo keeps a step (`kiln_undo::Undo<Layers>`), how the
//! card finds what changed ([`Shown`]), and how a thread saves while the user goes on.

mod area;
mod card;
mod changes;
pub mod corners;
pub mod correction;
pub mod effects;
pub mod few;
pub mod fill;
pub mod flats;
pub mod guides;
mod layer;
mod layers;
pub mod machines;
mod merging;
mod mix;
mod names;
mod pixels;
pub mod received;
mod removed;
pub mod resample;
mod reshape;
pub mod rulers;
pub mod symmetry;
pub mod turns;
pub mod wiggle;

pub use area::Area;
pub use card::Shown;
pub use changes::Change;
pub use guides::Guides;
pub use layer::{Brought, Edit, Kind, Layer, Mask, shows};
pub use layers::{Alone, Layers, Place, Wired};
pub use mix::{Given, Made};
pub use pixels::{Part, Pixel, Pixels, SIDE, Square};
pub use removed::{Bin, Removed};
pub use reshape::Reshape;
