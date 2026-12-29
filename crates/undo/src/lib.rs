//! Undo, the same way for every module. Nothing here knows the interface.
//!
//! - [`Undo`]: for a document that can be compared and copied whole. A module says when something is finished, and all
//!   that changed since the last time is one step.
//! - [`Steps`]: for a document too large for that, such as a painting. The module makes each step itself.
//! - [`Past`]: what both remember: the names and times of the steps, for the Undo button and the History panel.
//!
//! ```ignore
//! self.undo.keep(&self.document, "Move node"); // once the drag or the typing is over
//! self.undo.back(&mut self.document);
//! ```
//!
//! Both keep a number of steps and an amount of memory at most; the oldest steps go first.
mod past;
mod steps;
mod whole;

pub use past::{Kept, Limit, Past};
pub use steps::{Step, Steps};
pub use whole::{Document, Undo};
