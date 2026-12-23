//! What the keys do in Story, for F1 and changing them (`ui::key_list`). Answered in `tabs/dialogue.rs` and `tabs/dialogue/canvas.rs`, by their default keys.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;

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

pub static STORY: KeyList = KeyList::new(
    "dialogue",
    "Story",
    Runs::InTab,
    &[
        (
            "Nodes",
            &[
                act("add_after", "Add a node after the picked one", CTRL, Key::Enter),
                act("duplicate", "Duplicate", CTRL, Key::D),
                act("group", "Group", CTRL, Key::G),
                act("delete", "Delete", NONE, Key::Delete).also(BACKSPACE),
                act("rename", "Rename the conversation", NONE, Key::F2),
            ],
        ),
        (
            "Play test",
            &[
                aimed("go_on", "Go on", NONE, Key::Space).also(&[KeyboardShortcut::new(NONE, Key::Enter)]),
                aimed("choice_1", "Choice 1, or kind 1 of the Add menu", NONE, Key::Num1),
                aimed("choice_2", "Choice 2, or kind 2 of the Add menu", NONE, Key::Num2),
                aimed("choice_3", "Choice 3, or kind 3 of the Add menu", NONE, Key::Num3),
                aimed("choice_4", "Choice 4, or kind 4 of the Add menu", NONE, Key::Num4),
                aimed("choice_5", "Choice 5, or kind 5 of the Add menu", NONE, Key::Num5),
                aimed("choice_6", "Choice 6, or kind 6 of the Add menu", NONE, Key::Num6),
                aimed("choice_7", "Choice 7, or kind 7 of the Add menu", NONE, Key::Num7),
                aimed("choice_8", "Choice 8, or kind 8 of the Add menu", NONE, Key::Num8),
                aimed("choice_9", "Choice 9, or kind 9 of the Add menu", NONE, Key::Num9),
            ],
        ),
        (
            "Mouse",
            &[
                mouse("add", "Add a node", "Right-click empty canvas"),
                mouse("connect", "Connect", "Drag from a port"),
                mouse("cut", "Cut a wire", "Double-click it"),
                mouse("pan", "Pan", "Drag empty canvas or middle drag"),
                mouse("zoom", "Zoom", "Wheel"),
            ],
        ),
    ],
);
