//! The Fill part of the properties: what a fill layer lays on the whole sheet, wherever its mask shows it.
use super::super::Modelling;
use super::{Lays, panels::map_row};
use crate::{
    gfx::picture::{
        layers::{FILL_KINDS, Fill, FillKind},
        maps::{Map, Painting},
    },
    modules::model::doc::Id,
    theme::{self, kit},
};
use eframe::egui;

/// How large a cell of a pattern can be, in pixels.
const CELLS: std::ops::RangeInclusive<f32> = 1.0..=512.0;

/// The fill layer that a drag changes: its pixels already show the new settings, but no step has them.
pub(super) struct Refilled {
    sheet: Id,
    layer: u32,
    was: Fill,
    to: Fill,
    /// Paint went on its mask, and does again when the drag ends.
    on_mask: bool,
}

impl Modelling {
    /// Makes one step of the drag that changed a fill layer.
    pub(in super::super) fn end_refill(&mut self) {
        let Some(Refilled { sheet, layer, was, to, on_mask }) = self.texture.refilled.take() else { return };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        if painting.stack.list[painting.stack.active].uid != layer {
            return;
        }
        if was != to {
            painting.stack.show_fill(&mut painting.live, was);
            painting.stack.refill(&mut painting.live, to, true);
        }
        painting.end_stroke();
        painting.stack.edit_mask(&mut painting.live, on_mask);
        self.note_painted(sheet, "Change a fill layer");
    }
    pub(in super::super) fn fill_part(&mut self, ui: &mut egui::Ui) {
        let Some(sheet) = self.sheet() else { return };
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        let layer = &painting.stack.list[painting.stack.active];
        let (Some(was), layer) = (layer.fill, layer.uid) else { return };
        let begun = self.texture.refilled.as_ref().filter(|r| (r.sheet, r.layer) == (sheet, layer));
        let (shown, on_mask) = begun.map_or((was, painting.stack.editing_mask()), |r| (r.to, r.on_mask));
        let mut fill = shown;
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
                kit::prop_row(ui, "Second colour", "The colour between the marks", |ui| crate::ui::colour::button(ui, &mut fill.paper));
                let mut cell = fill.cell as f32;
                kit::slider_row(ui, "Cell", "", false, theme::slider(&mut cell, CELLS).max_decimals(0).suffix(" px"));
                fill.cell = cell.round() as u32;
            });
            for (map, grey) in Map::ALL.into_iter().zip(&mut now) {
                let mut lays = Lays { on: grey.is_some(), value: grey.map_or(0.5, |g| f32::from(g) / 255.0) };
                if map_row(ui, map, &mut lays, Some("Tick it to fill it too")) {
                    *grey = lays.grey();
                }
            }
        });
        if fill != shown {
            painting.stack.show_fill(&mut painting.live, fill);
        }
        for ((map, was), now) in Map::ALL.into_iter().zip(greys).zip(now) {
            if was != now {
                painting.refill_map(map, now);
            }
        }
        if fill != shown || now != greys {
            self.texture.refilled = Some(Refilled { sheet, layer, was, to: fill, on_mask });
        }
        // A drag is one step, taken when it is let go.
        if !ui.input(|i| i.pointer.any_down()) {
            self.end_refill();
        }
    }
}
impl Modelling {
    /// Makes the current layer one of pixels, to be painted on.
    pub(super) fn rasterize_layer(&mut self) {
        let made = |p: &Painting| p.stack.list[p.stack.active].kind().made();
        if self.sheet().and_then(|sheet| self.view.paintings.get(sheet)).is_some_and(|p| !made(p)) {
            return self.refused = Some("This layer takes paint already: only a layer made from settings is rasterized");
        }
        self.change_layers("Rasterize layer", |p| p.stack.rasterize());
    }
}
