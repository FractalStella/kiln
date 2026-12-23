//! What the keys do in Ref, for F1 and changing them (`ui::key_list`). Answered in `tabs/refboard.rs`, by their default keys.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;

const fn act(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

const fn mouse(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
    Action::gesture(id, label, gesture)
}

pub static REF: KeyList = KeyList::new(
    "ref",
    "Ref",
    Runs::InTab,
    &[
        (
            "Pictures",
            &[
                act("flip", "Mirror left to right", NONE, Key::H),
                act("turn", "Quarter turn", NONE, Key::R),
                act("grey", "Greyscale", NONE, Key::G),
                act("front", "Bring to the front", CTRL, Key::CloseBracket),
                act("back", "Send to the back", CTRL, Key::OpenBracket),
                act("delete", "Remove from the board", NONE, Key::Delete),
            ],
        ),
        (
            "View",
            &[
                act("fit", "Fit everything in view", NONE, Key::F),
                Action::new("pick_colour", "Read the colour under the pointer").held(Key::I),
            ],
        ),
        (
            "Mouse",
            &[
                mouse("size", "Change the size", "Drag the corner"),
                mouse("copy_colour", "Copy the colour", "Click while reading it"),
                mouse("pan", "Pan", "Drag the empty board"),
                mouse("zoom", "Zoom", "Wheel"),
            ],
        ),
    ],
);
