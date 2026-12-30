//! The bar with the mode and the menus, the strip of tools under it, and the line at the bottom.
use super::{Counted, Modelling, Snap, Tool, docks, hold::Held, keys, run::icon, scene::Look};
use crate::{
    gfx::gfx3d::{
        GizmoMode,
        mesh::{
            Mesh,
            choice::{Element, count},
        },
    },
    modules::model::doc::work::Mode,
    theme::{self, kit, size},
    ui::menu,
    util::text::pl,
};
use eframe::egui;

/// The tools of the strip that begin something at once, in groups.
const EDIT_TOOLS: [&[&str]; 2] =
    [&["extrude", "inset", "bevel", "loop_cut", "knife"], &["slide", "bridge", "subdivide", "merge", "dissolve"]];
const OBJECT_TOOLS: [&[&str]; 2] = [&["duplicate", "link_copy", "join"], &["parent", "drop", "delete"]];

impl Modelling {
    pub(super) fn bar(&mut self, ui: &mut egui::Ui) {
        let (mode, state) = (self.mode(), std::cell::RefCell::new(self));
        theme::module_bar(
            ui,
            "modelling_bar",
            |ui| {
                let me = &mut *state.borrow_mut();
                let (glyph, name) = if mode == Mode::Object { ("cube", "Object mode") } else { ("mesh", "Edit mode") };
                menu::pick(ui, glyph, name, false, &keys::BOTH.tip("What you work on: whole objects, or the mesh of one", "mode"), |ui| {
                    for (other, label) in [(Mode::Object, "Object mode"), (Mode::Edit, "Edit mode")] {
                        if menu::choice(ui, mode == other, label).clicked() && mode != other {
                            me.set_mode(other);
                        }
                    }
                });
                if mode == Mode::Edit {
                    let mut kind = me.work.selection().element();
                    let tips = ["points", "edges", "faces"].map(|id| keys::EDIT.tip(keys::EDIT.find(id).map_or("", |a| a.label), id));
                    let items = [
                        (Element::Point, "vertex", "Vertex", tips[0].as_str()),
                        (Element::Edge, "edge", "Edge", tips[1].as_str()),
                        (Element::Face, "face", "Face", tips[2].as_str()),
                    ];
                    if kit::segmented_icons(ui, &mut kind, &items) {
                        me.give_up();
                        me.set_element(kind);
                    }
                }
                for (name, lines) in keys::menus(mode) {
                    menu::named(ui, "", name, |ui| {
                        me.lines(ui, lines);
                        if *name == "View" {
                            menu::sub(ui, "docks", "Panels", docks::show_rows);
                        }
                    });
                }
            },
            |ui| {
                let me = &mut *state.borrow_mut();
                let tips = Look::ALL.map(|(_, label, tip)| keys::BOTH.tip(&format!("{label}: {tip}"), "look"));
                let looks = [
                    (Look::Wire, "wire", "", tips[0].as_str()),
                    (Look::Solid, "cube", "", tips[1].as_str()),
                    (Look::Material, "swatches", "", tips[2].as_str()),
                    (Look::Lit, "light", "", tips[3].as_str()),
                ];
                kit::segmented_icons(ui, &mut me.view.look, &looks);
                theme::icon_toggle(
                    ui,
                    &mut me.view.options.xray,
                    "opacity",
                    &keys::BOTH.tip("X-ray: see and pick through the surface", "xray"),
                );
                menu::pick(ui, "layers", "", false, "What the view shows besides the scene", |ui| {
                    menu::check(ui, &mut me.view.options.grid, "Grid");
                    menu::check(ui, &mut me.view.options.wire, "Edges of every mesh");
                    menu::check(ui, &mut me.view.options.helpers, "Empties");
                });
                theme::enabled_group(ui, mode == Mode::Edit, "Soft falloff works in Edit mode", |ui| {
                    let tip = keys::BOTH.tip("Soft falloff: points near the chosen ones go along", "soft");
                    menu::pick(ui, "radial", "", me.set.soft, &tip, |ui| me.falloff_rows(ui));
                });
                let tip = keys::BOTH.tip("Snapping", "snap");
                menu::pick(ui, "snap", "", me.set.snap, &tip, |ui| {
                    menu::check(ui, &mut me.set.snap, &keys::BOTH.row("Snap", "snap"));
                    ui.separator();
                    menu::value(ui, &mut me.set.snap_to, Snap::Steps, "In steps: 0.1 m, 5°, 0.1");
                    menu::value(ui, &mut me.set.snap_to, Snap::Points, "To vertices");
                });
                menu::pick(ui, "pivot", "", false, &keys::BOTH.tip("Pivot: what things turn and grow about", "pivot"), |ui| {
                    _ = me.pivot_rows(ui);
                });
                let tip = keys::BOTH.tip("Orientation: the axes that things move along", "orientation");
                menu::pick(ui, "axes", me.set.orient.label(), false, &tip, |ui| _ = me.orientation_rows(ui));
            },
        );
    }

    /// The tools, each with its name.
    pub(super) fn strip(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode();
        let tools: [&[&str]; 2] = if mode == Mode::Edit { EDIT_TOOLS } else { OBJECT_TOOLS };
        theme::tool_strip(ui, "modelling_strip", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                for (tool, glyph, name, key) in [
                    (Tool::Select, "select", "Select", ""),
                    (Tool::Cursor, "center", "3D cursor", ""),
                    (Tool::Handles(GizmoMode::Translate), "move", "Move", "move"),
                    (Tool::Handles(GizmoMode::Rotate), "rotate", "Rotate", "rotate"),
                    (Tool::Handles(GizmoMode::Scale), "scale", "Scale", "scale"),
                ] {
                    let tip = match tool {
                        Tool::Select => "Click to select, drag for a box",
                        Tool::Cursor => "Puts the 3D cursor where you click: new shapes go there",
                        Tool::Handles(_) => "Shows handles to drag; the key does it without them",
                    };
                    if theme::tool_tile(ui, glyph, name, self.tool == tool, &keys::BOTH.label(key), tip).clicked() {
                        self.give_up();
                        self.tool = tool;
                    }
                }
                for group in tools {
                    ui.separator();
                    for id in group {
                        let Some(list) = keys::list_of(mode, id) else { continue };
                        let name = list.find(id).map_or("", |a| a.label);
                        if theme::tool_tile(ui, strip_icon(id), name, self.does(id), &list.label(id), "").clicked() {
                            self.run_named(id);
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let tip = keys::BOTH.tip("Add a shape at the 3D cursor", "add");
                    menu::pick(ui, "plus", "Add", false, &tip, |ui| {
                        self.lines(ui, if mode == Mode::Object { keys::ADD_OBJECT } else { keys::ADD });
                    });
                });
            });
        });
    }
    /// Whether a tool of the strip goes on now.
    fn does(&self, id: &str) -> bool {
        use crate::modules::model::act::{Action, mesh::MeshTool};
        let Some(held) = &self.held else { return false };
        match &held.what {
            Held::Pull { pull, .. } => match &pull.tool {
                MeshTool::Inset { .. } => id == "inset",
                MeshTool::Bevel { .. } => id == "bevel",
                MeshTool::Slide { .. } => id == "slide",
                MeshTool::LoopCut { .. } => id == "loop_cut",
                _ => false,
            },
            Held::Move { moves: super::held::Moves::Made(Action::Mesh(MeshTool::Extrude { .. })), .. } => id == "extrude",
            Held::LoopAim { .. } => id == "loop_cut",
            Held::Knife(_) => id == "knife",
            _ => false,
        }
    }

    pub(super) fn status(&mut self, ui: &mut egui::Ui) {
        let mode = if self.mode() == Mode::Object { "Object mode" } else { "Edit mode" };
        // Counting what is chosen walks the whole mesh, so only when it changed; what is held shows the old numbers.
        let state = self.work.state();
        let same = |(revision, selection, _): &Counted| *revision == state.revision() && *selection == state.selection;
        if !self.work.is_going_on() && !self.counted.as_ref().is_some_and(same) {
            self.view.finish(state);
            self.counted = Some((state.revision(), state.selection.clone(), self.counts()));
        }
        let (chosen, triangles) = self.counted.as_ref().map(|(.., words)| words.clone()).unwrap_or_default();
        theme::status_bar(
            ui,
            "modelling_status",
            |ui| {
                theme::fact(ui, "mode", mode);
                match (self.held_words(), self.refused) {
                    (Some(words), _) => theme::message(ui, &words, theme::TEXT),
                    (None, Some(why)) => theme::message(ui, why, theme::WARNING),
                    _ => theme::hint(ui, "G moves, R rotates, S scales   Tab changes the mode   F1 lists every key"),
                };
            },
            |ui| {
                theme::fact(ui, "triangles", triangles);
                theme::fact(ui, "chosen", chosen);
            },
        );
    }
    /// How much is chosen of how much, and how many triangles there are.
    fn counts(&self) -> (String, String) {
        let state = self.work.state();
        let (doc, selection) = (&state.doc, &state.selection);
        if let Some((_, id)) = state.edited()
            && let Some(body) = doc.body(id)
        {
            let choice = state.choice(id);
            let mesh = &body.mesh;
            let of = |kind| {
                let some = choice.map_or(0, |c| match kind {
                    Element::Point => c.points(mesh).len(),
                    Element::Edge => c.edges(mesh).len(),
                    Element::Face => c.faces(mesh).len(),
                });
                format!("{some}/{}", count(kind, mesh))
            };
            let chosen = format!("Vertices {}   Edges {}   Faces {}", of(Element::Point), of(Element::Edge), of(Element::Face));
            return (chosen, pl(format!("{} triangle(s)", triangles(mesh))));
        }
        let all = doc.objects().iter().filter(|o| doc.is_shown(o.id)).filter_map(|o| {
            let own = doc.body(doc.mesh_of(o.id)?);
            self.view.results.of(o.id).map(|r| &r.body).or(own)
        });
        let total: usize = all.map(|b| triangles(&b.mesh)).sum();
        (pl(format!("{} of {} object(s)", selection.objects().len(), doc.objects().len())), pl(format!("{total} triangle(s)")))
    }
}

fn triangles(mesh: &Mesh) -> usize {
    (0..count(Element::Face, mesh)).map(|f| mesh.face(f).len().saturating_sub(2)).sum()
}
fn strip_icon(id: &str) -> &'static str {
    match id {
        "slide" => "distribute_across",
        "bridge" => "connector",
        "dissolve" => "eraser",
        "join" => "group",
        "parent" => "fork",
        "drop" => "align_bottom",
        id => icon(id),
    }
}
