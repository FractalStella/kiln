//! Layers moved to `crates/layers`. This is what waits for a later piece: kinds of layers, saving, and what tools do.
mod decal;
mod fill_layer;
mod flats_layer;
mod frames;
mod kind;
mod linked;
mod panel_folders;
mod rulers;
mod saving;
mod settings;
mod text_layer;
mod undo;
mod wiggle;
pub use decal::{Anchor, Decal, EM as DECAL_EM, Shows as DecalShows, Spot, Stamp, Words};
pub use flats_layer::{Flats, Ink, Scribble};
pub use frames::due as frame_due;
pub use kind::{Edit, FOLDER_HIDDEN, LayerKind};
pub use linked::Linked;
pub use rulers::{Remap, RulerLayer};
pub use saving::{Kept, moves, picture_mark, png_of, put_mark};
pub use text_layer::{TextLayer, default_size as text_default_size, image as text_image};

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/layers/tests.rs"]
mod tests;
