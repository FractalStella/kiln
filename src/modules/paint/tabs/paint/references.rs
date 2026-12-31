//! Reference images (QA-0121): pictures kept beside a canvas to look at while painting. They float over the canvas
//! area, are never part of the picture, belong to one canvas and are saved with the project. Drag the header to move
//! one, drag the corner to resize it, click it to pick a colour from it.
use super::Paint;
use super::aids::Aid;
use crate::modules::LaterEntries;
use egui::{Sense, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

const MIN_W: f32 = 80.0;
const MAX_W: f32 = 1600.0;
const START_W: f32 = 240.0;
const HEAD_H: f32 = 22.0;
/// The height of a reference whose picture is not there, by its width.
const EMPTY_ASPECT: f32 = 0.5;

/// What is saved in state.json about a reference; the picture itself is `refs/<canvas>_<n>.img`, as it was imported.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct RefMeta {
    pub name: String,
    pub pos: [f32; 2],
    pub width: f32,
}

/// A decoded reference picture.
pub(super) struct Picture {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

impl Picture {
    fn read(bytes: &[u8]) -> Option<Picture> {
        // Converted to sRGB like an imported picture, so colours picked from it match (QA F7).
        let (w, h, px, _) = crate::imgfmt::decode_rgba_managed(bytes)?;
        // Kept small: a large photo would pass the GPU's texture limit, and a reference is only looked at.
        let (w, h, px) = if w.max(h) > MAX_SIDE {
            let (w2, h2, p2) = super::ops::thumb(w as usize, h as usize, &px, MAX_SIDE as usize);
            (w2 as u32, h2 as u32, p2)
        } else {
            (w, h, px)
        };
        (w > 0 && h > 0).then_some(Picture { w, h, px })
    }
    /// Its height shown `width` wide.
    fn height(&self, width: f32) -> f32 {
        width * self.h as f32 / self.w as f32
    }
    fn rgb_at(&self, u: f32, v: f32) -> Option<[u8; 3]> {
        let x = ((u * self.w as f32) as u32).min(self.w - 1) as usize;
        let y = ((v * self.h as f32) as u32).min(self.h - 1) as usize;
        let p = self.px.get((y * self.w as usize + x) * 4..)?.get(..4)?;
        (p[3] > 0).then_some([p[0], p[1], p[2]])
    }
}

/// One reference. Undo steps hold copies of it, which share the file and the picture.
#[derive(Clone)]
pub struct Reference {
    /// The picture file as it was picked, saved again as it is even when it cannot be read.
    bytes: Arc<Vec<u8>>,
    meta: RefMeta,
    /// The picture, once the worker has read the file: None inside when it is not a picture.
    picture: Arc<OnceLock<Option<Picture>>>,
    tex: Option<egui::TextureHandle>,
}

impl Reference {
    fn new(bytes: Vec<u8>, meta: RefMeta) -> Reference {
        Reference { bytes: Arc::new(bytes), meta, picture: Arc::default(), tex: None }
    }
    /// The same picked file, wherever each is shown.
    pub(super) fn same(&self, other: &Reference) -> bool {
        Arc::ptr_eq(&self.bytes, &other.bytes)
    }
    /// Where its file lies in memory, and the bytes it holds: the file as picked, and the picture once it is read.
    pub(super) fn held(&self) -> (usize, usize) {
        let bytes = self.bytes.len() + self.picture.get().and_then(|p| p.as_ref()).map_or(0, |p| p.px.len());
        (Arc::as_ptr(&self.bytes) as usize, bytes)
    }
}

/// Reads the pictures of `refs` on a worker thread: a large photo took a moment on the interface's.
fn read_later<'a>(refs: impl Iterator<Item = &'a Reference>) {
    let work: Vec<_> = refs.map(|r| (r.bytes.clone(), r.picture.clone())).collect();
    if work.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for (bytes, picture) in work {
            picture.get_or_init(|| Picture::read(&bytes));
        }
    });
}

pub(super) const PICK_KEY: &str = "paint_ref";
const MAX_SIDE: u32 = 4096;

impl Paint {
    /// The References icon menu of the top bar: add one, show or hide them, take them all off this canvas.
    pub(super) fn references_menu(&mut self, ui: &mut egui::Ui) {
        let n = self.canvases.cur.and_then(|c| self.canvases.refs.get(&c)).map_or(0, Vec::len);
        let tip = if n == 0 {
            "Reference images: pictures kept beside this canvas to look at".to_string()
        } else {
            format!("Reference images ({n})")
        };
        crate::ui::menu::sub(ui, "image", "References", |ui| {
            if crate::ui::menu::item(ui, "plus", "Add reference image…")
                .on_hover_text("A picture to look at while you paint, not part of the canvas")
                .clicked()
            {
                crate::ui::files::pick(PICK_KEY, || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS));
                ui.close();
            }
            crate::ui::menu::check(ui, &mut self.canvases.refs_shown, "Show references")
                .on_hover_text("Show or hide this canvas's reference images");
            crate::theme::enabled_group(ui, n > 0, "This canvas has no reference images", |ui| {
                if crate::ui::menu::item(ui, "delete", "Remove this canvas's references").clicked() {
                    if let Some(c) = self.canvases.cur {
                        self.edit_aid(c, self.references_aid(c));
                        self.canvases.refs.remove(&c);
                    }
                    ui.close();
                }
            });
            // The whole Ref board, beside Paint in its own window (QA-0136); this menu's references are single pictures
            // floating over one canvas.
            if crate::suite::built("ref") {
                ui.separator();
                if crate::ui::menu::item(ui, "open", "Open reference board")
                    .on_hover_text("Your Ref board in its own window beside Paint")
                    .clicked()
                {
                    crate::modules::request_beside("ref");
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tip);
    }

    /// Takes a picked file as a reference of the open canvas.
    pub(super) fn add_reference(&mut self, path: &std::path::Path) {
        let Some(cur) = self.canvases.cur else { return };
        let Some(bytes) = std::fs::read(path).ok() else {
            self.status = format!("Could not read {}", path.display());
            return;
        };
        self.edit_aid(cur, self.references_aid(cur));
        let list = self.canvases.refs.entry(cur).or_default();
        let at = list.len() as f32 * 24.0 + 16.0;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("reference").to_string();
        list.push(Reference::new(bytes, RefMeta { name, pos: [at, at], width: START_W }));
        read_later(list.last().into_iter());
        self.canvases.refs_shown = true;
    }
    /// Canvas `doc`'s references as they are now, for undo.
    pub(super) fn references_aid(&self, doc: u32) -> Aid {
        Aid::References(self.canvases.refs.get(&doc).cloned().unwrap_or_default())
    }
    /// Undo or redo of adding or removing references. Moving one is no step: those still shown stay where they are.
    pub(super) fn put_references(&mut self, doc: u32, mut list: Vec<Reference>) {
        let now = self.canvases.refs.remove(&doc).unwrap_or_default();
        for r in &mut list {
            if let Some(n) = now.iter().find(|n| n.same(r)) {
                r.meta = n.meta.clone();
            }
        }
        if !list.is_empty() {
            self.canvases.refs.insert(doc, list);
        }
    }

    /// Draws the open canvas's references over the canvas area.
    pub(super) fn references_ui(&mut self, ctx: &egui::Context) {
        let Some(cur) = self.canvases.cur.filter(|_| self.canvases.refs_shown) else { return };
        let Some(mut list) = self.canvases.refs.remove(&cur) else { return };
        let area = self.view.canvas_rect;
        let mut gone = None;
        let mut picked = None;
        for (k, r) in list.iter_mut().enumerate() {
            let max_pos = (area.size() - vec2(40.0, HEAD_H + 20.0)).max(vec2(0.0, 0.0));
            let pos = vec2(r.meta.pos[0].clamp(0.0, max_pos.x), r.meta.pos[1].clamp(0.0, max_pos.y));
            let file = r.picture.clone();
            if file.get().is_none() {
                // The worker cannot wake the UI: look again shortly.
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            let picture = file.get().and_then(Option::as_ref);
            let tex = picture.map(|p| {
                r.tex
                    .get_or_insert_with(|| {
                        let img = egui::ColorImage::from_rgba_unmultiplied([p.w as usize, p.h as usize], &p.px);
                        ctx.load_texture(format!("paint_ref_{cur}_{k}"), img, egui::TextureOptions::LINEAR)
                    })
                    .id()
            });
            let w = r.meta.width;
            let ih = picture.map_or(w * EMPTY_ASPECT, |p| p.height(w));
            let id = egui::Id::unique(("paint_ref", cur, k));
            egui::Area::new(id).order(egui::Order::Middle).fixed_pos(area.min + pos).constrain_to(area).show(ctx, |ui| {
                crate::theme::card().outer_margin(egui::Margin::ZERO).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                    let (head, hresp) = ui.allocate_exact_size(vec2(w, HEAD_H), Sense::drag());
                    let p = ui.painter();
                    p.text(
                        head.left_center() + vec2(2.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        &r.meta.name,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_SECONDARY,
                    );
                    let hresp = hresp.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag to move this reference");
                    if hresp.dragged() {
                        let d = hresp.drag_delta();
                        // Clamped as drawn, so dragging back from past an edge moves it at once.
                        r.meta.pos = [(pos.x + d.x).clamp(0.0, max_pos.x), (pos.y + d.y).clamp(0.0, max_pos.y)];
                    }
                    let close_r =
                        egui::Rect::from_center_size(head.right_center() - vec2(HEAD_H / 2.0, 0.0), vec2(HEAD_H - 4.0, HEAD_H - 4.0));
                    let c = crate::theme::kit::name(ui, ui.interact(close_r, id.with("close"), Sense::click()), "Remove this reference");
                    if c.hovered() {
                        ui.painter().rect_filled(close_r, 4.0, crate::theme::CONTROL);
                    }
                    crate::theme::glyph(
                        ui.painter(),
                        "close",
                        close_r.center(),
                        if c.hovered() { crate::theme::TEXT } else { crate::theme::TEXT_MUTED },
                    );
                    if c.on_hover_text("Remove this reference").clicked() {
                        gone = Some(k);
                    }
                    let img = if let (Some(picture), Some(tex)) = (picture, tex) {
                        let (img, iresp) =
                            crate::theme::kit::hand_drawn(ui, vec2(w, ih), Sense::click(), "Click to pick a colour from this reference");
                        ui.painter().rect_filled(img, 3.0, crate::theme::BAR);
                        ui.painter().image(tex, img, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                        let iresp =
                            iresp.on_hover_cursor(egui::CursorIcon::Crosshair).on_hover_text("Click to pick a colour from this reference");
                        if iresp.clicked()
                            && let Some(at) = iresp.interact_pointer_pos()
                        {
                            picked = picture.rgb_at((at.x - img.min.x) / img.width(), (at.y - img.min.y) / img.height());
                        }
                        img
                    } else {
                        let (img, resp) = ui.allocate_exact_size(vec2(w, ih), Sense::hover());
                        ui.painter().rect_filled(img, 3.0, crate::theme::BAR);
                        let read = file.get().is_some();
                        ui.painter().text(
                            img.center(),
                            egui::Align2::CENTER_CENTER,
                            if read { "Not readable" } else { "Opening" },
                            egui::FontId::proportional(crate::theme::text::SMALL),
                            crate::theme::TEXT_MUTED,
                        );
                        if read {
                            resp.on_hover_text("Kiln could not read this picture. Its file stays in the project until you remove it");
                        }
                        img
                    };
                    let grip = egui::Rect::from_min_size(img.right_bottom() - vec2(14.0, 14.0), vec2(14.0, 14.0));
                    let g = ui.interact(grip, id.with("grip"), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeNwSe);
                    let col = if g.hovered() || g.dragged() { crate::theme::ACCENT } else { crate::theme::TEXT_SECONDARY };
                    for o in [4.0, 8.0, 12.0] {
                        ui.painter().line_segment(
                            [grip.right_bottom() - vec2(o, 1.0), grip.right_bottom() - vec2(1.0, o)],
                            egui::Stroke::new(1.5, col),
                        );
                    }
                    if g.dragged() {
                        r.meta.width = (r.meta.width + g.drag_delta().x).clamp(MIN_W, MAX_W);
                    }
                });
            });
        }
        if let Some(k) = gone {
            self.edit_aid(cur, Aid::References(list.clone()));
            list.remove(k);
        }
        if !list.is_empty() {
            self.canvases.refs.insert(cur, list);
        }
        if let Some(c) = picked {
            self.set_color(1, c);
        }
    }

    /// Place and size of every reference, by canvas. Cheap: `saved()` runs every frame for the unsaved check.
    pub(super) fn reference_metas(&self) -> std::collections::BTreeMap<u32, Vec<RefMeta>> {
        self.saved_references().map(|(id, list)| (*id, list.iter().map(|r| r.meta.clone()).collect())).collect()
    }

    /// Those of the deleted canvases too, which are saved to be restored.
    fn saved_references(&self) -> impl Iterator<Item = (&u32, &Vec<Reference>)> {
        let deleted = self.canvases.trash.iter().filter(|(_, t)| !t.blank && !t.refs.is_empty()).map(|(id, t)| (id, &t.refs));
        self.canvases.refs.iter().chain(deleted)
    }

    /// The pictures themselves, only when the project is written.
    pub(super) fn reference_files(&self) -> LaterEntries {
        let mut files = vec![];
        for (id, list) in self.saved_references() {
            for (k, r) in list.iter().enumerate() {
                files.push((format!("refs/{id}_{k}.img"), r.bytes.clone()));
            }
        }
        Box::new(move || files.into_iter().map(|(name, bytes)| (name, bytes.to_vec())).collect())
    }

    pub(super) fn load_references(
        &mut self,
        metas: std::collections::BTreeMap<u32, Vec<RefMeta>>,
        e: &std::collections::HashMap<String, Vec<u8>>,
    ) {
        self.canvases.refs.clear();
        for (id, list) in metas {
            let made: Vec<Reference> = list
                .into_iter()
                .enumerate()
                .map(|(k, m)| Reference::new(e.get(&format!("refs/{id}_{k}.img")).cloned().unwrap_or_default(), m))
                .collect();
            if !made.is_empty() {
                self.canvases.refs.insert(id, made);
            }
        }
        read_later(self.canvases.refs.values().flatten());
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/references/tests.rs"]
mod tests;
