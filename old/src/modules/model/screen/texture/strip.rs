//! The bar and the strip of the Texture area: the tools, the colours at hand, one map shown alone, and one material that
//! takes paint alone.
use super::super::keys;
use super::{Arc, Does, Id, Modelling, Shows};
use crate::{
    gfx::picture::maps::Map,
    theme::{self, kit, size},
    ui::{
        colour::{self, Press},
        menu,
    },
};
use eframe::egui;

const SHOWS: [(Shows, &str, &str); 5] = [
    (Shows::All, "All", "Every map together, as in the game"),
    (Shows::Colour, "Colour", "The colour alone, without light"),
    (Shows::One(Map::Rough), "Rough", "Roughness alone: white is dull, black is glossy"),
    (Shows::One(Map::Metal), "Metal", "Metal alone: white is bare metal"),
    (Shows::One(Map::Bumps), "Bumps", "Bumps alone: lighter stands out, darker lies deeper"),
];
/// How many colours the strip has at hand, picked last first.
const SWATCHES: usize = 8;

const FILL_LAYER: &str = "fill_layer";

impl Modelling {
    /// The one material that takes paint on a sheet, or None for all of them.
    pub(super) fn only(&self, sheet: Id) -> Option<Id> {
        self.texture.only.filter(|m| self.work.doc().sheet_of(*m).is_some_and(|s| s.id == sheet))
    }
    /// The texels that a stroke over the flat picture keeps to, when one material alone takes paint.
    pub(super) fn takes(&mut self, sheet: Id) -> Option<Arc<Vec<bool>>> {
        self.only(sheet)?;
        let surface = self.surface(sheet)?;
        let made = surface.takes.get_or_init(|| {
            let (w, h) = surface.sheet.size();
            let mut takes = vec![false; w as usize * h as usize];
            surface.sheet.texels_of(|_| true).into_iter().for_each(|i| takes[i as usize] = true);
            Arc::new(takes)
        });
        Some(made.clone())
    }
    /// The maps that show now: the other areas have every one.
    pub(in super::super) fn shown_maps(&self) -> Shows {
        if self.is_texturing() { self.texture.shows } else { Shows::All }
    }
    /// The choice of maps, and with `is_short` a menu of them.
    pub(in super::super) fn pick_maps(&mut self, ui: &mut egui::Ui, is_short: bool) {
        let shows = &mut self.texture.shows;
        if !is_short {
            kit::segmented(ui, shows, &SHOWS);
            return;
        }
        let name = SHOWS.iter().find(|(s, ..)| s == shows).map_or("", |(_, name, _)| name);
        menu::pick(ui, "eye", name, *shows != Shows::All, "Which map shows", |ui| {
            for (this, name, tip) in SHOWS {
                menu::value(ui, shows, this, name).on_hover_text(tip);
            }
        });
    }
    /// The choice of the one material that takes paint.
    pub(in super::super) fn pick_only(&mut self, ui: &mut egui::Ui, is_short: bool) {
        let sheet = self.sheet();
        let here = |m: &&crate::modules::model::doc::Material| sheet.is_some() && m.sheet == sheet;
        let materials: Vec<(Id, String)> = self.work.doc().materials.iter().filter(here).map(|m| (m.id, m.name.clone())).collect();
        let was = sheet.and_then(|sheet| self.only(sheet));
        let mut now = was;
        let name = materials.iter().find(|(id, _)| Some(*id) == now).map_or("All materials", |(_, name)| name);
        let why = match materials.len() {
            _ if sheet.is_none() => super::NO_SHEET,
            0 => "No material uses this sheet",
            _ => "The sheet has one material: there is nothing else to keep paint off",
        };
        theme::enabled_group(ui, materials.len() > 1, why, |ui| {
            let label = if is_short { "" } else { name };
            menu::pick(ui, "filter", label, now.is_some(), &format!("Takes paint: {name}"), |ui| {
                menu::value(ui, &mut now, None, "All materials");
                ui.separator();
                for (id, name) in &materials {
                    menu::value(ui, &mut now, Some(*id), name);
                }
            });
        });
        if now != was {
            // What waits to be kept is on the surface as it was.
            self.give_up();
            self.texture.only = now;
        }
    }
    /// The tools of the strip, with the two colours at its end.
    pub(in super::super) fn paint_tiles(&mut self, ui: &mut egui::Ui, fold: usize) {
        let list = &keys::TEXTURE;
        // The tiles that add a layer fold first.
        let (shown, folded) = Does::GROUPS.split_at(Does::GROUPS.len() - fold.saturating_sub(1));
        for (at, group) in shown.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            for (does, id, tip) in *group {
                let is_on = self.texture.does == *does;
                if theme::tool_tile(ui, super::super::run::icon(id), keys::label(list, id), is_on, &list.label(id), tip).clicked() {
                    self.run_named(id);
                }
            }
        }
        if fold == 0 {
            ui.separator();
            let tip = "A layer of one colour all over the sheet. Paint on its mask to choose where it shows";
            let icon = super::super::run::icon(FILL_LAYER);
            theme::enabled_group(ui, self.sheet().is_some(), super::NO_SHEET, |ui| {
                if theme::tool_tile(ui, icon, keys::label(list, FILL_LAYER), false, &list.label(FILL_LAYER), tip).clicked() {
                    self.run_named(FILL_LAYER);
                }
            });
        } else {
            menu::icon(ui, "menu", "More tools", |ui| {
                self.line(ui, FILL_LAYER);
                for (_, id, _) in folded.iter().copied().flatten() {
                    self.line(ui, id);
                }
            });
        }
    }
    pub(in super::super) fn paint_colours(&mut self, ui: &mut egui::Ui, is_wide: bool) {
        // Laid out from the end.
        let label = if is_wide { "Open in Paint" } else { "" };
        theme::enabled_group(ui, self.sheet().is_some(), super::NO_SHEET, |ui| {
            let tip =
                keys::TEXTURE.tip("Open the sheet in Paint, with its layers: the model follows what you paint there", "open_in_paint");
            if theme::icon_text_button(ui, super::super::run::icon("open_in_paint"), label, false, &tip).clicked() {
                self.run_named("open_in_paint");
            }
        });
        if is_wide {
            self.swatches(ui);
            ui.add_space(size::GAP_M);
        }
        colour::button(ui, &mut self.texture.second).on_hover_text("Second colour");
        if theme::icon_btn(ui, "swap", &keys::TEXTURE.tip("Swap the two colours", "swap_colours")).clicked() {
            self.run_named("swap_colours");
        }
        colour::button(ui, &mut self.texture.colour).on_hover_text("The colour the brush paints with");
    }
    /// The colours picked last. They stay where they are when one is taken.
    pub(super) fn swatches(&mut self, ui: &mut egui::Ui) {
        let wide = (size::ICON + theme::SPACE_XS) * SWATCHES as f32;
        // As high as the controls beside them, or they stand lower.
        let high = ui.spacing().interact_size.y;
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let t = &mut self.texture;
        let press = ui.allocate_ui_with_layout(egui::vec2(wide, high), row, |ui| colour::quick(ui, SWATCHES, t.colour)).inner;
        match press {
            Some(Press::Pick(c)) => t.colour = c,
            Some(Press::Second(c)) => t.second = c,
            _ => {}
        }
    }
}
