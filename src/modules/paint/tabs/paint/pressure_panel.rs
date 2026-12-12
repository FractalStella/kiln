//! Per-brush pen pressure (QA-0088): which of the brush's settings follow the pen, each with how low a light touch
//! takes it. They are the brush's own dynamics (`size_dyn`, `opacity_dyn`...), so they travel with the brush into the
//! library and the Brushes module, where the curve and the other sources are edited.

use crate::gfx::brush::settings::{Dyn, PRESS, Vals, find, paint_app};
use eframe::egui;

/// What pressure can change: the dynamic's id, its name, its icon, what it does, and the lowest it goes when first
/// switched on (size and opacity as Paint always did, `kiln::PRESSURE_SIZE_MIN` and `PRESSURE_OPACITY_MIN`).
pub const TARGETS: [(&str, &str, &str, &str, f32); 6] = [
    ("size_dyn", "Size", "scale", "A light touch draws thinner", crate::gfx::brush::kiln::PRESSURE_SIZE_MIN),
    ("opacity_dyn", "Opacity", "blend", "A light touch draws fainter", crate::gfx::brush::kiln::PRESSURE_OPACITY_MIN),
    ("flow_dyn", "Flow", "fog", "A light touch builds colour up more slowly", FLOW_MIN),
    ("wet_dyn", "Wetness", "liquid", "A light touch picks up less colour from the canvas (needs Color mixing)", WET_MIN),
    ("roundness_dyn", "Roundness", "nib", "A light touch flattens the tip", ROUND_MIN),
    ("grain_depth_dyn", "Grain", "patterns", "A light touch shows less of the texture", GRAIN_MIN),
];
const FLOW_MIN: f32 = 0.15;
const WET_MIN: f32 = 0.0;
const ROUND_MIN: f32 = 0.25;
const GRAIN_MIN: f32 = 0.0;

/// Switches pressure on or off for the dynamic `id`, keeping its other sources (speed, random...).
pub fn set_pressure(v: &mut Vals, id: &str, on: bool, first_min: f32) {
    let mut d: Dyn = v.dynm(id);
    d.src = if on { d.src | PRESS } else { d.src & !PRESS };
    if on && d.min <= 0.0 {
        d.min = first_min;
    }
    v.d.insert(id.into(), d);
}

/// The pressure rows for the brush `v`: an icon toggle per setting, and its lowest value while on. A setting the
/// brush's "Draws like" app does not have is greyed, with why in the tooltip.
pub fn rows(ui: &mut egui::Ui, v: &mut Vals) {
    let all = TARGETS.map(|t| t.0);
    rows_for(ui, v, &all);
}

/// The pressure rows for only the dynamics in `ids` (the smooth eraser has no colour to mix or grain to show).
pub fn rows_for(ui: &mut egui::Ui, v: &mut Vals, ids: &[&str]) {
    let app = paint_app(v);
    for (id, label, glyph, tip, first_min) in TARGETS.into_iter().filter(|t| ids.contains(&t.0)) {
        let has = find(id).is_some_and(|s| s.apps & app != 0);
        let mixing = id != "wet_dyn" || v.on("mix_on");
        ui.add_enabled_ui(has && mixing, |ui| {
            ui.horizontal(|ui| {
                let mut d = v.dynm(id);
                let mut on = d.src & PRESS != 0;
                let why = if !has {
                    format!("{label}: the app this brush draws like has no pressure for it")
                } else if !mixing {
                    format!("{label}: turn on Color mixing in Brush settings first")
                } else {
                    format!("Pressure changes {}: {tip}", label.to_lowercase())
                };
                if crate::theme::icon_toggle(ui, &mut on, glyph, &why).changed() {
                    set_pressure(v, id, on, first_min);
                    d = v.dynm(id);
                }
                ui.label(egui::RichText::new(label).color(if on { crate::theme::TEXT } else { crate::theme::TEXT_SECONDARY }));
                if on {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut lowest = d.min * 100.0;
                        if ui
                            .add(crate::theme::drag_value(&mut lowest).range(0.0..=100.0).speed(0.5).max_decimals(0).suffix(" %"))
                            .on_hover_text(format!("The lightest touch gives this much of the brush's {}", label.to_lowercase()))
                            .changed()
                        {
                            d.min = lowest.round() / 100.0;
                            v.d.insert(id.into(), d);
                        }
                    });
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/pressure_panel/tests.rs"]
mod tests;
