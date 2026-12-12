//! The Import menu inside an open canvas (QA-0023): bring a picture into the canvas you are working on, like the
//! Import submenu of other paint programs. It only picks files and routes them to what Paint already had:
//! `start_import` (the Import window) and `Stack::add` (a new layer). Paste is in the Edit menu (edit_menu.rs).
use super::{Doc, Paint};
use eframe::egui;

/// File-pick keys: one per place the picture goes (`paint_img` is the older "as a canvas, or resized into this one").
pub(super) const PICK_CANVAS: &str = "paint_img";
const PICK_LAYER: &str = "paint_layer_img";
const PICK_RESIZED: &str = "paint_img_into";
const PICK_REFERENCE: &str = "paint_reference";

fn pick(key: &'static str) {
    crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS));
}

/// The picture centred on a transparent page of the canvas size: not scaled, cropped where it is bigger.
fn centred(img: &super::Img, w: i32, h: i32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let (dx, dy) = ((w - img.w) / 2, (h - img.h) / 2);
    for y in 0..img.h {
        let ty = y + dy;
        if !(0..h).contains(&ty) {
            continue;
        }
        for x in 0..img.w {
            let tx = x + dx;
            if (0..w).contains(&tx) {
                let (s, t) = (((y * img.w + x) * 4) as usize, ((ty * w + tx) * 4) as usize);
                out[t..t + 4].copy_from_slice(&img.d[s..s + 4]);
            }
        }
    }
    out
}

impl Paint {
    /// The icon menu of the top bar, shown while a canvas is open.
    pub(super) fn import_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::icon_menu(ui, "import", "Import: bring a picture into this canvas", |ui| {
            if crate::theme::menu_item(ui, "Image as new layer…")
                .on_hover_text("A picture on its own layer, centred and not scaled")
                .clicked()
            {
                pick(PICK_LAYER);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Image, resized to this canvas…")
                .on_hover_text("Open the Import window with this canvas as the target")
                .clicked()
            {
                pick(PICK_RESIZED);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Image as new canvas…").on_hover_text("Open a picture as a canvas of its own").clicked() {
                pick(PICK_CANVAS);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Image as reference…")
                .on_hover_text("A picture beside the canvas on the board, to look at while drawing; it is never painted on")
                .clicked()
            {
                pick(PICK_REFERENCE);
                ui.close();
            }
        });
    }

    /// Picks that finished since the last frame. The older `paint_img` one is taken in `ui`.
    pub(super) fn take_imports(&mut self, doc: &mut Option<Doc>) {
        if let Some(p) = crate::ui::files::take(PICK_RESIZED) {
            self.start_import_as(&p, true);
        }
        if let Some(p) = crate::ui::files::take(PICK_REFERENCE) {
            self.add_reference(&p);
        }
        let Some(p) = crate::ui::files::take(PICK_LAYER) else { return };
        let Some(d) = doc.as_mut() else { return };
        let Some((w, h, px)) = std::fs::read(&p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) else {
            self.status = format!("Could not read {}", p.display());
            return;
        };
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
        let page = centred(&super::Img { w: w as i32, h: h as i32, d: px }, d.buf.w, d.buf.h);
        d.stack.add(&mut d.buf, Some(page), Some(name));
        Self::mark_changed(d);
    }
}
