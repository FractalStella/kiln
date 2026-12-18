//! Per-brush pen pressure (QA-0088): which of the brush's settings follow the pen, each with how low a light touch
//! takes it. They are the brush's own dynamics (`size_dyn`, `opacity_dyn`...), so they travel with the brush into the
//! library and the Brushes module, where the curve and the other sources are edited.
//! Pen tilt (QA-0145) gets the same rows (`tilt_rows`): the same dynamics, with the tilt source instead, and so do the
//! stroke's speed and direction (`motion_rows`, card 236).

use crate::gfx::brush::settings::{DIR, Dyn, KILN, PRESS, SOURCES, SPEED, TILT, Vals, find, paint_app};
use crate::gfx::brush::settings::{Key, key};
use eframe::egui;

/// What pressure can change: the dynamic's id, its name, its icon, what it does, and the lowest it goes when first
/// switched on (size and opacity as Paint always did, `kiln::PRESSURE_SIZE_MIN` and `PRESSURE_OPACITY_MIN`).
pub const TARGETS: [(Key, &str, &str, &str, f32); 6] = [
    (key::SIZE_DYN, "Size", "scale", "A light touch draws thinner", crate::gfx::brush::kiln::PRESSURE_SIZE_MIN),
    (key::OPACITY_DYN, "Opacity", "mask", "A light touch draws fainter", crate::gfx::brush::kiln::PRESSURE_OPACITY_MIN),
    (key::FLOW_DYN, "Flow", "fog", "A light touch builds colour up more slowly", FLOW_MIN),
    (key::WET_DYN, "Wetness", "liquid", "A light touch picks up less colour from the canvas", WET_MIN),
    (key::ROUNDNESS_DYN, "Roundness", "nib", "A light touch flattens the tip", ROUND_MIN),
    (key::GRAIN_DEPTH_DYN, "Grain", "patterns", "A light touch shows less of the texture", GRAIN_MIN),
];
/// What tilt can change, as `TARGETS`; the lowest value is the upright pen's. The angle has none: it turns the tip
/// with the way the pen leans.
pub const TILT_TARGETS: [(Key, &str, &str, &str, f32); 5] = [
    (key::SIZE_DYN, "Size", "scale", "An upright pen draws thinner, a tilted one wider, like shading with a pencil's side", 0.3),
    (key::OPACITY_DYN, "Opacity", "mask", "An upright pen draws fainter, a tilted one darker", 0.3),
    (key::FLOW_DYN, "Flow", "fog", "An upright pen builds colour up more slowly", FLOW_MIN),
    (key::ROUNDNESS_DYN, "Roundness", "nib", "An upright pen flattens the tip", ROUND_MIN),
    (key::ANGLE_DYN, "Angle", "rotate", "The tip turns to the way the pen leans, instead of the way the line goes", 0.0),
];
/// What the hand's speed can change; the lowest value is a fast stroke's.
pub const SPEED_TARGETS: [(Key, &str, &str, &str, f32); 4] = [
    (key::SIZE_DYN, "Size", "scale", "A fast stroke draws thinner, like a quick ink line", 0.4),
    (key::OPACITY_DYN, "Opacity", "mask", "A fast stroke draws fainter, like a dry brush", 0.4),
    (key::FLOW_DYN, "Flow", "fog", "A fast stroke builds colour up more slowly", FLOW_MIN),
    (key::SCATTER_DYN, "Scatter", "scatter", "A fast stroke keeps its stamps closer to the line", 0.0),
];
/// What the stroke's direction can change: the tip's angle, which turns to the way the line goes.
pub const DIR_TARGETS: [(Key, &str, &str, &str, f32); 1] =
    [(key::ANGLE_DYN, "Angle", "rotate", "The tip turns to the way the line goes, instead of the way the pen leans", 0.0)];
/// The sources that set the tip's angle outright: it follows one of them, as their angles do not add up to anything.
const ANGLE_FROM: u8 = DIR | TILT;
const FLOW_MIN: f32 = 0.15;
const WET_MIN: f32 = 0.0;
const ROUND_MIN: f32 = 0.25;
const GRAIN_MIN: f32 = 0.0;

/// Switches the source `src` (pressure, tilt) on or off for the dynamic `id`, keeping its other sources (speed,
/// random...).
pub fn set_source(v: &mut Vals, id: Key, src: u8, on: bool, first_min: f32) {
    let mut d: Dyn = v.dynm(id);
    d.src = if on { d.src | src } else { d.src & !src };
    if on && id == key::ANGLE_DYN && src & ANGLE_FROM != 0 {
        d.src &= !(ANGLE_FROM & !src);
    }
    if on && d.min <= 0.0 {
        d.min = first_min;
    }
    v.d.insert(id.0.into(), d);
}

/// The pressure rows for the brush `v`: an icon toggle per setting, and its lowest value while on. A setting the
/// brush's "Draws like" app does not have is greyed, with why in the tooltip.
pub fn rows(ui: &mut egui::Ui, v: &mut Vals) {
    let all = TARGETS.map(|t| t.0);
    rows_for(ui, v, &all);
}

/// The pressure rows for only the dynamics in `ids` (the smooth eraser has no colour to mix or grain to show).
pub fn rows_for(ui: &mut egui::Ui, v: &mut Vals, ids: &[Key]) {
    source_rows(ui, v, &TARGETS, PRESS, ids);
}

/// The tilt rows for the dynamics in `ids`.
pub fn tilt_rows(ui: &mut egui::Ui, v: &mut Vals, ids: &[Key]) {
    source_rows(ui, v, &TILT_TARGETS, TILT, ids);
}

/// The direction row: the tip's angle turning with the line.
pub fn direction_rows(ui: &mut egui::Ui, v: &mut Vals) {
    source_rows(ui, v, &DIR_TARGETS, DIR, &[key::ANGLE_DYN]);
}

/// The speed rows for the dynamics in `ids`.
pub fn speed_rows(ui: &mut egui::Ui, v: &mut Vals, ids: &[Key]) {
    source_rows(ui, v, &SPEED_TARGETS, SPEED, ids);
}

/// How the rows of source `src` name it: lower case, capitalised, and what the lowest value is.
fn words(src: u8) -> (&'static str, &'static str, &'static str) {
    match src {
        TILT => ("tilt", "Tilt", "An upright pen gives"),
        SPEED => ("speed", "Speed", "A fast stroke gives"),
        DIR => ("direction", "Direction", ""),
        _ => ("pressure", "Pressure", "The lightest touch gives"),
    }
}

/// Whether the dynamic `id` has anything to change for a brush drawing like `app`, and the switch that makes it so:
/// Wetness needs paint picked up from the canvas, which Kiln Paint's own brushes do with Carry paint and the
/// others with Color mixing.
pub fn wet_ready(v: &Vals, id: Key, app: u8) -> (bool, &'static str) {
    if id != key::WET_DYN {
        return (true, "");
    }
    if app == KILN {
        (v.on(key::WET_ON) || v.on(key::MIX_ON), "Carry paint in Paint mixing")
    } else {
        (v.on(key::MIX_ON), "Color mixing in Brush settings")
    }
}

fn source_rows(ui: &mut egui::Ui, v: &mut Vals, table: &[(&str, &str, &str, &str, f32)], src: u8, ids: &[Key]) {
    let app = paint_app(v);
    let (what, what_cap, lowest_tip) = words(src);
    let source_has = SOURCES.iter().any(|s| s.0 == src && s.3 & app != 0);
    for &(id, label, glyph, tip, first_min) in table.iter().filter(|t| ids.contains(&t.0)) {
        let has = source_has && find(id).is_some_and(|s| s.apps & app != 0);
        let (mixing, mix_switch) = wet_ready(v, id, app);
        let off = if !has {
            format!("The app this brush draws like cannot change {} with {what}", label.to_lowercase())
        } else {
            format!("Turn on {mix_switch} first")
        };
        crate::theme::enabled_group(ui, has && mixing, &off, |ui| {
            ui.horizontal(|ui| {
                let mut d = v.dynm(id);
                let mut on = d.src & src != 0;
                let why = if !has {
                    format!("{label}: the app this brush draws like cannot change it with {what}")
                } else if !mixing {
                    format!("{label}: turn on {mix_switch} first")
                } else {
                    format!("{what_cap} changes {}: {tip}", label.to_lowercase())
                };
                if crate::theme::icon_toggle(ui, &mut on, glyph, &why).changed() {
                    set_source(v, id, src, on, first_min);
                    d = v.dynm(id);
                }
                // The angle only turns; a lowest value means nothing for it.
                if on && id != key::ANGLE_DYN {
                    let mut lowest = d.min * 100.0;
                    let tip = format!("{lowest_tip} this much of the brush's {}", label.to_lowercase());
                    if ui.add(crate::theme::BarSlider::new(&mut lowest, 0.0..=100.0, label).suffix(" %")).on_hover_text(tip).changed() {
                        d.min = lowest.round() / 100.0;
                        v.d.insert(id.0.into(), d);
                    }
                } else {
                    ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/pressure_panel/tests.rs"]
mod tests;
