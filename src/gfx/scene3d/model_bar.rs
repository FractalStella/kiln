//! Model's bar (mode, how things move, the view), its row of tool options and its rows of the ☰ menu. The tool column,
//! the mode choice, the camera and the Show menu are Level's too; the rest of Level's is in `level_bar.rs`.
use super::model_keys::{Cmd, MenuKind, entries};
use super::model_ops::{Pivot, SnapTo};
use super::*;
use crate::theme::{self, size};
use crate::ui::menu;

/// The name the tool column's width is kept under.
pub(super) fn rail_id(kind: Kind) -> &'static str {
    match kind {
        Kind::Model => "model_tools",
        Kind::Level => "level_tools",
    }
}

/// The bar's width from which its choices and tools show their words beside their icons.
pub(super) const ROOMY: f32 = 1360.0;

/// A tool of the column: its key and what it does. Its name and icon are the tool's own.
pub(super) type RailTool = (Tool, &'static str, &'static str);

const OBJECT_TOOLS: [&[RailTool]; 4] = [
    &[
        (Tool::Block, "", "Drag on the grid or a surface to draw a box"),
        (Tool::Hole, "", "Pick a shape, drag on a surface to size it, Enter cuts"),
        (Tool::Mirror, "Ctrl+M", "Flip a mesh, or copy one side onto the other"),
        (Tool::Curve, "Tab", "Edit the points of a curve (Add > Curve makes one)"),
        (Tool::Brush, "", "Sculpt with 23 brushes: build up clay, crease, grab, pull out limbs, mask"),
    ],
    &[
        (Tool::TexPaint, "", "Click faces to apply the active texture"),
        (Tool::ModelPaint, "", "Paint directly on the model's texture"),
        (Tool::VPaint, "", "Paint colours onto vertices"),
    ],
    &[
        (Tool::Bone, "", "Drag to draw a bone chain"),
        (Tool::Pose, "", "Rotate bones to test the skin"),
        (Tool::Weights, "", "Paint which bones move which parts of a mesh"),
    ],
    &[
        (Tool::Light, "", "Click to place a light for previews and renders"),
        (Tool::Camera, "", "Click to place a camera"),
        (Tool::Measure, "", "Click two points to see the distance"),
        (Tool::Annotate, "", "Sketch notes on the model"),
    ],
];
/// Extrude and Inset stand in the bar, as in the accepted picture.
const EDIT_TOOLS: [&[RailTool]; 2] = [
    &[
        (Tool::Bevel, "Ctrl+B", "Press an edge and drag to round it off"),
        (Tool::LoopCut, "Ctrl+R", "Hover an edge to preview a ring of cuts, click to cut"),
        (Tool::Knife, "K", "Click points on edges, Enter slices the faces"),
        (Tool::Subdivide, "", "Click a face to split it, or round the whole mesh"),
    ],
    &[
        (Tool::Merge, "M", "Drag a vertex onto another to fuse them"),
        (Tool::Separate, "P", "Click a part to make it its own object"),
        (Tool::Linked, "L over a part", "Click a part to select everything connected to it"),
    ],
];
const GIZMOS: [(GizmoMode, &str, &str); 3] =
    [(GizmoMode::Translate, "move", "Move"), (GizmoMode::Rotate, "rotate", "Rotate"), (GizmoMode::Scale, "scale", "Scale")];

/// Workspaces by their number in `BuildTab::workspace`. Animation (6) is the bar's Animate.
const WORKSPACES: [(u8, &str); 7] =
    [(0, "Modelling"), (1, "Sculpting"), (2, "UV editing"), (3, "Texture painting"), (4, "Materials"), (5, "Rigging"), (7, "Rendering")];

/// What a bar has room for of a snap target; the menu has the whole name.
fn snap_label(to: SnapTo, grid: f32) -> String {
    match to {
        SnapTo::Increment => format!("{grid} m"),
        SnapTo::EdgeMiddle | SnapTo::EdgePerp => SnapTo::Edge.label().to_string(),
        other => other.label().to_string(),
    }
}

impl BuildTab {
    /// The mesh Edit takes when nothing is picked: the only one that can be edited.
    fn only_mesh(&self, scene: &BuildScene) -> Option<ObjId> {
        if !self.sel.objs.is_empty() {
            return None;
        }
        let shown = scene.effective_visible();
        let mut meshes = scene.objects.iter().enumerate().filter(|(i, o)| {
            let own_shape = o.curve.is_none() && o.text.is_none() && o.fog.is_none() && !o.mesh.verts.is_empty();
            shown[*i] && o.is_mesh() && own_shape && !o.locked && !o.reference && !o.cutter
        });
        let first = meshes.next()?.1.id;
        meshes.next().is_none().then_some(first)
    }

    fn mesh_picked(&self, scene: &BuildScene) -> bool {
        self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| o.is_mesh())
    }

    pub(super) fn pick_only_mesh(&mut self, scene: &BuildScene) {
        if let Some(id) = self.only_mesh(scene) {
            self.sel.set_objs(vec![id], scene);
        }
    }

    /// The bar's Object and Edit. Keeps the tool when it works in the new mode.
    pub(super) fn set_editing(&mut self, scene: &BuildScene, edit: bool) {
        if self.kind == Kind::Model && self.curve_target(scene).is_some() {
            self.set_tool(if edit { Tool::Curve } else { Tool::Select });
            return;
        }
        let mode = if !edit {
            if self.sel.mode != Mode::Object {
                self.last_edit_mode = self.sel.mode;
            }
            Mode::Object
        } else if self.last_edit_mode == Mode::Object {
            Mode::Face
        } else {
            self.last_edit_mode
        };
        self.switch_mode(scene, mode);
    }

    fn switch_mode(&mut self, scene: &BuildScene, mode: Mode) {
        if !self.tool.modes().contains(&mode) {
            self.set_tool(Tool::Select);
        }
        self.set_mode(scene, mode);
    }

    pub(super) fn model_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let roomy = ui.available_width() >= ROOMY;
        {
            let me = std::cell::RefCell::new((&mut *self, &mut *scene, &mut *cx));
            let left = |ui: &mut egui::Ui| {
                let (this, scene, cx) = &mut *me.borrow_mut();
                this.mode_switch(ui, scene);
                this.bar_modes(ui, scene, roomy);
                ui.separator();
                this.bar_moving(ui, scene, roomy);
                if this.editing() {
                    ui.separator();
                    this.bar_shaping(ui, scene, cx, roomy);
                }
            };
            // Laid out from the end.
            let right = |ui: &mut egui::Ui| {
                let (this, scene, _) = &mut *me.borrow_mut();
                menu::pick(ui, "", "Show", false, "What is drawn over the model", |ui| this.show_menu(ui, scene));
                let look = render::SHADINGS.iter().find(|s| s.0 == this.view.shading).map_or("Lit", |s| s.2);
                menu::pick(ui, "", look, false, "Shading, light and filters", |ui| {
                    ui.set_min_width(size::CARD_W);
                    render::look_ui(ui, "build", &mut this.view, render::ViewUi { game: true, xray: true, shading: true });
                });
                let view = if this.quad {
                    "Four views"
                } else if this.cam.view == ViewName::Persp && this.cam.flat {
                    "Orthographic"
                } else {
                    this.cam.view.label()
                };
                menu::pick(ui, "", view, false, "Where the view looks from", |ui| this.camera_menu(ui, scene));
            };
            theme::module_bar(ui, "model", left, right);
        }
        if self.view.filter_animates() {
            ui.ctx().request_repaint();
        }
        self.poll_files(ui, scene, cx);
    }

    pub(super) fn bar_modes(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, roomy: bool) {
        let mut edit = self.editing() || self.tool == Tool::Curve;
        let can = edit || self.mesh_picked(scene) || self.only_mesh(scene).is_some();
        let changed = theme::enabled_group(ui, can, "Select the mesh to edit first", |ui| {
            theme::segmented(
                ui,
                &mut edit,
                &[
                    (false, "Object", "Work on whole objects (Tab)"),
                    (true, "Edit", "Work on the points, edges and faces of the selected mesh (Tab)"),
                ],
            )
        })
        .inner;
        if changed {
            self.set_editing(scene, edit);
        }
        if !self.editing() {
            return;
        }
        let word = |w: &'static str| if roomy { w } else { "" };
        let mut mode = self.sel.mode;
        let parts = [
            (Mode::Vertex, "vertex", word("Points"), "Pick points (1)"),
            (Mode::Edge, "edge", word("Edges"), "Pick edges (2)"),
            (Mode::Face, "face", word("Faces"), "Pick faces (3)"),
        ];
        if theme::segmented_icons(ui, &mut mode, &parts) {
            self.switch_mode(scene, mode);
        }
    }

    /// Which way things move, what they snap to and what they turn around.
    fn bar_moving(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, roomy: bool) {
        let tip = "Which way the move, turn and scale axes point. Press an axis key twice to switch";
        menu::pick(ui, "", self.mk.orient.label(), false, tip, |ui| {
            for (o, l) in xform::Orient::ALL {
                if menu::value(ui, &mut self.mk.orient, o, l).clicked() {
                    ui.close();
                }
            }
        });
        theme::icon_toggle(ui, &mut self.snap, "snap", "Snap moves and new shapes (Shift+Tab)");
        let label = snap_label(self.mk.snap_to, scene.grid);
        let tip = "The grid size, and what moving snaps to while Snap is on or Ctrl is held";
        menu::pick(ui, "", &label, false, tip, |ui| self.snap_menu(ui, scene));
        let pivot = if roomy { self.mk.pivot.label() } else { "" };
        let tip = format!("Pivot: {}. What turning and scaling go around", self.mk.pivot.label().to_lowercase());
        menu::pick(ui, "pivot", pivot, false, &tip, |ui| {
            for p in Pivot::ALL {
                if menu::value(ui, &mut self.mk.pivot, p, p.label()).clicked() {
                    ui.close();
                }
            }
        });
    }

    fn snap_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        self.grid_rows(ui, scene);
        theme::section(ui, "Snap to");
        for to in SnapTo::ALL {
            if menu::value(ui, &mut self.mk.snap_to, to, to.label()).clicked() {
                ui.close();
            }
        }
        ui.separator();
        menu::check(ui, &mut self.mk.snap_align, "Turn objects to face the surface");
    }

    pub(super) fn grid_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        theme::section(ui, "Grid size");
        for v in panels::GRID_SIZES {
            if menu::choice(ui, scene.grid == v, &format!("{v} m")).clicked() {
                scene.grid = v;
                self.commit(scene, "change grid");
                ui.close();
            }
        }
    }

    /// The everyday tools for points, edges and faces. The rest are in the tool column.
    fn bar_shaping(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, roomy: bool) {
        let word = |w: &'static str| if roomy { w } else { "" };
        let on = self.tool == Tool::Extrude;
        menu::pick(ui, "extrude", word("Extrude"), on, "Extrude: pull faces and edges out", |ui| {
            if menu::choice(ui, on, "Drag a face out").on_hover_text("Tool: press a face and drag to pull it out").clicked() {
                self.set_tool(Tool::Extrude);
                ui.close();
            }
            ui.separator();
            self.kind_rows(ui, scene, cx, MenuKind::Extrude);
        });
        let tip = "Inset: press a face and drag to make a smaller face inside it (I)";
        if theme::icon_text_button(ui, "inset", word("Inset"), self.tool == Tool::Inset, tip).clicked() {
            self.set_tool(Tool::Inset);
        }
        menu::pick(ui, "uv", word("UV"), self.uv.shown, "UV: lay the faces out on the texture", |ui| {
            self.kind_rows(ui, scene, cx, MenuKind::Uv);
        });
    }

    /// The one camera list. Each module shows its own keys; Level also looks through the scene's cameras, and has its
    /// one or four views beside this menu.
    pub(super) fn camera_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let level = self.kind == Kind::Level;
        let keys = if level { ["0", "7", "9", "Ctrl+3"] } else { ["Numpad 0", "Numpad 7", "Numpad 1", "Numpad 3"] };
        for (v, key) in [ViewName::Persp, ViewName::Top, ViewName::Front, ViewName::Right].into_iter().zip(keys) {
            if menu::choice(ui, self.cam.view == v, &format!("{}  {key}", v.label())).clicked() {
                self.cam.set_view(v);
                ui.close();
            }
        }
        ui.separator();
        if level {
            if menu::item(ui, "fit", "Frame selected  F").clicked() {
                self.focus(scene);
                ui.close();
            }
            self.look_through_rows(ui, scene);
            return;
        }
        if menu::tick(ui, self.cam.view == ViewName::Persp && self.cam.flat, "Orthographic  Numpad 5").clicked() {
            self.cam.free();
            self.cam.flat = !self.cam.flat;
            ui.close();
        }
        if menu::tick(ui, self.quad, "Four views  Alt+Q").on_hover_text("Top, front, side and 3D at once").clicked() {
            self.toggle_quad();
            ui.close();
        }
        ui.separator();
        if menu::item(ui, "fit", "Frame selected  Numpad .").clicked() {
            self.focus(scene);
            ui.close();
        }
        if menu::item(ui, "move", "Walk through the scene  Shift+`").clicked() {
            self.start_walk();
            ui.close();
        }
    }

    pub(super) fn show_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        render::shown_ui(ui, &mut self.view, true);
        menu::check(ui, &mut self.view.colliders, "Colliders")
            .on_hover_text("Green wire over every mesh with a collider. Collider-only meshes always show as wire");
        if self.kind == Kind::Model {
            self.overlay_menu(ui);
        } else {
            theme::section(ui, "Gizmo axes");
            menu::value(ui, &mut self.local_space, false, "World");
            menu::value(ui, &mut self.local_space, true, "Local");
        }
        ui.separator();
        if menu::tick(ui, self.iso.is_some(), "Isolate selection  /").clicked() {
            self.toggle_isolate(scene);
            ui.close();
        }
        if menu::item(ui, "eye", "Show hidden  Alt+H").clicked() {
            self.show_hidden(scene);
            ui.close();
        }
    }

    fn kind_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, kind: MenuKind) {
        let list = entries(kind).1.into_iter().map(|e| (e.0, e.2)).collect();
        self.command_buttons(ui, scene, cx, list);
    }

    /// Model's rows of the ☰ menu. While animating only the ones that still apply.
    pub(super) fn model_menus(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        if menu::item(ui, "import", "Import…")
            .on_hover_text(
                "A .glb, .gltf, .vrm or .fbx (or drop one on the window): meshes, materials and textures, cameras, lights, bones, \
                 shape keys, animations",
            )
            .clicked()
        {
            self.ask_import();
            ui.close();
        }
        menu::sub(ui, "", "Workspace", |ui| {
            for (which, name) in WORKSPACES {
                if menu::choice(ui, self.mk.workspace == which, name)
                    .on_hover_text("Sets the tools and panels up for this kind of work")
                    .clicked()
                {
                    self.workspace(scene, which);
                    ui.close();
                }
            }
        });
        if self.animating {
            return;
        }
        if menu::item(ui, "image", "Render image…  F12")
            .on_hover_text("A PNG with the game lighting: any size, see-through background, or a sheet from many directions")
            .clicked()
        {
            self.still.open = true;
            self.still.status.clear();
            ui.close();
        }
        ui.separator();
        menu::sub(ui, "select", "Select", |ui| {
            self.select_menu(ui, scene);
            if self.editing() {
                ui.separator();
                menu::sub(ui, "select", "More ways to select", |ui| self.kind_rows(ui, scene, cx, MenuKind::SelectTools));
            }
        });
        if self.editing() {
            menu::sub(ui, "mesh", "Mesh", |ui| {
                if let Some(op) = self.mesh_items(ui, scene) {
                    self.mesh_op(scene, op);
                }
            });
            for (icon, name, kind) in [
                ("vertex", "Vertex", MenuKind::VertexMenu),
                ("edge", "Edge", MenuKind::EdgeMenu),
                ("face", "Face", MenuKind::FaceMenu),
                ("", "Shape tools", MenuKind::MeshTools),
            ] {
                menu::sub(ui, icon, name, |ui| self.kind_rows(ui, scene, cx, kind));
            }
        } else {
            menu::sub(ui, "obj", "Object", |ui| self.object_menu(ui, scene, cx));
        }
        ui.separator();
    }

    fn object_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        for (icon, name, kind) in [("", "Apply", MenuKind::Apply), ("", "Snap", MenuKind::Snap), ("", "Mirror", MenuKind::Mirror)] {
            menu::sub(ui, icon, name, |ui| self.kind_rows(ui, scene, cx, kind));
        }
        menu::sub(ui, "pivot", "Set origin", |ui| {
            let list = vec![
                ("Origin to geometry", Cmd::OriginToGeometry),
                ("Origin to 3D cursor", Cmd::OriginToCursor),
                ("Geometry to origin", Cmd::GeometryToOrigin),
            ];
            self.command_buttons(ui, scene, cx, list);
        });
        ui.separator();
        if let Some(op) = self.object_items(ui, scene) {
            self.obj_op(scene, op);
        }
    }

    /// The tools of the column: the ones for whole objects, or the ones for points, edges and faces. A tool started by
    /// its key before a mesh is picked shows with its own kind.
    fn rail_groups(&self) -> &'static [&'static [RailTool]] {
        let edits = if self.tool == Tool::Select { self.editing() } else { !self.tool.modes().contains(&Mode::Object) };
        match (self.kind, edits) {
            (Kind::Model, false) => &OBJECT_TOOLS,
            (Kind::Model, true) => &EDIT_TOOLS,
            (Kind::Level, false) => &level_bar::OBJECT_TOOLS,
            (Kind::Level, true) => &level_bar::EDIT_TOOLS,
        }
    }

    pub(super) fn tool_rail(&mut self, ui: &mut egui::Ui) {
        let level = self.kind == Kind::Level;
        let id = rail_id(self.kind);
        let tools = |ui: &mut egui::Ui, columns: usize| {
            let on = self.tool == Tool::Select;
            let key = if level { "Q" } else { "" };
            if theme::tool_button(ui, "select", on, "Select", key, "Click objects (Shift adds); drag the gizmo to transform").clicked() {
                self.set_tool(Tool::Select);
            }
            for (mode, icon, name) in GIZMOS {
                let key = gizmo::mode_key(mode).name();
                if theme::tool_button(ui, icon, on && self.gizmo_mode == mode, name, key, "Gizmo mode for the selection").clicked() {
                    self.set_tool(Tool::Select);
                    self.gizmo_mode = mode;
                }
            }
            for group in self.rail_groups() {
                // Several columns run on without a break, so no group leaves holes in its last row.
                if columns == 1 {
                    ui.add_space(size::GAP_M);
                }
                for &(tool, key, tip) in *group {
                    if theme::tool_button(ui, docks::tool_glyph(tool), self.tool == tool, tool.name(), key, tip).clicked() {
                        self.set_tool(tool);
                        if tool == Tool::Weights {
                            self.want_panel = Some(docks::OBJECT);
                            self.hide_side = false;
                        }
                    }
                }
            }
            // A panel, not a tool: Model opens it from its bar.
            if level {
                if columns == 1 {
                    ui.add_space(size::GAP_M);
                }
                let tip = "Lay the faces out on the texture by hand";
                if theme::tool_button(ui, "uv", self.uv.shown, "UV editor", "Shift+U", tip).clicked() {
                    self.flip_panel = Some(docks::UV);
                }
            }
        };
        theme::rail(ui, id, 0.0, tools, |_| {});
    }

    /// The options of the tool in use. The row is always there, so switching to Edit or picking a tool does not move the
    /// view; only the painting and sculpting tools, with more than fits one line, make it taller.
    pub(super) fn model_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let badge = self.tool_badge();
        theme::tool_strip(ui, "model_options", |ui| {
            crate::ui::dock::tool_bar(ui, badge, false, |ui| self.tool_options(ui, scene), |_| {});
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/model_bar/tests.rs"]
mod tests;
