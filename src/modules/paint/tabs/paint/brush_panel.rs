//! Paint's Brushes panel (QA-0008): the built-in brushes by group, each with a sample stroke, and the brushes in
//! the brush library ("Mine", `gfx::brush::library`), which the Brushes module edits too. Docked above the layers, like the sub tool panel of the usual paint programs.

use super::Paint;
use super::buf::PixBuf;
use super::soft;
use super::tools::Tool;
use crate::gfx::brush::{kiln, library, model::Brush};
use eframe::egui;
use std::path::PathBuf;

const PREVIEW_W: usize = 96;
const PREVIEW_H: usize = 24;
/// The brush list never gets shorter than this, however small the dock.
const LIST_MIN_H: f32 = 120.0;
/// Room under the list for the save row, an error line and the gaps around them.
const SAVE_ROW_ROOM: f32 = crate::theme::size::ROW * 2.0 + crate::theme::size::GAP_M * 2.0;
/// The largest brush size a preview draws at; bigger brushes are drawn at this size so the stroke fits.
const PREVIEW_SIZE_MAX: f32 = 16.0;
/// Seconds before the armed Delete button acts, so the second click of a double click on the cross does not delete.
const CONFIRM_DELAY: f64 = 0.5;
/// Room left next to the name field for the Save brush button.
const SAVE_BUTTON_W: f32 = 130.0;

/// The brushes in the shared library ("Mine"), listed again when the Brushes module saves or deletes one.
/// `armed` is the brush whose delete button was pressed once, and when: a second press, not part of a double
/// click, deletes its file; any other choice in the panel or Escape disarms it.
pub struct Mine {
    pub list: Vec<(PathBuf, Brush)>,
    rev: u64,
    armed: Option<(PathBuf, f64)>,
}

pub fn load_mine() -> Mine {
    Mine { list: library::list(), rev: library::revision(), armed: None }
}

/// A sample S-shaped stroke with the brush, pressure rising then falling, in `colour` on a clear picture. The pen
/// leans over with the pressure, so a brush that follows tilt (QA-0145) shows it too.
pub fn preview_pixels(brush: &Brush, colour: [u8; 3]) -> PixBuf {
    let mut b = PixBuf::new(PREVIEW_W as i32, PREVIEW_H as i32, vec![0; PREVIEW_W * PREVIEW_H * 4]);
    let mut brush = brush.clone();
    brush.vals.set("size", brush.vals.num("size").min(PREVIEW_SIZE_MAX));
    brush.vals.set("stabilize", 0.0);
    let margin = PREVIEW_SIZE_MAX / 2.0;
    let point = |t: f32| {
        let x = margin + t * (PREVIEW_W as f32 - 2.0 * margin);
        let y = PREVIEW_H as f32 / 2.0 + (t * std::f32::consts::TAU).sin() * (PREVIEW_H as f32 / 2.0 - margin / 2.0).max(1.0);
        (x, y)
    };
    let pressure = |t: f32| (t * std::f32::consts::PI).sin().max(0.2);
    // Smudge and Blur carry no paint, so their sample stroke drags across two stripes of colour.
    if brush.on(crate::gfx::brush::settings::KILN, "wet_on") && brush.num(crate::gfx::brush::settings::KILN, "wet_load") == 0.0 {
        for y in 0..PREVIEW_H {
            for x in 0..PREVIEW_W {
                let stripe = (y * 4 / PREVIEW_H) % 2 == 0;
                b.put(x as i32, y as i32, if stripe { [236, 120, 70, 255] } else { [70, 130, 210, 255] });
            }
        }
    }
    b.begin();
    let mut s = soft::Stroke::new(&brush, point(0.0), colour, colour, false, false, &soft::Group::new());
    s.dab(&mut b, point(0.0), pressure(0.0), None);
    const STEPS: usize = 48;
    for k in 1..=STEPS {
        let t = k as f32 / STEPS as f32;
        s.lean(crate::platform::tablet::Lean { tilt: pressure(t), az: std::f32::consts::FRAC_PI_4 * 3.0 });
        s.move_to(&mut b, point(t), pressure(t), None, false);
    }
    s.finish(&mut b, None);
    b.end();
    b
}

/// What a preview depends on, short of the picture bytes.
fn preview_key(b: &Brush) -> String {
    format!("{}|{:?}|{:?}", b.uuid, b.vals, b.pics.iter().map(|p| (&p.builtin, p.png.len())).collect::<Vec<_>>())
}

impl Paint {
    pub(super) fn brush_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        let mut pick = None;
        let mut forget = None;
        if self.brushes_mine.rev != library::revision() {
            self.brushes_mine = load_mine();
        }
        // The list takes what the dock leaves under it after the save row, so it grows with the dock (QA-0214).
        let list_h = (ui.available_height() - SAVE_ROW_ROOM).max(LIST_MIN_H);
        egui::ScrollArea::vertical().id_salt("paint_brushes").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            if !self.brushes_mine.list.is_empty() {
                group_label(ui, "Mine");
                let mine = std::mem::take(&mut self.brushes_mine.list);
                for (k, (path, b)) in mine.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if self.brush_row(ui, &ctx, b, "One of your brushes in the brush library") {
                            pick = Some(b.clone());
                        }
                        // Deleting removes the file for the Brushes module too and cannot be undone: it takes two presses.
                        if let Some((_, since)) = self.brushes_mine.armed.as_ref().filter(|(p, _)| p == path) {
                            let settled = now - since > CONFIRM_DELAY;
                            if crate::theme::btn(ui, "Delete")
                                .on_hover_text(format!("Delete {} from the brush library for good", b.name))
                                .clicked()
                                && settled
                            {
                                forget = Some(k);
                            }
                        } else if crate::theme::icon_btn(ui, "close", &format!("Delete the brush {} from the brush library", b.name))
                            .clicked()
                        {
                            self.brushes_mine.armed = Some((path.clone(), now));
                        }
                    });
                }
                self.brushes_mine.list = mine;
            }
            for group in kiln::GROUPS {
                group_label(ui, group);
                for b in kiln::builtins().iter().filter(|b| b.group == group) {
                    if self.brush_row(ui, &ctx, b, &b.note) {
                        pick = Some(b.clone());
                    }
                }
            }
        });
        if pick.is_some() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.brushes_mine.armed = None;
        }
        if let Some(b) = pick {
            self.pick_brush(b);
            self.tool = Tool::Brush;
        }
        if let Some(k) = forget
            && let Some((path, _)) = self.brushes_mine.list.get(k)
        {
            self.brush_error = library::remove(path).err().map(|e| format!("Could not delete the brush: {e:#}"));
            self.brushes_mine = load_mine();
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.brush_name)
                    .hint_text("Name this brush, e.g. my_inker")
                    .desired_width((ui.available_width() - SAVE_BUTTON_W).max(60.0)),
            );
            let can = !self.brush_name.trim().is_empty();
            // A name already in Mine turns the button into Replace, so replacing that brush is always a choice.
            let same = self.brushes_mine.list.iter().find(|(_, b)| b.name == self.brush_name.trim()).map(|(_, b)| b.uuid.clone());
            let (label, tip) = match same {
                Some(_) => ("Replace brush", "Mine has a brush with this name: replace it with the current brush (a new name keeps both)"),
                None => ("Save brush", "Keep the current brush in Mine: the brush library, which the Brushes module shares"),
            };
            if crate::theme::enabled_group(ui, can, "Name the brush first", |ui| crate::theme::btn(ui, label))
                .inner
                .on_hover_text(tip)
                .clicked()
            {
                let name = self.brush_name.trim().to_string();
                let mut b = self.opts.brush.clone();
                b.uuid = same.unwrap_or_else(crate::gfx::brush::model::new_uuid);
                b.name = name;
                b.group.clear();
                b.note.clear();
                if b.author == "Kiln" {
                    b.author.clear();
                }
                self.brush_name.clear();
                self.brush_error = library::save(&b).err().map(|e| format!("Could not save the brush: {e:#}"));
                self.brush_tweaks.remove(&b.uuid);
                self.opts.brush = b;
                self.brushes_mine = load_mine();
            }
        });
        if let Some(e) = &self.brush_error {
            ui.label(egui::RichText::new(e).color(crate::theme::DANGER));
        }
        ui.add_space(4.0);
    }

    /// One brush: its sample stroke and name; lit when it is the current brush. True when clicked.
    fn brush_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, brush: &Brush, tip: &str) -> bool {
        let texture = self.brush_preview(ctx, brush);
        // By uuid: a brush with changed settings (QA-0088) is still that brush.
        let on = self.tool == Tool::Brush && self.opts.brush.uuid == brush.uuid;
        let width = (ui.available_width() - 30.0).max(PREVIEW_W as f32 + 40.0);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(width, PREVIEW_H as f32 + 4.0), egui::Sense::click());
        let p = ui.painter();
        // The active brush gets a fill and an accent bar, so a hovered row (grey only) is never mistaken for it (QA gap 10).
        if on {
            const ACTIVE_FILL_ALPHA: u8 = 45;
            const ACCENT_BAR_W: f32 = 3.0;
            p.rect_filled(rect, 4.0, crate::theme::a(crate::theme::ACCENT, ACTIVE_FILL_ALPHA));
            p.rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(ACCENT_BAR_W, rect.height())), 2.0, crate::theme::ACCENT);
        } else if r.hovered() {
            p.rect_filled(rect, 4.0, crate::theme::CONTROL);
        }
        let img = egui::Rect::from_min_size(rect.min + egui::vec2(2.0, 2.0), egui::vec2(PREVIEW_W as f32, PREVIEW_H as f32));
        p.image(texture.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), crate::theme::NO_TINT);
        p.text(
            egui::pos2(img.right() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &brush.name,
            egui::FontId::proportional(crate::theme::text::BODY),
            if on { crate::theme::ACCENT } else { crate::theme::TEXT },
        );
        r.on_hover_text(format!("{}: {tip}. {} px", brush.name, brush.vals.num("size"))).clicked()
    }

    /// The brush as it is stored (built in or in Mine), before any change made in Paint.
    pub(super) fn brush_original(&self, uuid: &str) -> Option<Brush> {
        let mine = self.brushes_mine.list.iter().map(|(_, b)| b);
        mine.chain(kiln::builtins()).find(|b| b.uuid == uuid).cloned()
    }

    /// Makes `b` the current brush. The brush being left keeps its changed settings, so coming back to it finds
    /// them again; a brush that is back to how it is stored keeps nothing (QA-0088).
    pub(super) fn pick_brush(&mut self, b: Brush) {
        let left = self.opts.brush.clone();
        match self.brush_original(&left.uuid) {
            Some(original) if original == left => drop(self.brush_tweaks.remove(&left.uuid)),
            Some(_) => drop(self.brush_tweaks.insert(left.uuid.clone(), left)),
            None => {}
        }
        self.opts.brush = self.brush_tweaks.get(&b.uuid).cloned().unwrap_or(b);
    }

    /// Picks a tool. Smudge and Blur are brushes of the shared engine (QA-0165): their buttons and keys pick that brush.
    pub(super) fn select_tool(&mut self, t: Tool) {
        let wet = [kiln::SMUDGE, kiln::BLUR];
        let id = match t {
            Tool::Smudge => kiln::SMUDGE,
            Tool::Blur => kiln::BLUR,
            _ => {
                // The Brush button from Smudge or Blur goes back to the brush that was in use before.
                if t == Tool::Brush && wet.contains(&self.opts.brush.uuid.as_str()) {
                    let back = self.before_wet.take().and_then(|id| self.brush_original(&id)).unwrap_or_else(kiln::default_brush);
                    self.pick_brush(back);
                }
                return self.tool = t;
            }
        };
        if !wet.contains(&self.opts.brush.uuid.as_str()) {
            self.before_wet = Some(self.opts.brush.uuid.clone());
        }
        if let Some(b) = self.brush_original(id) {
            self.pick_brush(b);
        }
        self.tool = Tool::Brush;
    }

    /// Whether the tool column lights the tool `t`: Smudge and Blur are lit while their brush is the current one.
    pub(super) fn tool_lit(&self, t: Tool) -> bool {
        match t {
            Tool::Smudge => self.tool == Tool::Brush && self.opts.brush.uuid == kiln::SMUDGE,
            Tool::Blur => self.tool == Tool::Brush && self.opts.brush.uuid == kiln::BLUR,
            Tool::Brush => self.tool == Tool::Brush && ![kiln::SMUDGE, kiln::BLUR].contains(&self.opts.brush.uuid.as_str()),
            _ => self.tool == t,
        }
    }

    /// Puts the current brush back to how it is stored, forgetting its changes.
    pub(super) fn reset_brush(&mut self) {
        let uuid = self.opts.brush.uuid.clone();
        if let Some(original) = self.brush_original(&uuid) {
            self.brush_tweaks.remove(&uuid);
            self.opts.brush = original;
        }
    }

    /// The brush's sample stroke, made once per brush setting.
    pub(super) fn brush_preview(&mut self, ctx: &egui::Context, brush: &Brush) -> egui::TextureHandle {
        let key = preview_key(brush);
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
