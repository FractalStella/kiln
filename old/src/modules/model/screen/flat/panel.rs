//! The parts of the properties that belong to the UV area: the maps of the mesh, what is chosen on the map, how islands
//! are packed, and how much the map stretches.
use super::super::{Modelling, docks};
use crate::{
    gfx::gfx3d::mesh::{
        layers::Role,
        shapes::FIRST_UV,
        uv::{bounds, pack::MOST_MARGIN},
    },
    modules::model::{
        act::{
            Setting,
            uv::{Shift, UvTool},
        },
        doc::{Id, flat::uv_maps, work::State},
    },
    theme::{self, kit, size},
    ui::{
        menu,
        tree_list::{Part, Row},
    },
};
use eframe::egui;
use glam::Vec2;

/// What one point of a drag on a share of the sheet is worth, in percent.
const DRAG: f64 = 0.1;

enum Ask {
    Pick(String),
    New,
    First(String),
    Remove(String),
    /// For the map that is worked on.
    Name(String),
}

impl Modelling {
    pub(in super::super) fn flat_parts(&mut self, ui: &mut egui::Ui, mesh: Id) {
        self.island_part(ui, mesh);
        kit::Fold::new("Pack").default_open(true).show(ui, |ui| {
            docks::setting(ui, &mut Setting::Percent("Margin", &mut self.flat.pack.margin, 0.0..=MOST_MARGIN));
            docks::setting(ui, &mut Setting::Switch("Turn islands", &mut self.flat.pack.turn));
            docks::setting(ui, &mut Setting::Switch("Same detail", &mut self.flat.same_size));
            docks::note(ui, "For the next Unwrap, Auto unwrap and Pack");
        });
        if let Some((average, worst)) = self.flat.sheet().map(|sheet| sheet.stretched()) {
            kit::Fold::new("Stretch").show(ui, |ui| {
                kit::prop_row(ui, "Average", "How far faces are from their shape on the mesh", |ui| ui.label(percent(average)));
                kit::prop_row(ui, "Worst", "", |ui| ui.label(percent(worst)));
            });
        }
        self.maps_part(ui, mesh);
    }
    fn maps_part(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(body) = self.work.doc().body(id) else { return };
        let maps: Vec<String> = uv_maps(&body.mesh).into_iter().map(str::to_owned).collect();
        let now = self.work.state().uv_map(id);
        let mut ask = None;
        kit::Fold::new("UV maps").default_open(true).show(ui, |ui| {
            for (i, map) in maps.iter().enumerate() {
                let row = Row::new(ui.scope_id().with(("map", i)), map).selected(*map == now).show(ui, |ui, part| {
                    if let Part::Picture = part {
                        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                        theme::glyph(ui.painter(), "uv", rect.center(), theme::TEXT_SECONDARY);
                    }
                });
                if row.row.clicked() {
                    ask = Some(Ask::Pick(map.clone()));
                }
                menu::right_click(&row.row, |ui| {
                    let what = "The game draws pictures by the first map";
                    let first = menu::item_if(ui, i > 0, "", "Make it the first").on_hover_text(what);
                    if first.on_disabled_hover_text("It is the first already").clicked() {
                        ask = Some(Ask::First(map.clone()));
                    }
                    if menu::item(ui, "delete", "Delete map").clicked() {
                        ask = Some(Ask::Remove(map.clone()));
                    }
                });
            }
            if theme::btn(ui, "Add map").on_hover_text("A copy of this one, for another picture or for baked light").clicked() {
                ask = Some(Ask::New);
            }
            if maps.is_empty() {
                return;
            }
            let mut name = self.flat.naming.take().filter(|(of, _)| *of == id).map_or_else(|| now.clone(), |(_, name)| name);
            let field = kit::prop_row(ui, "Name", "As an export calls it", |ui| ui.add(kit::TextEdit::singleline(&mut name)));
            if field.has_focus() {
                self.flat.naming = Some((id, name));
            } else if field.lost_focus() && name.trim() != now {
                ask = Some(Ask::Name(name.trim().to_owned()));
            }
        });
        let Some(ask) = ask else { return };
        self.give_up();
        match ask {
            Ask::Pick(map) => self.work.change("Pick a UV map", |state| state.set_uv_map(id, &map)),
            Ask::New => self.work.change("Add a UV map", |state| add_map(state, id)),
            Ask::Name(name) if name.is_empty() => self.refused = Some("A UV map needs a name"),
            Ask::Name(name) if maps.contains(&name) => self.refused = Some("Another UV map has that name"),
            Ask::Name(name) => self.work.change("Rename a UV map", |state| {
                if let Some(body) = state.doc.body_mut(id) {
                    body.mesh.rename_layer(Role::Uv, &now, &name);
                }
                state.set_uv_map(id, &name);
            }),
            Ask::First(map) => self.work.change("Make a UV map the first", |state| {
                let now = state.uv_map(id);
                if let Some(body) = state.doc.body_mut(id) {
                    body.mesh.put_layer_first(Role::Uv, &map);
                }
                state.set_uv_map(id, &now);
            }),
            Ask::Remove(map) => self.work.change("Delete a UV map", |state| {
                if let Some(body) = state.doc.body_mut(id) {
                    body.mesh.remove_layer(Role::Uv, &map);
                }
            }),
        }
    }
    /// Where what is chosen lies and how large it is, in percent of the sheet.
    fn island_part(&mut self, ui: &mut egui::Ui, id: Id) {
        kit::Fold::new("On the map").default_open(true).show(ui, |ui| {
            let Some((low, high)) = self.flat.chosen_bounds() else {
                docks::note(ui, "Nothing is selected on the map");
                return;
            };
            let mut at = (low * 100.0).to_array();
            let mut wide = ((high - low) * 100.0).to_array();
            let mut changed = kit::VecRow::new("Position", &mut at).unit("%").speed(DRAG).show(ui).changed;
            changed |= kit::VecRow::new("Size", &mut wide).unit("%").speed(DRAG).show(ui).changed;
            if changed {
                let (at, wide) = (Vec2::from(at) / 100.0, Vec2::from(wide) / 100.0);
                self.change_field("Place on the map", |state| _ = place(state, id, at, wide));
            }
        });
    }
}
fn percent(share: f32) -> String {
    format!("{:.1} %", share * 100.0)
}
/// A copy of the map that is worked on, which is worked on then.
fn add_map(state: &mut State, id: Id) {
    let now = state.uv_map(id);
    let Some(body) = state.doc.body_mut(id) else { return };
    let taken: Vec<String> = uv_maps(&body.mesh).into_iter().map(str::to_owned).collect();
    let name = if taken.is_empty() {
        FIRST_UV.to_owned()
    } else {
        crate::util::text::free_name(taken.len() + 1, |n| format!("UVMap {n}"), |name| taken.iter().any(|t| t == name))
    };
    let places = body.mesh.uv_places(&now);
    body.mesh.set_uv_places(&name, &places);
    state.set_uv_map(id, &name);
}
/// Moves and stretches what is chosen so that its lower left corner is `at` and it is `wide`.
fn place(state: &mut State, id: Id, at: Vec2, wide: Vec2) -> Option<()> {
    let places = state.doc.body(id)?.mesh.uv_places(&state.uv_map(id));
    let (low, high) = bounds(state.uv_corners(id).iter().map(|c| places[*c as usize]))?;
    let size = high - low;
    // What is as thin as a line cannot be stretched wider.
    let scale = Vec2::select(size.cmpgt(Vec2::splat(1e-6)), wide / size.max(Vec2::splat(1e-6)), Vec2::ONE);
    UvTool::Move { shift: Shift { about: low, by: at - low, turn: 0.0, scale }, torn: false }.run(state).ok()
}
