// The controls (buttons, menus, dialogs, windows, tabs, lists, the colour picker, dates, tips) are in crates/controls.
// The canvas, nodes, timeline, curves, gradients and the history list are in crates/work, undo is in crates/undo, the code editor in crates/code.
pub mod background;
pub mod canvas2d;
pub mod code;
pub mod dock;
pub mod egui_util;
pub mod export_card;
pub mod files;
pub mod histories;
pub mod markdown;
pub mod mixer;
pub mod open_items;
pub mod theme;
pub mod usage;
pub mod window;
pub mod words;

#[cfg(test)]
#[path = "../../tests/unit/ui/pieces.rs"]
mod pieces;
