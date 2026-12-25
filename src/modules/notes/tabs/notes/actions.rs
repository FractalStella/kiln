//! Notes' actions: every key and gesture Notes answers to, listed once. The shell runs them from their keys, F1 and the
//! command palette list them, and Notes' buttons and menu rows take their keys from here.
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use crate::ui::{keymap, menu};
use eframe::egui::{self, Key, Modifiers as M};

/// Notes' tab id, which keeps the user's keys apart from other tabs'.
pub(super) const TAB: &str = "notes";

pub(super) const NEW: Action = Action::new("new", "New note").keys(M::COMMAND, Key::N);
pub(super) const NEW_FOLDER: Action = Action::new("new_folder", "New folder");
pub(super) const RENAME: Action = Action::new("rename", "Rename the note").keys(M::NONE, Key::F2);
pub(super) const DELETE: Action = Action::new("delete", "Delete note").keys(M::NONE, Key::Delete);
pub(super) const HEADING: Action = Action::new("heading", "Heading level (1, 2, 3, none)");
pub(super) const BOLD: Action = Action::new("bold", "Bold").keys(M::COMMAND, Key::B);
pub(super) const ITALIC: Action = Action::new("italic", "Italic").keys(M::COMMAND, Key::I);
pub(super) const LIST: Action = Action::new("list", "Bulleted list");
pub(super) const TASK: Action = Action::new("task", "Checkbox");
pub(super) const QUOTE: Action = Action::new("quote", "Quote");
pub(super) const CODE: Action = Action::new("code", "Code block");
pub(super) const PICTURE: Action = Action::new("picture", "Put a picture in").mouse("Drop one on the note");
pub(super) const TABLE: Action = Action::new("table", "Table");
pub(super) const LINK: Action = Action::new("link", "A web link");
pub(super) const WIKI: Action = Action::new("wiki", "Link to another note").mouse("Type [[its name]]");
pub(super) const TAG: Action = Action::new("tag", "Tag").mouse("Type #word anywhere in a note");
pub(super) const IMPORT: Action = Action::new("import", "Import a folder of notes");
pub(super) const EXPORT: Action = Action::new("export", "Export notes as files");

pub static KEYS: KeyList = KeyList::new(
    TAB,
    "Notes",
    Runs::ByShell,
    &[
        ("Notes", &[NEW, NEW_FOLDER, RENAME, DELETE, IMPORT, EXPORT]),
        ("Write", &[HEADING, BOLD, ITALIC, LIST, TASK, QUOTE, CODE, LINK, PICTURE, TABLE, WIKI, TAG]),
        (
            "Mouse",
            &[
                Action::gesture("follow", "Open a link; one with no note yet creates it", "Click a link"),
                Action::gesture("move", "Move a note into a folder, or out of it", "Drag it"),
            ],
        ),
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
