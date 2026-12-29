//! Work over time: the scale, the ruler, the playhead, keys, and the graph of their values.
//!
//! - [`Timeline::show`] is a whole timeline: names at the left, a lane of keys for each row. The module says which rows
//!   and keys there are, and does the [`Act`]s that come back (select, move, set the time). Its data stays its own.
//! - [`Graph::show`] draws the values of the keys as lines at the foot of a timeline, on the same scale.
//! - A screen that draws something else over time (sound, film) takes the parts: [`TimeView`] and [`Axis`] for the scale,
//!   [`ruler`], [`playhead`] and [`key`] to draw.
//! - [`play_buttons`], [`clip_fields`] and [`zoom_slider`] go in the bar above it.
mod axis;
mod bar;
mod board;
mod draw;
mod graph;

pub use axis::{Axis, TimeView};
pub use bar::{Clip, Moved, PlayKeys, clip_fields, key_button, play_buttons, zoom_slider};
pub use board::{NAMES, Out, Row, Setup, Timeline};
pub use draw::{RULER, Shape, grid, guide, key, playhead, playhead_line, ruler};
pub use graph::{Dot, Graph, Line, in_line};

use egui::Ui;

/// Whether a key is selected; `Some` when it stands for several keys and only some are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum On {
    #[default]
    No,
    Some,
    All,
}

/// A key on a lane.
pub struct Key<K> {
    /// Which of the rows it is in.
    pub row: usize,
    pub time: f32,
    /// What the module calls it; it comes back in an [`Act`].
    pub id: K,
    pub shape: Shape,
    pub on: On,
    /// Words after the key (the picture a switch shows), or empty.
    pub note: String,
}

/// What the user did, on the lanes or in the graph. `add` is with Shift or Ctrl held: add to the selection, or take out
/// of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Act<K> {
    /// The playhead goes to this time.
    Time(f32),
    /// A key was clicked.
    Click {
        key: K,
        add: bool,
    },
    /// A drag starts on a key: select it, unless it is selected already.
    Grab {
        key: K,
        add: bool,
    },
    /// The selected keys move by this many seconds, and in the graph by this much of their value. Answer with
    /// [`Timeline::moved`] or [`Graph::moved`].
    Move {
        time: f32,
        value: f32,
    },
    /// A handle of a key now points here: seconds and value from the key. `after` is the one towards the next key. The
    /// other one stays in line with it, unless `alone`: see [`in_line`].
    Handle {
        key: K,
        after: bool,
        to: [f32; 2],
        alone: bool,
    },
    /// What was dragged was let go: time for a step of undo.
    Drop,
    /// A right click on a key: select it, unless it is selected already.
    Menu(K),
    /// A box was dragged over these keys.
    Box {
        keys: Vec<K>,
        add: bool,
    },
    /// A click beside every key.
    Empty {
        add: bool,
    },
    /// The name of a row was clicked.
    Row {
        row: usize,
        add: bool,
    },
    /// The arrow of a row was clicked.
    Fold(usize),
    /// The end of the clip was dragged to this time.
    Length(f32),
    LengthDone,
    /// A press on a locked timeline.
    Locked,
}

/// Whether a click adds to the selection.
fn adds(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.shift || i.modifiers.command)
}
