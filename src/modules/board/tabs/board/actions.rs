//! Board's actions: every key and gesture Board answers to, listed once. The shell runs them from their keys, F1 and
//! the command palette list them, and Board's buttons and menu rows take their keys from here. Ctrl+V and Esc stay
//! Kiln's (docs/design.md, Shortcuts): Board hears them itself.
use crate::ui::actions::Action;
use crate::ui::{keymap, menu};
use eframe::egui::{self, Key, Modifiers as M};

/// Board's tab id, which keeps the user's keys apart from other tabs'.
pub(super) const TAB: &str = "board";

pub(super) const NEW_CARD: Action = Action::new("card", "New card").keys(M::NONE, Key::N);
pub(super) const FIND: Action = Action::new("find", "Search the cards").keys(M::NONE, Key::Slash);
pub(super) const DUPLICATE: Action = Action::new("dup", "Duplicate card").keys(M::COMMAND, Key::D);
pub(super) const COPY_KEY: Action = Action::new("copykey", "Copy key and title");
pub(super) const DELETE: Action = Action::new("delete", "Delete card").keys(M::NONE, Key::Delete);
pub(super) const NEW_BOARD: Action = Action::new("board", "New board");
pub(super) const DUPLICATE_BOARD: Action = Action::new("dupboard", "Duplicate board");
pub(super) const SETTINGS: Action = Action::new("settings", "Board settings…").mouse("Double-click its tab");
pub(super) const ADD_COLUMN: Action = Action::new("column", "Add a column");
pub(super) const SPLIT: Action = Action::new("split", "Two boards side by side");
pub(super) const EXPORT_CSV: Action = Action::new("csv", "Export cards as CSV…");
pub(super) const SAVE_FILE: Action = Action::new("exportboard", "Save this board as a file…");
pub(super) const OPEN_FILE: Action = Action::new("import", "Open boards from a file…");
pub(super) const LIVE_SAVE: Action = Action::new("livesave", "Keep this board in a live file…");
pub(super) const LIVE_OPEN: Action = Action::new("liveopen", "Open a live board file…");

pub(super) const ACTIONS: [Action; 26] = [
    NEW_CARD,
    FIND,
    Action::new("selall", "Select every card that shows").keys(M::COMMAND, Key::A),
    DUPLICATE,
    COPY_KEY,
    DELETE,
    Action::new("paste", "Paste a picture onto the card").mouse("Ctrl+V"),
    Action::new("nextboard", "Next board").keys(M::COMMAND, Key::Tab),
    NEW_BOARD,
    DUPLICATE_BOARD,
    SETTINGS,
    ADD_COLUMN,
    SPLIT,
    EXPORT_CSV,
    SAVE_FILE,
    OPEN_FILE,
    LIVE_SAVE,
    LIVE_OPEN,
    // Only the mouse or a fixed key does these: they are here for F1.
    Action::new("open_card", "Open a card").mouse("Click").not_in_palette(),
    Action::new("pick_more", "Pick more cards, to change them together").mouse("Ctrl+click").not_in_palette(),
    Action::new("pick_run", "Pick every card in between").mouse("Shift+click").not_in_palette(),
    Action::new("unpick", "Let go of the picked cards").mouse("Esc").not_in_palette(),
    Action::new("move", "Move the picked cards to a column, a lane, a day or the other board").mouse("Drag").not_in_palette(),
    Action::new("card_menu", "Status, priority, type, label, other board, archive").mouse("Right-click a card").not_in_palette(),
    Action::new("add_more", "Add the card and type the title of the next one").mouse("Enter").not_in_palette(),
    Action::new("sort", "Sort the list").mouse("Click a heading").not_in_palette(),
];

/// The tooltip of a button that runs `action`: what it does and the user's keys for it.
pub(super) fn tip(action: &Action) -> String {
    keymap::tooltip(TAB, action)
}

/// A menu row that runs `action`, with the user's keys for it.
pub(super) fn row(ui: &mut egui::Ui, icon: &str, action: &Action) -> egui::Response {
    menu::item(ui, icon, &keymap::menu_label(TAB, action))
}
