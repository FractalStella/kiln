//! The Import menu inside an open canvas (QA-0023): bring a picture into the canvas you are working on, like the
//! Import submenu of other paint programs. It only picks files and routes them to what Paint already had:
//! `start_import` (the Import window) and `Stack::add` (a new layer). Paste is in the Edit menu (edit_menu.rs).
use super::{Doc, Paint};
use eframe::egui;

/// File-pick keys: one per place the picture goes (`paint_img` is the older "as a canvas, or resized into this one").
pub(super) const PICK_CANVAS: &str = "paint_img";
const PICK_LAYER: &str = "paint_layer_img";
const PICK_RESIZED: &str = "paint_img_into";

// The menu and this file type name PSD and Clip Studio although docs/design.md keeps product names out of the UI: the
// owner asked (2026-12-30), as people look for the format they have.
/// Everything Paint can bring in, as one file type: PSD and Clip Studio files show without switching the list.
pub(super) fn openable() -> Vec<&'static str> {
    crate::imgfmt::EXTS.iter().chain(super::file_formats::LAYERED).copied().collect()
}

pub(super) fn pick(key: &'static str) {
    crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Images, PSD, Clip Studio", &openable()));
}

impl Paint {
    /// The icon menu of the top bar, shown while a canvas is open.
    pub(super) fn import_menu(&mut self, ui: &mut egui::Ui) {
        crate::ui::menu::sub(ui, "import", "Import", |ui| {
            if crate::ui::menu::item(ui, "plus", "Image as new layer…")
                .on_hover_text("A picture on its own layer, with handles to place and size it before it stays")
                .clicked()
            {
                pick(PICK_LAYER);
                ui.close();
            }
            if crate::ui::menu::item(ui, "fit", "Image, fitted to this canvas…")
                .on_hover_text("A new layer the size of this canvas, the picture scaled to fit it; the canvas keeps its size")
                .clicked()
            {
                pick(PICK_RESIZED);
                ui.close();
            }
            if crate::ui::menu::item(ui, "plus", "Image, PSD or Clip Studio as new canvas…")
                .on_hover_text("Open a picture as a canvas of its own; PSD and Clip Studio files keep their layers")
                .clicked()
            {
                pick(PICK_CANVAS);
                ui.close();
            }
        });
    }

    /// Picks that finished since the last frame. The older `paint_img` one is taken in `ui`.
    pub(super) fn take_imports(&mut self, doc: &mut Option<Doc>) {
        if let Some(p) = crate::ui::files::take(PICK_RESIZED) {
            self.start_import_as(&p, true);
        }
        let Some(p) = crate::ui::files::take(PICK_LAYER) else { return };
        if let Some(d) = doc.as_ref() {
            self.start_load(&p, super::loading::Want::Layer { into: d.id });
        }
    }
}
