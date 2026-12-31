//! The bar with the mode and the menus, the strip of tools under it, and the line at the bottom.
use super::{Area, Counted, Modelling, Tool, docks, flat::Back, hold::Held, keys, paintings::Shows, run::icon, scene::Look, snap::Snap};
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
/// In how many ways the strip of the Texture area is drawn: with all its groups, and with fewer and fewer of them.
const PAINT_FOLDS: usize = 6;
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
const UV_TOOLS: &[&[Tile]] = &[
    &[Do("seam"), Do("not_seam"), Do("auto")],
    &[Do("unwrap"), Menu("Project", "camview", keys::PROJECT), Do("uv_quads"), Do("relax")],
    &[Do("pack"), Do("straighten"), Menu("Align", "align_middle", keys::UV_ALIGN), Do("stitch"), Do("rip"), Do("pin")],
    &[Do("flip_x"), Do("same_scale"), Do("stack")],
];
/// How far the bar folds: every label; at the right that of the orientation alone, then none; then none at the left.
const BAR_FOLDS: usize = 4;
/// From here the right end has no labels, and from the next the left end has none.
pub(super) const NO_RIGHT_LABELS: usize = 2;
const STRIP_HEIGHT: f32 = size::TOOL_TILE_H + 2.0 * size::GAP_S;
/// One fact of the bottom line: a name for its place, and what it says.
pub(super) type Fact = (&'static str, String);

impl Modelling {
    pub(super) fn bar(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode();
        let pivot = Pivot::ALL.iter().find(|(pivot, _)| *pivot == self.set.pivot).map_or("", |(_, label)| label);
        let area = self.area;
        let content = (mode == Mode::Edit, area, pivot, self.set.orient.label());
        theme::tool_strip(ui, "modelling_bar", |ui| {
            theme::folding_bar(ui, "modelling_bar", content, size::BAR, BAR_FOLDS, |ui, end, fold| match end {
                theme::End::Left => self.bar_left(ui, mode, fold),
                theme::End::Right if area == Area::Uv => self.bar_flat(ui, fold),
                theme::End::Right if area == Area::Texture => self.bar_texture(ui, fold),
                theme::End::Right if area == Area::Sculpt => self.bar_sculpt(ui, fold),
                theme::End::Right => self.bar_right(ui, mode, pivot, fold),
            });
        });
    }
    fn bar_left(&mut self, ui: &mut egui::Ui, mode: Mode, fold: usize) {
        let named = |label| if fold <= NO_RIGHT_LABELS { label } else { "" };
        let mut area = self.area;
        let areas = [
            (Area::Model, "mesh", named("Model"), "Shape objects and their meshes"),
            (Area::Uv, "uv", named("UV"), "Lay the surface flat for pictures"),
            (Area::Texture, "paint3d", named("Texture"), "Paint the materials, on the model or flat"),
            (Area::Sculpt, "sculpt", named("Sculpt"), "Shape the mesh with brushes, like clay"),
        ];
        if kit::segmented_icons(ui, &mut area, &areas) {
            self.show_area(area);
        }
        if self.is_texturing() {
            return self.menus(ui, keys::TEXTURE_MENUS);
        }
        if self.is_sculpting() {
            return self.menus(ui, keys::SCULPT_MENUS);
        }
        let (glyph, name) = if mode == Mode::Object { ("cube", "Object mode") } else { ("edit", "Edit mode") };
        menu::pick(ui, glyph, named(name), false, &keys::BOTH.tip("What you work on: whole objects, or the mesh of one", "mode"), |ui| {
            for (other, label) in [(Mode::Object, "Object mode"), (Mode::Edit, "Edit mode")] {
                if menu::choice(ui, mode == other, label).clicked() && mode != other {
                    self.set_mode(other);
                }
            }
        });
        if mode == Mode::Edit && self.area == Area::Uv {
            let mut by = (self.work.selection().element(), self.flat.by_island);
            let tips = ["uv_points", "uv_edges", "uv_faces", "uv_islands"].map(|id| keys::UV.tip(keys::label(&keys::UV, id), id));
            let items = [
                ((Element::Point, false), "vertex", named("Vertex"), tips[0].as_str()),
                ((Element::Edge, false), "edge", named("Edge"), tips[1].as_str()),
                ((Element::Face, false), "face", named("Face"), tips[2].as_str()),
                ((Element::Face, true), "separate", named("Island"), tips[3].as_str()),
            ];
            if kit::segmented_icons(ui, &mut by, &items) {
                self.give_up();
                self.flat_by(by.0, by.1);
            }
        } else if mode == Mode::Edit {
            let mut kind = self.work.selection().element();
            let tips = ["points", "edges", "faces"].map(|id| keys::EDIT.tip(keys::label(&keys::EDIT, id), id));
            let items = [
                (Element::Point, "vertex", named("Vertex"), tips[0].as_str()),
                (Element::Edge, "edge", named("Edge"), tips[1].as_str()),
                (Element::Face, "face", named("Face"), tips[2].as_str()),
            ];
            if kit::segmented_icons(ui, &mut kind, &items) {
                self.give_up();
                self.set_element(kind);
            }
        }
        self.menus(ui, if self.area == Area::Uv && mode == Mode::Edit { keys::UV_MENUS } else { keys::menus(mode) });
    }
    fn menus(&mut self, ui: &mut egui::Ui, menus: &[(&str, &[keys::Line])]) {
        let area = self.area;
        for (name, lines) in menus {
            menu::named(ui, "", name, |ui| {
                self.lines(ui, lines);
                if *name == "View" {
                    menu::sub(ui, "docks", "Panels", |ui| docks::show_rows(ui, area));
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
            for (to, label) in Snap::ALL {
                menu::value(ui, &mut self.set.snap_to, to, label);
            }
        });
        menu::pick(ui, "pivot", named(pivot), false, &keys::BOTH.tip("Pivot: what things turn and grow about", "pivot"), |ui| {
            _ = self.pivot_rows(ui);
        });
        let tip = keys::BOTH.tip("Orientation: the axes that things move along", "orientation");
        let orient = if fold < NO_RIGHT_LABELS { self.set.orient.label() } else { "" };
        menu::pick(ui, "axes", orient, false, &tip, |ui| _ = self.orientation_rows(ui));
    }

    /// The right end of the bar in the UV area.
    fn bar_flat(&mut self, ui: &mut egui::Ui, fold: usize) {
        let named = |label| if fold < NO_RIGHT_LABELS { label } else { "" };
        let backs = Back::ALL.map(|(back, glyph, label, tip)| (back, glyph, named(label), tip));
        kit::segmented_icons(ui, &mut self.flat.back, &backs);
        let mut is_same = !self.work.selection().flat.is_apart;
        if theme::icon_toggle(ui, &mut is_same, "linked", "Same selection on the map and in the 3D view").clicked() {
            self.give_up();
            self.work.change("Select", |state| state.set_uv_apart(!is_same));
        }
        theme::icon_toggle(ui, &mut self.set.snap, "snap", &keys::BOTH.tip("Snapping: to 1/64 of the sheet, 5° and 0.1", "snap"));
        let tip = keys::BOTH.tip("X-ray: see and pick through the surface", "xray");
        theme::icon_toggle(ui, &mut self.view.options.xray, "opacity", &tip);
    }

    /// The right end of the bar in the Texture area.
    fn bar_texture(&mut self, ui: &mut egui::Ui, fold: usize) {
        let named = |label| if fold < NO_RIGHT_LABELS { label } else { "" };
        let looks = Look::PAINTED.map(|(look, glyph, label, tip)| (look, glyph, named(label), tip));
        let why = "One map shows alone, without light: pick All to light it";
        theme::enabled_group(ui, self.shown_maps() == Shows::All, why, |ui| kit::segmented_icons(ui, &mut self.view.look, &looks));
        self.pick_maps(ui, fold > 0);
        self.pick_only(ui, fold >= NO_RIGHT_LABELS);
        theme::icon_toggle(ui, &mut self.texture.shows_lines, "wire", "Lines of the UV map over the flat picture");
        let tip = keys::TEXTURE.tip("Paint both sides: a stroke shows mirrored on X of the selected object", "paint_mirror");
        let mut is_on = self.texture.mirror;
        if theme::icon_toggle(ui, &mut is_on, "mirror", &tip).changed() {
            self.run_named("paint_mirror");
        }
    }

    /// The tools, each with its name.
    pub(super) fn strip(&mut self, ui: &mut egui::Ui) {
        if self.is_texturing() {
            theme::tool_strip(ui, "modelling_strip", |ui| {
                theme::folding_bar(ui, "modelling_paint_strip", (), STRIP_HEIGHT, PAINT_FOLDS, |ui, end, fold| match end {
                    theme::End::Left => self.paint_tiles(ui, fold.saturating_sub(1)),
                    theme::End::Right => self.paint_colours(ui, fold == 0),
                });
            });
            return;
        }
        if self.is_sculpting() {
            // What the button for all brushes says makes it wider.
            let content = (self.sculpt.does, "sculpt");
            theme::tool_strip(ui, "modelling_strip", |ui| {
                theme::folding_bar(ui, "modelling_sculpt_strip", content, STRIP_HEIGHT, super::sculpt::FOLDS, |ui, end, fold| {
                    if matches!(end, theme::End::Left) {
                        self.sculpt_tiles(ui, fold);
                    }
                });
            });
            return;
        }
        let mode = self.mode();
        let (tools, content) = match mode {
            Mode::Edit if self.area == Area::Uv => (UV_TOOLS, "uv"),
            Mode::Edit => (EDIT_TOOLS, "edit"),
            Mode::Object => (OBJECT_TOOLS, "object"),
        };
        theme::tool_strip(ui, "modelling_strip", |ui| {
            theme::folding_bar(ui, "modelling_strip", content, STRIP_HEIGHT, tools.len() + 1, |ui, end, fold| match end {
                theme::End::Left => {
                    self.mouse_tools(ui);
                    let (shown, folded) = tools.split_at(tools.len() - fold);
                    for group in shown {
                        ui.separator();
                        group.iter().for_each(|tile| self.tile(ui, mode, tile));
                    }
                    ui.separator();
                    menu::icon(ui, "search", "All tools", |ui| self.all_tools(ui));
                    if !folded.is_empty() {
                        menu::icon(ui, "menu", "More tools", |ui| self.folded_tiles(ui, folded));
                    }
                }
                // Nothing is added to a map.
                theme::End::Right if content == "uv" => {}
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
    /// Everything that can be done now, to find by its name.
    fn all_tools(&mut self, ui: &mut egui::Ui) {
        let is_flat = self.area == Area::Uv && self.mode() == Mode::Edit;
        let lists = if is_flat { keys::IN_UV_AREA } else { keys::lists(self.mode()) };
        let mut taken = std::collections::HashSet::new();
        // What starts from the thing under the mouse cannot start in a menu.
        let actions = lists.iter().flat_map(|list| list.actions().map(move |a| (*list, a)));
        let tools: Vec<_> = actions.filter(|(_, a)| a.in_palette && taken.insert(a.id)).collect();
        let names: Vec<&str> = tools.iter().map(|(_, a)| a.label).collect();
        let row = |ui: &mut egui::Ui, i: usize| menu::item(ui, icon(tools[i].1.id), &tools[i].0.row(names[i], tools[i].1.id));
        if let Some(menu::Found::Row(i)) = menu::find(ui, "Find a tool", "", &names, row) {
            ui.close();
            self.run_named(tools[i].1.id);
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
                let now = match mode {
                    _ if self.is_texturing() => "Texture",
                    _ if self.is_sculpting() => "Sculpt",
                    Mode::Object => "Object mode",
                    Mode::Edit => "Edit mode",
                };
                theme::fact(ui, "mode", now);
                if let Some(words) = self.held_words() {
                    theme::message(ui, &words, theme::TEXT);
                } else if let Some(why) = self.refused {
                    theme::message(ui, why, theme::WARNING);
                } else if let Some(words) = self.decal_words() {
                    theme::message(ui, &words, theme::TEXT);
                } else if let Some(words) = self.importing.words(ui.ctx()) {
                    theme::message(ui, &words, theme::TEXT);
                } else if let Some(words) = self.sculpt_words(ui.ctx()) {
                    theme::message(ui, &words, theme::TEXT);
                } else {
                    let is_flat = self.area == Area::Uv;
                    let hint = match self.area {
                        _ if self.has_decal_handles() => keys::decal_hint(),
                        Area::Texture => keys::texture_hint(),
                        Area::Sculpt => keys::sculpt_hint(),
                        Area::Model | Area::Uv => keys::hint(mode, is_flat),
                    };
                    theme::hint(ui, &hint);
                }
            },
            |ui| {
                if let Some(facts) = self.flat_facts().or_else(|| self.paint_facts()).or_else(|| self.sculpt_facts()) {
                    for (name, fact) in &facts {
                        theme::fact(ui, name, fact);
                    }
                    return;
                }
                for (name, fact) in self.counted.iter().flat_map(|(.., facts)| facts) {
                    theme::fact(ui, name, fact);
                }
            },
        );
    }
    /// What to know about the map, while it shows; from the end of the bottom line.
    fn flat_facts(&self) -> Option<Vec<Fact>> {
        let report = &self.flat.sheet().filter(|_| self.area == Area::Uv)?.report;
        let or_none = |n: usize| if n == 0 { "none".to_owned() } else { pl(format!("{n} face(s)")) };
        Some(vec![
            ("Outside", format!("Outside {}", or_none(report.outside.len()))),
            ("Overlaps", format!("Overlaps {}", or_none(report.overlapping.len()))),
            ("Used", format!("Sheet used {:.0} %", report.used * 100.0)),
            ("Islands", format!("Islands {}", report.islands)),
        ])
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
        let shown = doc.objects().iter().filter(|o| state.is_shown(o.id));
        let all = shown.filter_map(|o| self.view.results.body_of(doc, o.id));
        let total: usize = all.map(|b| triangles(&b.mesh)).sum();
        let chosen = pl(format!("{} of {} object(s)", selection.objects().len(), doc.objects().len()));
        vec![("Triangles", pl(format!("{total} triangle(s)"))), ("Objects", chosen)]
    }
}

fn triangles(mesh: &Mesh) -> usize {
    (0..count(Element::Face, mesh)).map(|f| mesh.face(f).len().saturating_sub(2)).sum()
}
