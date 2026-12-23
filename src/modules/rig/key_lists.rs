//! What the keys do in Rig, for F1 and changing them (`ui::key_list`). Answered in `rig2d.rs`, `rig2d/qol.rs` and `rig2d/timeline.rs`, by their default keys.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;
const CTRL_SHIFT: M = M::COMMAND.plus(M::SHIFT);

const fn act(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

/// `act` that needs the pointer or a mode at its place, so the command palette leaves it out.
const fn aimed(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    act(id, label, mods, key).not_in_palette()
}

const fn mouse(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
    Action::gesture(id, label, gesture)
}

const BACKSPACE: &[KeyboardShortcut] = &[KeyboardShortcut::new(NONE, Key::Backspace)];

pub static RIG: KeyList = KeyList::new(
    "rig2d",
    "Rig",
    Runs::InTab,
    &[
        (
            "Tools",
            &[
                act("select", "Select", NONE, Key::Q),
                act("bone", "Bone", NONE, Key::B),
                act("mesh", "Mesh", NONE, Key::M),
                act("pivot", "Pivot", NONE, Key::O),
                act("weights", "Weights", NONE, Key::W),
                act("liquid", "Liquid", NONE, Key::L),
                act("mask", "Mask", NONE, Key::K),
                act("hole", "Hole", NONE, Key::J),
                act("text", "Text", NONE, Key::T),
                mouse("finish", "Finish what the tool draws", "Enter"),
                mouse("leave", "Leave the tool", "Esc"),
            ],
        ),
        (
            "Edit",
            &[
                aimed("select_all", "Select all layers, or all keys over the timeline", CTRL, Key::A),
                act("duplicate", "Duplicate", CTRL, Key::D),
                act("group", "Group", CTRL, Key::G),
                act("delete", "Delete", NONE, Key::Delete).also(BACKSPACE),
                act("parent", "Set the parent of the bone", NONE, Key::R),
                act("reset_pose", "Back to the setup pose", SHIFT, Key::R),
                act("copy_pose", "Copy the pose", CTRL_SHIFT, Key::C),
                act("paste_pose", "Paste the pose", CTRL_SHIFT, Key::V),
                act("import", "Import pictures as layers", CTRL_SHIFT, Key::I),
            ],
        ),
        (
            "Animate",
            &[
                act("mode", "Setup or Animate", NONE, Key::Tab),
                act("play", "Play or stop", NONE, Key::Space),
                act("key", "Key the selection", NONE, Key::I),
                act("key_all", "Key the whole pose", SHIFT, Key::I),
                act("prev_frame", "Previous frame", NONE, Key::ArrowLeft),
                act("next_frame", "Next frame", NONE, Key::ArrowRight),
                act("prev_key", "Previous key", SHIFT, Key::ArrowLeft),
                act("next_key", "Next key", SHIFT, Key::ArrowRight),
                act("start", "To the start", NONE, Key::Home),
                act("end", "To the end", NONE, Key::End),
                aimed("swap_1", "Swap set option 1", NONE, Key::Num1),
                aimed("swap_2", "Swap set option 2", NONE, Key::Num2),
                aimed("swap_3", "Swap set option 3", NONE, Key::Num3),
                aimed("swap_4", "Swap set option 4", NONE, Key::Num4),
                aimed("swap_5", "Swap set option 5", NONE, Key::Num5),
                aimed("swap_6", "Swap set option 6", NONE, Key::Num6),
                aimed("swap_7", "Swap set option 7", NONE, Key::Num7),
                aimed("swap_8", "Swap set option 8", NONE, Key::Num8),
                aimed("swap_9", "Swap set option 9", NONE, Key::Num9),
            ],
        ),
        (
            "View",
            &[
                act("fit", "Fit in view", NONE, Key::F),
                act("helpers", "Hide the helpers, or fit the curves under the pointer", NONE, Key::H),
                act("preview", "Small preview", NONE, Key::P),
            ],
        ),
        (
            "Mouse",
            &[
                mouse("more", "Add or take out", "Shift+click or Ctrl+click"),
                mouse("box", "Box select", "Drag empty space"),
                mouse("turn_bone", "Turn a bone", "Drag it"),
                mouse("move_bone", "Move a bone", "Alt+drag it"),
                mouse("pan", "Pan", "Middle drag or Space+drag"),
                mouse("zoom", "Zoom", "Wheel"),
            ],
        ),
    ],
);
