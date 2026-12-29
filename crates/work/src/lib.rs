//! What the user works in: the canvas, the nodes, the timeline, curves and gradients.
//!
//! - [`Canvas`]: a flat picture to zoom and move over, with [`canvas::zoom_buttons`] for the bar of the module.
//! - [`NodeCanvas`]: cards joined by wires, for a module that implements [`nodes::Graph`].
//! - [`Timeline`]: rows of keys over time, and [`time::Graph`], the lines of their values.
//! - [`hand`]: what the wheel, a touchpad and Space do. Every work area asks it, so they all do the same.
//! - [`pointer`]: where a pen really is, and how fast it goes.
//!
//! Nothing here reads or writes a file. **What is new here also goes in the gallery** (`crates/gallery`); a test there
//! fails until it does.
pub mod canvas;
pub mod hand;
pub mod nodes;
pub mod pointer;
pub mod time;

pub use canvas::Canvas;
pub use nodes::NodeCanvas;
pub use pointer::Pointer;
pub use time::Timeline;
