use super::formatui::OTHER_FORMATS;
use super::*;
use anyhow::Context as _;
use std::cell::RefCell;

type ShapeThumb = Vec<(Vec<egui::Pos2>, f32)>;
thread_local! { static SHAPES: RefCell<HashMap<&'static str, ShapeThumb>> = RefCell::new(HashMap::new()); }
pub(super) fn buffered_text_pub(ui: &mut egui::Ui, id: egui::Id, cur: &str) -> Option<String> {
    buffered_text(ui, id, cur)
}
fn buffered_text(ui: &mut egui::Ui, id: egui::Id, cur: &str) -> Option<String> {
    let mut buf: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| cur.to_string());
    let r = crate::theme::kit::text_edit_singleline(ui, &mut buf);
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    if r.lost_focus() && buf != cur { Some(buf) } else { None }
}
fn thumb_area(p: &[egui::Pos2]) -> f32 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        .abs()
        * 0.5
}
fn shape_thumb(key: &'static str) -> ShapeThumb {
    SHAPES.with(|c| {
        c.borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let Some(mesh) = emesh::make_prim(key) else { return vec![] };
                let (ya, xa) = (0.62f32, 0.5f32);
                let (cy, sy, cx, sx) = (ya.cos(), ya.sin(), xa.cos(), xa.sin());
                let rot = |p: [f32; 3]| {
                    let x = p[0] * cy + p[2] * sy;
                    let z0 = -p[0] * sy + p[2] * cy;
                    (x, p[1] * cx - z0 * sx, p[1] * sx + z0 * cx)
                };
                let pts: Vec<(f32, f32, f32)> = mesh.verts.iter().map(|p| rot(*p)).collect();
                let (mnx, mxx) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
                let (mny, mxy) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
                let k = 1.9 / (mxx - mnx).max(mxy - mny).max(0.01);
                let (ox, oy) = ((mnx + mxx) / 2.0, (mny + mxy) / 2.0);
                let mut faces: Vec<(f32, Vec<egui::Pos2>, f32)> = mesh
                    .faces
                    .iter()
                    .map(|f| {
                        let z: f32 = f.v.iter().map(|&i| pts[i as usize].2).sum::<f32>() / f.v.len() as f32;
                        let n = mesh.face_normal(f);
                        let nx = n.x * cy + n.z * sy;
                        let nz0 = -n.x * sy + n.z * cy;
                        let ny = n.y * cx - nz0 * sx;
                        let nz = n.y * sx + nz0 * cx;
                        (
                            z,
                            f.v.iter()
                                .map(|&i| {
                                    let p = pts[i as usize];
                                    egui::pos2((p.0 - ox) * k, -(p.1 - oy) * k)
                                })
                                .collect(),
                            (nx * -0.3 + ny * 0.7 + nz * 0.5).max(0.0),
                        )
                    })
                    .collect();
                for f in faces.iter_mut() {
                    f.1.dedup_by(|a, b| (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3);
                    while f.1.len() > 1 && (f.1[0].x - f.1[f.1.len() - 1].x).abs() < 1e-3 && (f.1[0].y - f.1[f.1.len() - 1].y).abs() < 1e-3
                    {
                        f.1.pop();
                    }
                }
                faces.retain(|f| f.1.len() >= 3 && thumb_area(&f.1) > 1e-3);
                faces.sort_by(|a, b| a.0.total_cmp(&b.0));
                faces.into_iter().map(|(_, p, l)| (p, l)).collect()
            })
            .clone()
    })
}

/// A shelf picture of a shape around `c`. The faces are a bare mesh and every edge its own line: egui's
/// feathered fills and closed outlines shoot long spikes out of the thin faces a turned shape has.
fn thumb_shapes(key: &'static str, c: egui::Pos2) -> Vec<egui::Shape> {
    let edge = egui::Stroke::new(0.8, crate::theme::DOCK);
    let mut out = vec![];
    for (poly, l) in shape_thumb(key) {
        let pts: Vec<egui::Pos2> = poly.iter().map(|q| c + q.to_vec2() * 16.0).collect();
        let fill = crate::theme::TEXT_MUTED.lerp_to_gamma(crate::theme::TEXT, l.clamp(0.0, 1.0));
        let mut mesh = egui::Mesh::default();
        for q in &pts {
            mesh.colored_vertex(*q, fill);
        }
        for i in 1..pts.len() as u32 - 1 {
            mesh.add_triangle(0, i, i + 1);
        }
        out.push(egui::Shape::mesh(mesh));
        out.extend((0..pts.len()).map(|i| egui::Shape::line_segment([pts[i], pts[(i + 1) % pts.len()]], edge)));
    }
    out
}

pub(super) fn ask_import_dialog() {
    crate::ui::files::pick("build_import", || {
        crate::ui::files::Dialog::new()
            .add_filter("3D models", &["glb", "gltf", "vrm", "fbx", "obj", "stl", "ply", "dae", "usd", "usda", "usdc", "usdz", "abc"])
    });
}

impl BuildTab {
    pub(super) fn ask_import(&mut self) {
        ask_import_dialog();
    }
    pub(super) fn thumb(&mut self, ctx: &egui::Context, shared: &Shared, id: u32) -> Option<egui::TextureId> {
        let t = shared.texture(id)?;
        if self.thumbs.get(&id).is_none_or(|(rev, _)| *rev != t.rev) {
            let img = egui::ColorImage::from_rgba_unmultiplied([t.w as usize, t.h as usize], &t.rgba);
            let h = ctx.load_texture(format!("buildtex{id}"), img, egui::TextureOptions::NEAREST);
            self.thumbs.insert(id, (t.rev, h));
        }
        self.thumbs.get(&id).map(|(_, h)| h.id())
    }
    fn f3(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3], speed: f64, deg: bool) -> (bool, bool) {
        let (mut ch, mut done) = (false, false);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_sized([38.0, 18.0], egui::Label::new(label));
            let each = ((ui.available_width() - 16.0) / 3.0).floor().max(34.0);
            let tall = ui.spacing().interact_size.y;
            for (i, name) in gizmo::AXIS_NAMES.into_iter().enumerate() {
                let mut x = if deg { v[i].to_degrees() } else { v[i] };
                let r = ui.add_sized([each, tall], crate::theme::drag_value(&mut x).speed(speed).max_decimals(3)).on_hover_text(name);
                if r.changed() {
                    v[i] = if deg { x.to_radians() } else { x };
                    ch = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
            }
        });
        (ch, done)
    }

    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let level = self.kind == Kind::Level;
        let me = RefCell::new((&mut *self, &mut *scene, &mut *cx));
        crate::theme::top_bar(
            ui,
            if level { "level" } else { "model" },
            |ui| {
                let mut g = me.borrow_mut();
                let (this, scene, cx) = &mut *g;
                if this.kind == Kind::Model {
                    this.mode_switch(ui, scene);
                }
                if this.kind == Kind::Level {
                    let mut q = this.quad;
                    if crate::theme::segmented(
                        ui,
                        &mut q,
                        &[(false, "1 view", "One big view (Alt+Q)"), (true, "4 views", "Top, front, side and 3D at once (Alt+Q)")],
                    ) && q != this.quad
                    {
                        this.toggle_quad();
                    }
                    if ui
                        .add(crate::theme::kit::Button::new("✨ Generate…").selected(this.lgen.open))
                        .on_hover_text("Dungeons, caves, mazes and arenas from a seed: preview the map, reroll, build")
                        .clicked()
                    {
                        this.lgen.open = !this.lgen.open;
                    }
                    let pl = crate::theme::kit::menu_button(ui, "Play", |ui| {
                        if ui
                            .add(crate::theme::kit::Button::new("Play from here").shortcut_text("F5"))
                            .on_hover_text("Walk the level in first person from the camera, with collision")
                            .clicked()
                        {
                            let c = ui.ctx().clone();
                            this.start_play(scene, &c, false);
                            ui.close();
                        }
                        if ui.add(crate::theme::kit::Button::new("Play from the spawn").shortcut_text("Shift+F5")).clicked() {
                            let c = ui.ctx().clone();
                            this.start_play(scene, &c, true);
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add(crate::theme::kit::Button::new("Run in Godot").shortcut_text("Ctrl+F5"))
                            .on_hover_text("Export into your Godot project and open it there with a simple first-person player")
                            .clicked()
                        {
                            this.run_in_godot(scene, cx);
                            ui.close();
                        }
                    });
                    let _ = pl;
                    let n = this.lv.check.items.iter().filter(|p| p.level > 0).count();
                    let lab = if this.lv.check.ran && n > 0 { format!("Check ({n})") } else { "Check".to_string() };
                    if ui
                        .add(crate::theme::kit::Button::new(lab).selected(this.lv.check.open))
                        .on_hover_text(
                            "Find problems: no spawn, spawn in a wall, no colliders, leaks, flickering faces, missing textures (F7)",
                        )
                        .clicked()
                    {
                        this.lv.check.open = !this.lv.check.open;
                        if this.lv.check.open {
                            this.run_checks(scene, cx.shared);
                        } else {
                            this.lv.check.leak.clear();
                        }
                    }
                    ui.separator();
                }
                let mut edit = this.sel.mode != Mode::Object;
                if crate::theme::segmented(
                    ui,
                    &mut edit,
                    &[
                        (false, "Object", "Work on whole objects (Tab)"),
                        (true, "Edit", "Work on the faces, edges and vertices of the selected mesh (Tab)"),
                    ],
                ) {
                    let m = if edit {
                        if this.last_edit_mode == Mode::Object { Mode::Face } else { this.last_edit_mode }
                    } else {
                        if this.sel.mode != Mode::Object {
                            this.last_edit_mode = this.sel.mode;
                        }
                        Mode::Object
                    };
                    if !this.tool.modes().contains(&m) {
                        this.set_tool(Tool::Select);
                    }
                    this.set_mode(scene, m);
                }
                if edit {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (m, icon, k, l) in [
                        (Mode::Vertex, "vertex", "1", "Vertex select"),
                        (Mode::Edge, "edge", "2", "Edge select"),
                        (Mode::Face, "face", "3", "Face select"),
                    ] {
                        let ok = this.tool.modes().contains(&m);
                        let note = this.tool.mode_note();
                        let r = crate::theme::enabled_group(ui, ok, "This part cannot be picked on this object", |ui| {
                            crate::theme::tool_button(ui, icon, this.sel.mode == m, l, k, "Pick and edit this part of the mesh")
                                .on_disabled_hover_text(note)
                        })
                        .inner;
                        if r.clicked() {
                            this.set_mode(scene, m);
                        }
                    }
                    ui.spacing_mut().item_spacing.x = 6.0;
                }
                ui.add_space(4.0);
                crate::theme::icon_menu_text(ui, "eye", "View", |ui| this.view_menu_bar(ui, scene));
                if this.kind == Kind::Level
                    && crate::theme::kit::selectable_label(ui, this.view.game, "Game look")
                        .on_hover_text("The level with its own sun, fog and sky, as in the game. Set them under Scene > Environment. Top, Front and Side stay evenly lit")
                        .clicked()
                {
                    this.view.game = !this.view.game;
                }
                if this.kind == Kind::Level {
                    crate::theme::icon_menu_text(ui, "world", "World", |ui| {
                        for (name, env) in crate::gfx::scene3d::world::presets() {
                            if crate::theme::btn_any(ui, name)
                                .on_hover_text("Start from this sky, fog and light. Everything stays editable in Env")
                                .clicked()
                            {
                                scene.env = env;
                                scene.touch_xf();
                                this.commit(scene, "environment");
                                ui.close();
                            }
                        }
                    });
                    crate::theme::icon_menu_text(ui, "camera", "Camera", |ui| {
                        for v in [ViewName::Persp, ViewName::Top, ViewName::Front, ViewName::Right] {
                            if ui.add(crate::theme::kit::Button::selectable(this.cam.view == v, v.label())).clicked() {
                                this.cam.set_view(v);
                                ui.close();
                            }
                        }
                        let cams: Vec<(ObjId, String)> =
                            scene.objects.iter().filter(|o| o.kind == ObjKind::Camera).map(|o| (o.id, o.name.clone())).collect();
                        if !cams.is_empty() {
                            ui.separator();
                        }
                        for (id, name) in cams {
                            if crate::theme::btn_any(ui, format!("Look through {name}")).clicked() {
                                if let Some(o) = scene.obj(id) {
                                    let fov = o.cam.as_ref().map_or(50.0, |c| c.fov);
                                    let w = scene.world_of(id);
                                    this.cam.look_through(w, fov);
                                }
                                ui.close();
                            }
                        }
                    });
                }
                crate::theme::kit::menu_button(ui, "Select", |ui| {
                    this.select_menu(ui, scene);
                    if edit && this.kind == Kind::Model {
                        ui.separator();
                        crate::theme::kit::menu_button(ui, "More ways to select", |ui| {
                            let list = super::model_keys::entries(super::model_keys::MenuKind::SelectTools)
                                .1
                                .into_iter()
                                .map(|e| (e.0, e.2))
                                .collect();
                            this.command_buttons(ui, scene, cx, list);
                        });
                    }
                });
                crate::theme::kit::menu_button(ui, "Add", |ui| this.add_menu_bar(ui, scene, cx));
                if edit {
                    crate::theme::kit::menu_button(ui, "Mesh", |ui| {
                        if let Some(op) = this.mesh_items(ui, scene) {
                            this.mesh_op(scene, op);
                        }
                    });
                }
                if edit && this.kind == Kind::Model {
                    use super::model_keys::MenuKind;
                    for (title, kind) in [
                        ("Vertex", MenuKind::VertexMenu),
                        ("Edge", MenuKind::EdgeMenu),
                        ("Face", MenuKind::FaceMenu),
                        ("Shape tools", MenuKind::MeshTools),
                        ("UV", MenuKind::Uv),
                    ] {
                        crate::theme::kit::menu_button(ui, title, |ui| {
                            let list = super::model_keys::entries(kind).1.into_iter().map(|e| (e.0, e.2)).collect();
                            this.command_buttons(ui, scene, cx, list);
                        });
                    }
                } else {
                    crate::theme::kit::menu_button(ui, "Object", |ui| {
                        if this.kind == Kind::Model {
                            use super::model_keys::MenuKind;
                            for (title, kind) in [("Apply", MenuKind::Apply), ("Snap", MenuKind::Snap), ("Mirror", MenuKind::Mirror)] {
                                crate::theme::kit::menu_button(ui, title, |ui| {
                                    let list = super::model_keys::entries(kind).1.into_iter().map(|e| (e.0, e.2)).collect();
                                    this.command_buttons(ui, scene, cx, list);
                                });
                            }
                            crate::theme::kit::menu_button(ui, "Set Origin", |ui| {
                                use super::model_keys::Cmd;
                                this.command_buttons(
                                    ui,
                                    scene,
                                    cx,
                                    vec![
                                        ("Origin to Geometry", Cmd::OriginToGeometry),
                                        ("Origin to 3D Cursor", Cmd::OriginToCursor),
                                        ("Geometry to Origin", Cmd::GeometryToOrigin),
                                    ],
                                );
                            });
                            ui.separator();
                        }
                        if let Some(op) = this.object_items(ui, scene) {
                            this.obj_op(scene, op);
                        }
                    });
                }
            },
            |ui| {
                let mut g = me.borrow_mut();
                let (this, scene, cx) = &mut *g;
                let label = "Export".to_string();
                let r = crate::theme::primary_button(
                    ui,
                    "export",
                    &label,
                    if level {
                        "Export the level: a ready-to-drag engine bundle or a plain glTF"
                    } else {
                        "Export the model: glTF for any 3D app, or a ready-to-drag engine bundle"
                    },
                );
                if std::mem::take(&mut this.export_asked) {
                    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&r));
                }
                crate::theme::export_window(&r, |ui| {
                    this.export_menu(ui, scene, cx);
                });
                if crate::theme::quiet_button(ui, "Import…", "Import a .glb, .gltf, .vrm or .fbx (or drop one on the window): meshes, hierarchy, materials + textures, cameras, lights, bones, shape keys, animations").clicked() { ask_import_dialog(); }
                crate::theme::more_menu(ui, "More", |ui| {
                    if ui
                        .add_enabled(this.undo_idx > 0, crate::theme::kit::Button::new("Undo").shortcut_text("Ctrl+Z"))
                        .on_disabled_hover_text("Nothing to undo yet")
                        .clicked()
                    {
                        this.do_undo(scene);
                    }
                    if ui
                        .add_enabled(
                            this.undo_idx + 1 < this.undo.len(),
                            crate::theme::kit::Button::new("Redo").shortcut_text("Ctrl+Shift+Z"),
                        )
                        .on_disabled_hover_text("Nothing to redo")
                        .clicked()
                    {
                        this.do_redo(scene);
                    }
                    if crate::theme::kit::selectable_label(ui, this.history, "History…")
                        .on_hover_text("Every step you can go back to")
                        .clicked()
                    {
                        this.history = !this.history;
                        ui.close();
                    }
                    ui.separator();
                    if crate::theme::kit::selectable_label(ui, this.uv.open, "UV editor")
                        .on_hover_text("Lay the faces out on the texture by hand (Shift+U)")
                        .clicked()
                    {
                        this.uv.open = !this.uv.open;
                        ui.close();
                    }
                    if crate::theme::kit::selectable_label(ui, !this.hide_tools, "Tool column").on_hover_text("T").clicked() {
                        this.hide_tools = !this.hide_tools;
                    }
                    if crate::theme::kit::selectable_label(ui, !this.hide_side, "Side panel").on_hover_text("N").clicked() {
                        this.hide_side = !this.hide_side;
                    }
                });
                ui.add_space(6.0);
                let mut gs = scene.grid;
                crate::theme::kit::ComboBox::from_id_salt("grid")
                    .selected_text(format!("{gs} m"))
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for v in [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0] {
                            crate::theme::kit::selectable_value(ui, &mut gs, v, format!("{v} m"));
                        }
                    })
                    .response
                    .on_hover_text(if level { "Grid size ([ and ])" } else { "Grid size" });
                if gs != scene.grid {
                    scene.grid = gs;
                    this.commit(scene, "grid");
                }
                if this.kind == Kind::Model {
                    use super::model_ops::Pivot;
                    crate::theme::kit::ComboBox::from_id_salt("model_pivot")
                        .selected_text(this.mk.pivot.label())
                        .width(104.0)
                        .show_ui(ui, |ui| {
                            for p in Pivot::ALL {
                                crate::theme::kit::selectable_value(ui, &mut this.mk.pivot, p, p.label());
                            }
                        })
                        .response
                        .on_hover_text("Pivot point for rotating and scaling");
                }
                if this.kind == Kind::Model {
                    this.workspace_box(ui, scene);
                }
                if this.kind == Kind::Model {
                    use super::xform::Orient;
                    crate::theme::kit::ComboBox::from_id_salt("model_orient")
                        .selected_text(this.mk.orient.label())
                        .width(70.0)
                        .show_ui(ui, |ui| {
                            for (o, l) in Orient::ALL {
                                crate::theme::kit::selectable_value(ui, &mut this.mk.orient, o, l);
                            }
                        })
                        .response
                        .on_hover_text("Orientation: which way the move, turn and scale axes point. Press an axis key twice to switch");
                }
                if this.kind == Kind::Model {
                    use super::model_ops::SnapTo;
                    crate::theme::kit::ComboBox::from_id_salt("model_snap_to")
                        .selected_text(this.mk.snap_to.label())
                        .width(86.0)
                        .show_ui(ui, |ui| {
                            for to in SnapTo::ALL {
                                crate::theme::kit::selectable_value(ui, &mut this.mk.snap_to, to, to.label());
                            }
                            ui.separator();
                            crate::theme::kit::checkbox(ui, &mut this.mk.snap_align, "Turn objects to face the surface");
                        })
                        .response
                        .on_hover_text("Snap To: what moving snaps to while Snap is on, or while Ctrl is held");
                }
                crate::theme::kit::switch(ui, &mut this.snap, "Snap", "").on_hover_text(if level {
                    "Snap moves and new brushes to the grid (Shift+G)"
                } else {
                    "Snap moves and new shapes to the grid"
                });
                if level {
                    let mut l = scene.tex_lock;
                    if crate::theme::kit::switch(ui, &mut l, "Texture lock", "").on_hover_text("On: moving a brush takes its world-aligned textures along. Off: object-aligned textures stay put in the world while the brush slides under them (Alt+T)").changed() { scene.tex_lock = l; this.commit(scene, "texture lock"); }
                }
            },
        );
        self.poll_files(ui, scene, cx);
    }
    pub(super) fn workspace_box(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        const NAMES: [&str; 8] =
            ["Modelling", "Sculpting", "UV Editing", "Texture Painting", "Materials", "Rigging", "Animation", "Rendering"];
        let now = self.mk.workspace.min(7) as usize;
        crate::theme::kit::ComboBox::from_id_salt("model_workspace")
            .selected_text(NAMES[now])
            .width(112.0)
            .show_ui(ui, |ui| {
                for (i, n) in NAMES.iter().enumerate() {
                    if crate::theme::kit::selectable_label(ui, i == now, *n).clicked() {
                        self.workspace(scene, i as u8);
                        ui.ctx().request_repaint();
                    }
                }
            })
            .response
            .on_hover_text("Workspace: sets the tools and panels up for one kind of work");
    }
    pub(super) fn poll_files(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.poll_conversion(ui.ctx(), scene, cx.shared);
        self.poll_format_export(ui.ctx(), scene, cx.shared);
        self.normal_bake_ui(ui.ctx(), scene, cx.shared);
        if let Some(p) = crate::ui::files::take("build_import") {
            match self.import_path(scene, cx, &p) {
                Ok(m) => crate::modules::notify_brief(m),
                Err(e) => crate::modules::notify_brief(format!("Import failed: {e}")),
            }
        }
        if let Some(d) = crate::ui::files::take("build_bundle") {
            self.bundling = Some(start_bundle(scene, cx.shared, d));
            crate::modules::notify_brief("Writing the bundle…".to_string());
        }
        if let Some(finished) = crate::auto_export::done(&mut self.bundling) {
            self.export_msg = match finished {
                Some((d, Ok(n))) => {
                    scene.godot_dir = Some(d.clone());
                    format!("Wrote {n} files to {}", d.display())
                }
                Some((_, Err(e))) => format!("Export failed: {e}"),
                None => "Export failed: it stopped unexpectedly".to_string(),
            };
            crate::modules::notify_brief(self.export_msg.clone());
        }
        self.poll_refs(scene, cx);
    }
    pub(super) fn export_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let engine = "Godot";
        let level = self.kind == Kind::Level;
        let animating = self.animating;
        let owner = if animating { Some("animate") } else { None };
        if self.kind == Kind::Model && (animating || !scene.anims.is_empty()) {
            crate::theme::section(ui, "Clips in this export");
            if scene.anims.is_empty() {
                ui.label(egui::RichText::new("No clips yet: the model exports without animation.").small().color(crate::theme::TEXT_MUTED));
            }
            for a in &scene.anims {
                ui.label(
                    egui::RichText::new(format!("{}   {:.2} s{}", a.name, a.length, if a.looped { "   loops" } else { "" }))
                        .color(crate::theme::TEXT_SECONDARY),
                );
            }
        }
        crate::theme::section(ui, "File name");
        let name = ui
            .add(crate::theme::kit::TextEdit::singleline(&mut scene.name).desired_width(f32::INFINITY).hint_text("scene name"))
            .on_hover_text("Scene name. Also the name of the exported files");
        if name.lost_focus() && self.undo.get(self.undo_idx).is_some_and(|p| p.scene.name != scene.name) {
            scene.touch();
            self.commit(scene, "rename scene");
        }
        crate::theme::section(ui, "Export as");
        if self.kind == Kind::Model
            && scene.objects.iter().any(|o| o.skin.is_some())
            && crate::theme::btn_any(ui, "VRM character (.vrm)…")
                .on_hover_text("VRM 1.0: needs a humanoid skeleton. Shape keys become expressions")
                .clicked()
        {
            let made = glb::export_glb_plain(scene, cx.shared)
                .and_then(|bytes| crate::export::vrm::wrap(&bytes, &scene.name, "", &crate::gfx::gfx3d::humanoid::bone_role));
            match made {
                Ok(bytes) => {
                    let n = format!("{}.vrm", glb::slug(&scene.name));
                    crate::ui::files::save_bytes(
                        move || crate::ui::files::Dialog::new().for_module(owner).add_filter("VRM", &["vrm"]).set_file_name(&n),
                        bytes,
                    );
                    ui.close();
                }
                Err(why) => crate::modules::notify_brief(format!("{why:#}")),
            }
        }
        let bundle = |ui: &mut egui::Ui| {
            let r = ui.add(crate::theme::kit::Button::new(egui::RichText::new(format!("{engine} bundle…")).strong()).min_size(vec2(ui.available_width(), crate::theme::size::CONTROL))).on_hover_text("Pick a folder inside your Godot project: glb + textures + environment + ready-to-drag scene + post-import script (paths follow the folder you pick)");
            ui.label(
                egui::RichText::new(format!("Ready to drag into {engine}: colliders, materials, lights, clips"))
                    .small()
                    .color(crate::theme::TEXT_MUTED),
            );
            r.clicked()
        };
        let gltf = |ui: &mut egui::Ui| {
            let r = ui.add(crate::theme::kit::Button::new(egui::RichText::new("glTF (.glb)…").strong()).min_size(vec2(ui.available_width(), crate::theme::size::CONTROL))).on_hover_text("A standard .glb for any 3D app (Blender, Unity, Unreal, three.js): meshes, materials, hierarchy, lights, cameras, bones and clips, without Godot naming hints or Kiln extras");
            crate::theme::note(ui, crate::theme::Tone::Teal, "For any 3D app: Blender, Unreal, three.js");
            r.clicked()
        };
        let (b, g) = if level {
            let b = bundle(ui);
            ui.add_space(4.0);
            (b, gltf(ui))
        } else {
            let g = gltf(ui);
            ui.add_space(4.0);
            (bundle(ui), g)
        };
        if !level {
            crate::theme::kit::menu_button(ui, "Other formats…", |ui| {
                for (key, label, tip) in OTHER_FORMATS {
                    let clicked = if matches!(key, "obj" | "stl" | "ply") {
                        crate::theme::btn_any(ui, label).on_hover_text(tip).clicked()
                    } else {
                        crate::platform::blender::ui::button(ui, label, tip, "Exporting this format")
                    };
                    if clicked {
                        self.ask_format_export(key);
                        ui.close();
                    }
                }
            });
        }
        if g {
            match glb::export_glb_plain(scene, cx.shared) {
                Ok(bytes) => {
                    let note = glb::export_note(scene);
                    if !note.is_empty() {
                        notify(Level::Warn, note.trim_start_matches(" - ").to_string());
                    }
                    let n = format!("{}.glb", glb::slug(&scene.name));
                    crate::ui::files::save_bytes(
                        move || crate::ui::files::Dialog::new().for_module(owner).add_filter("glTF binary", &["glb"]).set_file_name(&n),
                        bytes,
                    );
                }
                Err(e) => crate::modules::notify_brief(format!("Export failed: {e}")),
            }
            ui.close();
        }
        if b {
            crate::ui::files::export_folder("build_bundle", move || {
                crate::ui::files::Dialog::new()
                    .for_module(owner)
                    .set_title(format!("Export the {engine} bundle into this folder (inside your {engine} project)"))
            });
            ui.close();
        }
        crate::theme::section(ui, "Bundle options");
        crate::theme::kit::checkbox(ui, &mut scene.export_env, "Include environment").on_hover_text(if scene.objects.iter().any(|o| o.fog.is_some()) { "Include the sky, fog, ambient light and sun in the bundle. Off: fog walls need volumetric fog turned on in your own environment" } else { "Include the sky, fog, ambient light and sun in the bundle. Off: the level uses your scene's own" });
        if level {
            if crate::theme::btn_any(ui, "Environment only (_env.tres)…")
                .on_hover_text("Just a WorldEnvironment resource, for your own scene")
                .clicked()
            {
                crate::gfx::scene3d::world::save_env_only(scene, cx.shared);
                ui.close();
            }
            {
                egui::CollapsingHeader::new("The .tres text").id_salt("env_tres_text").show(ui, |ui| {
                    let mut t = glb::env_tres(&scene.env);
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        ui.add(crate::theme::kit::TextEdit::multiline(&mut t).code_editor().desired_width(f32::INFINITY).interactive(false))
                    });
                });
            }
        }
        let sync_tip =
            scene.godot_dir.as_ref().map_or(String::new(), |d| format!("Saving the project re-exports the bundle to {}", d.display()));
        ui.add_enabled(
            scene.godot_dir.is_some(),
            crate::theme::kit::Checkbox::new(&mut scene.godot_sync, format!("Sync with {engine} on save")),
        )
        .on_hover_text(sync_tip)
        .on_disabled_hover_text(format!("Export a {engine} bundle first: saving then re-exports to that folder"));
        if !self.export_msg.is_empty() {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(&self.export_msg).small().color(crate::theme::TEXT_SECONDARY));
        }
    }
    fn view_menu_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.set_min_width(290.0);
        let model = self.kind == Kind::Model;
        for (v, k) in [
            (ViewName::Persp, if model { "Numpad 0" } else { "" }),
            (ViewName::Top, if model { "Numpad 7" } else { "" }),
            (ViewName::Front, if model { "Numpad 1" } else { "" }),
            (ViewName::Right, if model { "Numpad 3" } else { "" }),
        ] {
            if ui.add(crate::theme::kit::Button::selectable(self.cam.view == v, v.label()).shortcut_text(k)).clicked() {
                self.cam.set_view(v);
                ui.close();
            }
        }
        if model {
            if ui
                .add(
                    crate::theme::kit::Button::selectable(self.cam.view == ViewName::Persp && self.cam.flat, "Orthographic")
                        .shortcut_text("Numpad 5"),
                )
                .clicked()
            {
                self.cam.free();
                self.cam.flat = !self.cam.flat;
                ui.close();
            }
        }
        if ui
            .add(crate::theme::kit::Button::new("Render image…").shortcut_text(if model { "F12" } else { "" }))
            .on_hover_text("A PNG with the game lighting: any size, see-through background, or a sheet from many directions")
            .clicked()
        {
            self.still.open = true;
            self.still.status.clear();
            ui.close();
        }
        if ui
            .add(crate::theme::kit::Button::selectable(self.quad, "Four views").shortcut_text("Alt+Q"))
            .on_hover_text("Top, front, side and 3D at once")
            .clicked()
        {
            self.toggle_quad();
            ui.close();
        }
        ui.separator();
        if ui.add(crate::theme::kit::Button::new("Frame selected").shortcut_text(if model { "Numpad ." } else { "F" })).clicked() {
            self.focus(scene);
            ui.close();
        }
        if ui.add(crate::theme::kit::Button::selectable(self.iso.is_some(), "Isolate selection").shortcut_text("/")).clicked() {
            self.toggle_isolate(scene);
            ui.close();
        }
        if ui.add(crate::theme::kit::Button::new("Show hidden").shortcut_text("Alt+H")).clicked() {
            for o in scene.objects.iter_mut() {
                o.visible = true;
            }
            scene.touch();
            self.commit(scene, "unhide");
            ui.close();
        }
        if model {
            self.overlay_menu(ui);
            if ui.add(crate::theme::kit::Button::new("Walk through the scene").shortcut_text("Shift+`")).clicked() {
                self.start_walk();
                ui.close();
            }
        }
        crate::theme::section(ui, "Overlays and look");
        render::view_ui(ui, "build", &mut self.view, render::ViewUi { game: true, xray: true, shading: true });
        crate::forge_ui::toggle(
            ui,
            &mut self.view.colliders,
            "Colliders",
            "Green wire over every mesh with a collider. Collider-only meshes always show as wire",
        );
        ui.horizontal(|ui| {
            ui.label("Gizmo axes");
            crate::theme::kit::selectable_value(ui, &mut self.local_space, false, "World");
            crate::theme::kit::selectable_value(ui, &mut self.local_space, true, "Local");
        });
        if self.view.filter_animates() {
            ui.ctx().request_repaint();
        }
    }
    fn select_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.set_min_width(220.0);
        let edit = self.sel.mode != Mode::Object;
        let n = if edit { self.sel.sub_count() } else { self.sel.objs.len() };
        if ui.add(crate::theme::kit::Button::new("All").shortcut_text("A")).clicked() {
            ops::select_all(scene, &mut self.sel);
            ui.close();
        }
        if ui.add(crate::theme::kit::Button::new("None").shortcut_text("Alt+A")).clicked() {
            ops::select_none(scene, &mut self.sel);
            ui.close();
        }
        if ui.add(crate::theme::kit::Button::new("Invert").shortcut_text("Ctrl+I")).clicked() {
            ops::invert(scene, &mut self.sel);
            ui.close();
        }
        ui.separator();
        if edit {
            if ui
                .add_enabled(
                    n > 0,
                    crate::theme::kit::Button::new("Grow").shortcut_text(if self.kind == Kind::Model { "Ctrl+Num +" } else { "=" }),
                )
                .on_disabled_hover_text("Select something first")
                .on_hover_text("Adds the elements around the selection")
                .clicked()
            {
                ops::grow(scene, &mut self.sel);
                ui.close();
            }
            if ui
                .add_enabled(n > 0, crate::theme::kit::Button::new("Linked").shortcut_text("Ctrl+L"))
                .on_disabled_hover_text("Select something first")
                .on_hover_text("Everything connected to the selection")
                .clicked()
            {
                ops::select_linked(scene, &mut self.sel);
                ui.close();
            }
        } else {
            let kids = scene.objects.iter().any(|o| o.parent.is_some_and(|p| self.sel.objs.contains(&p)));
            if ui
                .add_enabled(kids, crate::theme::kit::Button::new("Children"))
                .on_disabled_hover_text("The selection has no children")
                .clicked()
            {
                ops::select_children(scene, &mut self.sel);
                ui.close();
            }
        }
        if ui
            .add(
                crate::theme::kit::Button::selectable(self.tool == Tool::Linked, "Linked under the pointer…")
                    .shortcut_text(if self.kind == Kind::Level { "L" } else { "" }),
            )
            .on_hover_text("Tool: click a part to select everything connected to it")
            .clicked()
        {
            self.set_tool(Tool::Linked);
            ui.close();
        }
    }
    pub(super) fn add_menu_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.set_min_width(220.0);
        let level = self.kind == Kind::Level;
        if level {
            if ui.add(crate::theme::kit::Button::new("Block brush").shortcut_text("B")).on_hover_text("Drag on the grid or a surface to draw a box").clicked() { self.set_tool(Tool::Block); ui.close(); }
            if ui.add(crate::theme::kit::Button::new("Room").shortcut_text("N")).on_hover_text("Drag to draw a room (floor, walls, open top)").clicked() { self.set_tool(Tool::Room); ui.close(); }
            if ui.add(crate::theme::kit::Button::new("Fog wall").shortcut_text("Shift+F")).clicked() { self.set_tool(Tool::Fog); ui.close(); }
            self.sprite_menu(ui, scene, cx);
        } else if crate::theme::btn(ui, "New low-poly character").on_hover_text("Half a cube with a Mirror modifier (clipping on), a fine grid and Extrude ready: model one side, the other follows. Add Subdivision Surface in the Modifiers tab for a smoother look").clicked() { self.new_character(scene); ui.close(); }
        if !level
            && crate::theme::btn(ui, "Single vertex")
                .on_hover_text("One point at the 3D cursor. Extrude it (Shift+E) to draw edges")
                .clicked()
        {
            self.single_vertex(scene);
            ui.close();
        }
        if !level {
            crate::theme::kit::menu_button(ui, "Curve", |ui| {
                for (key, label) in curves::PRESETS {
                    if crate::theme::btn_any(ui, label).clicked() {
                        self.add_curve(scene, key);
                        ui.close();
                    }
                }
                if crate::theme::btn(ui, "From the selected loose edges").clicked() {
                    self.curve_from_wires(scene);
                    ui.close();
                }
            });
        }
        if !level {
            let list = scene.collections.clone();
            if !list.is_empty() {
                crate::theme::kit::menu_button(ui, "Collection instance", |ui| {
                    for c in list {
                        if crate::theme::btn_any(ui, &c.name).clicked() {
                            self.add_instance(scene, c.id);
                            ui.close();
                        }
                    }
                });
            }
        }
        if !level && crate::theme::btn(ui, "3D text").clicked() {
            self.add_text(scene, cx);
            ui.close();
        }
        if !level
            && crate::theme::btn_any(ui, "Lattice")
                .on_hover_text("A cage that bends a mesh. With a mesh selected it is fitted round it and wired up")
                .clicked()
        {
            self.add_lattice(scene);
            ui.close();
        }
        crate::theme::kit::menu_button(ui, "Shape", |ui| {
            for p in emesh::PRIMS.iter().filter(|p| p.group.is_empty()) {
                if crate::theme::btn_any(ui, p.short).clicked() {
                    self.add_prim(scene, cx, p.key);
                    ui.close();
                }
            }
        });
        crate::theme::kit::menu_button(ui, "Foliage", |ui| {
            for p in emesh::PRIMS.iter().filter(|p| p.group == "foliage") {
                if crate::theme::btn_any(ui, p.short).clicked() {
                    self.add_prim(scene, cx, p.key);
                    ui.close();
                }
            }
        });
        crate::theme::kit::menu_button(ui, "Character part", |ui| {
            for p in emesh::PRIMS.iter().filter(|p| p.group == "character") {
                if crate::theme::btn_any(ui, p.short).clicked() {
                    self.add_prim(scene, cx, p.key);
                    ui.close();
                }
            }
        });
        ui.separator();
        for (k, l) in [
            ("omni", "Light"),
            ("spot", "Spot light"),
            ("dir", "Sun"),
            ("area", "Area light"),
            ("spawn", "Player spawn"),
            ("empty", "Marker"),
        ] {
            if crate::theme::btn_any(ui, l).clicked() {
                let pl = self.place(self.view_center(), 0.0);
                self.set_tool(Tool::Select);
                ops::add_entity(scene, &mut self.sel, k, &pl);
                self.commit(scene, "add entity");
                ui.close();
            }
        }
        if ui
            .add(crate::theme::kit::Button::new("Camera").shortcut_text(if level { "Shift+K" } else { "" }))
            .on_hover_text("Click in the view to place it")
            .clicked()
        {
            self.set_tool(Tool::Camera);
            ui.close();
        }
        if !level && ui.add(crate::theme::kit::Button::new("Bone")).on_hover_text("Drag in the view to draw a bone chain").clicked() {
            self.set_tool(Tool::Bone);
            ui.close();
        }
        ui.separator();
        crate::theme::kit::menu_button(ui, "Reference image", |ui| {
            crate::theme::note(ui, crate::theme::Tone::Teal, "An image behind your model to trace, never exported");
            for (key, l) in [("ref_0", "Front…"), ("ref_1", "Side…"), ("ref_2", "Top…")] {
                if crate::theme::btn_any(ui, l).clicked() {
                    crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS));
                    ui.close();
                }
            }
        });
        crate::theme::note(ui, crate::theme::Tone::Teal, "Or drag one in from the Shapes shelf under the view");
    }
    fn add_prim(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, key: &str) {
        let pl = self.place(self.view_center(), 0.0);
        self.set_tool(Tool::Select);
        let m = self.active_mat;
        if ops::add_primitive(scene, &mut self.sel, cx.shared, key, &pl, m).is_some() {
            if self.kind == Kind::Model {
                self.as_model_primitive(scene, key);
            } else {
                self.commit(scene, "add shape");
            }
        }
    }
    fn new_character(&mut self, scene: &mut BuildScene) {
        let id = scene.add_mesh_object("Character", {
            let mut m = emesh::make_box(1.0, 1.0, 1.0);
            for f in m.faces.iter_mut() {
                f.m = self.active_mat;
            }
            for p in m.verts.iter_mut() {
                p[0] = p[0].max(0.0);
            }
            let mid: HashSet<usize> = (0..m.faces.len()).filter(|&i| m.face_center(&m.faces[i]).x.abs() < 1e-4).collect();
            emesh::delete_faces(&mut m, &mid);
            m
        });
        if let Some(o) = scene.obj_mut(id) {
            o.pos = [0.0, 0.5, 0.0];
            o.mods.push(modifiers::Modifier::new(modifiers::ModKind::new("mirror").unwrap()));
        }
        scene.grid = 0.125;
        scene.touch();
        self.sel.set_objs(vec![id], scene);
        self.sel.mode = Mode::Face;
        self.set_tool(Tool::Extrude);
        self.side = SideTab::Edit;
        self.commit(scene, "new character");
        self.focus(scene);
    }
    fn object_items(&self, ui: &mut egui::Ui, scene: &BuildScene) -> Option<ObjOp> {
        ui.set_min_width(230.0);
        let n = self.sel.objs.len();
        let meshes = self.sel.objs.iter().filter(|i| scene.obj(**i).is_some_and(|o| o.is_mesh())).count();
        let has_parent = self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.parent.is_some()));
        let has_kids = scene.objects.iter().any(|o| o.parent.is_some_and(|p| self.sel.objs.contains(&p)));
        let mut out = None;
        if self.kind == Kind::Model {
            let tip = "Copies the detail of one model onto a simpler one as a picture. Uses the free program Blender";
            if crate::platform::blender::ui::button(ui, "Bake normal map…", tip, "Baking a normal map") {
                out = Some(ObjOp::BakeNormal);
                ui.close();
            }
            ui.separator();
        }
        let mut row = |ui: &mut egui::Ui, on: bool, l: &str, k: &str, tip: &str, off: &str, op: ObjOp| {
            let r = ui.add_enabled(on, crate::theme::kit::Button::new(l).shortcut_text(k));
            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
            if r.on_disabled_hover_text(off).clicked() {
                out = Some(op);
                ui.close();
            }
        };
        let one = "Select an object first";
        row(ui, n > 0, "Duplicate", "Shift+D", "", one, ObjOp::Duplicate);
        row(ui, n > 0, "Rename", "F2", "", one, ObjOp::Rename);
        row(ui, n > 0, "Delete", "X", "", one, ObjOp::Delete);
        ui.separator();
        row(ui, n > 1, "Join", "Ctrl+J", "Make the selected meshes one object", "Select two or more meshes", ObjOp::Join);
        row(
            ui,
            n > 1,
            "Parent to active",
            "Ctrl+P",
            "The last clicked becomes the parent of the others",
            "Select two or more objects: the last clicked becomes the parent",
            ObjOp::Parent,
        );
        row(ui, has_parent, "Clear parent", "Alt+P", "", "The selection has no parent", ObjOp::Unparent);
        row(ui, has_kids, "Select children", "", "", "The selection has no children", ObjOp::Children);
        ui.separator();
        row(
            ui,
            meshes > 0,
            "Shade smooth",
            "",
            "Normals averaged across faces less than 60 degrees apart (hard edges stay hard)",
            "Select a mesh",
            ObjOp::Smooth,
        );
        row(ui, meshes > 0, "Shade flat", "", "Hard faceted look", "Select a mesh", ObjOp::Flat);
        row(ui, meshes > 0, "Apply scale", "", "Bake the scale into the mesh: scale becomes 1", "Select a mesh", ObjOp::ApplyScale);
        row(
            ui,
            meshes > 0,
            "Modifiers…",
            "",
            "Mirror, Subdivision Surface, Solidify, Bevel, Array, Decimate…: the Modifiers tab on the right",
            "Select a mesh",
            ObjOp::Modifiers,
        );
        let with_mods = self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| !o.mods.is_empty()));
        row(
            ui,
            with_mods,
            "Apply modifiers",
            "",
            "Bake the modifiers shown in the view into the mesh (Convert to mesh)",
            "The selection has no modifiers",
            ObjOp::ApplyMods,
        );
        let picked = self.sel.sub_count() > 0;
        let mut anchor = None;
        crate::theme::enabled_group(ui, meshes > 0, "The scene has no meshes yet", |ui| {
            crate::theme::kit::menu_button(ui, "Anchor point", |ui| {
                use ops::Anchor as A;
                for (a, label, tip, on) in [
                    (A::Bottom, "Bottom centre", "Stands on the floor: handy for props, doors and characters", true),
                    (A::Centre, "Centre", "The middle of the shape", true),
                    (A::Top, "Top centre", "For things that hang", true),
                    (A::Corner, "Lowest corner", "Lines up cleanly on the grid", true),
                    (
                        A::Selection,
                        "Selected points",
                        "The middle of the points, edges or faces picked in edit mode: put a hinge on an edge",
                        picked,
                    ),
                    (A::World, "World origin", "The middle of the scene", true),
                ] {
                    if ui
                        .add_enabled(on, crate::theme::kit::Button::new(label))
                        .on_hover_text(tip)
                        .on_disabled_hover_text("Pick points, edges or faces first")
                        .clicked()
                    {
                        anchor = Some(ObjOp::Anchor(a));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("The point an object turns, scales and snaps around. The shape itself does not move")
        });
        ui.separator();
        row(
            ui,
            meshes > 1,
            "Merge shapes",
            "",
            "Fuses them into one shell, removing what ends up inside. The last clicked acts on the others, then gets hidden",
            "Select two or more meshes",
            ObjOp::Union,
        );
        row(
            ui,
            meshes > 1,
            "Keep overlap",
            "",
            "Keeps only where they overlap. The last clicked acts on the others, then gets hidden",
            "Select two or more meshes",
            ObjOp::Intersect,
        );
        if self.kind == Kind::Level {
            row(
                ui,
                meshes > 1,
                "Subtract (carve)",
                "",
                "Carves the last clicked brush out of the others, then hides it",
                "Select the brushes to carve, then Shift-click the carving brush last",
                ObjOp::Subtract,
            );
            row(
                ui,
                meshes > 0,
                "Hollow",
                "Ctrl+Shift+H",
                "Turns a solid brush into a room with walls (thickness in the Clip options)",
                "Select a solid brush",
                ObjOp::Hollow,
            );
        }
        ui.separator();
        row(ui, n > 0, "Hide", "H", "", one, ObjOp::Hide);
        row(ui, n > 0 || self.iso.is_some(), if self.iso.is_some() { "Exit isolate" } else { "Isolate" }, "/", "", one, ObjOp::Isolate);
        anchor.or(out)
    }
    pub(super) fn set_subdivision(&mut self, scene: &mut BuildScene, level: u8) {
        let ids: Vec<ObjId> = self.sel.objs.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).collect();
        if ids.is_empty() {
            crate::modules::notify_brief("Select a mesh object first");
            return;
        }
        for id in ids {
            let Some(o) = scene.obj_mut(id) else { continue };
            let found = o.mods.iter_mut().find_map(|m| match &mut m.kind {
                modifiers::ModKind::Subsurf { levels, render_levels, .. } => Some((levels, render_levels)),
                _ => None,
            });
            match found {
                Some((view, render)) => {
                    *view = level;
                    *render = (*render).max(level);
                }
                None => {
                    if level > 0 {
                        o.mods.push(modifiers::Modifier::new(modifiers::ModKind::Subsurf {
                            levels: level,
                            render_levels: level.max(2),
                            simple: false,
                        }));
                    }
                }
            }
            o.rev = super::model::next_gen();
        }
        scene.touch();
        self.commit(scene, "subdivision level");
        crate::modules::notify_brief(format!("Subdivision level {level}"));
    }
    pub(super) fn obj_op(&mut self, scene: &mut BuildScene, op: ObjOp) {
        match op {
            ObjOp::BakeNormal => self.open_normal_bake(),
            ObjOp::Duplicate => self.run(scene, |s, sel| ops::duplicate(s, sel)),
            ObjOp::Delete => self.run(scene, |s, sel| ops::delete_selection(s, sel)),
            ObjOp::Rename => self.begin_rename(scene),
            ObjOp::Join => self.run(scene, |s, sel| ops::join(s, sel)),
            ObjOp::Parent => self.run(scene, |s, sel| ops::parent_to_active(s, sel)),
            ObjOp::Unparent => self.run(scene, |s, sel| ops::clear_parent(s, sel)),
            ObjOp::Children => ops::select_children(scene, &mut self.sel),
            ObjOp::Flat | ObjOp::Smooth => {
                let on = op == ObjOp::Smooth;
                for id in self.sel.objs.clone() {
                    if let Some(o) = scene.obj_mut(id).filter(|o| o.is_mesh()) {
                        o.smooth = on;
                        o.rev = super::model::next_gen();
                    }
                }
                scene.touch();
                self.commit(scene, if on { "shade smooth" } else { "shade flat" });
            }
            ObjOp::ApplyScale => {
                let s = self.sel.clone();
                self.run(scene, |sc, _| {
                    super::model_keys::own_shape(sc, &s.objs)?;
                    ops::apply_scale(sc, &s)
                });
            }
            ObjOp::Anchor(a) => {
                let s = self.sel.clone();
                self.run(scene, |sc, _| {
                    super::model_keys::own_shape(sc, &s.objs)?;
                    ops::set_anchor(sc, &s, a)
                });
            }
            ObjOp::Union => self.run(scene, |s, sel| ops::boolean(s, sel, super::csg::BoolOp::Union)),
            ObjOp::Subtract => self.run(scene, |s, sel| ops::boolean(s, sel, super::csg::BoolOp::Subtract)),
            ObjOp::Hollow => self.hollow(scene),
            ObjOp::Intersect => self.run(scene, |s, sel| ops::boolean(s, sel, super::csg::BoolOp::Intersect)),
            ObjOp::Modifiers => {
                self.side = SideTab::Mods;
                self.hide_side = false;
            }
            ObjOp::ApplyMods => {
                if let Err(e) = super::model_keys::own_shape(scene, &self.sel.objs) {
                    crate::modules::notify_brief(format!("{e:#}"));
                    return;
                }
                for id in self.sel.objs.clone() {
                    if let Some(o) = scene.obj_mut(id).filter(|o| !o.mods.is_empty()) {
                        let _ = modifiers::apply(o, None);
                    }
                }
                scene.touch();
                self.sel.clear_sub();
                self.sel.touch();
                self.commit(scene, "apply modifiers");
            }
            ObjOp::Hide => {
                for id in self.sel.objs.clone() {
                    if let Some(o) = scene.obj_mut(id) {
                        o.visible = false;
                    }
                }
                scene.touch();
                self.commit(scene, "hide");
            }
            ObjOp::Isolate => self.toggle_isolate(scene),
        }
    }
    fn mesh_items(&self, ui: &mut egui::Ui, scene: &BuildScene) -> Option<MeshOp> {
        ui.set_min_width(230.0);
        let o = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh());
        let n = self.sel.sub_count();
        let vs = o.map_or(0, |o| self.sel.sel_verts(&o.mesh).len());
        let ec = self.sel.edges.len();
        let edge = self.sel.mode == Mode::Edge;
        let holes = o.map_or(0, |o| meshtools::open_edges(&o.mesh).len());
        let mut out = None;
        let some = "Select something first";
        let mut row = |ui: &mut egui::Ui, on: bool, l: &str, k: &str, tip: &str, off: &str, op: MeshOp| {
            let r = ui.add_enabled(on, crate::theme::kit::Button::new(l).shortcut_text(k));
            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
            if r.on_disabled_hover_text(off).clicked() {
                out = Some(op);
                ui.close();
            }
        };
        row(
            ui,
            self.sel.mode == Mode::Face && !self.sel.faces.is_empty(),
            "Extrude individually",
            "",
            "Pull each selected face out along its own normal",
            "Select faces first (press 3)",
            MeshOp::ExtrudeEach,
        );
        row(
            ui,
            vs >= 3,
            "Fill",
            "F",
            "Make a face through the selected vertices or edges",
            "Select at least 3 vertices or 2 connected edges",
            MeshOp::Fill,
        );
        row(
            ui,
            edge && ec >= 2,
            "Bridge edge loops",
            "",
            "Join two edge loops with faces. Alt+click selects a loop, Shift+Alt+click adds another",
            "In edge mode, select two edge loops",
            MeshOp::Bridge,
        );
        crate::theme::kit::menu_button(ui, "Merge", |ui| {
            ui.set_min_width(170.0);
            row(
                ui,
                vs >= 2,
                "At center",
                "",
                "All selected vertices become one, in their middle",
                "Select two or more vertices",
                MeshOp::MergeCenter,
            );
            row(
                ui,
                vs >= 2,
                "Collapse",
                "",
                "Each connected group of selected vertices becomes one",
                "Select two or more vertices",
                MeshOp::Collapse,
            );
            row(
                ui,
                o.is_some(),
                "By distance",
                "",
                "Weld vertices that sit on top of each other (the Merge tool sets the distance)",
                "Select a mesh",
                MeshOp::ByDistance,
            );
            row(ui, o.is_some(), "Drag one onto another", "M", "The Merge tool", "Select a mesh", MeshOp::MergeTool);
        });
        row(
            ui,
            n > 0,
            "Dissolve",
            "",
            "Remove the selection but keep the surface: faces merge instead of leaving a hole",
            some,
            MeshOp::Dissolve,
        );
        row(ui, n > 0, "Delete", "X", "Leaves a hole. Dissolve keeps the surface", some, MeshOp::Delete);
        ui.separator();
        row(ui, o.is_some(), "Duplicate", "Shift+D", "", "Select a mesh", MeshOp::Duplicate);
        row(ui, n > 0, "Smooth vertices", "", "Relax the selected vertices toward their neighbours", some, MeshOp::Smooth);
        row(ui, n > 0, "Snap to grid", "", "", some, MeshOp::SnapGrid);
        ui.separator();
        row(
            ui,
            o.is_some(),
            "Triangulate",
            "",
            "Selected faces, or the whole mesh when none are selected",
            "Select a mesh",
            MeshOp::Triangulate,
        );
        row(
            ui,
            o.is_some(),
            "Tris to quads",
            "",
            "Merge neighbouring triangles that lie nearly flat",
            "Select a mesh",
            MeshOp::TrisToQuads,
        );
        ui.separator();
        row(ui, o.is_some(), "Flip normals", "", "", "Select a mesh", MeshOp::Flip);
        row(
            ui,
            o.is_some(),
            "Recalculate normals",
            "",
            "Make every face point outward. Use when parts look inside out",
            "Select a mesh",
            MeshOp::Recalc,
        );
        let hl = if holes > 0 { format!("Select holes ({holes} open edges)") } else { "Select holes".to_string() };
        row(ui, holes > 0, &hl, "", "Selects the edges that border only one face", "This mesh has no holes", MeshOp::Holes);
        out
    }
    fn command_buttons(
        &mut self,
        ui: &mut egui::Ui,
        scene: &mut BuildScene,
        cx: &mut TabCtx,
        list: Vec<(&'static str, super::model_keys::Cmd)>,
    ) {
        ui.set_min_width(210.0);
        let ctx = ui.ctx().clone();
        for (label, cmd) in list {
            let known = super::model_keys::info(cmd);
            let off = known.and_then(|i| self.missing(scene, i.3));
            if ui
                .add_enabled(off.is_none(), crate::theme::kit::Button::new(label).shortcut_text(known.map_or("", |i| i.2)))
                .on_disabled_hover_text(off.unwrap_or(""))
                .clicked()
            {
                self.exec(cmd, scene, cx, &ctx);
                ui.close();
            }
        }
    }
    pub(super) fn mesh_op(&mut self, scene: &mut BuildScene, op: MeshOp) {
        match op {
            MeshOp::MergeCenter => self.run(scene, |s, sel| ops::merge_center(s, sel, false)),
            MeshOp::Collapse => self.run(scene, |s, sel| ops::merge_center(s, sel, true)),
            MeshOp::ByDistance => {
                let e = self.merge_eps;
                self.run(scene, |s, sel| ops::weld(s, sel, e));
            }
            MeshOp::MergeTool => self.set_tool(Tool::Merge),
            MeshOp::ExtrudeEach => {
                let d = self.extrude_dist;
                self.run(scene, |s, sel| ops::extrude_individual(s, sel, d));
            }
            MeshOp::Fill => {
                let m = self.active_mat;
                self.run(scene, |s, sel| ops::fill_selection(s, sel, m));
            }
            MeshOp::Bridge => self.run(scene, |s, sel| ops::bridge_selection(s, sel)),
            MeshOp::Dissolve => self.run(scene, |s, sel| ops::dissolve_selection(s, sel)),
            MeshOp::Delete => self.run(scene, |s, sel| ops::delete_selection(s, sel)),
            MeshOp::Duplicate => self.run(scene, |s, sel| ops::duplicate(s, sel)),
            MeshOp::Smooth => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                let vs = sel.sel_verts(&o.mesh);
                meshtools::smooth(o.mesh_mut(), Some(&vs), 0.5);
                s.touch();
                Ok("smooth")
            }),
            MeshOp::Triangulate => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let f = if sel.mode == Mode::Face { sel.faces.clone() } else { HashSet::new() };
                let o = s.obj_mut(id).context("Select a mesh")?;
                meshtools::triangulate(o.mesh_mut(), &f);
                o.fix_morphs();
                sel.clear_sub();
                s.touch();
                Ok("triangulate")
            }),
            MeshOp::TrisToQuads => self.run(scene, |s, sel| {
                let id = sel.active().context("Select a mesh")?;
                let o = s.obj_mut(id).context("Select a mesh")?;
                meshtools::tris_to_quads(o.mesh_mut());
                sel.clear_sub();
                s.touch();
                Ok("tris to quads")
            }),
            MeshOp::SnapGrid => self.run(scene, |s, sel| ops::snap_to_grid(s, sel)),
            MeshOp::Flip => self.run(scene, |s, sel| ops::flip(s, sel)),
            MeshOp::Recalc => self.run(scene, |s, sel| ops::recalc_selection(s, sel)),
            MeshOp::Holes => {
                if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
                    let e = meshtools::open_edges(&o.mesh);
                    let _ = ops::set_mode(scene, &mut self.sel, Mode::Edge);
                    self.sel.clear_sub();
                    self.sel.edges = e;
                    self.sel.touch();
                }
            }
        }
    }
    pub(super) fn import_path(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, p: &std::path::Path) -> anyhow::Result<String> {
        let is_fbx = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("fbx"));
        let other = p.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| formats::CONVERTED.contains(&e.as_str()));
        if other && !cfg!(test) && !crate::platform::blender::ui::require("Opening this kind of model") {
            return Err(anyhow::anyhow!("{}. Open the file again once it is ready", crate::platform::blender::MISSING));
        }
        if (is_fbx || other) && !cfg!(test) {
            if self.converting.is_some() {
                return Err(anyhow::anyhow!("Still reading the last file. Try again when it is done"));
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let source = p.to_path_buf();
            let job = source.clone();
            std::thread::spawn(move || {
                let _ = tx.send(if is_fbx {
                    crate::import::convert::fbx_to_glb(&job)
                } else {
                    formats::convert_in(&job).and_then(|bytes| {
                        let out = std::env::temp_dir().join(format!("kiln_converted_{}_{}.glb", std::process::id(), model::next_gen()));
                        std::fs::write(&out, bytes).map(|()| out).map_err(anyhow::Error::from)
                    })
                });
            });
            self.converting = Some((rx, source));
            return Ok(format!("Reading {}…", p.file_name().and_then(|n| n.to_str()).unwrap_or("the FBX file")));
        }
        self.begin_import(scene);
        let done = import::import_file(scene, cx.shared, p)?;
        Ok(self.finish_import(scene, p, done))
    }
    fn begin_import(&mut self, scene: &mut BuildScene) {
        if self.undo.is_empty() {
            self.initialized = true;
            self.push_snap(scene, "open");
        }
    }
    pub(super) fn poll_conversion(&mut self, ctx: &egui::Context, scene: &mut BuildScene, shared: &mut Shared) {
        let Some((rx, source)) = &self.converting else { return };
        let converted = match rx.try_recv() {
            Ok(done) => done,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                crate::modules::notify_brief(format!("Reading {}…", source.file_name().and_then(|n| n.to_str()).unwrap_or("the FBX file")));
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("The conversion stopped unexpectedly")),
        };
        let source = source.clone();
        self.converting = None;
        self.begin_import(scene);
        match converted.and_then(|glb| import::import_converted(scene, shared, &source, &glb)) {
            Ok(done) => {
                let message = self.finish_import(scene, &source, done);
                crate::modules::notify_brief(message);
            }
            Err(e) => crate::modules::notify_brief(format!("Import failed: {e}")),
        }
    }
    fn finish_import(&mut self, scene: &mut BuildScene, p: &std::path::Path, (rep, roots): (import::Report, Vec<ObjId>)) -> String {
        self.sel.mode = Mode::Object;
        self.sel.set_objs(roots, scene);
        if self.active_mat.is_none_or(|m| scene.mat(m).is_none()) {
            self.active_mat = scene.materials.first().map(|m| m.id);
        }
        self.commit(scene, "import glb");
        self.focus(scene);
        let warn = match rep.warnings.len() {
            0 => String::new(),
            1 => format!(" - warning: {}", rep.warnings[0]),
            n => format!(" - {n} warnings, first: {}", rep.warnings[0]),
        };
        let vrm = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("vrm") || e.eq_ignore_ascii_case("glb")) {
            std::fs::read(p)
                .ok()
                .and_then(|b| crate::import::vrm::parse(&b))
                .map(|v| {
                    format!(
                        " - VRM {} \"{}\" by {}: {} humanoid bones, {} expressions",
                        v.version,
                        v.name,
                        v.author,
                        v.bones.len(),
                        v.expressions.len()
                    )
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        format!("Imported {}: {}{vrm}{warn}", p.file_name().and_then(|n| n.to_str()).unwrap_or("file"), rep.summary())
    }

    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui, _scene: &mut BuildScene) {
        let tb = |ui: &mut egui::Ui, on: bool, icon: &str, name: &str, key: &str, tip: &str| {
            crate::theme::tool_button(ui, icon, on, name, key, tip).clicked()
        };
        let gap = |ui: &mut egui::Ui| {
            ui.add_space(crate::theme::size::GAP_S);
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment(
                [egui::pos2(r.left() + crate::theme::size::GAP_S, r.top()), egui::pos2(r.right() - crate::theme::size::GAP_S, r.top())],
                egui::Stroke::new(crate::theme::size::SPLIT / 2.0, crate::theme::SEPARATOR),
            );
            ui.add_space(crate::theme::size::GAP_S);
        };
        let grid = |ui: &mut egui::Ui, f: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(crate::theme::size::GAP_S, crate::theme::size::GAP_S);
                f(ui);
            });
        };
        let sel = self.tool == Tool::Select;
        let level = self.kind == Kind::Level;
        let bk = !level;
        let key = |b: &'static str, o: &'static str| if bk { b } else { o };
        egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            grid(ui, &mut |ui| {
                if tb(ui, sel && self.gizmo_mode == GizmoMode::Translate, "select", "Select", key("", "Q"), "Click objects (Shift adds); drag the gizmo to transform") { self.set_tool(Tool::Select); }
                if tb(ui, self.tool == Tool::Block, "cube", if level { "Block brush" } else { "Block" }, key("", "B"), "Drag on the grid or a surface to draw a box") { self.set_tool(Tool::Block); }
                if level && tb(ui, self.tool == Tool::Room, "room", "Room", "N", "Drag to draw a room (floor, walls, open top)") { self.set_tool(Tool::Room); }
                if level && tb(ui, self.tool == Tool::Opening, "hole", "Door / window", "D", "Click a wall to cut a door, window or opening (with the door or glass)") { self.set_tool(Tool::Opening); }
                if level && tb(ui, self.tool == Tool::Path, "extrude", "Corridor / wall / stairs", "C", "Click points on the floor to lay a corridor, a wall or a flight of stairs") { self.set_tool(Tool::Path); }
                for (g, icon, l) in [(GizmoMode::Translate, "move", "Move"), (GizmoMode::Rotate, "rotate", "Rotate"), (GizmoMode::Scale, "scale", "Scale")] {
                    if tb(ui, sel && self.gizmo_mode == g, icon, l, gizmo::mode_key(g).name(), "Gizmo mode for the selection") { self.set_tool(Tool::Select); self.gizmo_mode = g; } }
            });
            gap(ui);
            grid(ui, &mut |ui| {
                for (t, icon, l, k, tip) in [(Tool::Extrude, "extrude", "Extrude", "Shift+E", "Press a face and drag to pull it out"), (Tool::Inset, "inset", "Inset", key("I", "I"), "Press a face and drag to make a smaller face inside it"), (Tool::Bevel, "bevel", "Bevel", key("Ctrl+B", "Shift+B"), "Press an edge and drag to round it off"),
                    (Tool::Curve, "path", "Edit curve", key("Tab", ""), "Edit the points of a curve (Add > Curve makes one)"), (Tool::Brush, "sculpt", "Sculpt mesh", key("", "Shift+Q"), "Sculpt with 23 brushes: build up clay, crease, grab, pull out limbs, mask"), (Tool::LoopCut, "loopcut", "Loop cut", key("Ctrl+R", "K"), "Hover an edge to preview a ring of cuts, click to cut"), (Tool::Knife, "knife", "Knife", key("K", "V"), "Click points on edges, Enter slices the faces"), (Tool::Hole, "hole", "Hole", key("", "O"), "Pick a shape, drag on a surface to size it, Enter cuts"),
                    (Tool::Subdivide, "subdiv", "Subdivide", key("", "U"), "Click a face to split it, or round the whole mesh"), (Tool::Merge, "merge", "Merge", key("M", "Shift+M"), "Drag a vertex onto another to fuse them"), (Tool::Separate, "separate", "Separate", key("P", "Shift+P"), "Click a part to make it its own object"), (Tool::Mirror, "mirror", "Mirror", key("Ctrl+M", "Shift+X"), "Flip a mesh, or copy one side onto the other"),
                    (Tool::Linked, "linked", "Select linked", key("L over a part", "L"), "Click a part to select everything connected to it")] { if self.kind.allows(t) && tb(ui, self.tool == t, icon, l, k, tip) { self.set_tool(t); } }
            });
            gap(ui);
            grid(ui, &mut |ui| {
                if level {
                    if tb(ui, self.tool == Tool::Collider, "collider", "Collider", "Shift+C", "Click brushes to set what the player collides with") { self.set_tool(Tool::Collider); }
                    if tb(ui, self.tool == Tool::Fog, "fog", "Fog wall", "Shift+F", "Draw a volume of fog") { self.set_tool(Tool::Fog); }
                    if tb(ui, self.tool == Tool::Clip, "clip", "Clip", "S", "Slice the selected brushes along a plane: 2 points in a flat view or 3 on surfaces, Tab picks the side, Enter cuts") { self.set_tool(Tool::Clip); }
                    if tb(ui, self.tool == Tool::Poly, "poly", "Poly shape", "Shift+N", "Click the outline of a room, platform or pillar on the floor, Enter raises it") { self.set_tool(Tool::Poly); }
                    if tb(ui, self.tool == Tool::Sculpt, "sculpt", "Terrain", "Shift+T", "Raise, lower, smooth, flatten and paint a terrain") { self.set_tool(Tool::Sculpt); }
                    if tb(ui, self.tool == Tool::Scatter, "scatter", "Scatter", "Shift+S", "Paint copies of an object (rocks, grass, trees) over surfaces") { self.set_tool(Tool::Scatter); }
                    if tb(ui, self.tool == Tool::Measure, "measure", "Measure", "Shift+R", "Click two points to see the distance") { self.set_tool(Tool::Measure); }
                } else {
                    if tb(ui, self.tool == Tool::Measure, "measure", "Measure", "", "Click two points to see the distance") { self.set_tool(Tool::Measure); }
                    if tb(ui, self.tool == Tool::Annotate, "brush", "Annotate", "", "Sketch notes on the model") { self.set_tool(Tool::Annotate); }
                    if tb(ui, self.tool == Tool::Bone, "bone", "Bone", "", "Drag to draw a bone chain") { self.set_tool(Tool::Bone); }
                    if tb(ui, self.tool == Tool::Pose, "pose", "Pose", "", "Rotate bones to test the skin") { self.set_tool(Tool::Pose); }
                }
                if tb(ui, self.tool == Tool::Light, "light", "Light", key("", "Shift+L"), if level { "Click to place a light" } else { "Click to place a light for previews and renders" }) { self.set_tool(Tool::Light); }
                if tb(ui, self.tool == Tool::Camera, "camera", "Camera", key("", "Shift+K"), "Click to place a camera") { self.set_tool(Tool::Camera); }
            });
            gap(ui);
            grid(ui, &mut |ui| {
                if tb(ui, self.tool == Tool::TexPaint, "brush", if level { "Texture faces" } else { "Texture" }, key("", "T"), "Click faces to apply the active texture") { self.set_tool(Tool::TexPaint); }
                if !level {
                    if tb(ui, self.tool == Tool::Weights, "bone", "Weights", "", "Paint which bones move which parts of a mesh") { self.set_tool(Tool::Weights); self.side = SideTab::Edit; self.hide_side = false; }
                    if tb(ui, self.tool == Tool::VPaint, "vcolor", "Vertex color", "", "Paint colors onto vertices") { self.set_tool(Tool::VPaint); }
                    if tb(ui, self.tool == Tool::ModelPaint, "paint3d", "Paint 3D", "", "Paint directly on the model's texture") { self.set_tool(Tool::ModelPaint); }
                }
                if tb(ui, self.uv.open, "uv", "UV editor", "Shift+U", "Lay the faces out on the texture by hand") { self.uv.open = !self.uv.open; }
            });
        });
    }

    fn material_of(scene: &mut BuildScene, tex: u32, name: &str) -> MatId {
        match scene.materials.iter().find(|m| m.tex == Some(tex) && m.shader_id.is_none()) {
            Some(m) => m.id,
            None => scene.new_material(name, Some(tex)),
        }
    }
    fn anim_badge(ui: &egui::Ui, rect: Rect) {
        let c = rect.right_top() + vec2(-9.0, 9.0);
        ui.painter().circle_filled(c, 7.0, crate::theme::a(crate::theme::SHADOW, 190));
        ui.painter().add(egui::Shape::convex_polygon(
            vec![c + vec2(-2.5, -3.5), c + vec2(3.5, 0.0), c + vec2(-2.5, 3.5)],
            crate::theme::WARNING,
            egui::Stroke::NONE,
        ));
    }
    fn drop_on_model(&mut self, ctx: &egui::Context, scene: &mut BuildScene, what: DropMat) {
        let Some(p) = ctx.input(|i| i.pointer.latest_pos()).filter(|p| self.vp_rect.contains(*p)) else { return };
        let shift = ctx.input(|i| i.modifiers.shift);
        let Some(h) = self.pick_obj(scene, self.ray(self.vp_rect, p)) else { return };
        if !scene.obj(h.id).is_some_and(|o| o.is_mesh()) {
            return;
        }
        let id = match what {
            DropMat::Existing(m) => m,
            DropMat::Texture(t, n) => Self::material_of(scene, t, &n),
        };
        if let Some(o) = scene.obj_mut(h.id) {
            let m = o.mesh_mut();
            match (shift, h.face) {
                (true, Some(f)) => m.faces[f as usize].m = Some(id),
                _ => {
                    for f in m.faces.iter_mut() {
                        f.m = Some(id);
                    }
                }
            }
        }
        self.active_mat = Some(id);
        scene.touch();
        self.commit(scene, "apply material");
    }
    fn poll_refs(&mut self, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.poll_sprites(scene, cx);
        for (k, key) in [(0u8, "ref_0"), (1, "ref_1"), (2, "ref_2")] {
            if let Some(p) = crate::ui::files::take(key) {
                match std::fs::read(&p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) {
                    Some((w, h, px)) => {
                        let n = p.file_stem().map_or("image".to_string(), |s| s.to_string_lossy().to_string());
                        ops::add_reference(scene, &mut self.sel, cx.shared, &n, w, h, px, k, self.ref_opacity);
                        self.commit(scene, "add reference");
                    }
                    None => crate::modules::notify_brief("That file is not an image Kiln can read"),
                }
            }
        }
    }
    fn references_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        crate::theme::section(ui, "Reference images");
        crate::theme::note(ui, crate::theme::Tone::Teal, "For tracing in Front, Side or Top view. Never exported.");
        ui.horizontal_wrapped(|ui| {
            ui.label("Add");
            for (key, l) in [("ref_0", "Front…"), ("ref_1", "Side…"), ("ref_2", "Top…")] {
                if crate::theme::btn_any(ui, l).clicked() {
                    crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS));
                }
            }
        });
        let any = scene.objects.iter().any(|o| o.reference);
        crate::theme::enabled_group(ui, any, "There are no reference objects yet", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Opacity");
                let r = ui.add(crate::theme::slider(&mut self.ref_opacity, 0.05..=1.0).show_value(false));
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    ops::set_reference_opacity(scene, cx.shared, self.ref_opacity);
                }
            });
            let hidden = scene.objects.iter().filter(|o| o.reference).all(|o| !o.visible);
            if crate::theme::btn_any(ui, if hidden { "Show all" } else { "Hide all" }).clicked() {
                for o in scene.objects.iter_mut().filter(|o| o.reference) {
                    o.visible = hidden;
                }
                scene.touch();
                self.commit(scene, "references");
            }
        });
        if any {
            crate::theme::note(ui, crate::theme::Tone::Teal, "To move or size one, unlock it in the outliner.");
        }
    }
    pub(super) fn shapes_shelf(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        for group in ["", "foliage", "character"] {
            if !group.is_empty() {
                ui.separator();
            }
            let shown: Vec<&emesh::Prim> =
                emesh::PRIMS.iter().filter(|p| p.group == group && (self.shelf_shows(p.label) || self.shelf_shows(p.short))).collect();
            for p in shown {
                self.tile(ui, scene, cx, p.key, p.short, Some(p.key), None);
            }
        }
        ui.separator();
        for (k, l) in [("omni", "Light"), ("spot", "Spot"), ("dir", "Sun"), ("spawn", "Spawn"), ("empty", "Marker")] {
            if !self.shelf_shows(l) {
                continue;
            }
            self.tile(ui, scene, cx, &format!("ent:{k}"), l, None, Some(k));
        }
        if self.kind == Kind::Level {
            self.level_shelf(ui, scene, cx);
        }
    }
    pub(super) fn texture_shelf(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let level = self.kind == Kind::Level;
        if level {
            self.shelf_filter_ui(ui, scene);
            ui.separator();
        }
        let mut mats: Vec<(MatId, String, Option<u32>, [f32; 3])> = scene
            .materials
            .iter()
            .map(|m| (m.id, m.name.clone(), m.tex, m.color))
            .filter(|(id, n, _, _)| self.shelf_shows(n) && (!level || self.shelf_keep(scene, *id, n)))
            .collect();
        if level && self.lv.tex_filter == 2 {
            mats.sort_by_key(|m| self.lv.recent.iter().position(|r| *r == m.0).unwrap_or(usize::MAX));
        }
        for (id, name, tex, color) in mats {
            let (rect, r) = ui.allocate_exact_size(super::docks::TILE, egui::Sense::click_and_drag());
            if let Some(t) = tex.and_then(|t| self.thumb(ui.ctx(), cx.shared, t)) {
                ui.painter().image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            } else {
                ui.painter().rect_filled(
                    rect,
                    2.0,
                    Color32::from_rgb((color[0] * 255.0) as u8, (color[1] * 255.0) as u8, (color[2] * 255.0) as u8),
                );
            }
            let on = self.active_mat == Some(id);
            ui.painter().rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { crate::theme::ACCENT } else { crate::theme::SELECTED }),
                egui::StrokeKind::Inside,
            );
            if scene.mat(id).is_some_and(|m| m.fav) {
                ui.painter().circle_filled(rect.right_top() + vec2(-7.0, 7.0), 4.0, crate::theme::ACCENT);
            }
            let used = if level { format!("\nused on {} face(s)", self.uses_of(id)) } else { String::new() };
            let r = r.on_hover_text(format!(
                "{name}{used}\nclick: assign to selection\ndrag onto an object: apply (Shift = one face)\nright-click: more"
            ));
            if r.clicked() {
                self.active_mat = Some(id);
                let sel = self.sel.clone();
                self.run(scene, |s, _| ops::assign_material(s, &sel, id));
            }
            if let Some(t) = tex {
                if crate::texgen::anim::store_has(t) {
                    Self::anim_badge(ui, rect);
                }
            }
            if r.dragged() {
                self.mat_drag = Some(tex.unwrap_or(u32::MAX));
            }
            if r.drag_stopped() {
                self.drop_on_model(ui.ctx(), scene, DropMat::Existing(id));
            }
            r.context_menu(|ui| {
                if crate::theme::btn(ui, "Use as active (no assign)").clicked() {
                    self.active_mat = Some(id);
                    ui.close();
                }
                if level {
                    let fav = scene.mat(id).is_some_and(|m| m.fav);
                    if crate::theme::btn_any(ui, if fav { "Unstar" } else { "Star" })
                        .on_hover_text("Starred textures have their own filter in the browser")
                        .clicked()
                    {
                        if let Some(m) = scene.mat_mut(id) {
                            m.fav = !fav;
                        }
                        self.commit(scene, "star texture");
                        ui.close();
                    }
                    if let Some(a) = self.active_mat.filter(|a| *a != id) {
                        let an = scene.mat(a).map(|m| m.name.clone()).unwrap_or_default();
                        if crate::theme::btn_any(ui, format!("Replace everywhere with {an}"))
                            .on_hover_text("Every face in the level that uses this texture gets the active one")
                            .clicked()
                        {
                            let n = self.replace_material(scene, id, a);
                            self.commit(scene, "replace texture");
                            crate::modules::notify_brief(crate::pl(format!("{n} face(s) changed")));
                            ui.close();
                        }
                    }
                }
                if crate::theme::btn(ui, "Select faces with this material").clicked() {
                    if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) {
                        let fs: HashSet<usize> = o.mesh.faces.iter().enumerate().filter(|(_, f)| f.m == Some(id)).map(|(i, _)| i).collect();
                        let _ = ops::set_mode(scene, &mut self.sel, Mode::Face);
                        self.sel.faces = fs;
                        self.sel.touch();
                    }
                    ui.close();
                }
                if crate::theme::btn(ui, "Edit material…").clicked() {
                    self.active_mat = Some(id);
                    self.side = SideTab::Look;
                    self.hide_side = false;
                    ui.close();
                }
                if crate::theme::btn(ui, "Duplicate").clicked() {
                    if let Some(m) = scene.mat(id).cloned() {
                        let nid = scene.new_material(&format!("{}_copy", m.name), m.tex);
                        let n = scene.mat_mut(nid).unwrap();
                        let (i, nm) = (n.id, n.name.clone());
                        *n = Material { id: i, name: nm, ..m };
                        self.active_mat = Some(nid);
                        self.commit(scene, "dup material");
                    }
                    ui.close();
                }
                if crate::theme::btn_if(ui, scene.materials.len() > 1, crate::theme::danger("Delete"))
                    .on_disabled_hover_text("The last one has to stay")
                    .clicked()
                {
                    scene.materials.retain(|m| m.id != id);
                    let fb = scene.materials[0].id;
                    for o in scene.objects.iter_mut().filter(|o| o.is_mesh()) {
                        if o.mesh.faces.iter().any(|f| f.m == Some(id)) {
                            for f in o.mesh_mut().faces.iter_mut() {
                                if f.m == Some(id) {
                                    f.m = Some(fb);
                                }
                            }
                        }
                    }
                    if self.active_mat == Some(id) {
                        self.active_mat = Some(fb);
                    }
                    scene.touch();
                    self.commit(scene, "delete material");
                    ui.close();
                }
            });
        }
        let q = self.lv.tex_q.trim().to_lowercase();
        let show_free = !level || self.lv.tex_filter == 0;
        let free: Vec<(u32, String)> = cx
            .shared
            .textures
            .iter()
            .filter(|t| {
                show_free && (q.is_empty() || t.name.to_lowercase().contains(&q)) && !scene.materials.iter().any(|m| m.tex == Some(t.id))
            })
            .map(|t| (t.id, t.name.clone()))
            .collect();
        if !free.is_empty() {
            ui.separator();
        }
        for (tid, name) in free {
            if !self.shelf_shows(&name) {
                continue;
            }
            let (rect, r) = ui.allocate_exact_size(super::docks::TILE, egui::Sense::click_and_drag());
            if let Some(t) = self.thumb(ui.ctx(), cx.shared, tid) {
                ui.painter().image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            }
            ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, crate::theme::SELECTED), egui::StrokeKind::Inside);
            let animated = crate::texgen::anim::store_has(tid);
            if animated {
                Self::anim_badge(ui, rect);
            }
            let r = r.on_hover_text(format!(
                "{name}{}\ndrag onto a model to apply it (Shift = one face)\nclick: apply to the selection",
                if animated { " (animated)" } else { "" }
            ));
            if r.dragged() {
                self.mat_drag = Some(tid);
            }
            if r.drag_stopped() {
                self.drop_on_model(ui.ctx(), scene, DropMat::Texture(tid, name.clone()));
            }
            if r.clicked() {
                let m = Self::material_of(scene, tid, &name);
                self.active_mat = Some(m);
                if self.sel.objs.is_empty() {
                    self.commit(scene, "new material");
                } else {
                    let sel = self.sel.clone();
                    self.run(scene, |s, _| ops::assign_material(s, &sel, m));
                }
            }
        }
        crate::theme::icon_menu(ui, "plus", "", |ui| {
            ui.label("New material from shared texture:");
            let texs: Vec<(u32, String)> = cx.shared.textures.iter().map(|t| (t.id, t.name.clone())).collect();
            if texs.is_empty() {
                crate::theme::note(ui, crate::theme::Tone::Teal, "(no textures yet - make some in Paint)");
            }
            for (id, name) in texs {
                if crate::theme::btn_any(ui, &name).clicked() {
                    let m = scene.new_material(&name, Some(id));
                    self.active_mat = Some(m);
                    self.commit(scene, "new material");
                    ui.close();
                }
            }
            ui.separator();
            if crate::theme::btn(ui, "Flat color material").clicked() {
                let m = scene.new_material("colour", None);
                self.active_mat = Some(m);
                self.commit(scene, "new material");
                ui.close();
            }
        })
        .response
        .on_hover_text("New material");
    }

    pub(super) fn side_body(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let level = self.kind == Kind::Level;
        match self.side {
            SideTab::Mods => self.modifiers_panel(ui, scene),
            SideTab::Edit if self.tool == Tool::Weights => self.weight_panel(ui, scene),
            SideTab::Edit => {
                self.inspector(ui, scene, cx);
                if level {
                    self.shape_ui(ui, scene);
                    self.terrain_ui(ui, scene, cx);
                }
                self.fog_panel(ui, scene);
                self.sprite_panel(ui, scene, cx);
                self.mesh_panel(ui, scene);
                self.shape_keys(ui, scene);
                if self.kind == Kind::Model {
                    self.curve_panel(ui, scene);
                    self.text_panel(ui, scene);
                    self.lattice_panel(ui, scene);
                    self.vertex_group_panel(ui, scene);
                    self.rig_panel(ui, scene);
                    egui::CollapsingHeader::new("Multiresolution").id_salt("model_multires").show(ui, |ui| self.multires_rows(ui, scene));
                    self.physics_panel(ui, scene);
                }
            }
            SideTab::Look => {
                self.material_panel(ui, scene, cx);
                self.uv_section(ui, scene, cx);
                if !level {
                    self.paint_panel(ui, scene, cx);
                    self.vcolor_panel(ui, scene);
                }
            }
            SideTab::Scene => {
                if level {
                    self.layers_ui(ui, scene);
                    self.level_scene_ui(ui, scene, cx);
                }
                self.world_picture(ui, scene, cx.shared);
                self.references_ui(ui, scene, cx);
            }
        }
    }
    pub(super) fn tile(
        &mut self,
        ui: &mut egui::Ui,
        scene: &mut BuildScene,
        cx: &mut TabCtx,
        id: &str,
        label: &str,
        prim: Option<&'static str>,
        ent: Option<&str>,
    ) {
        let (rect, r) = ui.allocate_exact_size(super::docks::TILE, egui::Sense::click_and_drag());
        let p = ui.painter_at(rect);
        if ui.is_rect_visible(rect) {
            p.rect_filled(rect, 4.0, if r.hovered() { crate::theme::CONTROL } else { crate::theme::DOCK });
            let c = rect.center() - vec2(0.0, 6.0);
            if let Some(k) = prim {
                p.extend(thumb_shapes(k, c));
            } else if let Some(icon) = ent.and_then(|e| match e {
                "shape" => Some("cube"),
                "decal" => Some("decal"),
                e if super::entities::class(e).is_some_and(|c| c.kind == 1) => Some("trigger"),
                e if super::entities::class(e).is_some() => Some("entity"),
                _ => None,
            }) {
                crate::theme::glyph(
                    &p,
                    icon,
                    c,
                    if icon == "trigger" {
                        crate::theme::ACCENT
                    } else if icon == "entity" {
                        crate::theme::GROUP_6
                    } else {
                        crate::theme::TEXT
                    },
                );
            } else {
                let col = match ent {
                    Some("spawn") => crate::theme::SUCCESS,
                    Some("empty") => crate::theme::GROUP_6,
                    _ => crate::theme::WARNING,
                };
                p.circle_filled(c, 9.0, col);
                p.circle_stroke(c, 9.0, egui::Stroke::new(1.5, crate::theme::BACKGROUND));
            }
            p.text(
                rect.center_bottom() - vec2(0.0, 3.0),
                egui::Align2::CENTER_BOTTOM,
                label,
                egui::FontId::proportional(crate::theme::text::SMALL),
                crate::theme::TEXT_SECONDARY,
            );
        }
        let r = r.on_hover_text(format!("{label}: drag into the view, or click to drop it at the view centre"));
        if r.drag_started() {
            self.shelf_drag = Some(id.to_string());
        }
        if r.clicked()
            && self.kind == Kind::Level
            && (id.starts_with("shape:") || id == "decal" || id.strip_prefix("ent:").is_some_and(|c| super::entities::class(c).is_some()))
        {
            let pl = self.place(self.view_center(), 0.0);
            self.set_tool(Tool::Select);
            self.level_drop(scene, cx, id, &pl);
            return;
        }
        if r.clicked() {
            let pl = self.place(self.view_center(), 0.0);
            self.set_tool(Tool::Select);
            if let Some(e) = ent {
                ops::add_entity(scene, &mut self.sel, e, &pl);
                self.commit(scene, "add entity");
            } else {
                let m = self.active_mat;
                if ops::add_primitive(scene, &mut self.sel, cx.shared, id, &pl, m).is_some() {
                    self.commit(scene, "add shape");
                }
            }
        }
    }

    pub(super) fn scene_list(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, h: f32) {
        if self.order.0 != scene.sgen || self.order.1.len() != scene.objects.len() {
            self.order = (scene.sgen, scene.ordered());
        }
        let q = self.list_q.to_lowercase();
        let order: Vec<(usize, usize)> = self
            .order
            .1
            .iter()
            .copied()
            .filter(|(i, _)| q.is_empty() || scene.objects.get(*i).is_some_and(|o| o.name.to_lowercase().contains(&q)))
            .collect();
        let mut toggles: Vec<(ObjId, u8)> = vec![];
        let mut clicks: Vec<(ObjId, egui::Modifiers)> = vec![];
        let mut colliders: Vec<(ObjId, Option<u8>, Option<bool>)> = vec![];
        let mut ctx_op: Option<ObjOp> = None;
        egui::ScrollArea::vertical().id_salt("objlist").max_height(h.max(crate::theme::size::ROW)).auto_shrink([false, false]).show_rows(
            ui,
            crate::theme::size::CONTROL,
            order.len(),
            |ui, range| {
                for k in range {
                    let (i, depth) = order[k];
                    let Some(o) = scene.objects.get(i) else { continue };
                    let slot = crate::theme::look::row_slot(ui);
                    let row = ui.horizontal(|ui| {
                        ui.set_min_height(crate::theme::size::CONTROL);
                        ui.add_space(crate::theme::size::GAP_S + depth as f32 * crate::theme::size::GAP_L);
                        let kind = match o.kind {
                            ObjKind::Mesh => "mesh",
                            ObjKind::Light => "light",
                            ObjKind::Spawn => "spawn",
                            ObjKind::Empty => "empty",
                            ObjKind::Bone => "bone",
                            ObjKind::Camera => "camera",
                        };
                        crate::theme::kind_icon(
                            ui,
                            kind,
                            if self.sel.objs.contains(&o.id) { crate::theme::ACCENT } else { crate::theme::TEXT_MUTED },
                        );
                        let on = self.sel.objs.contains(&o.id);
                        let r = crate::theme::kit::selectable_label(ui, false, o.name.as_str());
                        if r.clicked() || (r.secondary_clicked() && !on) {
                            clicks.push((o.id, if r.clicked() { ui.input(|i| i.modifiers) } else { egui::Modifiers::NONE }));
                        }
                        r.context_menu(|ui| {
                            if let Some(op) = self.object_items(ui, scene) {
                                ctx_op = Some(op);
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(6.0);
                            if crate::theme::lock_toggle(ui, o.locked).clicked() {
                                toggles.push((o.id, 1));
                            }
                            if crate::theme::eye_toggle(ui, o.visible).clicked() {
                                toggles.push((o.id, 0));
                            }
                            if o.fog.is_some() {
                                ui.small("fog");
                            } else if o.cutter {
                                ui.small("hole");
                            } else if o.is_mesh() {
                                let c = o.collision;
                                let r = crate::theme::collider_toggle(
                                    ui,
                                    c.role(),
                                    &format!("{}\nClick: none > mesh + collider > collider only. Right-click for options", c.label()),
                                );
                                if r.clicked() {
                                    colliders.push((o.id, Some((c.role() + 1) % 3), None));
                                }
                                r.context_menu(|ui| {
                                    for (k, l) in [(0u8, "No collider"), (1, "Mesh + collider"), (2, "Collider only")] {
                                        if crate::theme::kit::selectable_label(ui, c.role() == k, l).clicked() {
                                            colliders.push((o.id, Some(k), None));
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    if ui
                                        .add_enabled(c.role() != 0, crate::theme::kit::Button::selectable(c.convex(), "Convex shape"))
                                        .on_disabled_hover_text("Give it a collider first")
                                        .clicked()
                                    {
                                        colliders.push((o.id, None, Some(!c.convex())));
                                        ui.close();
                                    }
                                });
                            }
                        });
                    });
                    if self.sel.objs.contains(&o.id) {
                        crate::theme::look::row_in_slot(ui, slot, row.response.rect, crate::theme::look::State::Selected);
                    }
                }
            },
        );
        if scene.objects.is_empty() {
            crate::theme::empty_note(ui, "star", "Empty", "Press B and drag in the view, or drag a shape in from the shelf below.");
        }
        for (id, m) in clicks {
            if self.sel.mode != Mode::Object {
                self.set_mode(scene, Mode::Object);
            }
            let ord: Vec<ObjId> = order.iter().filter_map(|(i, _)| scene.objects.get(*i).map(|o| o.id)).collect();
            let ids = super::multisel::list_click(&self.sel.objs, &ord, &mut self.list_anchor, id, m);
            self.sel.set_objs(ids, scene);
        }
        for (id, role, conv) in colliders {
            let ids = if self.sel.objs.contains(&id) { self.sel.objs.clone() } else { vec![id] };
            self.set_collision(scene, &ids, role, conv);
        }
        for (id, k) in toggles {
            if let Some(o) = scene.obj_mut(id) {
                if k == 0 {
                    o.visible = !o.visible;
                } else {
                    o.locked = !o.locked;
                }
            }
            scene.touch();
            self.commit(scene, if k == 0 { "visibility" } else { "lock" });
        }
        if let Some(op) = ctx_op {
            self.obj_op(scene, op);
        }
    }

    pub(super) fn set_collision(&mut self, scene: &mut BuildScene, ids: &[ObjId], role: Option<u8>, convex: Option<bool>) {
        for id in ids {
            if let Some(o) = scene.obj_mut(*id) {
                if o.is_mesh() && o.fog.is_none() && !o.cutter {
                    let c = role.map_or(o.collision, |r| o.collision.with_role(r));
                    o.collision = convex.map_or(c, |x| c.with_convex(x));
                }
            }
        }
        scene.touch();
        self.commit(scene, "collider");
    }
    fn fog_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let ids: Vec<ObjId> = self.sel.objs.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).collect();
        if ids.is_empty() {
            return;
        }
        let cur = ids.iter().find_map(|i| scene.obj(*i).and_then(|o| o.fog.clone()));
        let all = ids.iter().all(|i| scene.obj(*i).is_some_and(|o| o.fog.is_some()));
        if cur.is_none() {
            return;
        }
        ui.separator();
        ui.label(egui::RichText::new("Fog wall").strong());
        if crate::theme::btn_any(ui, if all { "Turn back into mesh" } else { "Turn into fog wall" })
            .on_hover_text("Exports as a trigger volume filled with fog, sized to this mesh's bounding box, instead of a model")
            .clicked()
        {
            for id in &ids {
                if let Some(o) = scene.obj_mut(*id) {
                    if all {
                        o.fog = None;
                    } else if o.fog.is_none() {
                        o.fog = Some(FogVol::default());
                        o.collision = Collision::None;
                        o.cutter = false;
                    }
                }
            }
            scene.touch();
            self.commit(scene, "fog wall");
            return;
        }
        let (true, Some(mut f)) = (all, cur) else { return };
        let (mut ch, mut done) = (false, false);
        ui.horizontal_wrapped(|ui| {
            ui.label("colour");
            if crate::theme::color_rgb(ui, &mut f.color).changed() {
                ch = true;
                done = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("density");
            let r = ui.add(crate::theme::drag_value(&mut f.density).speed(0.02).range(0.0..=8.0));
            ch |= r.changed();
            done |= r.drag_stopped() || r.lost_focus();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("edge softness");
            let r = ui.add(crate::theme::drag_value(&mut f.edge).speed(0.01).range(0.0..=1.0));
            ch |= r.changed();
            done |= r.drag_stopped() || r.lost_focus();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("shape");
            for (k, l) in [(0u8, "Box"), (1, "Ellipsoid"), (2, "Cylinder"), (3, "Cone")] {
                if crate::theme::kit::selectable_label(ui, f.kind() == k, l).clicked() && f.kind() != k {
                    f.shape = k;
                    f.ellipsoid = k == 1;
                    ch = true;
                    done = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("emission");
            if crate::theme::color_rgb(ui, &mut f.emission).changed() {
                ch = true;
                done = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut on = f.noise > 0.0;
            if crate::forge_ui::toggle(
                ui,
                &mut on,
                "density noise",
                "Godot's density texture, as generated 3D noise. Exports to Godot only; not shown in this preview",
            ) {
                f.noise = if on { 0.05 } else { 0.0 };
                ch = true;
                done = true;
            }
            if on {
                let r = ui.add(crate::theme::drag_value(&mut f.noise).speed(0.002).range(0.001..=1.0).prefix("frequency "));
                ch |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("height falloff");
            let r = ui.add(crate::theme::drag_value(&mut f.height_falloff).speed(0.01).range(0.0..=64.0));
            ch |= r.changed();
            done |= r.drag_stopped() || r.lost_focus();
        });
        if crate::forge_ui::toggle(
            ui,
            &mut f.blocks,
            "Blocks movement",
            "Adds a StaticBody3D so nothing can walk through. Off = only the Area3D, which detects bodies entering",
        ) {
            ch = true;
            done = true;
        }
        ui.small("Godot needs the Forward+ renderer for volumetric fog");
        if ch {
            for id in &ids {
                if let Some(o) = scene.obj_mut(*id) {
                    o.fog = Some(f.clone());
                }
            }
        }
        if done {
            scene.touch();
            self.commit(scene, "fog wall");
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some(id) = self.sel.active() else {
            ui.add_space(12.0);
            crate::theme::empty_note(
                ui,
                "select",
                "Nothing selected",
                "Click an object in the view or the outliner to see its properties here.",
            );
            return;
        };
        crate::theme::section(ui, "Object");
        let Some(mut o) = scene.obj(id).map(|o| o.clone_light()) else { return };
        let (mut changed, mut done, mut structural) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            ui.label("name");
            if let Some(n) = buffered_text(ui, egui::Id::unique(("obj_name", id)), &o.name) {
                o.name = scene.unique_name(&n, Some(id));
                scene.reindex();
                structural = true;
                done = true;
                changed = true;
            }
        });
        let (c1, d1) = Self::f3(ui, "pos", &mut o.pos, 0.05, false);
        let (c2, d2) = Self::f3(ui, "rot", &mut o.rot, 1.0, true);
        let (c3, d3) = Self::f3(ui, "scale", &mut o.scl, 0.02, false);
        changed |= c1 | c2 | c3;
        done |= d1 | d2 | d3;
        if let Some(l) = &mut o.light {
            ui.horizontal_wrapped(|ui| {
                ui.label("kind");
                for (k, n) in [(LightKind::Omni, "Omni"), (LightKind::Spot, "Spot"), (LightKind::Dir, "Sun"), (LightKind::Area, "Area")] {
                    if crate::theme::kit::selectable_value(ui, &mut l.kind, k, n).changed() {
                        changed = true;
                        done = true;
                        structural = true;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("color");
                if crate::theme::color_rgb(ui, &mut l.color).changed() {
                    changed = true;
                    done = true;
                    structural = true;
                }
                ui.label("energy");
                let r = ui.add(crate::theme::drag_value(&mut l.energy).speed(0.05).range(0.0..=100.0));
                if r.changed() {
                    changed = true;
                    structural = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
            });
            if self.kind == Kind::Model {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if l.kind == LightKind::Area { "size" } else { "softness" });
                    let r = ui
                        .add(crate::theme::drag_value(&mut l.size).speed(0.005).range(0.0..=100.0))
                        .on_hover_text("Bigger lights make softer shadows in the path traced render");
                    if r.changed() {
                        changed = true;
                        structural = true;
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        done = true;
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("range");
                let r = ui.add(crate::theme::drag_value(&mut l.range).speed(0.1).range(0.1..=500.0));
                if r.changed() {
                    changed = true;
                    structural = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
                if l.kind == LightKind::Spot {
                    ui.label("angle");
                    let r = ui.add(crate::theme::drag_value(&mut l.angle).range(1.0..=89.0));
                    if r.changed() {
                        changed = true;
                        structural = true;
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        done = true;
                    }
                }
            });
        }
        if o.kind == ObjKind::Empty && o.instance.is_none() {
            ui.horizontal_wrapped(|ui| {
                ui.label("shown as");
                let at = (o.empty_shape as usize).min(collections::EMPTY_SHAPES.len() - 1);
                crate::theme::kit::ComboBox::from_id_salt(("empty_shape", id)).selected_text(collections::EMPTY_SHAPES[at]).show_ui(
                    ui,
                    |ui| {
                        for (i, n) in collections::EMPTY_SHAPES.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, i == at, *n).clicked() {
                                o.empty_shape = i as u8;
                                changed = true;
                                done = true;
                                structural = true;
                            }
                        }
                    },
                );
            });
        }
        if o.instance.is_some() {
            ui.small("A collection instance: move it like any object. Edit the originals and it follows.");
        }
        if o.kind == ObjKind::Bone {
            ui.horizontal_wrapped(|ui| {
                ui.label("length");
                let r = ui.add(crate::theme::drag_value(&mut o.length).speed(0.02).range(0.02..=100.0));
                if r.changed() {
                    changed = true;
                    structural = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
            });
            ui.small("Child bones start at this bone's tail. Ctrl+P parents meshes to a bone.");
        }
        {
            let classes: &[&str] = match (&o.light, &o.cam, o.is_mesh()) {
                (Some(l), _, _) => match l.kind {
                    LightKind::Omni => &["Light3D", "OmniLight3D"],
                    LightKind::Spot => &["Light3D", "SpotLight3D"],
                    _ => &["Light3D", "DirectionalLight3D"],
                },
                (_, Some(_), _) => &["Camera3D"],
                (_, _, true) => &["GeometryInstance3D"],
                _ => &[],
            };
            if !classes.is_empty() {
                egui::CollapsingHeader::new("All Godot settings").id_salt(("obj_engine", id)).show(ui, |ui| {
                    if crate::godot_props::props_ui(ui, classes, &mut o.engine, "obj") {
                        changed = true;
                        done = true;
                    }
                    if crate::godot_props::links_ui(ui, classes, &mut o.links, cx.shared, "objl") {
                        changed = true;
                        done = true;
                    }
                });
            }
        }
        if let Some(c) = &mut o.cam {
            ui.horizontal_wrapped(|ui| {
                ui.label("fov");
                let r = ui.add(crate::theme::drag_value(&mut c.fov).range(5.0..=120.0));
                if r.changed() {
                    changed = true;
                    structural = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
                ui.label("near");
                let r = ui.add(crate::theme::drag_value(&mut c.near).speed(0.01).range(0.01..=10.0));
                if r.changed() {
                    changed = true;
                    structural = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
                ui.label("far");
                let r = ui.add(crate::theme::drag_value(&mut c.far).speed(1.0).range(1.0..=5000.0));
                if r.changed() {
                    changed = true;
                    structural = true;
                }
                if r.drag_stopped() || r.lost_focus() {
                    done = true;
                }
            });
            let fov = c.fov;
            if crate::theme::btn(ui, "Look through").clicked() {
                let w = scene.world_of(id);
                self.cam.look_through(w, fov);
            }
        }
        if self.kind == Kind::Level {
            let (c, d) = self.entity_ui(ui, scene, cx, &mut o);
            changed |= c;
            done |= d;
            if c {
                structural = true;
            }
        }
        if o.kind != ObjKind::Light {
            ui.separator();
            ui.small("custom properties -> glTF extras");
            let keys: Vec<String> = o.props.keys().cloned().collect();
            let mut del = None;
            for k in keys {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&k);
                    let cur = o.props.get(&k).cloned().unwrap_or_default();
                    if let Some(n) = buffered_text(ui, egui::Id::unique(("obj_prop", id, &k)), &cur) {
                        o.props.insert(k.clone(), n);
                        changed = true;
                        done = true;
                        structural = true;
                    }
                    if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                        del = Some(k.clone());
                    }
                });
            }
            if let Some(k) = del {
                o.props.remove(&k);
                changed = true;
                done = true;
                structural = true;
            }
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_prop.0).hint_text("key").desired_width(70.0));
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_prop.1).hint_text("value").desired_width(70.0));
                if crate::theme::small(ui, "+ property").clicked() && !self.new_prop.0.is_empty() {
                    o.props.insert(self.new_prop.0.clone(), self.new_prop.1.clone());
                    self.new_prop = Default::default();
                    changed = true;
                    done = true;
                    structural = true;
                }
            });
        }
        if changed {
            if let Some(t) = scene.obj_mut(id) {
                let rev = t.rev;
                let mesh = t.mesh.clone();
                let morphs = std::mem::take(&mut t.morphs);
                let skin = t.skin.take();
                let mods = std::mem::take(&mut t.mods);
                *t = o;
                t.mesh = mesh;
                t.rev = rev;
                t.morphs = morphs;
                t.skin = skin;
                t.mods = mods;
            }
            if structural {
                scene.touch();
            } else {
                scene.touch_xf();
            }
        }
        if done && changed {
            self.commit(scene, "inspector");
        }
    }

    fn mesh_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) else { return };
        crate::theme::section(ui, "Mesh");
        if let Some(st) = scene.skin_status(o) {
            let bad = !st.ends_with("OK");
            ui.label(egui::RichText::new(st).small().color(if bad { crate::theme::WARNING } else { crate::theme::TEXT_MUTED }));
        }
        let meshes: Vec<bool> = self.sel.objs.iter().filter_map(|i| scene.obj(*i)).filter(|o| o.is_mesh()).map(|o| o.smooth).collect();
        ui.horizontal_wrapped(|ui| { ui.label("Shading");
            let mut cur = if meshes.iter().all(|s| *s) { 1u8 } else if meshes.iter().all(|s| !*s) { 0 } else { 2 };
            if crate::theme::segmented(ui, &mut cur, &[(0u8, "Flat", "Hard faceted look. Applies to every selected mesh"), (1, "Smooth", "Smooth shading: normals averaged across faces less than 60 degrees apart (hard edges stay hard). Applies to every selected mesh")]) { self.obj_op(scene, if cur == 1 { ObjOp::Smooth } else { ObjOp::Flat }); }
            if cur == 2 { ui.weak("(mixed)"); } });
        if self.sel.mode == Mode::Object {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Edit mesh").on_hover_text("Tab. Then 1 vertex, 2 edge, 3 face").clicked() {
                    self.set_mode(scene, Mode::Face);
                }
            });
        } else {
            ui.label(
                egui::RichText::new(format!("{} selected: {}", self.sel.mode.label().to_lowercase(), self.sel.sub_count()))
                    .small()
                    .color(crate::theme::TEXT_MUTED),
            );
        }
    }
    fn uv_section(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        crate::theme::section(ui, "Texture mapping");
        self.uv_panel(ui, scene, cx);
        if crate::theme::btn(ui, "UV editor…").on_hover_text("Lay the faces out on the texture by hand (Shift+U)").clicked() {
            self.uv.open = true;
        }
    }

    fn uv_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some((id, faces)) = ops::target_faces(scene, &self.sel) else {
            crate::theme::note(ui, crate::theme::Tone::Teal, "Select faces (3) or an object to edit mapping.");
            return;
        };
        let Some(f0) = faces.first().and_then(|f| scene.obj(id).and_then(|o| o.mesh.faces.get(*f)).cloned()) else {
            ui.weak("No faces selected.");
            return;
        };
        let mut tx = f0.tx;
        let mname = f0.m.and_then(|m| scene.mat(m)).map(|m| m.name.clone()).unwrap_or("-".into());
        ui.horizontal_wrapped(|ui| {
            ui.label("texture");
            ui.label(mname);
            if crate::theme::small(ui, "Assign active").clicked() {
                if let Some(m) = self.active_mat {
                    let s = self.sel.clone();
                    self.run(scene, |sc, _| ops::assign_material(sc, &s, m));
                }
            }
        });
        ui.small(crate::pl(format!("{} face(s), box-projected, {} px/unit", faces.len(), scene.texel)));
        let mut ch = false;
        let mut done = false;
        for (l, a, b, sp) in [("offset", 0, 1, 1.0), ("scale", 2, 3, 0.05)] {
            ui.horizontal_wrapped(|ui| {
                ui.label(l);
                for k in [a, b] {
                    let v = match k {
                        0 => &mut tx.ox,
                        1 => &mut tx.oy,
                        2 => &mut tx.sx,
                        _ => &mut tx.sy,
                    };
                    let r = ui.add(crate::theme::drag_value(v).speed(sp));
                    if r.changed() {
                        ch = true;
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        done = true;
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("rotate");
            let r = ui.add(crate::theme::drag_value(&mut tx.rot).speed(1.0));
            if r.changed() {
                ch = true;
            }
            if r.drag_stopped() || r.lost_focus() {
                done = true;
            }
        });
        if ch {
            let t = tx;
            let s = self.sel.clone();
            let _ = ops::edit_tx(scene, &s, "uv", move |f| {
                f.tx.ox = t.ox;
                f.tx.oy = t.oy;
                f.tx.sx = t.sx;
                f.tx.sy = t.sy;
                f.tx.rot = t.rot;
                f.tx.auto = true;
            });
        }
        if done && ch {
            self.commit(scene, "uv");
        }
        ui.horizontal_wrapped(|ui| {
            let s = self.sel.clone();
            if crate::theme::btn(ui, "Reset").clicked() {
                self.run(scene, |sc, _| ops::edit_tx(sc, &s, "reset uv", |f| f.tx = emesh::Tx::default()));
            }
            if crate::theme::btn(ui, "Fit to face").clicked() {
                let dims: HashMap<MatId, (u32, u32)> =
                    scene.materials.iter().filter_map(|m| m.tex.and_then(|t| cx.shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect();
                let sz = move |m: Option<u32>| m.and_then(|m| dims.get(&m).copied()).unwrap_or((64, 64));
                self.run(scene, |sc, _| ops::fit_uv(sc, &s, &sz));
            }
            if crate::theme::btn(ui, "Rot +90").clicked() {
                self.run(scene, |sc, _| {
                    ops::edit_tx(sc, &s, "uv", |f| {
                        f.tx.rot = (f.tx.rot + 90.0) % 360.0;
                        f.tx.auto = true;
                    })
                });
            }
            if crate::theme::btn(ui, "Flip U").clicked() {
                self.run(scene, |sc, _| ops::edit_tx(sc, &s, "uv", |f| f.tx.sx = -f.tx.sx));
            }
            if crate::theme::btn(ui, "Flip V").clicked() {
                self.run(scene, |sc, _| ops::edit_tx(sc, &s, "uv", |f| f.tx.sy = -f.tx.sy));
            }
        });
        if self.kind == Kind::Level {
            self.uv_extras(ui, scene, cx, &f0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("density px/u");
            let mut t = scene.texel;
            let r = ui.add(crate::theme::drag_value(&mut t).range(1.0..=512.0));
            if r.changed() {
                scene.texel = t;
                scene.touch();
            }
            if r.drag_stopped() || r.lost_focus() {
                self.commit(scene, "texel density");
            }
        });
    }

    fn shape_keys(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.separator();
        ui.collapsing("Shape keys (bendy meshes)", |ui| {
            let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
                ui.weak("Select a mesh.");
                return;
            };
            ui.small("A shape key is a deformed copy of the mesh; it exports as a glTF morph target.");
            let n = scene.obj(id).unwrap().morphs.len();
            let mut del = None;
            let mut changed = false;
            for i in 0..n {
                let o = scene.obj_mut(id).unwrap();
                let m = &mut o.morphs[i];
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.add(crate::theme::kit::TextEdit::singleline(&mut m.name).desired_width(70.0)).changed();
                    changed |= ui.add(crate::theme::slider(&mut m.weight, 0.0..=1.0)).changed();
                    if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                scene.obj_mut(id).unwrap().morphs.remove(i);
                changed = true;
            }
            if crate::theme::btn(ui, "+ New shape key (copy of mesh)").clicked() {
                let o = scene.obj_mut(id).unwrap();
                let v = o.mesh.verts.clone();
                let name = format!("Key{}", o.morphs.len() + 1);
                o.morphs.push(Morph { name, weight: 0.0, verts: v });
                changed = true;
                self.set_mode(scene, Mode::Vertex);
                ui.ctx().request_repaint();
            }
            if changed {
                scene.touch();
                self.commit(scene, "shape keys");
            }
        });
    }

    fn material_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        crate::theme::section(ui, if self.kind == Kind::Level { "Texture" } else { "Material" });
        self.material_slots(ui, scene);
        self.material_ball(ui, scene, cx.shared);
        let Some(mid) = self.active_mat else { return };
        let Some(mut m) = scene.mat(mid).cloned() else { return };
        let before = m.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label("name");
            crate::theme::kit::text_edit_singleline(ui, &mut m.name);
        });
        egui::CollapsingHeader::new("All Godot settings").id_salt(("mat_engine", mid)).show(ui, |ui| {
            crate::godot_props::props_ui(ui, &["BaseMaterial3D"], &mut m.engine, "mat");
            crate::godot_props::links_ui(ui, &["BaseMaterial3D"], &mut m.links, cx.shared, "matl");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("texture");
            let cur = m.tex.and_then(|t| cx.shared.texture(t)).map(|t| t.name.clone()).unwrap_or("- none -".into());
            crate::theme::kit::ComboBox::from_id_salt("mtex").selected_text(cur).show_ui(ui, |ui| {
                crate::theme::kit::selectable_value(ui, &mut m.tex, None, "- none -");
                for t in &cx.shared.textures {
                    crate::theme::kit::selectable_value(ui, &mut m.tex, Some(t.id), &t.name);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("tint");
            crate::theme::color_rgb(ui, &mut m.color);
            ui.label("emissive");
            crate::theme::color_rgb(ui, &mut m.emissive);
            ui.add(crate::theme::drag_value(&mut m.emissive_strength).speed(0.05).range(0.0..=20.0));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("alpha");
            crate::theme::kit::ComboBox::from_id_salt("malpha").selected_text(m.alpha.label()).show_ui(ui, |ui| {
                for a in [AlphaMode::Opaque, AlphaMode::Cutout, AlphaMode::Blend] {
                    crate::theme::kit::selectable_value(ui, &mut m.alpha, a, a.label());
                }
            });
            if m.alpha == AlphaMode::Cutout {
                ui.add(crate::theme::drag_value(&mut m.cutoff).speed(0.01).range(0.0..=1.0));
            }
        });
        {
            let (_, list) = crate::gfx::shaderdef::published_shaders();
            let cur =
                m.shader_id.as_ref().and_then(|id| list.iter().find(|s| &s.id == id)).map(|s| s.name.clone()).unwrap_or("- none -".into());
            ui.horizontal_wrapped(|ui| {
                ui.label("shader");
                crate::theme::kit::ComboBox::from_id_salt("mshader").selected_text(cur).show_ui(ui, |ui| {
                    crate::theme::kit::selectable_value(ui, &mut m.shader_id, None, "- none -");
                    for s in list.iter() {
                        crate::theme::kit::selectable_value(ui, &mut m.shader_id, Some(s.id.clone()), &s.name);
                    }
                });
            });
            if list.is_empty() && crate::suite::reachable("shaders") {
                ui.small("Create shaders in the Shaders tab; they appear here.");
            }
            if m.shader_id.is_none() {
                if let Some(t) = m.tex {
                    if crate::texgen::anim::store_get(t).is_some() {
                        ui.small("animated texture: plays live, exported as a ShaderMaterial");
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            crate::forge_ui::toggle(ui, &mut m.unlit, "Unlit (vertex colors only)", "");
            crate::forge_ui::toggle(ui, &mut m.double_sided, "double sided", "");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("rough");
            ui.add(crate::theme::drag_value(&mut m.roughness).speed(0.01).range(0.0..=1.0));
            ui.label("metal");
            ui.add(crate::theme::drag_value(&mut m.metallic).speed(0.01).range(0.0..=1.0));
        });
        let mut bake_bumps = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("normal map");
            let cur = m.normal_map();
            let shown = cur.and_then(|t| cx.shared.texture(t)).map_or("- none -".to_string(), |t| t.name.clone());
            let mut pick = cur;
            crate::theme::kit::ComboBox::from_id_salt("mnormal").selected_text(shown).show_ui(ui, |ui| {
                crate::theme::kit::selectable_value(ui, &mut pick, None, "- none -");
                for t in &cx.shared.textures {
                    crate::theme::kit::selectable_value(ui, &mut pick, Some(t.id), &t.name);
                }
            });
            if pick != cur {
                m.set_normal_map(pick);
            }
            if m.normal_map().is_some() {
                let mut s = m.normal_strength();
                if ui.add(crate::theme::drag_value(&mut s).speed(0.02).range(0.0..=4.0)).on_hover_text("How deep the bumps look").changed()
                {
                    m.set_normal_strength(s);
                }
            }
        });
        if m.tex.is_some()
            && crate::theme::btn_any(ui, "Bumps from the texture")
                .on_hover_text("Makes a normal map from the texture: light parts stick out, dark parts sink in")
                .clicked()
        {
            bake_bumps = true;
        }
        if bake_bumps {
            if let Some((name, w, h, px)) =
                m.tex.and_then(|t| cx.shared.texture(t)).map(|t| (t.name.clone(), t.w, t.h, normal_from_height(t.w, t.h, &t.rgba, 2.0)))
            {
                let made = cx.shared.add_texture(&format!("{name}_normal"), w, h, px);
                m.set_normal_map(Some(made));
                crate::modules::notify_brief(format!("Made {name}_normal"));
            }
        }
        self.material_extras(ui, cx.shared, &mut m);
        if self.kind == Kind::Model
            && crate::theme::btn_any(ui, if m.nodes.is_some() { "Edit the material nodes…" } else { "Build it with nodes…" })
                .on_hover_text("Wire patterns, colours and maths together; the result becomes this material's textures")
                .clicked()
        {
            self.open_material_nodes(scene, mid);
            if let Some(fresh) = scene.mat(mid) {
                m.nodes = fresh.nodes.clone();
            }
        }
        if m != before {
            if let Some(t) = scene.mat_mut(mid) {
                *t = m;
            }
            scene.touch();
            self.commit(scene, "material");
        }
    }
    fn vcolor_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.separator();
        ui.collapsing("Vertex color (painted light)", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("color");
                crate::theme::color_rgb(ui, &mut self.paint_color);
                if crate::theme::btn(ui, "Apply to selection").clicked() {
                    let c = render::lin3(self.paint_color);
                    self.run(scene, |s, sel| ops::apply_vertex_color(s, sel, c));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("radius");
                ui.add(crate::theme::drag_value(&mut self.paint_radius).speed(0.05).range(0.05..=20.0));
                ui.label("strength");
                ui.add(crate::theme::slider(&mut self.paint_strength, 0.05..=1.0));
            });
            ui.small("Brush: press C then drag. Shift lightens, Alt resets.");
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Reset white").clicked() {
                    self.run(scene, |s, sel| ops::apply_vertex_color(s, sel, [1.0; 3]));
                }
                if crate::theme::btn(ui, "Bake sun light").clicked() {
                    let s = self.sel.clone();
                    self.run(scene, |sc, _| ops::bake_light(sc, &s, false));
                }
                if crate::theme::btn(ui, "Height gradient").clicked() {
                    let s = self.sel.clone();
                    self.run(scene, |sc, _| ops::bake_light(sc, &s, true));
                }
                crate::forge_ui::toggle(ui, &mut self.view.colors_on, "show colors", "");
            });
        });
    }
    pub(super) fn env_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.label(
            egui::RichText::new(if self.kind == Kind::Level {
                "Sky, fog and light. Exported with the level."
            } else {
                "Sky, fog and light for previews and renders."
            })
            .small()
            .color(crate::theme::TEXT_MUTED),
        );
        let cams: Vec<(ObjId, String)> =
            scene.objects.iter().filter(|o| o.kind == ObjKind::Camera).map(|o| (o.id, o.name.clone())).collect();
        if !cams.is_empty() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Look through").color(crate::theme::TEXT_MUTED));
                crate::theme::kit::ComboBox::from_id_salt("env_cam").selected_text("Camera…").width(130.0).show_ui(ui, |ui| {
                    for (id, name) in &cams {
                        if crate::theme::kit::selectable_label(ui, false, name).clicked() {
                            if let Some(o) = scene.obj(*id) {
                                let fov = o.cam.as_ref().map_or(50.0, |c| c.fov);
                                let w = scene.world_of(*id);
                                self.cam.look_through(w, fov);
                            }
                        }
                    }
                });
            });
        }
        let changed = ui.scope(|ui| crate::gfx::scene3d::world::env_ui(ui, scene, cx.shared)).inner;
        ui.add_space(crate::theme::size::GAP_M);
        if crate::theme::btn_icon(ui, "export", crate::theme::GROUP_6, "Export .tres")
            .on_hover_text("Save the sky, sun, ambient light and fog as a Godot Environment (_env.tres) for your own scene")
            .clicked()
        {
            crate::gfx::scene3d::world::save_env_only(scene, cx.shared);
        }
        if changed {
            self.env_dirty = true;
            scene.touch_xf();
        }
        if self.env_dirty && !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            self.env_dirty = false;
            self.commit(scene, "environment");
        }
    }
}

enum DropMat {
    Existing(MatId),
    Texture(u32, String),
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ObjOp {
    Duplicate,
    Delete,
    Rename,
    Join,
    Parent,
    Unparent,
    Children,
    Flat,
    Smooth,
    ApplyScale,
    Modifiers,
    ApplyMods,
    Anchor(ops::Anchor),
    Union,
    Intersect,
    Subtract,
    Hollow,
    Hide,
    Isolate,
    BakeNormal,
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum MeshOp {
    ExtrudeEach,
    MergeCenter,
    Collapse,
    ByDistance,
    MergeTool,
    Fill,
    Bridge,
    Dissolve,
    Delete,
    Duplicate,
    Smooth,
    SnapGrid,
    Triangulate,
    TrisToQuads,
    Flip,
    Recalc,
    Holes,
}
pub(super) fn write_bundle(scene: &BuildScene, shared: &Shared, dir: &std::path::Path) -> anyhow::Result<usize> {
    let files = glb::engine_bundle(scene, shared, dir)?;
    let n = glb::write_files(dir, &files)?;
    let note = glb::export_note(scene);
    if !note.is_empty() {
        notify(Level::Warn, note.trim_start_matches(" - ").to_string());
    }
    Ok(n)
}
fn start_bundle(
    scene: &BuildScene,
    shared: &Shared,
    dir: std::path::PathBuf,
) -> crate::auto_export::Pending<(std::path::PathBuf, anyhow::Result<usize>)> {
    let (copy, textures) = (scene.clone(), Shared { textures: shared.textures.clone(), next_id: shared.next_id, ..Default::default() });
    crate::auto_export::start(move || {
        let result = write_bundle(&copy, &textures, &dir);
        (dir, result)
    })
}

impl Tab for BuildTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.pending = Some(if redo { "redo" } else { "undo" }.to_string());
        true
    }
    fn forge_files(&mut self, _stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        let guard = self.handle.read().unwrap_or_else(|e| e.into_inner());
        let scene: &BuildScene = &guard;
        if !scene.objects.iter().any(|o| o.is_mesh() && !o.mesh.faces.is_empty()) {
            return vec![];
        }
        let Some((project, game)) = crate::auto_export::game_folder() else { return vec![] };
        let kind = match self.kind {
            Kind::Model => "meshes",
            Kind::Level => "levels",
        };
        let res = crate::auto_export::res_dir(&project, &game, kind);
        let (copy, textures) =
            (scene.clone(), Shared { textures: cx.shared.textures.clone(), next_id: cx.shared.next_id, ..Default::default() });
        let mut files = vec![];
        if super::entities::has_entities(scene) {
            // The package the level's entity nodes use, at the game's root (kind "").
            files.extend(super::entities::package_files("").into_iter().map(|(n, b)| crate::auto_export::ForgeFile::new("", n, b)));
        }
        files.push(crate::auto_export::ForgeFile::set(kind, move || super::glb::godot_bundle(&copy, &textures, &res)));
        files
    }
    fn id(&self) -> &'static str {
        match self.kind {
            Kind::Model => "model",
            Kind::Level => "level",
        }
    }
    fn loaded(&self) -> bool {
        self.rendered
    }
    fn help(&self) -> &'static str {
        match self.kind {
            Kind::Model if self.animating => crate::gfx::scene3d::animate::HELP,
            Kind::Model => {
                "Animate: the Shape | Animate switch in the top bar (or the Animation workspace) opens the timeline, graph editor, clips and sounds. Press F1 there for its keys\nMiddle mouse orbits, Shift+middle pans, Ctrl+middle or the wheel zooms. F3 searches every tool. Right-click opens the menu for what you are editing\nViews: 1 front, 3 right, 7 top (Ctrl: the opposite side), 9 flips, 5 perspective or flat, 4 6 8 2 turn the view, . frames the selection, Home frames all, / local view, ` view menu. In edit mode 1 2 3 choose vertex, edge or face\nSelect: click, Shift+click adds or removes, Ctrl+click picks the shortest path, Alt+click a loop, B box, C circle, A all, double A or Alt+A none, Ctrl+I invert, L linked under the pointer (Shift+L removes), Ctrl+L linked, Ctrl + and Ctrl - more or less\nW move, E rotate, R scale: drag the gizmo, as in every 3D view. G moves freely with the pointer, then E or R turns or scales instead: X Y Z lock an axis (Y is up; press again for local, a third time to free), Shift+X locks the plane, type a value, hold Shift for precision, Ctrl to snap. Click or Enter confirms, right-click or Esc cancels. Alt+W E R clear (in edit mode Alt+E is the extrude menu)\nEdit: Shift+E extrude, Alt+E extrude menu, I inset, Ctrl+B bevel, Ctrl+R loop cut (wheel sets the number), K knife, F make face, J connect, M merge, X delete menu, Ctrl+X dissolve, Ctrl+Shift+E crease, P separate, Y split, Alt+S shrink or fatten, Shift+N recalculate normals, Ctrl+T triangulate, Alt+J tris to quads, U UV, Ctrl+V E F vertex, edge and face menus\nObjects: Shift+A add at the 3D cursor, Shift+D duplicate, X delete, Ctrl+J join, Ctrl+P and Alt+P parent, H, Shift+H, Alt+H hide and show, Ctrl+A apply, Ctrl+M mirror, F2 rename\nMore: V rips, Ctrl+Shift+B bevels vertices, G twice slides edges, H hides parts in edit mode (Alt+H shows them), F9 adjusts the last operation, the Pivot box sets what rotate and scale turn around\nCursor and view: Shift+right-click places the 3D cursor, Shift+S snap menu, Shift+C resets, Z shading menu, Shift+Z wireframe, Alt+Z x-ray, N sidebar, T toolbar, O proportional editing, comma global or local axes, Shift+Tab snapping, Shift+R repeats the last tool"
            }
            Kind::Level => {
                "1 view / 4 views (top bar, Alt+Q): Top, Front, Side and 3D at once; draw brushes in any of them\nD door / window: click a wall to cut it (adds the door or glass)\nC corridor / wall / stairs: click points on the floor, Enter builds (straight by default, Alt bends)\nSubdivide, loop cut, inset and bevel work on brushes too\nSelect a brush: drag the coloured squares on its sides to move a wall, floor or ceiling (snaps to the grid)\nB block brush, N room, Q select; W E R move / rotate / scale gizmo; G grab (X Y Z lock, E or R turns or scales instead), Shift+D duplicate, X or Delete delete\nShift+E extrude, V knife, O hole, Shift+M merge; T texture faces, Shift+C collider, Shift+F fog, Shift+L light, Shift+K camera\nRight mouse drag looks around (W A S D Q E fly), middle mouse pans, scroll zooms; [ ] grid size, Shift+G snap\nTab object / face; 1 2 3 4 vertex / edge / face / object; F frames the selection; Ctrl+Z / Ctrl+Shift+Z undo / redo\nF5 play from here (walk in first person), Shift+F5 from the spawn, Ctrl+F5 run in Godot; F7 check for problems (leaks show as a red line)\nS clip (2 points in a flat view or 3 on surfaces, Tab picks the side, Enter cuts); Ctrl+Shift+H hollow; Object menu: Subtract (carve)\nShift+N poly shape, Shift+T terrain, Shift+S scatter, Shift+R measure; library shapes (arch, stairs, spiral stairs, pipe...) and entities are on the Shapes shelf\nTextures: World / Object alignment, Texture lock (Alt+T), Alt+click picks a face's texture and mapping, Ctrl+click stamps it, Ctrl+Shift+C / V copy and paste"
            }
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let handle = self.handle.clone();
        let mut guard = handle.write().unwrap_or_else(|e| e.into_inner());
        let scene: &mut BuildScene = &mut guard;
        self.ensure_defaults(scene, cx);
        if self.animating {
            self.animate_frame(ui, scene, cx);
            return;
        }
        if (scene.sgen, scene.xgen) != self.solved_key {
            let clean = (scene.sgen, scene.xgen) == self.key;
            if constraints::solve(scene) {
                scene.touch_xf();
                if clean {
                    self.key = (scene.sgen, scene.xgen);
                }
            }
            self.solved_key = (scene.sgen, scene.xgen);
        }
        if (scene.sgen, scene.xgen) != self.key && self.gdrag.is_none() && !self.painting {
            self.push_snap(scene, "external edit");
            self.sel.validate(scene);
        }
        let ctx = ui.ctx().clone();
        self.handle_keys(&ctx, scene, cx);
        self.poll_entity_files(scene);
        if let Some(p) = crate::ui::files::take("godot_exe") {
            super::play::remember_godot(&p);
            self.run_in_godot(scene, cx);
        }
        self.uv_window(&ui.ctx().clone(), scene, cx);
        self.material_node_window(&ui.ctx().clone(), scene, cx.shared);
        self.geometry_node_window(&ui.ctx().clone(), scene);
        if self.kind == Kind::Model {
            self.physics_tick(&ui.ctx().clone(), scene);
        }
        self.render_window(&ui.ctx().clone(), scene, cx.shared);
        self.history_window(&ui.ctx().clone(), scene);
        self.generator_window(&ui.ctx().clone(), scene);
        self.rename_popup_pub(&ui.ctx().clone(), scene);
        if let Some(c) = self.pending.take() {
            self.run_named(&c, scene);
        }
        if self.lv.play.is_none() {
            self.top_bar(ui, scene, cx);
        }
        // Playing shows the game alone: play already hides the side column and the tools.
        let editing = self.lv.play.is_none();
        if editing {
            self.status_bar(ui, scene);
        }
        if !self.hide_tools {
            self.tool_column(ui, scene);
        }
        if !self.hide_side {
            self.side_column(ui, scene, cx);
        }
        if editing {
            self.shelf_dock(ui, scene, cx);
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            if editing && self.has_options(scene) {
                self.tool_bar_row(ui, scene);
            }
            crate::wallpaper::solid(ui, ui.available_rect_before_wrap(), crate::wallpaper::Solid::Viewport);
            self.viewport(ui, scene, cx);
        });
        if self.kind == Kind::Model {
            let asked = take_key_requests();
            if !asked.is_empty() {
                self.key_from_model(scene, asked);
                ui.ctx().request_repaint();
            }
        }
    }
    fn open_path_active(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        if self.animating && crate::sfx::ui::is_audio(p) {
            let handle = self.handle.clone();
            let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
            self.animate_drop(p, &mut g);
            return true;
        }
        self.open_path(p, cx)
    }
    fn open_asset_file(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        {
            let mut g = self.handle.write().unwrap_or_else(|e| e.into_inner());
            g.objects.clear();
            g.materials.clear();
        }
        self.sel.touch();
        let ok = self.open_path(p, cx);
        {
            let mut g = self.handle.write().unwrap_or_else(|e| e.into_inner());
            let used: std::collections::HashSet<super::model::MatId> =
                g.objects.iter().flat_map(|o| o.mesh.faces.iter().filter_map(|f| f.m)).collect();
            g.materials.retain(|m| used.contains(&m.id));
        }
        self.undo.clear();
        self.initialized = true;
        ok
    }
    fn asset_bytes(&mut self, ext: &str, cx: &mut TabCtx) -> Option<anyhow::Result<Vec<u8>>> {
        if ext != "glb" {
            return None;
        }
        let g = self.handle.read().unwrap_or_else(|e| e.into_inner());
        if !g.objects.iter().any(|o| o.is_mesh() && !o.mesh.faces.is_empty()) {
            return Some(Err(anyhow::anyhow!("the model is empty, so the file is left as it was")));
        }
        Some(super::glb::export_glb_plain(&g, cx.shared))
    }
    fn open_path(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        if !p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["glb", "gltf", "vrm", "fbx", "obj", "stl", "ply", "dae", "usd", "usda", "usdc", "usdz", "abc"]
                .iter()
                .any(|k| e.eq_ignore_ascii_case(k))
        }) {
            return false;
        }
        let handle = self.handle.clone();
        let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
        let scene: &mut BuildScene = &mut g;
        match self.import_path(scene, cx, p) {
            Ok(m) => {
                crate::modules::notify_brief(m);
                true
            }
            Err(e) => {
                crate::modules::notify_brief(format!("Import failed: {e}"));
                false
            }
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let mut out = self.handle.read().unwrap_or_else(|e| e.into_inner()).to_entries();
        if let Some(a) = &self.anim {
            out.push((super::animating::STATE.into(), a.state(self.animating)));
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(s) = BuildScene::from_entries(e) {
            let mut g = self.handle.write().unwrap_or_else(|e| e.into_inner());
            *g = s;
            self.sel = Sel::default();
            self.picker.invalidate();
            self.undo.clear();
            self.initialized = true;
            self.active_mat = g.materials.first().map(|m| m.id);
            let sc = g.clone();
            drop(g);
            self.push_snap(&sc, "open");
        }
        if self.kind != Kind::Model {
            return;
        }
        self.anim = None;
        self.animating = false;
        self.rendered = false;
        if self.mk.workspace == 6 {
            self.mk.workspace = 0;
        }
        if let Some(bytes) = e.get(super::animating::STATE) {
            let mut a = Box::new(crate::gfx::scene3d::animate::new(&self.gpu, &self.rs, self.handle.clone()));
            let open = a.load_state(bytes);
            self.anim = Some(a);
            if open {
                let handle = self.handle.clone();
                let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
                self.enter_animate(&mut g);
            }
        }
    }
    fn after_save(&mut self, cx: &mut TabCtx) {
        let g = self.handle.read().unwrap_or_else(|e| e.into_inner());
        if !g.godot_sync {
            return;
        }
        let Some(d) = g.godot_dir.as_ref() else { return };
        if !d.is_dir() {
            notify(Level::Warn, format!("Godot sync skipped: {} no longer exists", d.display()));
            return;
        }
        let (copy, textures, d) =
            (g.clone(), Shared { textures: cx.shared.textures.clone(), next_id: cx.shared.next_id, ..Default::default() }, d.clone());
        drop(g);
        crate::auto_export::in_background(move || match write_bundle(&copy, &textures, &d) {
            Ok(n) => notify(Level::Success, format!("Synced {n} files to {}", d.display())),
            Err(e) => notify(Level::Error, format!("Godot sync failed: {e}")),
        });
    }
    fn commands(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> =
            TOOLS.iter().filter(|t| self.kind.allows(**t)).map(|t| (format!("Tool: {}", t.name()), format!("tool:{}", t.name()))).collect();
        if self.kind == Kind::Model {
            if self.animating {
                v.push(("Back to modelling".into(), "modelling".into()));
                v.extend(super::animating::COMMANDS.iter().map(|c| (c.0.to_string(), c.1.to_string())));
            } else {
                v.push(("Animate: open the timeline".into(), "animate".into()));
            }
        }
        for (l, id) in [
            ("Four views", "quad"),
            ("Frame selection", "frame"),
            ("History", "history"),
            ("UV editor", "uv"),
            ("Isolate selection", "isolate"),
            ("Undo", "undo"),
            ("Redo", "redo"),
            ("Rename", "rename"),
            ("Toggle wireframe", "wire"),
            ("Toggle snap", "snap"),
            ("Recalculate normals", "recalc"),
            ("Fill", "fill"),
            ("Bridge edge loops", "bridge"),
            ("Dissolve", "dissolve"),
        ] {
            v.push((l.to_string(), id.to_string()));
        }
        v
    }
    fn run_command(&mut self, id: &str) {
        self.pending = Some(id.to_string());
    }
    fn load_example(&mut self, cx: &mut TabCtx) {
        if self.kind == Kind::Level {
            self.scenario(cx);
            return;
        }
        let handle = self.handle.clone();
        let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
        crate::gfx::scene3d::world::preview::demo_scene(&mut g, cx.shared);
        g.touch();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        if self.kind == Kind::Model
            && (self.animating || self.pending.as_deref() == Some("animate") || crate::dev_env("KILN_ANIMATE").is_ok())
        {
            self.anim_scenario(cx);
            return;
        }
        if self.kind == Kind::Level
            && let Ok(step) = crate::dev_env("KILN_SHOT_STEP")
        {
            let handle = self.handle.clone();
            let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
            let scene: &mut BuildScene = &mut g;
            self.ensure_defaults(scene, cx);
            self.lgen.seed = 11;
            self.lgen.w = 30;
            self.lgen.h = 30;
            self.lgen.rooms = 7;
            self.lgen.ceiling = false;
            if step == "gen" {
                self.lgen.open = true;
                return;
            }
            self.build_generated(scene);
            self.sel.set_objs(vec![], scene);
            if step == "built1" {
                if self.quad {
                    self.toggle_quad();
                }
                self.cam.yaw = 0.6;
                self.cam.pitch = 0.75;
                self.cam.dist *= 0.62;
            }
            if step == "door" {
                self.set_tool(Tool::Opening);
            } else if step == "path" {
                self.set_tool(Tool::Path);
            }
            return;
        }
        self.scenario(cx);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/panels/tests.rs"]
mod tests;
