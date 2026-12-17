//! The Import menu inside an open canvas (QA-0023): bring a picture into the canvas you are working on, like the
//! Import submenu of other paint programs. It only picks files and routes them to what Paint already had:
//! `start_import` (the Import window) and `Stack::add` (a new layer). Paste is in the Edit menu (edit_menu.rs).
use super::{Doc, Paint};
use eframe::egui;

/// File-pick keys: one per place the picture goes (`paint_img` is the older "as a canvas, or resized into this one").
pub(super) const PICK_CANVAS: &str = "paint_img";
const PICK_LAYER: &str = "paint_layer_img";
const PICK_RESIZED: &str = "paint_img_into";

fn pick(key: &'static str) {
    crate::ui::files::pick(key, || {
        crate::ui::files::Dialog::new()
            .add_filter("Images", &crate::imgfmt::EXTS)
            .add_filter("Layered images", &super::file_formats::LAYERED)
    });
}

impl Paint {
    /// The icon menu of the top bar, shown while a canvas is open.
    pub(super) fn import_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::sub_menu(ui, "Import", "import", |ui| {
            if crate::theme::menu_item(ui, "Image as new layer…")
                .on_hover_text("A picture on its own layer, with handles to place and size it before it stays")
                .clicked()
            {
                pick(PICK_LAYER);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Image, fitted to this canvas…")
                .on_hover_text("A new layer the size of this canvas, the picture scaled to fit it; the canvas keeps its size")
                .clicked()
            {
                pick(PICK_RESIZED);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Image as new canvas…").on_hover_text("Open a picture as a canvas of its own").clicked() {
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
        let Some(d) = doc.as_mut() else { return };
        let Some((w, h, px, from)) = super::file_formats::decode_any(&p) else {
            self.status = format!("Could not read {}", p.display());
            return;
        };
        if let Some(from) = from {
            self.status = super::file_formats::converted_note(&from);
        }
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
        d.stack.add(&mut d.buf, None, Some(name));
        self.place_import(d, super::Img { w: w as i32, h: h as i32, d: px });
        Self::mark_changed(d);
    }
}
