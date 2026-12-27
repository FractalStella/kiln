//! Rows of a mixer: name, mute, solo, volume and where the sound goes, in columns that line up. The module draws what
//! follows (effects), and keeps its own data.
use crate::theme::{
    kit::{self, ComboBox, Slider},
    size,
};
use eframe::egui::{Response, Ui, vec2};

/// The columns of the names and of the targets.
const NAME_W: f32 = 104.0;
const TARGET_W: f32 = 104.0;
/// The volume takes the room that is left, up to this.
const VOLUME_MOST: f32 = 300.0;
const VOLUME_LEAST: f32 = 120.0;
const SWITCH: eframe::egui::Vec2 = vec2(size::ICON_BUTTON, size::FIELD_H);

/// The range of a volume, in decibels.
const QUIET: f32 = -60.0;
const LOUD: f32 = 12.0;

/// One channel or bus.
pub struct Strip<'a> {
    pub name: &'a str,
    /// In decibels.
    pub volume: &'a mut f32,
    pub mute: &'a mut bool,
    pub solo: &'a mut bool,
    /// What it plays into, and what it can play into; None for the last one.
    pub into: Option<(&'a mut String, &'a [String])>,
}

/// What a row changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Volume,
    Mute,
    Solo,
    Into,
}

/// The M and S of a channel; returns which of the two was clicked.
pub fn mute_solo(ui: &mut Ui, mute: &mut bool, solo: &mut bool) -> (bool, bool) {
    let mut switch = |on: &mut bool, letter: &str, name: &str, tip: &str| {
        let resp = ui.add_sized(SWITCH, kit::Button::new(letter).selected(*on).min_size(SWITCH));
        let clicked = kit::name(ui, resp, name).on_hover_text(tip).clicked();
        *on ^= clicked;
        clicked
    };
    (switch(mute, "M", "Mute", "Mute: no sound from this one"), switch(solo, "S", "Solo", "Solo: only this one plays"))
}

/// Draws one row; `after` draws what stands behind it. Returns the name, for a menu on it, and what was changed.
pub fn row(ui: &mut Ui, strip: Strip, after: impl FnOnce(&mut Ui)) -> (Response, Option<Change>) {
    let mut change = None;
    let room = ui.available_width() - NAME_W - 2.0 * SWITCH.x - TARGET_W - 5.0 * size::GAP_M;
    // Half of what is left is for what stands behind the row.
    let volume_w = (room / 2.0).min(VOLUME_MOST).max(VOLUME_LEAST);
    let name = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_M;
        ui.set_min_height(size::ROW);
        let name = kit::row_label(ui, strip.name, NAME_W);
        let (mute, solo) = mute_solo(ui, strip.mute, strip.solo);
        if mute || solo {
            change = Some(if mute { Change::Mute } else { Change::Solo });
        }
        ui.spacing_mut().slider_width = volume_w;
        let volume = Slider::new(strip.volume, QUIET..=LOUD).suffix(" dB").fixed_decimals(1).named(&format!("Volume of {}", strip.name));
        if ui.add(volume).changed() {
            change = Some(Change::Volume);
        }
        let (column, _) = ui.allocate_exact_size(vec2(TARGET_W, size::CONTROL), eframe::egui::Sense::hover());
        if let Some((into, targets)) = strip.into {
            let mut child = ui.new_child(eframe::egui::UiBuilder::new().max_rect(column));
            let list = ComboBox::from_id_salt(("mixer_into", strip.name)).width(TARGET_W).truncate().selected_text(into.as_str());
            let shown = list.show_ui(&mut child, |ui| {
                for target in targets {
                    if kit::selectable_value(ui, into, target.clone(), target).changed() {
                        change = Some(Change::Into);
                    }
                }
            });
            shown.response.on_hover_text(format!("What {} plays into", strip.name));
        }
        after(ui);
        name
    });
    (name.inner, change)
}

#[cfg(test)]
#[path = "../../tests/unit/ui/mixer.rs"]
mod tests;
