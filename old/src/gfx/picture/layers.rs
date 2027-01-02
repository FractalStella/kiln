//! Layers moved to `crates/layers`. This is what waits for a later piece: text, decals, frames and folders of comic panels.
mod decal;
mod frames;
mod panel_folders;
mod text_layer;
mod wiggle;
pub use decal::{Anchor, Decal, EM as DECAL_EM, Shows as DecalShows, Spot, Stamp, Words};
pub use frames::due as frame_due;
pub use text_layer::{TextLayer, default_size as text_default_size, image as text_image};
