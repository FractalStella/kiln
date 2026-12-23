//! What the keys do in Code, for F1 and changing them (`ui::key_list`). Answered by `Code::keys` and what it calls, `lang::ide` and `ui::code::keys`, by their default keys.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;
const CTRL_SHIFT: M = M::COMMAND.plus(M::SHIFT);
const CTRL_ALT: M = M::COMMAND.plus(M::ALT);

/// `act` that needs the text cursor or a choice in Preferences, so the command palette leaves it out.
const fn aimed(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    act(id, label, mods, key).not_in_palette()
}

const fn act(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

pub static CODE: KeyList = KeyList::new(
    "code",
    "Code",
    Runs::InTab,
    &[
        (
            "Files",
            &[
                Action::new("quick_open", "Open a file by name").waits_for(CTRL, Key::P),
                Action::new("close_tab", "Close the file").waits_for(CTRL, Key::W),
                Action::new("next_tab", "Next file").waits_for(CTRL, Key::Tab),
                Action::new("save_all", "Save every file").waits_for(CTRL_SHIFT, Key::S),
                Action::new("commands", "Code commands").waits_for(CTRL_SHIFT, Key::P),
                act("terminal", "Terminal or output", CTRL, Key::Backtick),
            ],
        ),
        (
            "Find",
            &[
                act("find", "Find", CTRL, Key::F),
                act("replace", "Replace", CTRL, Key::H).also(&[KeyboardShortcut::new(CTRL, Key::R)]),
                act("find_all", "Find in every file", CTRL_SHIFT, Key::F),
                Action::new("find_next", "Next match").waits_for(NONE, Key::F3),
                act("find_previous", "Previous match", SHIFT, Key::F3),
                act("line", "Go to a line", CTRL, Key::G).also(&[KeyboardShortcut::new(CTRL, Key::L)]),
            ],
        ),
        (
            "Go to",
            &[
                act("definition", "Definition", NONE, Key::F12),
                act("references", "Where it is used", SHIFT, Key::F12),
                act("implementations", "Implementations", CTRL, Key::F12),
                act("peek", "Peek at the definition", ALT, Key::F12),
                act("callers", "Callers", CTRL_SHIFT, Key::H),
                act("symbols", "Names in this file", CTRL_SHIFT, Key::O),
                act("all_symbols", "Names in the project", CTRL, Key::T),
                Action::new("back", "Back").waits_for(ALT, Key::ArrowLeft),
                act("forward", "Forward", ALT, Key::ArrowRight),
                act("reference", "Reference page of the word", SHIFT, Key::F1),
            ],
        ),
        (
            "Edit",
            &[
                aimed("complete", "Suggestions", CTRL, Key::Space),
                act("fixes", "Quick fixes", CTRL, Key::Period).also(&[KeyboardShortcut::new(ALT, Key::Enter)]),
                act("rename", "Rename everywhere", NONE, Key::F2),
                act("format", "Format", ALT.plus(SHIFT), Key::F),
                aimed("comment", "Comment or uncomment", CTRL, Key::Slash),
                aimed("duplicate_line", "Duplicate the line", CTRL, Key::D),
                aimed("delete_line", "Delete the line", CTRL_SHIFT, Key::K),
                aimed("line_up", "Move the line up", ALT, Key::ArrowUp),
                aimed("line_down", "Move the line down", ALT, Key::ArrowDown),
                aimed("caret_up", "Add a cursor on the line above", CTRL_ALT, Key::ArrowUp),
                aimed("caret_down", "Add a cursor on the line below", CTRL_ALT, Key::ArrowDown),
                aimed("bookmark", "Bookmark (VS Code keys), or implementations (JetBrains keys)", CTRL_ALT, Key::B),
                aimed("next_bookmark", "Next bookmark (VS Code keys), or definition (JetBrains keys)", CTRL, Key::B),
                aimed("previous_bookmark", "Previous bookmark (VS Code keys)", CTRL_SHIFT, Key::B),
            ],
        ),
        (
            "Run and debug",
            &[
                act("debug", "Debug, or go on", NONE, Key::F5),
                act("run", "Run", CTRL, Key::F5),
                act("stop", "Stop", SHIFT, Key::F5),
                act("restart", "Debug again", CTRL_SHIFT, Key::F5),
                act("pause", "Pause", NONE, Key::F6),
                act("breakpoint", "Breakpoint", NONE, Key::F9),
                act("step_over", "Step over", NONE, Key::F10),
                act("step_into", "Step into", NONE, Key::F11),
                act("step_out", "Step out", SHIFT, Key::F11),
                act("run_to", "Run to the cursor", CTRL, Key::F10),
            ],
        ),
        (
            "JetBrains keys (Preferences > Keys)",
            &[
                aimed("jb_rename", "Rename everywhere", SHIFT, Key::F6),
                aimed("jb_format", "Format", CTRL_ALT, Key::L),
                aimed("jb_references", "Where it is used", ALT, Key::F7),
                aimed("jb_quick_open", "Open a file by name", CTRL_SHIFT, Key::N),
            ],
        ),
    ],
)
.while_typing();
