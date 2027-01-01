//! What the user works in: the canvas, the nodes, the timeline, curves and gradients.
//!
//! - [`Canvas`]: a flat picture to zoom and move over, with [`canvas::zoom_buttons`] for the bar of the module.
//! - [`BoardView`]: the big canvas, with the canvases and nodes of `kiln_nodes`. A module draws its own with a [`board::Face`].
//! - [`Timeline`]: rows of keys over time, and [`time::Graph`], the lines of their values.
//! - [`curve::CurveView`] and [`gradient::Editor`]: how one value answers another, and colours from one to the next.
//! - [`history::History`] and [`history::undo_buttons`]: the steps of `kiln_undo` on screen.
//! - [`picture`]: sends pictures to the graphics card, and [`card`]: shows those that Kiln draws on the card itself.
//! - [`hand`]: what the wheel, a touchpad and Space do. Every work area asks it, so they all do the same.
//! - [`pen`]: what a pen says, how hard it presses included. What draws reads its events there.
//! - [`pointer`]: where a pen really is, and how fast it goes.
//!
//! Nothing here reads or writes a file. **What is new here also goes in the gallery** (`crates/gallery`); a test there
//! fails until it does.
pub mod board;
pub mod canvas;
pub mod card;
pub mod curve;
pub mod gradient;
pub mod hand;
pub mod history;
pub mod pen;
pub mod picture;
pub mod pointer;
pub mod time;

pub use board::BoardView;
pub use canvas::Canvas;
pub use pointer::Pointer;
pub use time::Timeline;
