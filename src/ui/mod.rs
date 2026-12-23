pub mod a11y;
pub mod actions;
pub mod avatar;
pub mod canvas2d;
pub mod code;
pub mod colour;
pub mod curve;
pub mod date;
pub mod dialog;
pub mod dock;
pub mod egui_util;
pub mod export_card;
pub mod files;
pub mod forge_ui;
pub mod gradient;
pub mod help;
pub mod history;
pub mod key_list;
pub mod keymap;
pub mod list_view;
pub mod markdown;
pub mod menu;
pub mod nodekit;
pub mod pointer;
pub mod shortcuts_window;
pub mod tabs;
pub mod texture;
pub mod theme;
pub mod timeline;
pub mod tip;
pub mod touchpad;
pub mod tree_list;
pub mod usage;
pub mod window;

#[cfg(test)]
#[path = "../../tests/unit/ui/pieces.rs"]
mod pieces;
