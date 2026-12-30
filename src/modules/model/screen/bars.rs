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
    modules::model::{act::transform::Pivot, doc::work::Mode},
    theme::{self, kit, size},
    ui::menu,
    util::text::pl,
};
use eframe::egui;

/// What the strip holds after the tools for the mouse: an action, or a menu of actions.
enum Tile {
    Do(&'static str),
    Menu(&'static str, &'static str, &'static [keys::Line]),
}
use Tile::{Do, Menu};
/// In groups; in a narrow window the last ones go into a menu.
const EDIT_TOOLS: &[&[Tile]] = &[
    &[Do("extrude"), Do("inset"), Do("bevel"), Do("loop_cut"), Do("knife")],
    &[Do("slide"), Do("bridge"), Do("subdivide"), Do("fill"), Do("split")],
    &[Do("merge"), Do("dissolve"), Do("crease"), Do("smooth")],
];
const OBJECT_TOOLS: &[&[Tile]] = &[
    &[Do("duplicate"), Do("link_copy"), Do("join")],
    &[Do("parent"), Do("drop"), Do("delete")],
    &[Menu("Origin", "pivot", keys::ORIGIN), Menu("Align", "align_middle", keys::ALIGN)],
];
/// How far the bar folds: every label, that of the orientation alone, or none.
const BAR_FOLDS: usize = 3;
const STRIP_HEIGHT: f32 = size::TOOL_TILE_H + 2.0 * size::GAP_S;
/// One fact of the bottom line: a name for its place, and what it says.
pub(super) type Fact = (&'static str, String);

impl Modelling {
    pub(super) fn bar(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode();
        let pivot = Pivot::ALL.iter().find(|(pivot, _)| *pivot == self.set.pivot).map_or("", |(_, label)| label);
        let content = (mode == Mode::Edit, pivot, self.set.orient.label());
        theme::tool_strip(ui, "modelling_bar", |ui| {
            theme::folding_bar(ui, "modelling_bar", content, size::BAR, BAR_FOLDS, |ui, end, fold| match end {
                theme::End::Left => self.bar_left(ui, mode),
                theme::End::Right => self.bar_right(ui, mode, pivot, fold),
            });
        });
    }
    fn bar_left(&mut self, ui: &mut egui::Ui, mode: Mode) {
        let (glyph, name) = if mode == Mode::Object { ("cube", "Object mode") } else { ("edit", "Edit mode") };
        menu::pick(ui, glyph, name, false, &keys::BOTH.tip("What you work on: whole objects, or the mesh of one", "mode"), |ui| {
            for (other, label) in [(Mode::Object, "Object mode"), (Mode::Edit, "Edit mode")] {
                if menu::choice(ui, mode == other, label).clicked() && mode != other {
                    self.set_mode(other);
                }
            }
        });
        if mode == Mode::Edit {
            let mut kind = self.work.selection().element();
            let tips = ["points", "edges", "faces"].map(|id| keys::EDIT.tip(keys::label(&keys::EDIT, id), id));
            let items = [
                (Element::Point, "vertex", "Vertex", tips[0].as_str()),
                (Element::Edge, "edge", "Edge", tips[1].as_str()),
                (Element::Face, "face", "Face", tips[2].as_str()),
            ];
            if kit::segmented_icons(ui, &mut kind, &items) {
                self.give_up();
                self.set_element(kind);
            }
        }
        for (name, lines) in keys::menus(mode) {
            menu::named(ui, "", name, |ui| {
                self.lines(ui, lines);
                if *name == "View" {
                    menu::sub(ui, "docks", "Panels", docks::show_rows);
                }
            });
        }
    }
    /// Laid out from the end.
    fn bar_right(&mut self, ui: &mut egui::Ui, mode: Mode, pivot: &str, fold: usize) {
        let named = |label| if fold == 0 { label } else { "" };
        let tips = Look::ALL.map(|(_, label, tip)| keys::BOTH.tip(&format!("{label}: {tip}"), "look"));
        let looks = [
            (Look::Wire, "wire", "", tips[0].as_str()),
            (Look::Solid, "cube", "", tips[1].as_str()),
            (Look::Material, "swatches", "", tips[2].as_str()),
            (Look::Lit, "light", "", tips[3].as_str()),
        ];
        kit::segmented_icons(ui, &mut self.view.look, &looks);
        let tip = keys::BOTH.tip("X-ray: see and pick through the surface", "xray");
        theme::icon_toggle(ui, &mut self.view.options.xray, "opacity", &tip);
        menu::pick(ui, "layers", named("Overlays"), false, "What the view shows besides the scene", |ui| {
            menu::check(ui, &mut self.view.options.grid, "Grid");
            menu::check(ui, &mut self.view.options.wire, "Edges of every mesh");
            menu::check(ui, &mut self.view.options.helpers, "Empties");
        });
        theme::enabled_group(ui, mode == Mode::Edit, "Soft falloff works in Edit mode", |ui| {
            let tip = keys::BOTH.tip("Soft falloff: points near the chosen ones go along", "soft");
            menu::pick(ui, "radial", named("Falloff"), self.set.soft, &tip, |ui| self.falloff_rows(ui));
        });
        menu::pick(ui, "snap", named("Snap"), self.set.snap, &keys::BOTH.tip("Snapping", "snap"), |ui| {
            menu::check(ui, &mut self.set.snap, &keys::BOTH.row("Snap", "snap"));
            ui.separator();
            menu::value(ui, &mut self.set.snap_to, Snap::Steps, "In steps: 0.1 m, 5°, 0.1");
            menu::value(ui, &mut self.set.snap_to, Snap::Points, "To vertices");
        });
        menu::pick(ui, "pivot", named(pivot), false, &keys::BOTH.tip("Pivot: what things turn and grow about", "pivot"), |ui| {
            _ = self.pivot_rows(ui);
        });
        let tip = keys::BOTH.tip("Orientation: the axes that things move along", "orientation");
        let orient = if fold < BAR_FOLDS - 1 { self.set.orient.label() } else { "" };
        menu::pick(ui, "axes", orient, false, &tip, |ui| _ = self.orientation_rows(ui));
    }

    /// The tools, each with its name.
    pub(super) fn strip(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode();
        let tools = if mode == Mode::Edit { EDIT_TOOLS } else { OBJECT_TOOLS };
        theme::tool_strip(ui, "modelling_strip", |ui| {
            theme::folding_bar(ui, "modelling_strip", mode == Mode::Edit, STRIP_HEIGHT, tools.len() + 1, |ui, end, fold| match end {
                theme::End::Left => {
                    self.mouse_tools(ui);
                    let (shown, folded) = tools.split_at(tools.len() - fold);
                    for group in shown {
                        ui.separator();
                        group.iter().for_each(|tile| self.tile(ui, mode, tile));
                    }
                    if !folded.is_empty() {
                        ui.separator();
                        menu::icon(ui, "menu", "More tools", |ui| self.folded_tiles(ui, folded));
                    }
                }
                theme::End::Right => {
                    let (name, lines) = if mode == Mode::Object { ("Add object", keys::ADD_OBJECT) } else { ("Add shape", keys::ADD) };
                    menu::pick(ui, "plus", name, false, &keys::BOTH.tip("Goes to the 3D cursor", "add"), |ui| _ = self.lines(ui, lines));
                }
            });
        });
    }
    /// What a click or a drag in the view does.
    fn mouse_tools(&mut self, ui: &mut egui::Ui) {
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
    }
    fn tile(&mut self, ui: &mut egui::Ui, mode: Mode, tile: &Tile) {
        match tile {
            Do(id) => {
                let Some(list) = keys::list_of(mode, id) else { return };
                if theme::tool_tile(ui, icon(id), keys::label(list, id), self.does(id), &list.label(id), "").clicked() {
                    self.run_named(id);
                }
            }
            Menu(name, glyph, lines) => {
                let button = theme::tool_tile(ui, glyph, name, false, "", "");
                menu::card(ui, &button, |ui| self.lines(ui, lines));
            }
        }
    }
    /// The groups that the strip has no room for, as rows of a menu.
    fn folded_tiles(&mut self, ui: &mut egui::Ui, groups: &[&[Tile]]) {
        for (i, group) in groups.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            for tile in *group {
                match tile {
                    Do(id) => _ = self.line(ui, id),
                    Menu(name, glyph, lines) => _ = menu::sub(ui, glyph, name, |ui| self.lines(ui, lines)),
                }
            }
        }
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
        let mode = self.mode();
        // Counting what is chosen walks the whole mesh, so only when it changed; what is held shows the old numbers.
        let state = self.work.state();
        let same = |(revision, selection, _): &Counted| *revision == state.revision() && *selection == state.selection;
        if !self.work.is_going_on() && !self.counted.as_ref().is_some_and(same) {
            self.view.finish(state);
            self.counted = Some((state.revision(), state.selection.clone(), self.counts()));
        }
        if !theme::message_fresh(ui, "modelling", self.refused.unwrap_or_default()) {
            self.refused = None;
        }
        theme::status_bar(
            ui,
            "modelling_status",
            |ui| {
                theme::fact(ui, "mode", if mode == Mode::Object { "Object mode" } else { "Edit mode" });
                match (self.held_words(), self.refused) {
                    (Some(words), _) => theme::message(ui, &words, theme::TEXT),
                    (None, Some(why)) => theme::message(ui, why, theme::WARNING),
                    _ => theme::hint(ui, &keys::hint(mode)),
                };
            },
            |ui| {
                for (name, fact) in self.counted.iter().flat_map(|(.., facts)| facts) {
                    theme::fact(ui, name, fact);
                }
            },
        );
    }
    /// How many triangles there are, and how much is chosen of how much; from the end of the bottom line.
    fn counts(&self) -> Vec<Fact> {
        let state = self.work.state();
        let (doc, selection) = (&state.doc, &state.selection);
        if let Some((_, id)) = state.edited()
            && let Some(body) = doc.body(id)
        {
            let choice = state.choice(id);
            let mesh = &body.mesh;
            let of = |name, kind| {
                let some = choice.map_or(0, |c| match kind {
                    Element::Point => c.points(mesh).len(),
                    Element::Edge => c.edges(mesh).len(),
                    Element::Face => c.faces(mesh).len(),
                });
                (name, format!("{name} {some}/{}", count(kind, mesh)))
            };
            let all = ("Triangles", pl(format!("{} triangle(s)", triangles(mesh))));
            return vec![all, of("Faces", Element::Face), of("Edges", Element::Edge), of("Vertices", Element::Point)];
        }
        let all = doc.objects().iter().filter(|o| doc.is_shown(o.id)).filter_map(|o| self.view.results.body_of(doc, o.id));
        let total: usize = all.map(|b| triangles(&b.mesh)).sum();
        let chosen = pl(format!("{} of {} object(s)", selection.objects().len(), doc.objects().len()));
        vec![("Triangles", pl(format!("{total} triangle(s)"))), ("Objects", chosen)]
    }
}

fn triangles(mesh: &Mesh) -> usize {
    (0..count(Element::Face, mesh)).map(|f| mesh.face(f).len().saturating_sub(2)).sum()
}
