//! The Import menu inside an open canvas (QA-0023): bring a picture into the canvas you are working on, like the
//! Import submenu of other paint programs. It only picks files and routes them to what Paint already had:
//! `start_import` (the Import window), `Stack::add` (a new layer) and `paste` (the copied area).
use super::{Doc, Paint};
use eframe::egui;

/// File-pick keys: one per place the picture goes (`paint_img` is the older "as a canvas, or resized into this one").
pub(super) const PICK_CANVAS: &str = "paint_img";
const PICK_LAYER: &str = "paint_layer_img";
const PICK_RESIZED: &str = "paint_img_into";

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
    /// The icon menu of the top bar; `d` is the canvas that is open.
    pub(super) fn import_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let can_paste = self.clip.is_some();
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
            ui.separator();
            let paste = crate::theme::enabled_group(ui, can_paste, "Copy an area first (Ctrl+C)", |ui| {
                crate::theme::menu_item(ui, "Paste copied area").on_hover_text("Put the area you copied into this canvas (Ctrl+V)")
            });
            if paste.inner.clicked() {
                self.paste(d);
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
