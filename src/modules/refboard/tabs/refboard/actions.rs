//! Ref's actions: every key and gesture Ref answers to, listed once. The shell runs them from their keys, F1 and the
//! command palette list them, and Ref's buttons and menu rows take their keys from here. Ctrl+V stays fixed
//! (docs/design.md, Shortcuts): the board hears it itself, because the system sends a paste, not a key.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use crate::ui::{keymap, menu};
use eframe::egui::{self, Key, Modifiers as M};

/// Ref's tab id, which keeps the user's keys apart from other tabs'.
pub(super) const TAB: &str = "ref";

pub(super) const IMPORT: Action = Action::new("import", "Add pictures").mouse("Drop files");
/// Its keys are written as a gesture: they belong to the system, so the user cannot change them.
pub(super) const PASTE: Action = Action::new("paste", "Paste a picture, a link or text").mouse("Ctrl+V");
pub(super) const NOTE: Action = Action::new("note", "Add a note");
pub(super) const ARRANGE: Action = Action::new("arrange", "Arrange in a grid");
pub(super) const FIT: Action = Action::new("fit", "Fit everything in view").keys(M::NONE, Key::F);
pub(super) const ACTUAL_SIZE: Action = Action::new("actual_size", "Actual size (100%)").keys(M::COMMAND, Key::Num1);
pub(super) const ZOOM_IN: Action = Action::new("zoom_in", "Zoom in").keys(M::NONE, Key::Equals).mouse("Scroll").repeats();
pub(super) const ZOOM_OUT: Action = Action::new("zoom_out", "Zoom out").keys(M::NONE, Key::Minus).mouse("Scroll").repeats();
/// The tool column's tools.
pub(super) const SELECT: Action = Action::new("tool_select", "Select").keys(M::NONE, Key::V);
pub(super) const HAND: Action = Action::new("tool_hand", "Hand");
pub(super) const STICKY: Action = Action::new("tool_note", "Note").keys(M::NONE, Key::N);
pub(super) const TEXT: Action = Action::new("tool_text", "Text").keys(M::NONE, Key::T);
pub(super) const ARROW: Action = Action::new("tool_arrow", "Arrow").keys(M::NONE, Key::A);
pub(super) const PENCIL: Action = Action::new("tool_pencil", "Pencil").keys(M::NONE, Key::P);
pub(super) const EYEDROPPER: Action = Action::new("tool_pick", "Eyedropper");
pub(super) const EXPORT: Action = Action::new("export", "Export");
pub(super) const ON_TOP: Action = Action::new("ontop", "Keep Kiln on top");
pub(super) const EDIT: Action = Action::new("edit", "Edit text").mouse("Double-click a note").not_in_palette();
pub(super) const FLIP: Action = Action::new("flip", "Flip").keys(M::NONE, Key::H);
pub(super) const TURN: Action = Action::new("turn", "Turn 90\u{b0}").keys(M::NONE, Key::R);
pub(super) const GREY: Action = Action::new("grey", "Value check, to judge light and dark").keys(M::NONE, Key::G);
pub(super) const LOCK: Action = Action::new("lock", "Lock in place");
pub(super) const FRONT: Action = Action::new("front", "Bring to front").keys(M::COMMAND, Key::CloseBracket);
pub(super) const BACK: Action = Action::new("back", "Send to back").keys(M::COMMAND, Key::OpenBracket);
/// Read while it is down, by `Refs::ui`.
pub(super) const PICK: Action = Action::new("pick", "Copy a colour of a picture, with a click while held").held(Key::I);
pub(super) const DELETE: Action = Action::new("delete", "Remove").keys(M::NONE, Key::Delete);

pub static KEYS: KeyList = KeyList::new(
    TAB,
    "Ref",
    Runs::ByShell,
    &[
        ("Board", &[IMPORT, PASTE, NOTE, ARRANGE, ON_TOP, EXPORT]),
        ("Tools", &[SELECT, HAND, STICKY, TEXT, ARROW, PENCIL, EYEDROPPER]),
        (
            "Selected picture or note",
            &[
                EDIT,
                FLIP,
                TURN,
                GREY,
                LOCK,
                FRONT,
                BACK,
                DELETE,
                Action::gesture("move", "Move a picture, or the board where it is empty", "Drag"),
                Action::gesture("resize", "Resize the selected picture", "Drag its corner"),
            ],
        ),
        ("View", &[FIT, ACTUAL_SIZE, ZOOM_IN, ZOOM_OUT]),
        ("Colours", &[PICK]),
    ],
);

/// The tooltip of a button that runs `action`: what it does and the user's keys for it.
pub(super) fn tip(action: &Action) -> String {
    keymap::tooltip(TAB, action)
}

/// A menu row that runs `action`, with the user's keys for it.
pub(super) fn row(ui: &mut egui::Ui, icon: &str, action: &Action) -> egui::Response {
    menu::item(ui, icon, &keymap::menu_label(TAB, action))
}
