//! Level's bar (mode, snap and textures, play, the view), the tools of its column and its rows of the ☰ menu. The mode
//! choice, the camera, the Show menu and the column itself are shared with Model (`model_bar.rs`).
use super::model_bar::{ROOMY, RailTool};
use super::*;
use crate::theme;
use crate::ui::menu;
use std::cell::RefCell;

pub(super) const OBJECT_TOOLS: [&[RailTool]; 4] = [
    &[
        (Tool::Block, "B", "Drag on the grid or a surface to draw a box"),
        (Tool::Room, "N", "Drag to draw a room (floor, walls, open top)"),
        (Tool::Opening, "D", "Click a wall to cut a door, window or opening (with the door or glass)"),
        (Tool::Path, "C", "Click points on the floor to lay a corridor, a wall or a flight of stairs"),
        (Tool::Poly, "Shift+N", "Click the outline of a room, platform or pillar on the floor, Enter raises it"),
    ],
    &[
        (
            Tool::Clip,
            "S",
            "Slice the selected brushes along a plane: 2 points in a flat view or 3 on surfaces, Tab picks the side, Enter cuts",
        ),
        (Tool::Hole, "O", "Pick a shape, drag on a surface to size it, Enter cuts"),
        (Tool::Mirror, "Shift+X", "Flip a mesh, or copy one side onto the other"),
        (Tool::TexPaint, "T", "Click faces to apply the active texture"),
    ],
    &[
        (Tool::Collider, "Shift+C", "Click brushes to set what the player collides with"),
        (Tool::Fog, "Shift+F", "Draw a volume of fog"),
        (Tool::Light, "Shift+L", "Click to place a light"),
        (Tool::Camera, "Shift+K", "Click to place a camera"),
        (Tool::Measure, "Shift+R", "Click two points to see the distance"),
    ],
    &[
        (Tool::Sculpt, "Shift+T", "Raise, lower, smooth, flatten and paint a terrain"),
        (Tool::Scatter, "Shift+S", "Paint copies of an object (rocks, grass, trees) over surfaces"),
    ],
];
pub(super) const EDIT_TOOLS: [&[RailTool]; 2] = [
    &[
        (Tool::Extrude, "Shift+E", "Press a face and drag to pull it out"),
        (Tool::Inset, "I", "Press a face and drag to make a smaller face inside it"),
        (Tool::Bevel, "Shift+B", "Press an edge and drag to round it off"),
        (Tool::LoopCut, "K", "Hover an edge to preview a ring of cuts, click to cut"),
        (Tool::Knife, "V", "Click points on edges, Enter slices the faces"),
        (Tool::Subdivide, "U", "Click a face to split it, or round the whole mesh"),
    ],
    &[
        (Tool::Merge, "Shift+M", "Drag a vertex onto another to fuse them"),
        (Tool::Separate, "Shift+P", "Click a part to make it its own object"),
        (Tool::Linked, "L", "Click a part to select everything connected to it"),
    ],
];

/// The ☰ row that brings a model file into the scene.
fn import_row(ui: &mut egui::Ui) -> bool {
    menu::item(ui, "import", "Import…")
        .on_hover_text(
            "A .glb, .gltf, .vrm or .fbx (or drop one on the window): meshes, materials and textures, cameras, lights, bones, \
             shape keys, animations",
        )
        .clicked()
}

fn render_row(ui: &mut egui::Ui) -> bool {
    menu::item(ui, "image", "Render image…")
        .on_hover_text("A PNG with the game lighting: any size, see-through background, or a sheet from many directions")
        .clicked()
}

impl BuildTab {
    pub(super) fn level_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let roomy = ui.available_width() >= ROOMY;
        {
            let me = RefCell::new((&mut *self, &mut *scene, &mut *cx));
            let left = |ui: &mut egui::Ui| {
                let (this, scene, cx) = &mut *me.borrow_mut();
                this.bar_modes(ui, scene, roomy);
                ui.separator();
                this.bar_brushes(ui, scene, roomy);
                ui.separator();
                this.play_menu(ui, scene, cx, roomy);
            };
            // Laid out from the end.
            let right = |ui: &mut egui::Ui| {
                let (this, scene, _) = &mut *me.borrow_mut();
                let word = |w: &'static str| if roomy { w } else { "" };
                let mut quad = this.quad;
                let views = [
                    (false, "rect", word("One view"), "One big view (Alt+Q)"),
                    (true, "grid", word("Four views"), "Top, front, side and 3D at once (Alt+Q)"),
                ];
                if theme::segmented_icons(ui, &mut quad, &views) {
                    this.toggle_quad();
                }
                ui.separator();
                menu::pick(ui, "", "Show", false, "What is drawn over the level", |ui| this.show_menu(ui, scene));
                let look = render::SHADINGS.iter().find(|s| s.0 == this.view.shading).map_or("Lit", |s| s.2);
                let tip = "Shading, game lighting and filters. The sky, sun and fog are in the World panel";
                menu::pick(ui, "", look, false, tip, |ui| {
                    ui.set_min_width(theme::size::CARD_W);
                    render::look_ui(ui, "build", &mut this.view, render::ViewUi { game: true, xray: true, shading: true });
                });
                let view = if this.cam.view == ViewName::Persp && this.cam.flat { "Orthographic" } else { this.cam.view.label() };
                menu::pick(ui, "", view, false, "Where the view looks from", |ui| this.camera_menu(ui, scene));
            };
            theme::module_bar(ui, "level", left, right);
        }
        if self.view.filter_animates() {
            ui.ctx().request_repaint();
        }
        self.poll_files(ui, scene, cx);
    }

    /// Snap, the grid and whether textures move with their brush.
    fn bar_brushes(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, roomy: bool) {
        theme::icon_toggle(ui, &mut self.snap, "snap", "Snap moves and new brushes to the grid (Shift+G)");
        let grid = format!("{} m", scene.grid);
        menu::pick(ui, "", &grid, false, "Grid size ([ and ])", |ui| self.grid_rows(ui, scene));
        let word = if roomy { "Keep textures in place" } else { "" };
        let tip = "Keep textures in place (Alt+T). On: moving a brush takes its world-aligned textures along. Off: \
                   object-aligned textures stay put in the world while the brush slides under them";
        if theme::icon_text_button(ui, "pin", word, scene.tex_lock, tip).clicked() {
            scene.tex_lock = !scene.tex_lock;
            self.commit(scene, "texture lock");
        }
    }

    fn play_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, roomy: bool) {
        let word = if roomy { "Play" } else { "" };
        menu::pick(ui, "play", word, false, "Play: walk the level, or run it in Godot", |ui| {
            if menu::item(ui, "play", "Play from here  F5")
                .on_hover_text("Walk the level in first person from the camera, with collision")
                .clicked()
            {
                let c = ui.ctx().clone();
                self.start_play(scene, &c, false);
                ui.close();
            }
            if menu::item(ui, "play", "Play from the spawn  Shift+F5").clicked() {
                let c = ui.ctx().clone();
                self.start_play(scene, &c, true);
                ui.close();
            }
            ui.separator();
            if menu::item(ui, "play", "Run in Godot  Ctrl+F5")
                .on_hover_text("Export into your Godot project and open it there with a simple first-person player")
                .clicked()
            {
                self.run_in_godot(scene, cx);
                ui.close();
            }
        });
    }

    /// The camera menu's rows for the cameras placed in the level.
    pub(super) fn look_through_rows(&mut self, ui: &mut egui::Ui, scene: &BuildScene) {
        let cams: Vec<(ObjId, String)> =
            scene.objects.iter().filter(|o| o.kind == ObjKind::Camera).map(|o| (o.id, o.name.clone())).collect();
        if !cams.is_empty() {
            ui.separator();
        }
        for (id, name) in cams {
            if menu::item(ui, "camera", &format!("Look through {name}")).clicked() {
                if let Some(o) = scene.obj(id) {
                    let fov = o.cam.as_ref().map_or(50.0, |c| c.fov);
                    let w = scene.world_of(id);
                    self.cam.look_through(w, fov);
                }
                ui.close();
            }
        }
    }

    /// Level's rows of the ☰ menu.
    pub(super) fn level_menus(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        if import_row(ui) {
            self.ask_import();
            ui.close();
        }
        if render_row(ui) {
            self.still.open = true;
            self.still.status.clear();
            ui.close();
        }
        ui.separator();
        menu::sub(ui, "select", "Select", |ui| self.select_menu(ui, scene));
        if self.sel.mode != Mode::Object {
            menu::sub(ui, "mesh", "Mesh", |ui| {
                if let Some(op) = self.mesh_items(ui, scene) {
                    self.mesh_op(scene, op);
                }
            });
        } else {
            menu::sub(ui, "obj", "Object", |ui| {
                if let Some(op) = self.object_items(ui, scene) {
                    self.obj_op(scene, op);
                }
            });
        }
        ui.separator();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/level_bar/tests.rs"]
mod tests;
