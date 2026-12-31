//! The sheets of the scene, as a panel, and making a new one.
use super::super::{Modelling, docks};
use crate::{
    modules::model::doc::{Id, sheets::Sheet},
    theme::{self, kit, size},
    ui::{
        menu,
        tree_list::{Part, Row},
    },
};
use eframe::egui;

/// The sides a new sheet can have, in pixels.
const SIDES: [u32; 5] = [256, 512, 1024, 2048, 4096];

enum Ask {
    Pick(Id),
    Rename(Id, String),
}

impl Modelling {
    /// Gives the material picked on the selected object a sheet, and the object a material when it has none.
    pub(in super::super) fn new_sheet(&mut self) {
        self.give_up();
        let doc = self.work.doc();
        let Some(mesh) = self.work.selection().active().and_then(|o| doc.mesh_of(o)) else {
            return self.refused = Some("Select the object to paint first");
        };
        if doc.body(mesh).is_none_or(|b| crate::modules::model::doc::flat::uv_maps(&b.mesh).is_empty()) {
            return self.refused = Some("It has no UV map yet: unwrap it in the UV area first");
        }
        let (slot, side) = (self.slot, self.texture.side);
        let made = self.work.change("New sheet", |state| {
            let slots = state.doc.body(mesh)?.slots.clone();
            let material = match slots.get(slot).or(slots.first()) {
                Some(id) => *id,
                None => {
                    let name = state.selection.active().and_then(|o| state.doc.object(o)).map_or("Material".into(), |o| o.name.clone());
                    let id = state.doc.add_material(&name);
                    state.doc.body_mut(mesh)?.slots.push(id);
                    id
                }
            };
            state.doc.add_sheet(material, [side, side])
        });
        match made {
            Some(id) => {
                self.texture.sheet = Some(id);
                // An undone sheet can have had this number: its painting goes.
                if let Some(sheet) = self.work.doc().sheet(id) {
                    self.view.paintings.begin(sheet);
                }
            }
            None => self.refused = Some("This object has no material to paint"),
        }
    }

    pub(in super::super) fn sheets_panel(&mut self, ui: &mut egui::Ui) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if theme::btn(ui, "New sheet").on_hover_text("For the material of the selected object").clicked() {
                    self.new_sheet();
                }
                let side = &mut self.texture.side;
                menu::field(ui, &format!("{side} px"), |ui| {
                    for n in SIDES {
                        _ = menu::value(ui, side, n, &format!("{n} x {n} pixels"));
                    }
                });
            });
            ui.add_space(size::GAP_S);
            let now = self.sheet();
            let sheets: Vec<Sheet> = self.work.doc().sheets().to_vec();
            if sheets.is_empty() {
                docks::note(ui, "A sheet holds the pictures of a material: its colour, and how rough, metal and high it is");
                return;
            }
            let mut ask = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for s in &sheets {
                    let across = s.size[0].to_string();
                    let row = Row::new(ui.scope_id().with(("sheet", s.id)), &s.name)
                        .selected(now == Some(s.id))
                        .column(&across, size::CONTROL * 2.0, "Pixels across")
                        .show(ui, |ui, part| {
                            if let Part::Picture = part {
                                let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                                theme::glyph(ui.painter(), "image", rect.center(), theme::TEXT_SECONDARY);
                            }
                        });
                    if row.row.clicked() {
                        ask = Some(Ask::Pick(s.id));
                    }
                }
                self.sheet_settings(ui, sheets.iter().find(|s| Some(s.id) == now), &mut ask);
            });
            match ask {
                Some(Ask::Pick(id)) => {
                    self.give_up();
                    self.texture.sheet = Some(id);
                }
                Some(Ask::Rename(id, name)) => self.change_field("Rename a sheet", |state| {
                    if let Some(s) = state.doc.sheet_mut(id) {
                        s.name = name;
                    }
                }),
                None => {}
            }
        });
    }
    /// What shows where nothing is painted, and how deep the bumps are.
    fn sheet_settings(&mut self, ui: &mut egui::Ui, sheet: Option<&Sheet>, ask: &mut Option<Ask>) {
        let Some(was) = sheet else { return };
        let mut new = was.clone();
        ui.add_space(size::GAP_M);
        kit::prop_row(ui, "Name", "", |ui| ui.add(kit::TextEdit::singleline(&mut new.name)));
        if new.name != was.name {
            *ask = Some(Ask::Rename(was.id, new.name.clone()));
            return;
        }
        kit::prop_row(ui, "Under it", "The colour where nothing is painted", |ui| {
            crate::ui::colour::button(ui, &mut new.colour);
        });
        for (label, value, most, help) in [
            ("Roughness", &mut new.roughness, 1.0, "Where no roughness is painted"),
            ("Metal", &mut new.metal, 1.0, "Where no metal is painted"),
            ("Bump depth", &mut new.depth, crate::modules::model::doc::sheets::MOST_DEPTH, "How deep the painted bumps look"),
        ] {
            kit::slider_row(ui, label, help, false, theme::slider(value, 0.0..=most).max_decimals(2));
        }
        if new != *was {
            self.change_field("Change a sheet", |state| {
                if let Some(s) = state.doc.sheet_mut(new.id) {
                    *s = Sheet { painted: s.painted, ..new };
                }
            });
        }
    }
}
