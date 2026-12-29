// The tabs of what is open in one document are in crates/panels/src/documents.rs. What is left, the tabs of whole files,
// goes with Kiln's window: every open file of such a module is a copy of the module that the shell keeps
// (`suite::file_tabs`). The shell offers the list (`offer`), the module draws it over its bar (`files`), and the shell does
// what was asked (`asked`).
use super::{menu, tabs};
use crate::theme::{self, size};
use eframe::egui;
use egui::Ui;
use std::path::PathBuf;

/// One open file of a module.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub name: String,
    /// The whole path, or that it is not saved yet.
    pub tip: String,
    pub unsaved: bool,
}

/// The open files of the module that is about to be drawn.
#[derive(Clone, Debug, Default)]
pub struct Files {
    pub list: Vec<File>,
    pub cur: usize,
    /// Files opened before, for the + menu.
    pub recent: Vec<PathBuf>,
}

/// What the file tabs ask the shell to do; the numbers are places in `Files::list`.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAsk {
    Show(usize),
    Close(usize),
    CloseOthers(usize),
    New,
    Open,
    Recent(PathBuf),
}

/// Kept per window: a module popped out into its own window has no file tabs, the main window has.
fn key(ctx: &egui::Context, what: &str) -> egui::Id {
    egui::Id::unique(("kiln_file_tabs", what, ctx.viewport_id()))
}

/// The shell's half, before it draws a module: its open files, or None for a module without file tabs.
pub fn offer(ctx: &egui::Context, files: Option<Files>) {
    let k = key(ctx, "list");
    ctx.data_mut(|d| match files {
        Some(f) => {
            d.insert_temp(k, std::sync::Arc::new(f));
        }
        None => d.remove::<std::sync::Arc<Files>>(k),
    });
}

/// The shell's half, after it drew the module: what a file tab or its menu asked for.
pub fn asked(ctx: &egui::Context) -> Option<FileAsk> {
    let k = key(ctx, "ask");
    ctx.data_mut(|d| d.remove_temp::<Option<FileAsk>>(k)).flatten()
}

/// The module's half: its open files as tabs, over its bar. `glyph` is the picture of its files.
pub fn files(ui: &mut Ui, glyph: &'static str) {
    let ctx = ui.ctx().clone();
    let k = key(&ctx, "list");
    let Some(files) = ctx.data(|d| d.get_temp::<std::sync::Arc<Files>>(k)) else { return };
    let items: Vec<(usize, Item, bool)> = files
        .list
        .iter()
        .enumerate()
        .map(|(at, f)| {
            let item = Item { name: f.name.clone(), tip: f.tip.clone(), unsaved: f.unsaved, picture: Picture::Glyph(glyph) };
            (at, item, at == files.cur)
        })
        .collect();
    let mut more = None;
    let ask = tab_row(ui, "kiln_files", "file", &items, &mut |_, _| {}, false, |ui| {
        menu::of(&theme::icon_btn(ui, "plus", "New file, or open another one")).show(|ui| {
            if menu::item(ui, "plus", "New file").clicked() {
                more = Some(FileAsk::New);
                ui.close();
            }
            if menu::item(ui, "open", "Open…").clicked() {
                more = Some(FileAsk::Open);
                ui.close();
            }
            if !files.recent.is_empty() {
                ui.separator();
            }
            for p in &files.recent {
                let name = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
                if menu::item(ui, "history", &name).on_hover_text(p.display().to_string()).clicked() {
                    more = Some(FileAsk::Recent(p.clone()));
                    ui.close();
                }
            }
        });
    });
    let ask = match ask {
        Some(Ask::Show(k) | Ask::Twice(k)) => Some(FileAsk::Show(k)),
        Some(Ask::Close(k)) => Some(FileAsk::Close(k)),
        Some(Ask::CloseOthers(k)) => Some(FileAsk::CloseOthers(k)),
        None => more,
    };
    if ask.is_some() {
        let k = key(&ctx, "ask");
        ctx.data_mut(|d| d.insert_temp(k, ask));
        ctx.request_repaint();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/open_items/tests.rs"]
mod tests;
