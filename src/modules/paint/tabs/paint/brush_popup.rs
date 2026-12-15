//! Paint's compact brush settings (QA-0058): in the Tool properties dock, beside the canvas, with the current brush's settings by
//! category, in place of opening the whole Brushes module. Only the settings Kiln Paint draws with are listed.

use super::Paint;
use crate::gfx::brush::settings::{K, KILN, PRESS, S, TABLE, Vals};
use eframe::egui;

const LABEL_SIZE: [f32; 2] = [118.0, 18.0];
const COMBO_W: f32 = 130.0;

/// The categories with at least one setting Paint uses, each with its icon.
const CATS: &[(&str, &str)] = &[
    ("Brush", "brush"),
    ("Tip shape", "nib"),
    ("Size & opacity", "scale"),
    ("Grain & texture", "patterns"),
    ("Colour dynamics", "sparkle"),
    ("Spray", "scatter"),
    ("Edges & effects", "effect"),
    ("Stabilization", "curve"),
];

fn rows(sec: &str) -> impl Iterator<Item = &'static S> + '_ {
    TABLE.iter().filter(move |s| s.sec == sec && s.apps & KILN != 0 && !matches!(s.k, K::Img(_)) && s.id != "paint_app")
}

fn row(ui: &mut egui::Ui, v: &mut Vals, s: &'static S) {
    ui.horizontal(|ui| {
        let changed = v.changed(s);
        ui.add_sized(
            LABEL_SIZE,
            egui::Label::new(egui::RichText::new(s.label).color(if changed { crate::theme::TEXT } else { crate::theme::TEXT_SECONDARY }))
                .truncate(),
        )
        .on_hover_text(s.help);
        match s.k {
            K::N(lo, hi, _, unit) => {
                let mut x = v.num(s.id);
                let mut sl = crate::theme::slider(&mut x, lo..=hi).suffix(if unit.is_empty() { String::new() } else { format!(" {unit}") });
                if hi - lo > 300.0 {
                    sl = sl.logarithmic(lo >= 0.0);
                }
                if ui.add(sl).changed() {
                    v.set(s.id, x);
                }
            }
            K::B(_) => {
                let mut x = v.on(s.id);
                if crate::forge_ui::toggle(ui, &mut x, "", s.help) {
                    v.set(s.id, x as u8 as f32);
                }
            }
            K::C(opts, _) => {
                let mut x = v.pick(s.id).min(opts.len() - 1);
                egui::ComboBox::from_id_salt(("paint_pop", s.id)).width(COMBO_W).selected_text(opts[x]).show_ui(ui, |ui| {
                    for (i, o) in opts.iter().enumerate() {
                        ui.selectable_value(&mut x, i, *o);
                    }
                });
                if x != v.pick(s.id) {
                    v.set(s.id, x as f32);
                }
            }
            K::D(..) => {
                let mut d = v.dynm(s.id);
                let mut on = d.src & PRESS != 0;
                if crate::forge_ui::toggle(ui, &mut on, "Pressure", "Pen pressure changes it") {
                    d.src = if on { d.src | PRESS } else { d.src & !PRESS };
                    v.d.insert(s.id.into(), d);
                }
                if on {
                    let mut m = d.min * 100.0;
                    if ui
                        .add(crate::theme::slider(&mut m, 0.0..=100.0).suffix(" % min"))
                        .on_hover_text("How low a light touch goes")
                        .changed()
                    {
                        d.min = m / 100.0;
                        v.d.insert(s.id.into(), d);
                    }
                }
            }
            K::Img(_) => {}
        }
        if changed && crate::theme::small(ui, "↺").on_hover_text("Back to default").clicked() {
            v.reset(s.id);
        }
    });
}

impl Paint {
    /// The brush's settings by category, inside the Tool properties dock (mockup Main: Brush settings with its
    /// category tabs), in place of the window this used to be. `brush_pop` keeps the category shown.
    pub(super) fn brush_settings(&mut self, ui: &mut egui::Ui) {
        let mut sec = self.brush_pop.unwrap_or(CATS[0].0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
            for (name, icon) in CATS {
                if crate::theme::tool_button(ui, icon, sec == *name, name, "", "Show these settings").clicked() {
                    sec = name;
                }
            }
        });
        crate::theme::section(ui, sec);
        for s in rows(sec) {
            row(ui, &mut self.opts.brush.vals, s);
        }
        ui.add_space(crate::theme::SPACE_M);
        if crate::theme::icon_text_button(
            ui,
            "open",
            "Open in Brushes",
            false,
            "Every setting, tip and grain pictures included, in the Brushes module",
        )
        .clicked()
        {
            crate::gfx::brush::library::send_to_editor(&self.opts.brush);
            crate::modules::request_tab("brushes");
        }
        self.brush_pop = Some(sec);
    }
}
