// The controls (buttons, menus, dialogs, windows, tabs, lists, the colour picker, dates, tips) are in crates/controls.
pub mod actions;
pub mod background;
pub mod canvas2d;
pub mod code;
pub mod curve;
pub mod dock;
pub mod egui_util;
pub mod export_card;
pub mod files;
pub mod gradient;
pub mod help;
pub mod histories;
pub mod history;
pub mod history_list;
pub mod key_list;
pub mod keymap;
pub mod markdown;
pub mod mixer;
pub mod nodekit;
pub mod open_items;
pub mod pointer;
pub mod search;
pub mod shortcuts_window;
pub mod texture;
pub mod theme;
pub mod timeline;
pub mod tip;
pub mod touchpad;
pub mod usage;
pub mod window;
pub mod words;

#[cfg(test)]
#[path = "../../tests/unit/ui/pieces.rs"]
mod pieces;
