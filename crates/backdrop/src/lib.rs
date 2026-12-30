//! What stands behind Kiln: the wallpaper behind its panels, and on Home a pattern and sparks. It is decoration, so it never slows
//! the work: pictures are opened on a thread, and nothing moves after a late frame or in a window that is not in front.
//!
//! Panels let the wallpaper through ([`kiln_look::see_through`]). Where colours or letters must be exact (canvases, views, code,
//! fields), an opaque ground covers it.
mod backdrop;
pub mod chance;
pub mod choices;
pub mod pattern;
pub mod pictures;
pub mod sparks;

pub use backdrop::{Backdrop, HOME, middle_of};
pub use choices::{Choices, Pick};
pub use pattern::Pattern;

/// A frame that took longer than this, in seconds, was late.
pub(crate) const LATE: f32 = 0.05;
/// How long between two frames of what moves.
pub(crate) const TICK: std::time::Duration = std::time::Duration::from_millis(40);
