//! The one timeline: its scale, ruler, playhead, keys and play buttons (docs/architecture.md, "Shared pieces").
//! - `Timeline::show` is a whole key timeline: names at the left, a lane of keys per row. The module says which rows and
//!   keys there are, and carries out the `Act`s that come back (select, move, set the time); its data stays its own.
//! - A screen that draws something else over time (sound clips, frames, curves) takes the parts: `View` and `Axis` for
//!   the scale, `ruler`, `playhead` and `key` for the drawing.
//! - `play_buttons`, `clip_fields` and `zoom_slider` go in the bar above it.
mod axis;
mod board;
mod draw;
mod transport;

pub use axis::{Axis, View};
pub use board::{Act, Key, NAMES_W, On, Out, Row, Setup, Timeline};
pub use draw::{RULER_H, Shape, box_select, grid, guide, key, playhead, playhead_line, ruler};
pub use transport::{Clip, Hints, Moved, clip_fields, key_button, play_buttons, zoom_slider};

#[cfg(test)]
#[path = "../../tests/unit/ui/timeline/tests.rs"]
mod tests;
