//! Paint's Brushes panel (QA-0008): the ready-made brushes by group, each with a sample stroke, and the brushes the
//! user saved ("Mine", kept Kiln-wide). Docked above the layers, like the sub tool panel of the usual paint programs.

use super::Paint;
use super::buf::PixBuf;
use super::soft::{self, Soft};
use super::tools::Tool;
use eframe::egui;
use serde::{Deserialize, Serialize};

const PREVIEW_W: usize = 96;
const PREVIEW_H: usize = 24;
/// The list's height before it scrolls, so the layers keep their room.
const LIST_H: f32 = 220.0;
/// The largest brush size a preview draws at; bigger brushes are drawn at this size so the stroke fits.
const PREVIEW_SIZE_MAX: f32 = 16.0;
/// Room left next to the name field for the Save brush button.
const SAVE_BUTTON_W: f32 = 130.0;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Mine {
    pub name: String,
    pub brush: Soft,
}

// Test runs get no data folder, so they never read or change the user's brushes.
fn mine_file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("paint_brushes.json"))
}
pub fn load_mine() -> Vec<Mine> {
    mine_file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save_mine(list: &[Mine]) -> anyhow::Result<()> {
    use anyhow::Context;
    let Some(path) = mine_file() else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(list).context("writing the saved brushes as JSON")?;
    crate::util::files::save_file(&path, bytes).with_context(|| format!("saving {}", path.display()))
}

/// A sample S-shaped stroke with the brush, pressure rising then falling, in `colour` on a clear picture.
pub fn preview_pixels(brush: &Soft, colour: [u8; 3]) -> PixBuf {
    let mut b = PixBuf::new(PREVIEW_W as i32, PREVIEW_H as i32, vec![0; PREVIEW_W * PREVIEW_H * 4]);
    let brush = Soft { size: brush.size.min(PREVIEW_SIZE_MAX), steady: 0.0, ..*brush };
    let margin = PREVIEW_SIZE_MAX / 2.0;
    let point = |t: f32| {
        let x = margin + t * (PREVIEW_W as f32 - 2.0 * margin);
        let y = PREVIEW_H as f32 / 2.0 + (t * std::f32::consts::TAU).sin() * (PREVIEW_H as f32 / 2.0 - margin / 2.0).max(1.0);
        (x, y)
    };
    let pressure = |t: f32| (t * std::f32::consts::PI).sin().max(0.2);
    b.begin();
    let mut s = soft::Stroke::new(point(0.0), colour, false, false);
    s.dab(&mut b, &brush, point(0.0), pressure(0.0), None);
    const STEPS: usize = 48;
    for k in 1..=STEPS {
        let t = k as f32 / STEPS as f32;
        s.move_to(&mut b, &brush, point(t), pressure(t), None);
    }
    b.end();
    b
}

impl Paint {
    pub(super) fn brush_panel(&mut self, ui: &mut egui::Ui) {
        crate::theme::section(ui, "Brushes");
        let ctx = ui.ctx().clone();
        let mut pick = None;
        let mut forget = None;
        egui::ScrollArea::vertical().id_salt("paint_brushes").max_height(LIST_H).auto_shrink([false, true]).show(ui, |ui| {
            if !self.brushes_mine.is_empty() {
                group_label(ui, "Mine");
                for (k, m) in self.brushes_mine.clone().iter().enumerate() {
                    ui.horizontal(|ui| {
                        if self.brush_row(ui, &ctx, &m.name, "One of your saved brushes", &m.brush) {
                            pick = Some(m.brush);
                        }
                        if crate::theme::icon_btn(ui, "close", &format!("Forget the brush {}", m.name)).clicked() {
                            forget = Some(k);
                        }
                    });
                }
            }
            for group in soft::GROUPS {
                group_label(ui, group);
                for p in soft::PRESETS.iter().filter(|p| p.group == group) {
                    if self.brush_row(ui, &ctx, p.name, p.tip, &p.brush) {
                        pick = Some(p.brush);
                    }
                }
            }
        });
        if let Some(b) = pick {
            self.opts.brush = b;
            self.tool = Tool::Brush;
        }
        if let Some(k) = forget {
            self.brushes_mine.remove(k);
            self.brush_error = save_mine(&self.brushes_mine).err().map(|e| format!("Could not save the brushes: {e:#}"));
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.brush_name)
                    .hint_text("Name this brush, e.g. my_inker")
                    .desired_width((ui.available_width() - SAVE_BUTTON_W).max(60.0)),
            );
            let can = !self.brush_name.trim().is_empty();
            if crate::theme::enabled_group(ui, can, "Name the brush first", |ui| crate::theme::btn(ui, "Save brush"))
                .inner
                .on_hover_text("Keep the current brush settings in Mine, for every project")
                .clicked()
            {
                let name = self.brush_name.trim().to_string();
                self.brushes_mine.retain(|m| m.name != name);
                self.brushes_mine.push(Mine { name, brush: self.opts.brush });
                self.brush_name.clear();
                self.brush_error = save_mine(&self.brushes_mine).err().map(|e| format!("Could not save the brushes: {e:#}"));
            }
        });
        if let Some(e) = &self.brush_error {
            ui.label(egui::RichText::new(e).color(crate::theme::DANGER));
        }
        ui.add_space(4.0);
    }

    /// One brush: its sample stroke and name; lit when it is the current brush. True when clicked.
    fn brush_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, name: &str, tip: &str, brush: &Soft) -> bool {
        let texture = self.brush_preview(ctx, brush);
        let on = self.tool == Tool::Brush && self.opts.brush == *brush;
        let width = (ui.available_width() - 30.0).max(PREVIEW_W as f32 + 40.0);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(width, PREVIEW_H as f32 + 4.0), egui::Sense::click());
        let p = ui.painter();
        if on {
            p.rect_filled(rect, 4.0, crate::theme::a(crate::theme::ACCENT, 30));
        } else if r.hovered() {
            p.rect_filled(rect, 4.0, crate::theme::SURFACE_RAISED);
        }
        let img = egui::Rect::from_min_size(rect.min + egui::vec2(2.0, 2.0), egui::vec2(PREVIEW_W as f32, PREVIEW_H as f32));
        p.image(texture.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), crate::theme::NO_TINT);
        p.text(
            egui::pos2(img.right() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(crate::theme::text::BODY),
            if on { crate::theme::ACCENT } else { crate::theme::TEXT },
        );
        r.on_hover_text(format!("{name}: {tip}. {} px", brush.size)).clicked()
    }

    /// The brush's sample stroke, made once per brush setting.
    fn brush_preview(&mut self, ctx: &egui::Context, brush: &Soft) -> egui::TextureHandle {
        let key = format!("{brush:?}");
        if let Some(t) = self.brush_previews.get(&key) {
            return t.clone();
        }
        let ink = crate::theme::TEXT;
        let b = preview_pixels(brush, [ink.r(), ink.g(), ink.b()]);
        let img = egui::ColorImage::from_rgba_unmultiplied([PREVIEW_W, PREVIEW_H], &b.px);
        let t = ctx.load_texture(format!("paint_brush_{}", self.brush_previews.len()), img, egui::TextureOptions::LINEAR);
        self.brush_previews.insert(key, t.clone());
        t
    }
}

fn group_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/brush_panel/tests.rs"]
mod tests;
