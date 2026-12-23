//! What the keys do in Fonts, for F1 and changing them (`ui::key_list`). Answered by `Fonts::keys` in `tabs/font.rs`, by their default keys; a test keeps the tools equal to its `TOOLS`.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;

const fn act(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

const fn mouse(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
    Action::gesture(id, label, gesture)
}

pub static FONTS: KeyList = KeyList::new(
    "font",
    "Fonts",
    Runs::InTab,
    &[
        (
            "Tools",
            &[
                act("pen", "Pen", NONE, Key::B),
                act("nib", "Calligraphy nib", NONE, Key::C),
                act("brush", "Brush", NONE, Key::N),
                act("eraser", "Eraser", NONE, Key::E),
                act("fill", "Fill", NONE, Key::G),
                act("move", "Move", NONE, Key::V),
                act("smaller", "Thinner", NONE, Key::OpenBracket),
                act("bigger", "Thicker", NONE, Key::CloseBracket),
            ],
        ),
        (
            "Characters",
            &[
                act("draw", "Draw the picked character", NONE, Key::Enter),
                act("next", "Next character", NONE, Key::ArrowRight).also(&[KeyboardShortcut::new(NONE, Key::ArrowDown)]),
                act("previous", "Previous character", NONE, Key::ArrowLeft).also(&[KeyboardShortcut::new(NONE, Key::ArrowUp)]),
                act("clear", "Clear the drawing", NONE, Key::Delete),
                act("nudge_left", "Move the drawing left", SHIFT, Key::ArrowLeft),
                act("nudge_right", "Move the drawing right", SHIFT, Key::ArrowRight),
                act("nudge_up", "Move the drawing up", SHIFT, Key::ArrowUp),
                act("nudge_down", "Move the drawing down", SHIFT, Key::ArrowDown),
            ],
        ),
        ("Mouse", &[mouse("erase", "Erase, or remove a blob with Fill", "Right mouse button")]),
    ],
);
