//! The bars at the edges of a module, one kind each: [`module`] at the top, [`Tool`] for the tool in use, [`status`] at the
//! bottom, and [`Strip`] for any other row at an edge. They keep the margins and the gaps, and what is on them is never cut:
//! a bar that is too narrow takes another line, or with [`folding`] shows less.
mod line;
mod status;
mod strip;
mod tool;

pub use line::{End, Slots, folding};
pub use status::{fact, fact_in, hint, message, status};
pub use strip::Strip;
pub use tool::{Pending, Tool};

use egui::Ui;
use kiln_look::sizes::BAR;

/// The bar at the top of a module, the same height in all of them. `slots.right` is laid out from the end: its main action
/// comes first.
pub fn module(ui: &mut Ui, id: &str, slots: Slots) {
    Strip::top(id).show(ui, |ui| line::wrapping(ui, id, BAR, slots));
}
