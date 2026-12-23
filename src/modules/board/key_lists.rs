//! What the keys do in Board, for F1 and changing them (`ui::key_list`). Answered in `tabs/board.rs`, by their default keys.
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

pub static BOARD: KeyList = KeyList::new(
    "board",
    "Board",
    Runs::InTab,
    &[
        (
            "Cards",
            &[
                act("new_card", "New card", NONE, Key::N),
                act("filter", "Find a card", NONE, Key::Slash),
                act("select_all", "Pick every card showing", CTRL, Key::A),
                act("duplicate", "Duplicate", CTRL, Key::D),
                act("delete", "Delete", NONE, Key::Delete),
                Action::new("next_board", "Next board").waits_for(CTRL, Key::Tab),
                mouse("unpick", "Pick nothing", "Esc"),
            ],
        ),
        (
            "Mouse",
            &[
                mouse("more", "Pick more cards", "Ctrl+click"),
                mouse("run", "Pick a run of cards", "Shift+click"),
                mouse("menu", "Menu of a card", "Right-click"),
            ],
        ),
    ],
);
