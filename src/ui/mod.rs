pub mod a11y;
pub mod actions;
pub mod canvas2d;
pub mod code;
pub mod curve;
pub mod dock;
pub mod egui_util;
pub mod files;
pub mod forge_ui;
pub mod gradient;
pub mod history;
pub mod keymap;
pub mod list_view;
pub mod markdown;
pub mod nodekit;
pub mod pointer;
pub mod shortcuts_window;
pub mod texture;
pub mod theme;
pub mod touchpad;
pub mod usage;

#[cfg(test)]
#[path = "../../tests/unit/ui/pieces.rs"]
mod pieces;
