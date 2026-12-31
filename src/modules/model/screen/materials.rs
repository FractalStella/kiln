//! The Materials part of the properties: the materials of a mesh, which faces have them, and how each looks.
use super::{Modelling, docks, scene::Look};
use crate::{
    gfx::gfx3d::{
        mesh::{
            choice::{Element, Join},
            layers::MATERIAL,
        },
        render::material::AlphaMode,
    },
    modules::model::{
        act::{Action, Setting, mesh::MeshTool},
        doc::{Id, Material, work::Mode},
    },
    theme::{self, kit, size},
    ui::{
        colour, menu,
        tree_list::{Part, Row},
    },
};
use eframe::egui;

const SHARE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
/// Brighter light than this only burns out.
const MOST_GLOW: f32 = 100.0;

enum Ask {
    Pick(usize),
    Assign(usize),
    Select(usize),
    New,
    Add(Id),
    /// Another material in the place of one.
    Swap(usize, Id),
    Copy(usize),
    Remove(usize),
    Delete(Id),
}

impl Modelling {
    pub(super) fn materials_part(&mut self, ui: &mut egui::Ui, mesh: Id) {
        kit::Fold::new("Materials").default_open(true).show(ui, |ui| {
            let doc = self.work.doc();
            let Some(slots) = doc.body(mesh).map(|b| b.slots.clone()) else { return };
            self.slot = self.slot.min(slots.len().saturating_sub(1));
            let picked = self.slot;
            let is_edit = self.mode() == Mode::Edit;
            let mut ask = None;
            for (i, id) in slots.iter().enumerate() {
                let Some(material) = doc.material(*id) else { continue };
                ui.push_id(i, |ui| ask = slot_row(ui, material, i, i == picked, is_edit).or(ask.take()));
            }
            if slots.is_empty() {
                docks::note(ui, "It has no material yet, so it is plain grey");
            }
            ui.horizontal_wrapped(|ui| {
                menu::named(ui, "plus", "Add material", |ui| {
                    if menu::item(ui, "plus", "New").clicked() {
                        ask = Some(Ask::New);
                    }
                    let others: Vec<_> = doc.materials.iter().filter(|m| !slots.contains(&m.id)).collect();
                    if !others.is_empty() {
                        ui.separator();
                    }
                    for m in others {
                        if menu::item(ui, "", &m.name).clicked() {
                            ask = Some(Ask::Add(m.id));
                        }
                    }
                });
                if is_edit && !slots.is_empty() {
                    if theme::btn(ui, "Assign to faces").on_hover_text("Gives the chosen faces this material").clicked() {
                        ask = Some(Ask::Assign(picked));
                    }
                    if theme::btn(ui, "Select its faces").on_hover_text("Chooses the faces that have this material").clicked() {
                        ask = Some(Ask::Select(picked));
                    }
                }
            });
            if let Some(material) = slots.get(picked).and_then(|id| doc.material(*id)).cloned() {
                ui.separator();
                let mut new = material.clone();
                kit::prop_row(ui, "Material", "What another mesh shares with it looks the same there", |ui| {
                    menu::field(ui, &material.name, |ui| {
                        for m in &doc.materials {
                            let mut now = material.id;
                            if menu::value(ui, &mut now, m.id, &m.name).changed() {
                                ask = Some(Ask::Swap(picked, m.id));
                            }
                        }
                    });
                });
                let users = doc.meshes_with(material.id);
                if users > 1 {
                    docks::note(ui, &format!("{users} meshes have it: a change shows on all of them"));
                }
                if matches!(self.view.look, Look::Wire | Look::Solid) {
                    docks::note(ui, "Material and Lit in the bar show how it looks");
                }
                if !doc.sheets().is_empty() {
                    let now = doc.sheet_of(material.id).map(|s| format!("{}, {} × {}", s.name, s.size[0], s.size[1]));
                    kit::prop_row(ui, "Sheet", "The pictures it is painted with. Materials on the same sheet share them", |ui| {
                        menu::field(ui, now.as_deref().unwrap_or("None"), |ui| {
                            _ = menu::value(ui, &mut new.sheet, None, "None");
                            for s in doc.sheets() {
                                _ = menu::value(ui, &mut new.sheet, Some(s.id), &s.name);
                            }
                        });
                    });
                }
                settings(ui, &mut new);
                if new != material {
                    self.change_field("Change a material", |state| {
                        let sheet = new.sheet;
                        if let Some(m) = state.doc.material_mut(new.id) {
                            *m = Material { sheet: m.sheet, ..new };
                        }
                        state.doc.set_sheet(material.id, sheet);
                    });
                }
            }
            if let Some(ask) = ask {
                self.answer_slot(mesh, ask);
            }
        });
    }
    fn answer_slot(&mut self, mesh: Id, ask: Ask) {
        // What a panel was changing is a step of its own.
        self.give_up();
        match ask {
            Ask::Pick(i) => self.slot = i,
            Ask::Assign(i) => self.act(Action::Mesh(MeshTool::Material { slot: i as i32 })),
            Ask::Select(i) => self.work.change("Select", |state| {
                state.set_element(Element::Face);
                super::select::choose(state, |choice, mesh| {
                    let of = |f: u32| mesh.layer(MATERIAL, "").map_or(MATERIAL.plain, |s| s[f as usize]);
                    let faces = (0..mesh.face_count() as u32).filter(|f| of(*f) == i as i32 && !mesh.is_hidden(Element::Face, *f));
                    choice.become_kind(Element::Face, mesh);
                    choice.join(faces.collect::<Vec<u32>>(), Join::Replace);
                });
            }),
            Ask::New => self.add_slot(mesh, |doc| doc.add_material("Material")),
            Ask::Add(id) => self.add_slot(mesh, |_| id),
            Ask::Copy(i) => self.add_slot(mesh, |doc| {
                let from = doc.body(mesh).and_then(|b| doc.material(*b.slots.get(i)?)).cloned().unwrap_or_default();
                let new = doc.add_material(&from.name);
                if let Some(m) = doc.material_mut(new) {
                    *m = Material { id: m.id, name: std::mem::take(&mut m.name), ..from };
                }
                new
            }),
            Ask::Swap(i, id) => self.work.change("Use another material", |state| {
                if let Some(slot) = state.doc.body_mut(mesh).and_then(|b| b.slots.get_mut(i)) {
                    *slot = id;
                }
            }),
            Ask::Remove(i) => self.work.change("Remove a material", |state| state.doc.remove_slot(mesh, i)),
            Ask::Delete(id) => self.work.change("Delete a material", |state| state.doc.delete_material(id)),
        }
    }
    fn add_slot(&mut self, mesh: Id, which: impl FnOnce(&mut crate::modules::model::doc::Doc) -> Id) {
        let place = self.work.change("Add a material", |state| {
            let id = which(&mut state.doc);
            let slots = &mut state.doc.body_mut(mesh)?.slots;
            slots.push(id);
            Some(slots.len() - 1)
        });
        self.slot = place.unwrap_or(self.slot);
    }
}

fn slot_row(ui: &mut egui::Ui, material: &Material, i: usize, is_picked: bool, is_edit: bool) -> Option<Ask> {
    let row = Row::new(ui.scope_id().with("slot"), &material.name).selected(is_picked).show(ui, |ui, part| {
        if let Part::Picture = part {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
            colour::swatch(ui.painter(), rect, colour::Colour::rgba(&material.colour));
        }
    });
    let mut ask = row.row.clicked().then_some(Ask::Pick(i));
    menu::right_click(&row.row, |ui| {
        if is_edit {
            if menu::told(ui, "check", "Assign to faces", "Gives the chosen faces this material").clicked() {
                ask = Some(Ask::Assign(i));
            }
            if menu::told(ui, "select", "Select its faces", "Chooses the faces that have this material").clicked() {
                ask = Some(Ask::Select(i));
            }
            ui.separator();
        }
        if menu::told(ui, "duplicate", "Duplicate", "A new material that looks the same").clicked() {
            ask = Some(Ask::Copy(i));
        }
        if menu::told(ui, "", "Remove from this mesh", "Its faces get the material above it").clicked() {
            ask = Some(Ask::Remove(i));
        }
        if menu::told(ui, "delete", "Delete material", "Takes it out of the scene and off every mesh").clicked() {
            ask = Some(Ask::Delete(material.id));
        }
    });
    ask
}
fn settings(ui: &mut egui::Ui, m: &mut Material) {
    let number = |ui: &mut egui::Ui, label, value: &mut f32, range| docks::setting(ui, &mut Setting::Number(label, value, range));
    kit::prop_row(ui, "Name", "As the game calls it", |ui| ui.add(kit::TextEdit::singleline(&mut m.name)));
    theme::enabled_group(ui, m.sheet.is_none(), "Its sheet says this", |ui| {
        kit::prop_row(ui, "Colour", "", |ui| colour::button(ui, &mut m.colour));
        number(ui, "Roughness", &mut m.roughness, SHARE);
        number(ui, "Metal", &mut m.metal, SHARE);
    });
    kit::prop_row(ui, "Surface", "", |ui| {
        let ways = [
            (AlphaMode::Opaque, "", "Solid", "Nothing shows through"),
            (AlphaMode::Cutout, "", "Cut out", "The see-through parts of its picture are holes, as in leaves"),
            (AlphaMode::Blend, "", "Glass", "As see-through as its picture says"),
        ];
        kit::segmented_even(ui, &mut m.alpha, &ways)
    });
    theme::enabled_group(ui, m.alpha == AlphaMode::Cutout, "For a surface that is cut out", |ui| {
        number(ui, "Cut below", &mut m.cutoff, SHARE);
    });
    kit::prop_row(ui, "Glow", "The colour of its own light; black is none", |ui| colour::button(ui, &mut m.glow));
    theme::enabled_group(ui, m.glow != [0.0; 3], "Pick a colour for the glow first", |ui| {
        number(ui, "Glow strength", &mut m.glow_strength, 0.0..=MOST_GLOW);
    });
    docks::setting(ui, &mut Setting::Switch("Show both sides", &mut m.double_sided));
}
