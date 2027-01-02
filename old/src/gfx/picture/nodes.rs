//! What is left of the board's nodes: a booklet's check, the files that the board saves, and the list beside a sheet of
//! sprites. The rest is in `crates/nodes/` and `crates/paint_nodes/`.
pub mod batch;
mod offers;
mod specs;
mod sprites;
mod telling;
pub use sprites::{Places, SPRITE_KEYS};

/// A picture on its way through the wires.
#[derive(Clone)]
pub struct Pic {
    /// The canvas it is of, or the first one it was made from.
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub dpi: u32,
    pub role: Role,
    /// For a sheet, where its sprites are. A changed picture has lost them.
    pub places: Option<Arc<Places>>,
    pub rgba: Arc<Vec<u8>>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Finding {
    pub good: bool,
    pub text: String,
}
