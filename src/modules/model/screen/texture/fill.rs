//! The Fill part of the properties: what a fill layer lays on the whole sheet, wherever its mask shows it.
use super::super::Modelling;
use super::{map_ink, map_tip};
use crate::{
    gfx::picture::{layers::FILL_KINDS, layers::FillKind, maps::Map},
    theme::{self, kit, size},
};
use eframe::egui;

/// How large a cell of a pattern can be, in pixels.
const CELLS: std::ops::RangeInclusive<f32> = 1.0..=512.0;

impl Modelling {
    pub(in super::super) fn fill_part(&mut self, ui: &mut egui::Ui) {
        let Some(sheet) = self.sheet() else { return };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        let Some(was) = painting.stack.list[painting.stack.active].fill else { return };
        let mut fill = was;
        let greys = Map::ALL.map(|map| painting.fill_of(map));
        let mut now = greys;
        kit::Fold::new("Fill").id_salt("modelling_fill").default_open(true).show(ui, |ui| {
            kit::prop_row(ui, "Pattern", "", |ui| {
                kit::ComboBox::from_id_salt("modelling_fill_kind").selected_text(fill.kind.name()).show_ui(ui, |ui| {
                    for kind in FILL_KINDS {
                        kit::selectable_value(ui, &mut fill.kind, kind, kind.name());
                    }
                });
            });
            kit::prop_row(ui, "Colour", "", |ui| crate::ui::colour::button(ui, &mut fill.ink));
            theme::enabled_group(ui, fill.kind != FillKind::Solid, "A solid fill has one colour", |ui| {
                kit::prop_row(ui, "Between", "The colour between the marks", |ui| crate::ui::colour::button(ui, &mut fill.paper));
                let mut cell = fill.cell as f32;
                kit::slider_row(ui, "Cell", "", false, theme::slider(&mut cell, CELLS).max_decimals(0).suffix(" px"));
                fill.cell = cell.round() as u32;
            });
            for (map, grey) in Map::ALL.into_iter().zip(&mut now) {
                kit::prop_row(ui, map.name(), map_tip(map), |ui| {
                    let mut on = grey.is_some();
                    let mut value = grey.map_or(0.5, |g| f32::from(g) / 255.0);
                    theme::named(ui.add(kit::Checkbox::without_text(&mut on)), map.name());
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                    ui.painter().rect_filled(rect, theme::SPACE_XS, map_ink(value));
                    let slider = theme::slider(&mut value, 0.0..=1.0).max_decimals(2).named(map.name());
                    let moved = theme::enabled_group(ui, on, "Tick it to fill it too", |ui| ui.add(slider).changed()).inner;
                    if moved || on != grey.is_some() {
                        *grey = on.then_some((value * 255.0).round() as u8);
                    }
                });
            }
        });
        let is_held = ui.input(|i| i.pointer.any_down());
        let is_new = fill != was || now != greys;
        if fill != was {
            painting.stack.refill(&mut painting.live, fill, !self.texture.refills);
        }
        for ((map, was), now) in Map::ALL.into_iter().zip(greys).zip(now) {
            if was != now {
                painting.refill_map(map, now);
            }
        }
        // A drag is one step, taken when it is let go.
        if (is_new || self.texture.refills) && !is_held {
            painting.end_stroke();
            self.note_painted(sheet, "Change a fill layer");
        }
        self.texture.refills = is_held && (is_new || self.texture.refills);
    }
}
