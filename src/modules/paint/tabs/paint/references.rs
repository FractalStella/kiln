//! Reference images (QA-0121): pictures kept beside a canvas to look at while painting. They float over the canvas
//! area, are never part of the picture, belong to one canvas and are saved with the project. Drag the header to move
//! one, drag the corner to resize it, click it to pick a colour from it.
use super::Paint;
use egui::{Sense, pos2, vec2};
use serde::{Deserialize, Serialize};

const MIN_W: f32 = 80.0;
const MAX_W: f32 = 1600.0;
const START_W: f32 = 240.0;
const HEAD_H: f32 = 22.0;

/// What is saved in state.json about a reference; the picture itself is `refs/<canvas>_<n>.img`, as it was imported.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct RefMeta {
    pub name: String,
    pub pos: [f32; 2],
    pub width: f32,
}

pub(super) struct Reference {
    pub bytes: Vec<u8>,
    pub meta: RefMeta,
    w: u32,
    h: u32,
    px: Vec<u8>,
    tex: Option<egui::TextureHandle>,
}

impl Reference {
    pub(super) fn new(bytes: Vec<u8>, meta: RefMeta) -> Option<Self> {
        // Converted to sRGB like an imported picture, so colours picked from it match (QA F7).
        let (w, h, px, _) = crate::imgfmt::decode_rgba_managed(&bytes)?;
        // Kept small: a large photo would pass the GPU's texture limit, and a reference is only looked at.
        let (w, h, px) = if w.max(h) > MAX_SIDE {
            let (w2, h2, p2) = super::ops::thumb(w as usize, h as usize, &px, MAX_SIDE as usize);
            (w2 as u32, h2 as u32, p2)
        } else {
            (w, h, px)
        };
        (w > 0 && h > 0).then_some(Self { bytes, meta, w, h, px, tex: None })
    }
    fn height(&self) -> f32 {
        self.meta.width * self.h as f32 / self.w as f32
    }
    fn rgb_at(&self, u: f32, v: f32) -> Option<[u8; 3]> {
        let x = ((u * self.w as f32) as u32).min(self.w - 1) as usize;
        let y = ((v * self.h as f32) as u32).min(self.h - 1) as usize;
        let p = self.px.get((y * self.w as usize + x) * 4..)?.get(..4)?;
        (p[3] > 0).then_some([p[0], p[1], p[2]])
    }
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
        crate::ui::menu::sub(ui, "assets", "References", |ui| {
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
        let list = self.canvases.refs.entry(cur).or_default();
        let at = list.len() as f32 * 24.0 + 16.0;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("reference").to_string();
        match Reference::new(bytes, RefMeta { name, pos: [at, at], width: START_W }) {
            Some(r) => {
                list.push(r);
                self.canvases.refs_shown = true;
            }
            None => self.status = format!("Could not read {}", path.display()),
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
            let tex = r
                .tex
                .get_or_insert_with(|| {
                    let img = egui::ColorImage::from_rgba_unmultiplied([r.w as usize, r.h as usize], &r.px);
                    ctx.load_texture(format!("paint_ref_{cur}_{k}"), img, egui::TextureOptions::LINEAR)
                })
                .id();
            let (w, ih) = (r.meta.width, r.height());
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
                    let (img, iresp) =
                        crate::theme::kit::hand_drawn(ui, vec2(w, ih), Sense::click(), "Click to pick a colour from this reference");
                    ui.painter().rect_filled(img, 3.0, crate::theme::BAR);
                    ui.painter().image(tex, img, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    let iresp =
                        iresp.on_hover_cursor(egui::CursorIcon::Crosshair).on_hover_text("Click to pick a colour from this reference");
                    if iresp.clicked()
                        && let Some(at) = iresp.interact_pointer_pos()
                    {
                        picked = r.rgb_at((at.x - img.min.x) / img.width(), (at.y - img.min.y) / img.height());
                    }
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
            list.remove(k);
        }
        if !list.is_empty() {
            self.canvases.refs.insert(cur, list);
        }
        if let Some(c) = picked {
            self.set_color(1, c);
        }
    }

    /// The references as state.json metas and the picture files to save.
    /// Place and size of every reference, by canvas. Cheap: `saved()` runs every frame for the unsaved check.
    pub(super) fn reference_metas(&self) -> std::collections::BTreeMap<u32, Vec<RefMeta>> {
        self.canvases.refs.iter().map(|(id, list)| (*id, list.iter().map(|r| r.meta.clone()).collect())).collect()
    }

    /// The pictures themselves, only when the project is written.
    pub(super) fn reference_files(&self) -> Vec<(String, Vec<u8>)> {
        let mut files = vec![];
        for (id, list) in &self.canvases.refs {
            for (k, r) in list.iter().enumerate() {
                files.push((format!("refs/{id}_{k}.img"), r.bytes.clone()));
            }
        }
        files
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
                .filter_map(|(k, m)| Reference::new(e.get(&format!("refs/{id}_{k}.img"))?.clone(), m))
                .collect();
            if !made.is_empty() {
                self.canvases.refs.insert(id, made);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/references/tests.rs"]
mod tests;
