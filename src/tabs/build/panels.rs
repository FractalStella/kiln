//! egui panels of the Build tab: toolbox, mode bar, shapes shelf, scene list, inspector, materials, view options, export, texture strip.
use super::*;
use std::cell::RefCell;

type ShapeThumb = Vec<(Vec<egui::Pos2>, f32)>;
thread_local! { static SHAPES: RefCell<HashMap<&'static str, ShapeThumb>> = RefCell::new(HashMap::new()); }
/// Single-line text field over a value that is re-cloned from the scene every frame: edits live in an egui temp buffer while focused
/// and `Some(new)` is returned on the frame the field loses focus with a changed text.
fn buffered_text(ui: &mut egui::Ui, id: egui::Id, cur: &str) -> Option<String> {
    let mut buf: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| cur.to_string());
    let r = ui.text_edit_singleline(&mut buf);
    if r.has_focus() { ui.data_mut(|d| d.insert_temp(id, buf.clone())); return None; }
    ui.data_mut(|d| d.remove::<String>(id));
    if r.lost_focus() && buf != cur { Some(buf) } else { None }
}
fn thumb_area(p: &[egui::Pos2]) -> f32 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.x * b.y - b.x * a.y }).sum::<f32>().abs() * 0.5 }
fn thumb_convex(p: &[egui::Pos2]) -> bool { let n = p.len(); let mut sg = 0.0f32; for i in 0..n { let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]); let cr = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x); if cr.abs() < 1e-6 { continue; } if sg == 0.0 { sg = cr.signum(); } else if cr.signum() != sg { return false; } } true }
fn shape_thumb(key: &'static str) -> ShapeThumb {
    SHAPES.with(|c| c.borrow_mut().entry(key).or_insert_with(|| {
        let Some(mesh) = emesh::make_prim(key) else { return vec![] }; let (ya, xa) = (0.62f32, 0.5f32); let (cy, sy, cx, sx) = (ya.cos(), ya.sin(), xa.cos(), xa.sin());
        let rot = |p: [f32; 3]| { let x = p[0] * cy + p[2] * sy; let z0 = -p[0] * sy + p[2] * cy; (x, p[1] * cx - z0 * sx, p[1] * sx + z0 * cx) };
        let pts: Vec<(f32, f32, f32)> = mesh.verts.iter().map(|p| rot(*p)).collect();
        let (mnx, mxx) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0))); let (mny, mxy) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let k = 1.9 / (mxx - mnx).max(mxy - mny).max(0.01); let (ox, oy) = ((mnx + mxx) / 2.0, (mny + mxy) / 2.0);
        let mut faces: Vec<(f32, Vec<egui::Pos2>, f32)> = mesh.faces.iter().map(|f| { let z: f32 = f.v.iter().map(|&i| pts[i as usize].2).sum::<f32>() / f.v.len() as f32; let n = mesh.face_normal(f); let nx = n.x * cy + n.z * sy; let nz0 = -n.x * sy + n.z * cy; let ny = n.y * cx - nz0 * sx; let nz = n.y * sx + nz0 * cx;
            (z, f.v.iter().map(|&i| { let p = pts[i as usize]; egui::pos2((p.0 - ox) * k, -(p.1 - oy) * k) }).collect(), (nx * -0.3 + ny * 0.7 + nz * 0.5).max(0.0)) }).collect();
        // drop repeated points and degenerate faces: egui's feathered convex_polygon spikes on zero-length edges / zero area
        for f in faces.iter_mut() { f.1.dedup_by(|a, b| (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3); while f.1.len() > 1 && (f.1[0].x - f.1[f.1.len() - 1].x).abs() < 1e-3 && (f.1[0].y - f.1[f.1.len() - 1].y).abs() < 1e-3 { f.1.pop(); } }
        faces.retain(|f| f.1.len() >= 3 && thumb_area(&f.1) > 1e-3);
        faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap()); faces.into_iter().map(|(_, p, l)| (p, l)).collect()
    }).clone())
}

impl BuildTab {
    pub(super) fn thumb(&mut self, ctx: &egui::Context, shared: &Shared, id: u32) -> Option<egui::TextureId> {
        let t = shared.texture(id)?;
        if self.thumbs.get(&id).is_none_or(|(rev, _)| *rev != t.rev) { let img = egui::ColorImage::from_rgba_unmultiplied([t.w as usize, t.h as usize], &t.rgba); let h = ctx.load_texture(format!("buildtex{id}"), img, egui::TextureOptions::NEAREST); self.thumbs.insert(id, (t.rev, h)); }
        self.thumbs.get(&id).map(|(_, h)| h.id())
    }
    fn f3(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3], speed: f64, deg: bool) -> (bool, bool) {
        let (mut ch, mut done) = (false, false);
        ui.horizontal(|ui| { ui.add_sized([44.0, 18.0], egui::Label::new(label)); for i in 0..3 { let mut x = if deg { v[i].to_degrees() } else { v[i] };
            let r = ui.add(crate::theme::drag_value(&mut x).speed(speed).max_decimals(3)); if r.changed() { v[i] = if deg { x.to_radians() } else { x }; ch = true; } if r.drag_stopped() || r.lost_focus() { done = true; } } });
        (ch, done)
    }

    // ------------------------------------------------------------ top bar
    fn top_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.horizontal_wrapped(|ui| {
            for v in [ViewName::Persp, ViewName::Top, ViewName::Front, ViewName::Right] { if ui.selectable_label(self.cam.view == v, v.label()).clicked() { self.cam.set_view(v); } }
            ui.separator(); ui.menu_button(self.view.menu_label(), |ui| { ui.set_min_width(300.0); render::view_ui(ui, "build", &mut self.view, render::ViewUi { game: true, xray: true, shading: true }); ui.separator(); ui.checkbox(&mut self.view.colliders, "Colliders").on_hover_text("Green wire over every mesh with a collider. Collider-only meshes always show as wire"); }); if self.view.filter_animates() { ui.ctx().request_repaint(); }
            ui.toggle_value(&mut self.snap, "Snap");
            let mut g = scene.grid; egui::ComboBox::from_id_salt("grid").selected_text(format!("grid {g} m")).width(86.0).show_ui(ui, |ui| { for v in [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0] { ui.selectable_value(&mut g, v, format!("{v} m")); } });
            if g != scene.grid { scene.grid = g; self.commit(scene, "grid"); }
            ui.separator();
            if ui.add_enabled(self.undo_idx > 0, egui::Button::new("Undo")).clicked() { self.do_undo(scene); }
            if ui.add_enabled(self.undo_idx + 1 < self.undo.len(), egui::Button::new("Redo")).clicked() { self.do_redo(scene); } ui.toggle_value(&mut self.history, "History").on_hover_text("Every step you can go back to");
            ui.toggle_value(&mut self.quad.clone(), "4 views").on_hover_text("Top, front, side and 3D at once (Alt+Q)").clicked().then(|| self.toggle_quad());
            ui.separator();
            let name = ui.add(egui::TextEdit::singleline(&mut scene.name).desired_width(140.0).hint_text("scene name")).on_hover_text("Scene name. Also the default export filename");
            if name.lost_focus() && self.undo.get(self.undo_idx).is_some_and(|p| p.scene.name != scene.name) { scene.touch(); self.commit(scene, "rename scene"); }
            ui.menu_button("Import / Export", |ui| { ui.set_min_width(210.0);
            if ui.button("Import GLB").on_hover_text("Import a .glb / .gltf (or drop one on the window): meshes, hierarchy, materials + textures, cameras, lights, bones, shape keys, animations").clicked() { crate::tabs::fd::pick("build_import", || rfd::FileDialog::new().add_filter("glTF", &["glb", "gltf"])); }
            if ui.button("Export glTF").on_hover_text("A standard .glb for any 3D app (Blender, Unity, Unreal, three.js): meshes, materials, hierarchy, lights, cameras, bones and clips, without Godot naming hints or Kiln extras").clicked() {
                match glb::export_glb_plain(scene, cx.shared) { Ok(b) => { let n = format!("{}.glb", glb::slug(&scene.name)); crate::tabs::fd::save_bytes(move || rfd::FileDialog::new().add_filter("glTF binary", &["glb"]).set_file_name(&n), b); } Err(e) => self.toast(format!("Export failed: {e}")) } }
            let engine = crate::unity::name(); if ui.button(format!("{engine} bundle")).on_hover_text(if crate::unity::is_unity() { "Pick a folder inside your project's Assets: glb + data file that Kiln's editor scripts turn into a ready-to-drag prefab with colliders, fog walls, materials, sounds and environment" } else { "Pick a folder inside your Godot project: glb + textures + environment + ready-to-drag scene + post-import script (paths follow the folder you pick)" }).clicked() { crate::tabs::fd::pick_folder("build_bundle", move || rfd::FileDialog::new().set_title(format!("Export the {engine} bundle into this folder (inside your {engine} project)"))); }
            ui.checkbox(&mut scene.export_env, "Environment").on_hover_text(if scene.objects.iter().any(|o| o.fog.is_some()) && !crate::unity::is_unity() { "Include the sky, fog, ambient light and sun in the bundle. Off: fog walls need volumetric fog turned on in your own environment" } else { "Include the sky, fog, ambient light and sun in the bundle. Off: the level uses your scene's own" });
            let sync_tip = scene.godot_dir.as_ref().map_or(String::new(), |d| format!("Saving the project re-exports the bundle to {}", d.display()));
            ui.add_enabled(scene.godot_dir.is_some(), egui::Checkbox::new(&mut scene.godot_sync, format!("Sync with {engine}"))).on_hover_text(sync_tip).on_disabled_hover_text(format!("Export a {engine} bundle first: saving then re-exports to that folder"));
            });
            if let Some(p) = crate::tabs::fd::take("build_import") { match self.import_path(scene, cx, &p) { Ok(m) => self.toast(m), Err(e) => self.toast(format!("Import failed: {e}")) } }
            if let Some(d) = crate::tabs::fd::take("build_bundle") { self.export_msg = match self.write_bundle(scene, cx.shared, &d) { Ok(n) => { scene.godot_dir = Some(d.clone()); format!("Wrote {n} files to {}", d.display()) } Err(e) => format!("Export failed: {e}") }; self.toast(self.export_msg.clone()); }
        });
    }
    /// Import a glTF file into the current scene (selection becomes the imported roots; one undo step).
    pub(super) fn import_path(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, p: &std::path::Path) -> Result<String, String> {
        if self.undo.is_empty() { self.initialized = true; self.push_snap(scene, "open"); }
        let (rep, roots) = import::import_file(scene, cx.shared, p).map_err(|e| e.to_string())?;
        self.sel.mode = Mode::Object; self.sel.set_objs(roots, scene); if self.active_mat.is_none_or(|m| scene.mat(m).is_none()) { self.active_mat = scene.materials.first().map(|m| m.id); }
        self.commit(scene, "import glb"); self.focus(scene); let warn = match rep.warnings.len() { 0 => String::new(), 1 => format!(" - warning: {}", rep.warnings[0]), n => format!(" - {n} warnings, first: {}", rep.warnings[0]) };
        Ok(format!("Imported {}: {}{warn}", p.file_name().and_then(|n| n.to_str()).unwrap_or("file"), rep.summary()))
    }
    pub(super) fn write_bundle(&self, scene: &BuildScene, shared: &Shared, dir: &std::path::Path) -> anyhow::Result<usize> {
        let files = glb::engine_bundle(scene, shared, dir)?;
        if crate::unity::is_unity() { let msg = crate::unity::write_export(dir, &files)?; if crate::unity::project_root(dir).is_none() { notify(Level::Warn, msg); } return Ok(files.len()); }
        for (n, b) in &files { let p = dir.join(n); if let Some(pa) = p.parent() { std::fs::create_dir_all(pa)?; } std::fs::write(p, b)?; } Ok(files.len())
    }

    // ------------------------------------------------------------ toolbox
    /// Tool column: icon buttons in groups (tooltip = name, shortcut, purpose), like the other workspaces' toolbars.
    fn tool_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let head = |ui: &mut egui::Ui, t: &str| { ui.add_space(4.0); ui.label(egui::RichText::new(t).size(9.5).extra_letter_spacing(1.4).color(crate::theme::BONE3)); };
        let tb = |ui: &mut egui::Ui, on: bool, icon: &str, name: &str, key: &str, tip: &str| crate::theme::tool_button(ui, icon, on, name, key, tip).clicked();
        let sel = self.tool == Tool::Select; let level = self.kind == Kind::Level;
        head(ui, if level { "Brushes" } else { "Create" });
        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
            if tb(ui, sel && self.gizmo_mode == GizmoMode::Translate, "select", "Select", "Q", "Click objects (Shift adds); drag the gizmo to transform") { self.set_tool(Tool::Select); }
            if tb(ui, self.tool == Tool::Block, "cube", "Block", "B", "Drag on the grid or a surface to draw a box") { self.set_tool(Tool::Block); }
            if level && tb(ui, self.tool == Tool::Room, "room", "Room", "N", "Drag to draw a room (floor, walls, open top)") { self.set_tool(Tool::Room); } });
        head(ui, "Transform");
        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
            let bk = !level; for (g, icon, l, k) in [(GizmoMode::Translate, "move", "Move", if bk { "G" } else { "W" }), (GizmoMode::Rotate, "rotate", "Rotate", if bk { "R" } else { "E" }), (GizmoMode::Scale, "scale", "Scale", if bk { "S" } else { "R" })] {
                if tb(ui, sel && self.gizmo_mode == g, icon, l, k, "Gizmo mode for the selection") { self.set_tool(Tool::Select); self.gizmo_mode = g; } } });
        head(ui, "Select");
        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
            if tb(ui, self.tool == Tool::Linked, "linked", "Linked", "L", "Click a part to select everything connected to it") { self.set_tool(Tool::Linked); }
            ui.add_enabled_ui(self.sel.mode != Mode::Object, |ui| { if tb(ui, false, "grow", "Grow", "=", "Adds the elements around the selection. Needs an edit mode") { ops::grow(scene, &mut self.sel); } });
            if tb(ui, false, "invert", "Invert", "Ctrl+I", "Selects everything that is not selected") { ops::invert(scene, &mut self.sel); } });
        head(ui, if level { "Shape brushes" } else { "Model" });
        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
            let bk = !level; let key = |b: &'static str, o: &'static str| if bk { b } else { o };
            for (t, icon, l, k, tip) in [(Tool::Extrude, "extrude", "Extrude", key("E", "Shift+E"), "Press a face and drag to pull it out"), (Tool::Inset, "inset", "Inset", key("I", "I"), "Press a face and drag to make a smaller face inside it"), (Tool::Bevel, "bevel", "Bevel", key("Ctrl+B", "Shift+B"), "Press an edge and drag to round it off"),
                (Tool::LoopCut, "loopcut", "Loop cut", key("Ctrl+R", "K"), "Hover an edge to preview a ring of cuts, click to cut"), (Tool::Knife, "knife", "Knife", key("K", "V"), "Click points on edges, Enter slices the faces"), (Tool::Hole, "hole", "Hole", "O", "Pick a shape, drag on a surface to size it, Enter cuts"),
                (Tool::Subdivide, "subdiv", "Subdivide", "U", "Click a face to split it, or round the whole mesh"), (Tool::Merge, "merge", "Merge", key("M", "Shift+M"), "Drag a vertex onto another to fuse them"), (Tool::Separate, "separate", "Separate", key("P", "Shift+P"), "Click a part to make it its own object"), (Tool::Mirror, "mirror", "Mirror", "Shift+X", "Flip a mesh, or copy one side onto the other")] { if self.kind.allows(t) && tb(ui, self.tool == t, icon, l, k, tip) { self.set_tool(t); } } });
        head(ui, "Texture");
        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0); if tb(ui, self.uv.open, "uv", "UV editor", "Shift+U", "Lay the faces out on the texture by hand") { self.uv.open = !self.uv.open; } });
        if level {
            head(ui, "Game");
            ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                if tb(ui, self.tool == Tool::Collider, "collider", "Collider", "Shift+C", "Click brushes to set what the player collides with") { self.set_tool(Tool::Collider); }
                if tb(ui, self.tool == Tool::Fog, "fog", "Fog wall", "Shift+F", "Draw a volume of fog") { self.set_tool(Tool::Fog); }
                if tb(ui, self.tool == Tool::Light, "light", "Light", "Shift+L", "Click to place a light") { self.set_tool(Tool::Light); }
                if tb(ui, self.tool == Tool::Camera, "camera", "Camera", "Shift+K", "Click to place a camera") { self.set_tool(Tool::Camera); } });
            head(ui, "Faces");
            ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                if tb(ui, self.tool == Tool::TexPaint, "brush", "Texture", "T", "Click faces to apply the active texture") { self.set_tool(Tool::TexPaint); } });
        } else {
            head(ui, "Rig");
            ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                if tb(ui, self.tool == Tool::Bone, "bone", "Bone", "J", "Drag to draw a bone chain") { self.set_tool(Tool::Bone); }
                if tb(ui, self.tool == Tool::Pose, "pose", "Pose", "P", "Rotate bones to test the skin") { self.set_tool(Tool::Pose); }
                if tb(ui, self.tool == Tool::Light, "light", "Light", "Shift+L", "Click to place a light for previews and renders") { self.set_tool(Tool::Light); }
                if tb(ui, self.tool == Tool::Camera, "camera", "Camera", "Shift+K", "Click to place a camera") { self.set_tool(Tool::Camera); } });
            head(ui, "Paint");
            ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                if tb(ui, self.tool == Tool::TexPaint, "brush", "Texture", "T", "Click faces to apply the active texture") { self.set_tool(Tool::TexPaint); }
                if tb(ui, self.tool == Tool::VPaint, "vcolor", "Vertex color", "C", "Paint colors onto vertices") { self.set_tool(Tool::VPaint); }
                if tb(ui, self.tool == Tool::ModelPaint, "paint3d", "Paint 3D", "M", "Paint directly on the model's texture") { self.set_tool(Tool::ModelPaint); } });
        }
        head(ui, "Edit");
        ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
            for (m, icon, k) in [(Mode::Object, "obj", "4"), (Mode::Face, "face", "3"), (Mode::Edge, "edge", "2"), (Mode::Vertex, "vertex", "1")] { let ok = self.tool.modes().contains(&m); let note = self.tool.mode_note(); let r = ui.add_enabled_ui(ok, |ui| crate::theme::tool_button(ui, icon, self.sel.mode == m, m.label(), k, "Selection mode (Tab toggles object / face)").on_disabled_hover_text(note)).inner; if r.clicked() { self.set_mode(scene, m); } } });
    }

    // ------------------------------------------------------------ texture strip
    /// The plain material showing this texture, made if there is none.
    fn material_of(scene: &mut BuildScene, tex: u32, name: &str) -> MatId { match scene.materials.iter().find(|m| m.tex == Some(tex) && m.shader_id.is_none()) { Some(m) => m.id, None => scene.new_material(name, Some(tex)) } }
    fn anim_badge(ui: &egui::Ui, rect: Rect) {
        let c = rect.right_top() + vec2(-9.0, 9.0); ui.painter().circle_filled(c, 7.0, Color32::from_black_alpha(190));
        ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-2.5, -3.5), c + vec2(3.5, 0.0), c + vec2(-2.5, 3.5)], Color32::from_rgb(255, 170, 70), egui::Stroke::NONE));
    }
    /// A strip tile was released: apply it to the model under the pointer, the whole mesh or (Shift) one face.
    fn drop_on_model(&mut self, ctx: &egui::Context, scene: &mut BuildScene, what: DropMat) {
        let Some(p) = ctx.input(|i| i.pointer.latest_pos()).filter(|p| self.vp_rect.contains(*p)) else { return }; let shift = ctx.input(|i| i.modifiers.shift);
        let Some(h) = self.pick_obj(scene, self.ray(self.vp_rect, p)) else { return }; if !scene.obj(h.id).is_some_and(|o| o.is_mesh()) { return; }
        let id = match what { DropMat::Existing(m) => m, DropMat::Texture(t, n) => Self::material_of(scene, t, &n) };
        if let Some(o) = scene.obj_mut(h.id) { let m = o.mesh_mut(); match (shift, h.face) { (true, Some(f)) => m.faces[f as usize].m = Some(id), _ => for f in m.faces.iter_mut() { f.m = Some(id); } } }
        self.active_mat = Some(id); scene.touch(); self.commit(scene, "apply material");
    }
    fn references_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        egui::CollapsingHeader::new("Reference images").show(ui, |ui| { ui.small("An image behind your model to trace, never exported. Look at it with the Front, Side or Top view.");
            ui.horizontal_wrapped(|ui| { for (k, key, l) in [(0u8, "ref_0", "Front…"), (1, "ref_1", "Side…"), (2, "ref_2", "Top…")] { if ui.button(l).clicked() { crate::tabs::fd::pick(key, || rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])); } if let Some(p) = crate::tabs::fd::take(key) { match std::fs::read(&p).ok().and_then(|b| crate::project::decode_rgba(&b)) { Some((w, h, px)) => { let n = p.file_stem().map_or("image".to_string(), |s| s.to_string_lossy().to_string()); ops::add_reference(scene, &mut self.sel, cx.shared, &n, w, h, px, k, self.ref_opacity); self.commit(scene, "add reference"); } None => self.toast("That file is not an image Kiln can read") } } } });
            let any = scene.objects.iter().any(|o| o.reference); ui.add_enabled_ui(any, |ui| { ui.horizontal_wrapped(|ui| { ui.label("opacity"); let r = ui.add(crate::theme::slider(&mut self.ref_opacity, 0.05..=1.0).show_value(false)); if r.drag_stopped() || (r.changed() && !r.dragged()) { ops::set_reference_opacity(scene, cx.shared, self.ref_opacity); } });
                let hidden = scene.objects.iter().filter(|o| o.reference).all(|o| !o.visible); if ui.button(if hidden { "Show all" } else { "Hide all" }).clicked() { for o in scene.objects.iter_mut().filter(|o| o.reference) { o.visible = hidden; } scene.touch(); self.commit(scene, "references"); } }); ui.small("To move or size one, unlock it in the object list."); });
    }
    fn strip(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.mat_drag = None;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Textures").small().weak());
            egui::ScrollArea::horizontal().show(ui, |ui| { ui.horizontal(|ui| {
                let mats: Vec<(MatId, String, Option<u32>, [f32; 3])> = scene.materials.iter().map(|m| (m.id, m.name.clone(), m.tex, m.color)).collect();
                for (id, name, tex, color) in mats {
                    let (rect, r) = ui.allocate_exact_size(vec2(52.0, 52.0), egui::Sense::click_and_drag());
                    if let Some(t) = tex.and_then(|t| self.thumb(ui.ctx(), cx.shared, t)) { ui.painter().image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } else { ui.painter().rect_filled(rect, 2.0, Color32::from_rgb((color[0] * 255.0) as u8, (color[1] * 255.0) as u8, (color[2] * 255.0) as u8)); }
                    let on = self.active_mat == Some(id); ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { Color32::from_rgb(255, 106, 26) } else { Color32::from_gray(60) }), egui::StrokeKind::Inside);
                    let r = r.on_hover_text(format!("{name}\nclick: assign to selection\ndrag onto an object: apply (Shift = one face)\nright-click: more"));
                    if r.clicked() { self.active_mat = Some(id); let sel = self.sel.clone(); self.run(scene, |s, _| ops::assign_material(s, &sel, id)); }
                    if let Some(t) = tex { if crate::texgen::anim::store_has(t) { Self::anim_badge(ui, rect); } }
                    if r.dragged() { self.mat_drag = Some(tex.unwrap_or(u32::MAX)); }
                    if r.drag_stopped() { self.drop_on_model(ui.ctx(), scene, DropMat::Existing(id)); }
                    r.context_menu(|ui| {
                        if ui.button("Use as active (no assign)").clicked() { self.active_mat = Some(id); ui.close(); }
                        if ui.button("Select faces with this material").clicked() { if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) { let fs: HashSet<usize> = o.mesh.faces.iter().enumerate().filter(|(_, f)| f.m == Some(id)).map(|(i, _)| i).collect(); let _ = ops::set_mode(scene, &mut self.sel, Mode::Face); self.sel.faces = fs; self.sel.touch(); } ui.close(); }
                        if ui.button("Duplicate").clicked() { if let Some(m) = scene.mat(id).cloned() { let nid = scene.new_material(&format!("{}_copy", m.name), m.tex); let n = scene.mat_mut(nid).unwrap(); let (i, nm) = (n.id, n.name.clone()); *n = Material { id: i, name: nm, ..m }; self.active_mat = Some(nid); self.commit(scene, "dup material"); } ui.close(); }
                        if ui.add_enabled(scene.materials.len() > 1, egui::Button::new("Delete")).clicked() { scene.materials.retain(|m| m.id != id); let fb = scene.materials[0].id; for o in scene.objects.iter_mut().filter(|o| o.is_mesh()) { if o.mesh.faces.iter().any(|f| f.m == Some(id)) { for f in o.mesh_mut().faces.iter_mut() { if f.m == Some(id) { f.m = Some(fb); } } } } if self.active_mat == Some(id) { self.active_mat = Some(fb); } scene.touch(); self.commit(scene, "delete material"); ui.close(); }
                    });
                }
                // textures no material uses yet (fresh from GENERATE or PAINT): same click and drag; the material is made on first use
                let free: Vec<(u32, String)> = cx.shared.textures.iter().filter(|t| !scene.materials.iter().any(|m| m.tex == Some(t.id))).map(|t| (t.id, t.name.clone())).collect();
                if !free.is_empty() { ui.separator(); }
                for (tid, name) in free {
                    let (rect, r) = ui.allocate_exact_size(vec2(52.0, 52.0), egui::Sense::click_and_drag());
                    if let Some(t) = self.thumb(ui.ctx(), cx.shared, tid) { ui.painter().image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
                    ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, Color32::from_gray(60)), egui::StrokeKind::Inside);
                    let animated = crate::texgen::anim::store_has(tid); if animated { Self::anim_badge(ui, rect); }
                    let r = r.on_hover_text(format!("{name}{}\ndrag onto a model to apply it (Shift = one face)\nclick: apply to the selection", if animated { " (animated)" } else { "" }));
                    if r.dragged() { self.mat_drag = Some(tid); }
                    if r.drag_stopped() { self.drop_on_model(ui.ctx(), scene, DropMat::Texture(tid, name.clone())); }
                    if r.clicked() { let m = Self::material_of(scene, tid, &name); self.active_mat = Some(m); if self.sel.objs.is_empty() { self.commit(scene, "new material"); } else { let sel = self.sel.clone(); self.run(scene, |s, _| ops::assign_material(s, &sel, m)); } }
                }
                ui.menu_button("+", |ui| {
                    ui.label("New material from shared texture:");
                    let texs: Vec<(u32, String)> = cx.shared.textures.iter().map(|t| (t.id, t.name.clone())).collect();
                    if texs.is_empty() { ui.weak("(no textures yet - make some in Paint / Generate)"); }
                    for (id, name) in texs { if ui.button(&name).clicked() { let m = scene.new_material(&name, Some(id)); self.active_mat = Some(m); self.commit(scene, "new material"); ui.close(); } }
                    ui.separator(); if ui.button("Flat color material").clicked() { let m = scene.new_material("colour", None); self.active_mat = Some(m); self.commit(scene, "new material"); ui.close(); }
                });
            }); });
        });
    }

    // ------------------------------------------------------------ side panel
    fn side_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        { let tabs = [(SideTab::Scene, "Scene"), (SideTab::Edit, "Edit"), (SideTab::Look, "Look")]; let cur = tabs.iter().position(|t| t.0 == self.side).unwrap_or(0); if let Some(i) = crate::theme::tab_bar(ui, &tabs.map(|t| t.1), cur) { self.side = tabs[i].0; } }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| match self.side {
            SideTab::Scene => { self.shelf(ui, scene, cx); self.scene_list(ui, scene); }
            SideTab::Edit => { self.inspector(ui, scene, cx); self.fog_panel(ui, scene); self.mesh_panel(ui, scene, cx); self.shape_keys(ui, scene); }
            SideTab::Look => { self.material_panel(ui, scene, cx); self.paint_panel(ui, scene, cx); self.vcolor_panel(ui, scene); self.view_panel(ui, scene); self.env_panel(ui, scene); }
        });
    }

    fn shelf(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.references_ui(ui, scene, cx);
        if self.kind == Kind::Model && ui.button("New low-poly character").on_hover_text("A cube with mirror editing on, a fine grid and Extrude ready: pull the body out of it, then use Loop cut, Bevel and Merge").clicked() { let id = scene.add_mesh_object("Character", { let mut m = emesh::make_box(1.0, 1.0, 1.0); for f in m.faces.iter_mut() { f.m = self.active_mat; } m }); if let Some(o) = scene.obj_mut(id) { o.sym_x = true; o.pos = [0.0, 0.5, 0.0]; } scene.grid = 0.125; scene.touch(); self.sel.set_objs(vec![id], scene); self.sel.mode = Mode::Face; self.set_tool(Tool::Extrude); self.side = SideTab::Edit; self.commit(scene, "new character"); self.focus(scene); }
        ui.collapsing("Shapes - drag in", |ui| {
            ui.small("Drag a shape into the viewport (snaps to grid and surfaces) or click to drop it at the view centre.");
            for (title, group) in [("", ""), ("Foliage (brings its own leaf textures)", "foliage"), ("CHARACTER PARTS (Humanoid = posable, parented)", "character")] {
                if !title.is_empty() { ui.small(title); }
                ui.horizontal_wrapped(|ui| { for p in emesh::PRIMS.iter().filter(|p| p.group == group) { self.tile(ui, scene, cx, p.key, p.short, Some(p.key), None); } });
            }
            ui.small("Lights & markers");
            ui.horizontal_wrapped(|ui| { for (k, l) in [("omni", "Light"), ("spot", "Spot"), ("dir", "Sun"), ("spawn", "Spawn"), ("empty", "Marker")] { self.tile(ui, scene, cx, &format!("ent:{k}"), l, None, Some(k)); } });
        });
    }
    fn tile(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, id: &str, label: &str, prim: Option<&'static str>, ent: Option<&str>) {
        let (rect, r) = ui.allocate_exact_size(vec2(56.0, 50.0), egui::Sense::click_and_drag()); let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, if r.hovered() { Color32::from_gray(52) } else { Color32::from_gray(36) });
        let c = rect.center() - vec2(0.0, 6.0);
        if let Some(k) = prim { for (poly, l) in shape_thumb(k) { let pts: Vec<egui::Pos2> = poly.iter().map(|q| c + q.to_vec2() * 16.0).collect(); let (fill, st) = (Color32::from_rgb((140.0 + 100.0 * l) as u8, (120.0 + 90.0 * l) as u8, (84.0 + 70.0 * l) as u8), egui::Stroke::new(0.8, Color32::from_rgb(32, 26, 24)));
            if thumb_convex(&pts) { p.add(egui::Shape::convex_polygon(pts, fill, st)); } else { for i in 1..pts.len() - 1 { p.add(egui::Shape::convex_polygon(vec![pts[0], pts[i], pts[i + 1]], fill, egui::Stroke::NONE)); } p.add(egui::Shape::closed_line(pts, st)); } } }
        else { let col = match ent { Some("spawn") => Color32::from_rgb(126, 224, 75), Some("empty") => Color32::from_rgb(111, 168, 255), _ => Color32::from_rgb(255, 210, 63) }; p.circle_filled(c, 9.0, col); p.circle_stroke(c, 9.0, egui::Stroke::new(1.5, Color32::BLACK)); }
        p.text(rect.center_bottom() - vec2(0.0, 3.0), egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(10.0), Color32::from_gray(200));
        if r.drag_started() { self.shelf_drag = Some(id.to_string()); }
        if r.clicked() { let pl = self.place(self.view_center(), 0.0); self.set_tool(Tool::Select); if let Some(e) = ent { ops::add_entity(scene, &mut self.sel, e, &pl); self.commit(scene, "add entity"); } else { let m = self.active_mat; if ops::add_primitive(scene, &mut self.sel, cx.shared, id, &pl, m).is_some() { self.commit(scene, "add shape"); } } }
    }

    fn scene_list(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.separator(); ui.label(egui::RichText::new("Objects in this level").strong());
        if self.order.0 != scene.sgen || self.order.1.len() != scene.objects.len() { self.order = (scene.sgen, scene.ordered()); }
        if scene.objects.len() > 8 { ui.add(egui::TextEdit::singleline(&mut self.list_q).hint_text("Find an object…").desired_width(f32::INFINITY)); }
        let q = self.list_q.to_lowercase(); let order: Vec<(usize, usize)> = self.order.1.iter().copied().filter(|(i, _)| q.is_empty() || scene.objects.get(*i).is_some_and(|o| o.name.to_lowercase().contains(&q))).collect(); let mut toggles: Vec<(ObjId, u8)> = vec![]; let mut clicks: Vec<(ObjId, egui::Modifiers)> = vec![]; let mut colliders: Vec<(ObjId, Option<u8>, Option<bool>)> = vec![];
        egui::ScrollArea::vertical().id_salt("objlist").max_height((ui.available_height() - 76.0).max(120.0)).auto_shrink([false, false]).show_rows(ui, 18.0, order.len(), |ui, range| {
            for k in range { let (i, depth) = order[k]; let Some(o) = scene.objects.get(i) else { continue };
                ui.horizontal(|ui| { ui.add_space(depth as f32 * 12.0);
                    let kind = match o.kind { ObjKind::Mesh => "mesh", ObjKind::Light => "light", ObjKind::Spawn => "spawn", ObjKind::Empty => "empty", ObjKind::Bone => "bone", ObjKind::Camera => "camera" };
                    crate::theme::kind_icon(ui, kind, if self.sel.objs.contains(&o.id) { crate::theme::EMBER_HI } else { crate::theme::BONE3 });
                    let r = ui.selectable_label(self.sel.objs.contains(&o.id), o.name.as_str()); if r.clicked() { clicks.push((o.id, ui.input(|i| i.modifiers))); }
                    // the toggles line up in columns at the right edge, whatever the name's length
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add_space(6.0);
                    if crate::theme::lock_toggle(ui, o.locked).clicked() { toggles.push((o.id, 1)); }
                    if crate::theme::eye_toggle(ui, o.visible).clicked() { toggles.push((o.id, 0)); }
                    if o.fog.is_some() { ui.small("fog"); } else if o.cutter { ui.small("hole"); } else if o.is_mesh() { let c = o.collision; let r = crate::theme::collider_toggle(ui, c.role(), &format!("{}\nClick: none > mesh + collider > collider only. Right-click for options", c.label()));
                        if r.clicked() { colliders.push((o.id, Some((c.role() + 1) % 3), None)); }
                        r.context_menu(|ui| { for (k, l) in [(0u8, "No collider"), (1, "Mesh + collider"), (2, "Collider only")] { if ui.selectable_label(c.role() == k, l).clicked() { colliders.push((o.id, Some(k), None)); ui.close(); } }
                            ui.separator(); if ui.add_enabled(c.role() != 0, egui::Button::selectable(c.convex(), "Convex shape")).clicked() { colliders.push((o.id, None, Some(!c.convex()))); ui.close(); } }); }
                    }); }); } });
        if scene.objects.is_empty() { ui.weak("Empty - press B and drag in the viewport"); }
        for (id, m) in clicks { if self.sel.mode != Mode::Object { self.set_mode(scene, Mode::Object); } let ord: Vec<ObjId> = order.iter().filter_map(|(i, _)| scene.objects.get(*i).map(|o| o.id)).collect(); let ids = super::multisel::list_click(&self.sel.objs, &ord, &mut self.list_anchor, id, m); self.sel.set_objs(ids, scene); }
        for (id, role, conv) in colliders { let ids = if self.sel.objs.contains(&id) { self.sel.objs.clone() } else { vec![id] }; self.set_collision(scene, &ids, role, conv); }
        for (id, k) in toggles { if let Some(o) = scene.obj_mut(id) { if k == 0 { o.visible = !o.visible; } else { o.locked = !o.locked; } } scene.touch(); self.commit(scene, if k == 0 { "visibility" } else { "lock" }); }
        ui.horizontal_wrapped(|ui| {
            let n = self.sel.objs.len(); let has_parent = self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.parent.is_some())); let has_kids = scene.objects.iter().any(|o| o.parent.is_some_and(|p| self.sel.objs.contains(&p)));
            if ui.add_enabled(n > 0, egui::Button::new("Duplicate")).on_disabled_hover_text("Select an object first").clicked() { self.run(scene, |s, sel| ops::duplicate(s, sel)); } if ui.add_enabled(n > 0, egui::Button::new("Delete")).on_disabled_hover_text("Select an object first").clicked() { self.run(scene, |s, sel| ops::delete_selection(s, sel)); }
            if ui.add_enabled(n > 1, egui::Button::new("Join")).on_disabled_hover_text("Select two or more meshes").clicked() { self.run(scene, |s, sel| ops::join(s, sel)); } if ui.add_enabled(n > 1, egui::Button::new("Parent to active")).on_disabled_hover_text("Select two or more objects: the last clicked becomes the parent").clicked() { self.run(scene, |s, sel| ops::parent_to_active(s, sel)); }
            if ui.add_enabled(has_parent, egui::Button::new("Unparent")).on_disabled_hover_text("The selection has no parent").clicked() { self.run(scene, |s, sel| ops::clear_parent(s, sel)); } if ui.add_enabled(has_kids, egui::Button::new("Children")).on_disabled_hover_text("The selection has no children").clicked() { ops::select_children(scene, &mut self.sel); }
        });
    }

    /// Change the collider role and / or shape of these objects (non-meshes are ignored); one undo step.
    pub(super) fn set_collision(&mut self, scene: &mut BuildScene, ids: &[ObjId], role: Option<u8>, convex: Option<bool>) {
        for id in ids { if let Some(o) = scene.obj_mut(*id) { if o.is_mesh() && o.fog.is_none() && !o.cutter { let c = role.map_or(o.collision, |r| o.collision.with_role(r)); o.collision = convex.map_or(c, |x| c.with_convex(x)); } } }
        scene.touch(); self.commit(scene, "collider");
    }
    /// Turn the selected meshes into fog walls and edit them.
    fn fog_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let ids: Vec<ObjId> = self.sel.objs.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())).collect(); if ids.is_empty() { return; }
        let cur = ids.iter().find_map(|i| scene.obj(*i).and_then(|o| o.fog.clone())); let all = ids.iter().all(|i| scene.obj(*i).is_some_and(|o| o.fog.is_some()));
        if cur.is_none() { return; }
        ui.separator(); ui.label(egui::RichText::new("Fog wall").strong());
        if ui.button(if all { "Turn back into mesh" } else { "Turn into fog wall" }).on_hover_text("Exports as a trigger volume filled with fog, sized to this mesh's bounding box, instead of a model").clicked() {
            for id in &ids { if let Some(o) = scene.obj_mut(*id) { if all { o.fog = None; } else if o.fog.is_none() { o.fog = Some(FogVol::default()); o.collision = Collision::None; o.cutter = false; } } }
            scene.touch(); self.commit(scene, "fog wall"); return;
        }
        let (true, Some(mut f)) = (all, cur) else { return }; let (mut ch, mut done) = (false, false);
        ui.horizontal_wrapped(|ui| { ui.label("colour"); if crate::theme::color_rgb(ui, &mut f.color).changed() { ch = true; done = true; } });
        ui.horizontal_wrapped(|ui| { ui.label("density"); let r = ui.add(crate::theme::drag_value(&mut f.density).speed(0.02).range(0.0..=8.0)); ch |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); });
        ui.horizontal_wrapped(|ui| { ui.label("edge softness"); let r = ui.add(crate::theme::drag_value(&mut f.edge).speed(0.01).range(0.0..=1.0)); ch |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); });
        ui.horizontal_wrapped(|ui| { ui.label("shape"); for (k, l) in [(0u8, "Box"), (1, "Ellipsoid"), (2, "Cylinder"), (3, "Cone")] { if ui.selectable_label(f.kind() == k, l).clicked() && f.kind() != k { f.shape = k; f.ellipsoid = k == 1; ch = true; done = true; } } });
        ui.horizontal_wrapped(|ui| { ui.label("emission"); if crate::theme::color_rgb(ui, &mut f.emission).changed() { ch = true; done = true; } });
        ui.horizontal_wrapped(|ui| { let mut on = f.noise > 0.0; if ui.checkbox(&mut on, "density noise").on_hover_text("Godot's density texture, as generated 3D noise. Exports to Godot only; not shown in this preview").changed() { f.noise = if on { 0.05 } else { 0.0 }; ch = true; done = true; } if on { let r = ui.add(crate::theme::drag_value(&mut f.noise).speed(0.002).range(0.001..=1.0).prefix("frequency ")); ch |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); } });
        ui.horizontal_wrapped(|ui| { ui.label("height falloff"); let r = ui.add(crate::theme::drag_value(&mut f.height_falloff).speed(0.01).range(0.0..=64.0)); ch |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); });
        if ui.checkbox(&mut f.blocks, "Blocks movement").on_hover_text("Adds a StaticBody3D so nothing can walk through. Off = only the Area3D, which detects bodies entering").changed() { ch = true; done = true; }
        ui.small(if crate::unity::is_unity() { "On URP, turn on Depth Texture in the pipeline asset" } else { "Godot needs the Forward+ renderer for volumetric fog" });
        if ch { for id in &ids { if let Some(o) = scene.obj_mut(*id) { o.fog = Some(f.clone()); } } }
        if done { scene.touch(); self.commit(scene, "fog wall"); }
    }

    fn inspector(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.label(egui::RichText::new("Selected object").strong());
        let Some(id) = self.sel.active() else { ui.weak("Nothing selected."); return }; let Some(mut o) = scene.obj(id).cloned() else { return };
        let (mut changed, mut done, mut structural) = (false, false, false);
        ui.horizontal_wrapped(|ui| { ui.label("name"); if let Some(n) = buffered_text(ui, egui::Id::unique(("obj_name", id)), &o.name) { o.name = scene.unique_name(&n, Some(id)); scene.reindex(); structural = true; done = true; changed = true; } });
        let (c1, d1) = Self::f3(ui, "pos", &mut o.pos, 0.05, false); let (c2, d2) = Self::f3(ui, "rot", &mut o.rot, 1.0, true); let (c3, d3) = Self::f3(ui, "scale", &mut o.scl, 0.02, false); changed |= c1 | c2 | c3; done |= d1 | d2 | d3;
        if let Some(l) = &mut o.light { ui.horizontal_wrapped(|ui| { ui.label("kind"); for (k, n) in [(LightKind::Omni, "Omni"), (LightKind::Spot, "Spot"), (LightKind::Dir, "Sun")] { if ui.selectable_value(&mut l.kind, k, n).changed() { changed = true; done = true; structural = true; } } });
            ui.horizontal_wrapped(|ui| { ui.label("color"); if crate::theme::color_rgb(ui, &mut l.color).changed() { changed = true; done = true; structural = true; } ui.label("energy"); let r = ui.add(crate::theme::drag_value(&mut l.energy).speed(0.05).range(0.0..=100.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } });
            ui.horizontal_wrapped(|ui| { ui.label("range"); let r = ui.add(crate::theme::drag_value(&mut l.range).speed(0.1).range(0.1..=500.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } if l.kind == LightKind::Spot { ui.label("angle"); let r = ui.add(crate::theme::drag_value(&mut l.angle).range(1.0..=89.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } } }); }
        if o.kind == ObjKind::Bone { ui.horizontal_wrapped(|ui| { ui.label("length"); let r = ui.add(crate::theme::drag_value(&mut o.length).speed(0.02).range(0.02..=100.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } }); ui.small("Child bones start at this bone's tail. Ctrl+P parents meshes to a bone."); }
        { let unity = crate::unity::is_unity(); let classes: &[&str] = match (&o.light, &o.cam, o.is_mesh()) { (Some(l), _, _) => if unity { &["Light"] } else { match l.kind { LightKind::Omni => &["Light3D", "OmniLight3D"], LightKind::Spot => &["Light3D", "SpotLight3D"], _ => &["Light3D", "DirectionalLight3D"] } }, (_, Some(_), _) => if unity { &["Camera"] } else { &["Camera3D"] }, (_, _, true) => if unity { &["Renderer"] } else { &["GeometryInstance3D"] }, _ => &[] };
            if !classes.is_empty() { egui::CollapsingHeader::new(format!("All {} settings", crate::unity::name())).id_salt(("obj_engine", id)).show(ui, |ui| { if crate::unity::props_ui(ui, classes, &mut o.engine, "obj") { changed = true; done = true; } if crate::unity::links_ui(ui, classes, &mut o.links, cx.shared, "objl") { changed = true; done = true; } }); } }
        if let Some(c) = &mut o.cam { ui.horizontal_wrapped(|ui| { ui.label("fov"); let r = ui.add(crate::theme::drag_value(&mut c.fov).range(5.0..=120.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } ui.label("near"); let r = ui.add(crate::theme::drag_value(&mut c.near).speed(0.01).range(0.01..=10.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } ui.label("far"); let r = ui.add(crate::theme::drag_value(&mut c.far).speed(1.0).range(1.0..=5000.0)); if r.changed() { changed = true; structural = true; } if r.drag_stopped() || r.lost_focus() { done = true; } });
            let fov = c.fov; if ui.button("Look through").clicked() { let w = scene.world_of(id); self.cam.look_through(w, fov); } }
        if o.kind != ObjKind::Light { ui.separator(); ui.small("custom properties -> glTF extras"); let keys: Vec<String> = o.props.keys().cloned().collect(); let mut del = None;
            for k in keys { ui.horizontal_wrapped(|ui| { ui.label(&k); let cur = o.props.get(&k).cloned().unwrap_or_default(); if let Some(n) = buffered_text(ui, egui::Id::unique(("obj_prop", id, &k)), &cur) { o.props.insert(k.clone(), n); changed = true; done = true; structural = true; } if ui.small_button("x").clicked() { del = Some(k.clone()); } }); }
            if let Some(k) = del { o.props.remove(&k); changed = true; done = true; structural = true; }
            ui.horizontal_wrapped(|ui| { ui.add(egui::TextEdit::singleline(&mut self.new_prop.0).hint_text("key").desired_width(70.0)); ui.add(egui::TextEdit::singleline(&mut self.new_prop.1).hint_text("value").desired_width(70.0)); if ui.small_button("+ property").clicked() && !self.new_prop.0.is_empty() { o.props.insert(self.new_prop.0.clone(), self.new_prop.1.clone()); self.new_prop = Default::default(); changed = true; done = true; structural = true; } }); }
        if o.is_mesh() { ui.horizontal_wrapped(|ui| { if ui.button("Apply scale").clicked() { let s = self.sel.clone(); self.run(scene, |sc, _| ops::apply_scale(sc, &s)); } if ui.button("Origin to centre").clicked() { let s = self.sel.clone(); self.run(scene, |sc, _| ops::origin_to_center(sc, &s)); }
             }); }
        if changed { if let Some(t) = scene.obj_mut(id) { let rev = t.rev; let mesh = t.mesh.clone(); let morphs = std::mem::take(&mut t.morphs); *t = o; t.mesh = mesh; t.rev = rev; t.morphs = morphs; } if structural { scene.touch(); } else { scene.touch_xf(); } }
        if done && changed { self.commit(scene, "inspector"); }
    }

    fn mesh_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.separator(); ui.label(egui::RichText::new("Edit geometry").strong());
        let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) else { ui.weak("Select a mesh. Tab toggles edit mode - 1 vert, 2 edge, 3 face."); return };
        let (verts, faces) = (o.mesh.verts.len(), o.mesh.faces.len()); let _sym = o.sym_x; let skin = scene.skin_status(o);
        ui.small(format!("{verts} verts, {faces} faces"));
        if let Some(st) = skin { let bad = !st.ends_with("OK"); ui.label(egui::RichText::new(st).small().color(if bad { Color32::from_rgb(240, 150, 70) } else { Color32::from_gray(170) })); }
        // each group remembers its open state per mode; by default the group that matters in the current mode is open
        let mode = self.sel.mode;
        egui::CollapsingHeader::new("Shading").id_salt(("geo_shading", mode as u8)).default_open(mode == Mode::Object).show(ui, |ui| {
            let meshes: Vec<bool> = self.sel.objs.iter().filter_map(|i| scene.obj(*i)).filter(|o| o.is_mesh()).map(|o| o.smooth).collect();
            ui.horizontal_wrapped(|ui| {
                for (on, label, tip) in [(false, "Flat", "Hard faceted look"), (true, "Smooth", "Blender's Shade Smooth: normals averaged across faces less than 60 degrees apart (hard edges stay hard)")] {
                    let all = !meshes.is_empty() && meshes.iter().all(|s| *s == on);
                    if ui.selectable_label(all, label).on_hover_text(format!("{tip}. Applies to every selected mesh.")).clicked() && !all {
                        let ids: Vec<_> = self.sel.objs.clone(); for id in ids { if let Some(o) = scene.obj_mut(id).filter(|o| o.is_mesh()) { o.smooth = on; o.rev = super::model::next_gen(); } } scene.touch(); self.commit(scene, if on { "shade smooth" } else { "shade flat" }); } }
                if meshes.iter().any(|s| *s) && meshes.iter().any(|s| !*s) { ui.weak("(mixed)"); } });
            ui.horizontal_wrapped(|ui| { if ui.button("Flip normals").clicked() { self.run(scene, |s, sel| ops::flip(s, sel)); } if ui.button("Recalculate normals").on_hover_text("Make every face point outward. Use when parts look inside out").clicked() { self.run(scene, |s, sel| ops::recalc_selection(s, sel)); } });
            if let Some(n) = self.sel.active().and_then(|i| scene.obj(i)).map(|o| meshtools::open_edges(&o.mesh).len()) { if n > 0 { ui.horizontal_wrapped(|ui| { ui.small(format!("{n} open edges (holes)")); if ui.small_button("Select").clicked() { if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) { let e = meshtools::open_edges(&o.mesh); let _ = ops::set_mode(scene, &mut self.sel, Mode::Edge); self.sel.clear_sub(); self.sel.edges = e; self.sel.touch(); } } }); } }
        });
        let meshes = self.sel.objs.iter().filter(|i| scene.obj(**i).is_some_and(|o| o.is_mesh())).count();
        if mode == Mode::Object && meshes >= 2 {
            ui.label(egui::RichText::new("Combine objects").strong()); ui.small("The last object you clicked acts on the others, then gets hidden.");
            ui.horizontal_wrapped(|ui| { for (op, l, tip) in [(super::csg::BoolOp::Union, "Merge", "Fuses them into one shell, removing what ends up inside"), (super::csg::BoolOp::Intersect, "Keep overlap", "Keeps only where they overlap")] {
                if ui.button(l).on_hover_text(tip).clicked() { self.run(scene, |s, sel| ops::boolean(s, sel, op)); } } });
        }
        egui::CollapsingHeader::new("Modelling").id_salt(("geo_model", mode as u8)).default_open(mode != Mode::Object).show(ui, |ui| {
            if mode == Mode::Object { ui.horizontal_wrapped(|ui| { if ui.button("Edit faces").clicked() { self.set_mode(scene, Mode::Face); } if ui.button("Edit verts").clicked() { self.set_mode(scene, Mode::Vertex); } }); ui.small("Tab toggles edit mode - 1 vert, 2 edge, 3 face."); return; }
            ui.small(format!("{}: {} selected", mode.label(), self.sel.sub_count()));
            ui.horizontal_wrapped(|ui| {
                { let vs = scene.obj(self.sel.active().unwrap_or(0)).map_or(0, |o| self.sel.sel_verts(&o.mesh).len()); let ec = self.sel.edges.len(); let is_edge = mode == Mode::Edge; if ui.add_enabled(vs >= 3, egui::Button::new("Fill")).on_hover_text("Make a face through the selected vertices or edges").on_disabled_hover_text("Select at least 3 vertices or 2 connected edges").clicked() { let m = self.active_mat; self.run(scene, |s, sel| ops::fill_selection(s, sel, m)); }
                    if ui.add_enabled(is_edge && ec >= 2, egui::Button::new("Bridge")).on_hover_text("Join two edge loops with faces. Alt+click selects a loop, Shift+Alt+click adds another").on_disabled_hover_text("In edge mode, select two edge loops").clicked() { self.run(scene, |s, sel| ops::bridge_selection(s, sel)); }
                    if ui.add_enabled(self.sel.sub_count() > 0, egui::Button::new("Dissolve")).on_hover_text("Remove the selection but keep the surface: faces merge instead of leaving a hole").on_disabled_hover_text("Select something first").clicked() { self.run(scene, |s, sel| ops::dissolve_selection(s, sel)); } } if ui.button("Duplicate").clicked() { self.run(scene, |s, sel| ops::duplicate(s, sel)); }
                if ui.add_enabled(self.sel.sub_count() > 0, egui::Button::new("Smooth")).on_hover_text("Relax the selected vertices toward their neighbours").on_disabled_hover_text("Select something first").clicked() { self.run(scene, |s, sel| { let id = sel.active().ok_or("Select a mesh")?; let o = s.obj_mut(id).ok_or("Select a mesh")?; let vs = sel.sel_verts(&o.mesh); meshtools::smooth(o.mesh_mut(), Some(&vs), 0.5); s.touch(); Ok("smooth") }); }
                if ui.button("Triangulate").on_hover_text("Selected faces, or the whole mesh when none are selected").clicked() { self.run(scene, |s, sel| { let id = sel.active().ok_or("Select a mesh")?; let f = if sel.mode == Mode::Face { sel.faces.clone() } else { HashSet::new() }; let o = s.obj_mut(id).ok_or("Select a mesh")?; meshtools::triangulate(o.mesh_mut(), &f); o.fix_morphs(); sel.clear_sub(); s.touch(); Ok("triangulate") }); }
                if ui.button("Tris to quads").on_hover_text("Merge neighbouring triangles that lie nearly flat").clicked() { self.run(scene, |s, sel| { let id = sel.active().ok_or("Select a mesh")?; let o = s.obj_mut(id).ok_or("Select a mesh")?; meshtools::tris_to_quads(o.mesh_mut()); sel.clear_sub(); s.touch(); Ok("tris to quads") }); }
                if ui.add_enabled(self.sel.sub_count() > 0, egui::Button::new("Snap to grid")).on_disabled_hover_text("Select something first").clicked() { self.run(scene, |s, sel| ops::snap_to_grid(s, sel)); }
                if ui.add_enabled(self.sel.sub_count() > 0, egui::Button::new("Delete")).on_hover_text("Leaves a hole. Dissolve keeps the surface").on_disabled_hover_text("Select something first").clicked() { self.run(scene, |s, sel| ops::delete_selection(s, sel)); } });
        });
        egui::CollapsingHeader::new("UV / texture mapping").id_salt(("geo_uv", mode as u8)).default_open(mode == Mode::Face).show(ui, |ui| self.uv_panel(ui, scene, cx));
    }

    fn uv_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some((id, faces)) = ops::target_faces(scene, &self.sel) else { ui.weak("Select faces (3) or an object to edit mapping."); return };
        let Some(f0) = faces.first().and_then(|f| scene.obj(id).and_then(|o| o.mesh.faces.get(*f)).cloned()) else { ui.weak("No faces selected."); return };
        let mut tx = f0.tx; let mname = f0.m.and_then(|m| scene.mat(m)).map(|m| m.name.clone()).unwrap_or("-".into());
        ui.horizontal_wrapped(|ui| { ui.label("texture"); ui.label(mname); if ui.small_button("Assign active").clicked() { if let Some(m) = self.active_mat { let s = self.sel.clone(); self.run(scene, |sc, _| ops::assign_material(sc, &s, m)); } } });
        ui.small(crate::pl(format!("{} face(s), box-projected, {} px/unit", faces.len(), scene.texel)));
        let mut ch = false; let mut done = false;
        for (l, a, b, sp) in [("offset", 0, 1, 1.0), ("scale", 2, 3, 0.05)] { ui.horizontal_wrapped(|ui| { ui.label(l); for k in [a, b] { let v = match k { 0 => &mut tx.ox, 1 => &mut tx.oy, 2 => &mut tx.sx, _ => &mut tx.sy }; let r = ui.add(crate::theme::drag_value(v).speed(sp)); if r.changed() { ch = true; } if r.drag_stopped() || r.lost_focus() { done = true; } } }); }
        ui.horizontal_wrapped(|ui| { ui.label("rotate"); let r = ui.add(crate::theme::drag_value(&mut tx.rot).speed(1.0)); if r.changed() { ch = true; } if r.drag_stopped() || r.lost_focus() { done = true; } });
        if ch { let t = tx; let s = self.sel.clone(); let _ = ops::edit_tx(scene, &s, "uv", move |f| { f.tx.ox = t.ox; f.tx.oy = t.oy; f.tx.sx = t.sx; f.tx.sy = t.sy; f.tx.rot = t.rot; f.tx.auto = true; }); }
        if done && ch { self.commit(scene, "uv"); }
        ui.horizontal_wrapped(|ui| {
            let s = self.sel.clone();
            if ui.button("Reset").clicked() { self.run(scene, |sc, _| ops::edit_tx(sc, &s, "reset uv", |f| f.tx = emesh::Tx::default())); }
            if ui.button("Fit to face").clicked() { let dims: HashMap<MatId, (u32, u32)> = scene.materials.iter().filter_map(|m| m.tex.and_then(|t| cx.shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect(); let sz = move |m: Option<u32>| m.and_then(|m| dims.get(&m).copied()).unwrap_or((64, 64)); self.run(scene, |sc, _| ops::fit_uv(sc, &s, &sz)); }
            if ui.button("Rot +90").clicked() { self.run(scene, |sc, _| ops::edit_tx(sc, &s, "uv", |f| { f.tx.rot = (f.tx.rot + 90.0) % 360.0; f.tx.auto = true; })); }
            if ui.button("Flip U").clicked() { self.run(scene, |sc, _| ops::edit_tx(sc, &s, "uv", |f| f.tx.sx = -f.tx.sx)); } if ui.button("Flip V").clicked() { self.run(scene, |sc, _| ops::edit_tx(sc, &s, "uv", |f| f.tx.sy = -f.tx.sy)); } });
        ui.horizontal_wrapped(|ui| { ui.label("density px/u"); let mut t = scene.texel; let r = ui.add(crate::theme::drag_value(&mut t).range(1.0..=512.0)); if r.changed() { scene.texel = t; scene.touch(); } if r.drag_stopped() || r.lost_focus() { self.commit(scene, "texel density"); } });
    }

    fn shape_keys(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.separator(); ui.collapsing("Shape keys (bendy meshes)", |ui| {
            let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else { ui.weak("Select a mesh."); return };
            ui.small("A shape key is a deformed copy of the mesh; it exports as a glTF morph target.");
            let n = scene.obj(id).unwrap().morphs.len(); let mut del = None; let mut changed = false;
            for i in 0..n { let o = scene.obj_mut(id).unwrap(); let m = &mut o.morphs[i]; ui.horizontal_wrapped(|ui| { changed |= ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(70.0)).changed(); changed |= ui.add(crate::theme::slider(&mut m.weight, 0.0..=1.0)).changed(); if ui.small_button("x").clicked() { del = Some(i); } }); }
            if let Some(i) = del { scene.obj_mut(id).unwrap().morphs.remove(i); changed = true; }
            if ui.button("+ New shape key (copy of mesh)").clicked() { let o = scene.obj_mut(id).unwrap(); let v = o.mesh.verts.clone(); let name = format!("Key{}", o.morphs.len() + 1); o.morphs.push(Morph { name, weight: 0.0, verts: v }); changed = true; self.set_mode(scene, Mode::Vertex); ui.ctx().request_repaint(); }
            if changed { scene.touch(); self.commit(scene, "shape keys"); }
        });
    }

    fn material_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.label(egui::RichText::new("Texture & material").strong());
        let Some(mid) = self.active_mat else { return }; let Some(mut m) = scene.mat(mid).cloned() else { return }; let before = m.clone();
        ui.horizontal_wrapped(|ui| { ui.label("name"); ui.text_edit_singleline(&mut m.name); });
        egui::CollapsingHeader::new(format!("All {} settings", crate::unity::name())).id_salt(("mat_engine", mid)).show(ui, |ui| { crate::unity::props_ui(ui, if crate::unity::is_unity() { &["Material"] } else { &["BaseMaterial3D"] }, &mut m.engine, "mat"); crate::unity::links_ui(ui, if crate::unity::is_unity() { &["Material"] } else { &["BaseMaterial3D"] }, &mut m.links, cx.shared, "matl"); });
        ui.horizontal_wrapped(|ui| { ui.label("texture"); let cur = m.tex.and_then(|t| cx.shared.texture(t)).map(|t| t.name.clone()).unwrap_or("- none -".into());
            egui::ComboBox::from_id_salt("mtex").selected_text(cur).show_ui(ui, |ui| { ui.selectable_value(&mut m.tex, None, "- none -"); for t in &cx.shared.textures { ui.selectable_value(&mut m.tex, Some(t.id), &t.name); } }); });
        ui.horizontal_wrapped(|ui| { ui.label("tint"); crate::theme::color_rgb(ui, &mut m.color); ui.label("emissive"); crate::theme::color_rgb(ui, &mut m.emissive); ui.add(crate::theme::drag_value(&mut m.emissive_strength).speed(0.05).range(0.0..=20.0)); });
        ui.horizontal_wrapped(|ui| { ui.label("alpha"); egui::ComboBox::from_id_salt("malpha").selected_text(m.alpha.label()).show_ui(ui, |ui| { for a in [AlphaMode::Opaque, AlphaMode::Cutout, AlphaMode::Blend] { ui.selectable_value(&mut m.alpha, a, a.label()); } }); if m.alpha == AlphaMode::Cutout { ui.add(crate::theme::drag_value(&mut m.cutoff).speed(0.01).range(0.0..=1.0)); } });
        { let (_, list) = crate::tabs::shaders::published_shaders(); let cur = m.shader_id.as_ref().and_then(|id| list.iter().find(|s| &s.id == id)).map(|s| s.name.clone()).unwrap_or("- none -".into());
          ui.horizontal_wrapped(|ui| { ui.label("shader"); egui::ComboBox::from_id_salt("mshader").selected_text(cur).show_ui(ui, |ui| { ui.selectable_value(&mut m.shader_id, None, "- none -"); for s in list.iter() { ui.selectable_value(&mut m.shader_id, Some(s.id.clone()), &s.name); } }); });
          if list.is_empty() { ui.small("Create shaders in the Shaders tab; they appear here."); }
          if m.shader_id.is_none() { if let Some(t) = m.tex { if crate::texgen::anim::store_get(t).is_some() { ui.small("animated texture (Generate / Library): plays live, exported as a ShaderMaterial"); } } } }
        ui.horizontal_wrapped(|ui| { ui.checkbox(&mut m.unlit, "Unlit (vertex colors only)"); ui.checkbox(&mut m.double_sided, "double sided"); });
        ui.horizontal_wrapped(|ui| { ui.label("rough"); ui.add(crate::theme::drag_value(&mut m.roughness).speed(0.01).range(0.0..=1.0)); ui.label("metal"); ui.add(crate::theme::drag_value(&mut m.metallic).speed(0.01).range(0.0..=1.0)); });
        if m != before { if let Some(t) = scene.mat_mut(mid) { *t = m; } scene.touch(); self.commit(scene, "material"); }
    }
    fn vcolor_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.separator(); ui.collapsing("Vertex color (painted light)", |ui| {
            ui.horizontal_wrapped(|ui| { ui.label("color"); crate::theme::color_rgb(ui, &mut self.paint_color); if ui.button("Apply to selection").clicked() { let c = render::lin3(self.paint_color); self.run(scene, |s, sel| ops::apply_vertex_color(s, sel, c)); } });
            ui.horizontal_wrapped(|ui| { ui.label("radius"); ui.add(crate::theme::drag_value(&mut self.paint_radius).speed(0.05).range(0.05..=20.0)); ui.label("strength"); ui.add(crate::theme::slider(&mut self.paint_strength, 0.05..=1.0)); });
            ui.small("Brush: press C then drag. Shift lightens, Alt resets.");
            ui.horizontal_wrapped(|ui| { if ui.button("Reset white").clicked() { self.run(scene, |s, sel| ops::apply_vertex_color(s, sel, [1.0; 3])); } if ui.button("Bake sun light").clicked() { let s = self.sel.clone(); self.run(scene, |sc, _| ops::bake_light(sc, &s, false)); }
                if ui.button("Height gradient").clicked() { let s = self.sel.clone(); self.run(scene, |sc, _| ops::bake_light(sc, &s, true)); } ui.checkbox(&mut self.view.colors_on, "show colors"); });
        });
    }
    fn view_panel(&mut self, ui: &mut egui::Ui, _scene: &mut BuildScene) {
        ui.separator(); ui.label(egui::RichText::new("View & PSX look").strong());
        render::view_ui(ui, "build_side", &mut self.view, render::ViewUi { game: true, xray: true, shading: true });
        ui.horizontal_wrapped(|ui| { ui.label("gizmo"); ui.selectable_value(&mut self.local_space, false, "World"); ui.selectable_value(&mut self.local_space, true, "Local"); });
    }
    fn env_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.separator(); ui.collapsing("Environment (sun / fog / ambient)", |ui| {
            let before = scene.env.clone(); let e = &mut scene.env;
            ui.horizontal_wrapped(|ui| { ui.checkbox(&mut e.sun.on, "sun"); crate::theme::color_rgb(ui, &mut e.sun.color); ui.label("energy"); ui.add(crate::theme::drag_value(&mut e.sun.energy).speed(0.05)); });
            ui.horizontal_wrapped(|ui| { ui.label("yaw"); ui.add(crate::theme::drag_value(&mut e.sun.yaw)); ui.label("pitch"); ui.add(crate::theme::drag_value(&mut e.sun.pitch)); });
            ui.horizontal_wrapped(|ui| { ui.label("ambient"); crate::theme::color_rgb(ui, &mut e.ambient); ui.add(crate::theme::drag_value(&mut e.ambient_energy).speed(0.05)); });
            ui.horizontal_wrapped(|ui| { ui.checkbox(&mut e.fog.on, "fog"); crate::theme::color_rgb(ui, &mut e.fog.color); ui.checkbox(&mut e.fog.exp, "exp"); });
            ui.horizontal_wrapped(|ui| { ui.label("near"); ui.add(crate::theme::drag_value(&mut e.fog.near)); ui.label("far"); ui.add(crate::theme::drag_value(&mut e.fog.far)); ui.label("dens"); ui.add(crate::theme::drag_value(&mut e.fog.density).speed(0.005)); });
            ui.horizontal_wrapped(|ui| { ui.label("sky"); crate::theme::color_rgb(ui, &mut e.sky.top); crate::theme::color_rgb(ui, &mut e.sky.horizon); crate::theme::color_rgb(ui, &mut e.sky.ground); });
            ui.horizontal_wrapped(|ui| { ui.label("tonemap"); egui::ComboBox::from_id_salt("tonemap").selected_text(e.tonemap.clone()).show_ui(ui, |ui| { for t in ["linear", "reinhard", "filmic", "aces"] { ui.selectable_value(&mut e.tonemap, t.to_string(), t); } }); });
            let changed = format!("{:?}", scene.env) != format!("{:?}", before); if changed { scene.touch(); self.commit(scene, "environment"); }
        });
    }
}

enum DropMat { Existing(MatId), Texture(u32, String) }
impl Tab for BuildTab {
    fn id(&self) -> &'static str { match self.kind { Kind::Model => "model", Kind::Level => "level" } }
    fn title(&self) -> &'static str { match self.kind { Kind::Model => "MODEL", Kind::Level => "LEVEL" } }
    fn ready(&self) -> bool { self.rendered }
    fn help(&self) -> &'static str { match self.kind {
        Kind::Model => "Blender keys. Middle mouse orbits, Shift+middle pans, scroll zooms; 1 3 7 front / right / top (Ctrl: opposite), 5 perspective / flat, 9 flips the view, Home frames all, . frames the selection\nTab object / edit mode; 1 2 3 vertex / edge / face in edit mode; A all, Alt+A none, Ctrl+I invert, B box select, L linked under the pointer, Ctrl+L linked to the selection\nG move, R rotate, S scale: then X Y Z lock an axis (Shift+X the plane across it), type a value, click or Enter confirms, Esc or right-click cancels\nShift+A add a shape, Shift+D duplicate, X or Delete delete, H hide, Shift+H hide others, Alt+H show all, Ctrl+J join, Ctrl+P parent\nE extrude, I inset, Ctrl+B bevel, Ctrl+R loop cut, K knife, M merge, P separate, F fill\nO proportional editing, Z wireframe, Alt+Z x-ray, N side panel, T tools, Ctrl+Z / Ctrl+Shift+Z undo / redo, F3 search",
        Kind::Level => "B block brush, N room, Q select; W E R move / rotate / scale gizmo; G grab (X Y Z lock), Shift+D duplicate, X or Delete delete\nShift+E extrude, V knife, O hole, Shift+M merge; T texture faces, Shift+C collider, Shift+F fog, Shift+L light, Shift+K camera\nRight mouse drag looks around (W A S D Q E fly), middle mouse pans, scroll zooms; [ ] grid size, Shift+G snap\nTab object / face; 1 2 3 4 vertex / edge / face / object; F frames the selection; Ctrl+Z / Ctrl+Shift+Z undo / redo" } }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let handle = self.handle.clone(); let mut guard = handle.write().unwrap_or_else(|e| e.into_inner()); let scene: &mut BuildScene = &mut guard;
        self.ensure_defaults(scene, cx);
        if (scene.sgen, scene.xgen) != self.key && self.gdrag.is_none() && !self.painting { self.push_snap(scene, "external edit"); self.sel.validate(scene); }
        let ctx = ui.ctx().clone(); self.handle_keys(&ctx, scene, cx);
        self.uv_window(&ui.ctx().clone(), scene, cx); self.history_window(&ui.ctx().clone(), scene); self.rename_popup_pub(&ui.ctx().clone(), scene); if let Some(c) = self.pending.take() { self.run_named(&c, scene); }
        if !self.hide_tools { egui::Panel::left("build_tools").exact_size(152.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.tool_panel(ui, scene))); }
        if !self.hide_side { egui::Panel::right("build_side").default_size(330.0).size_range(230.0..=380.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.side_panel(ui, scene, cx))); }
        egui::Panel::bottom("build_strip").frame(crate::theme::card()).show(ui, |ui| self.strip(ui, scene, cx));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| { crate::theme::bar_card().show(ui, |ui| { ui.set_width(ui.available_width()); self.top_bar(ui, scene, cx); }); if self.has_options(scene) { egui::Frame::new().fill(crate::theme::INK2).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| { ui.set_width(ui.available_width()); self.tool_options(ui, scene); }); } self.viewport(ui, scene, cx); });
    }
    fn open_path(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        if !p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf")) { return false; }
        let handle = self.handle.clone(); let mut g = handle.write().unwrap_or_else(|e| e.into_inner()); let scene: &mut BuildScene = &mut g;
        match self.import_path(scene, cx, p) { Ok(m) => { self.toast(m); true } Err(e) => { self.toast(format!("Import failed: {e}")); false } }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { self.handle.read().unwrap_or_else(|e| e.into_inner()).to_entries() }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(s) = BuildScene::from_entries(e) { let mut g = self.handle.write().unwrap_or_else(|e| e.into_inner()); *g = s; self.sel = Sel::default(); self.picker.invalidate(); self.undo.clear(); self.initialized = true; self.active_mat = g.materials.first().map(|m| m.id); let sc = g.clone(); drop(g); self.push_snap(&sc, "open"); }
    }
    fn after_save(&mut self, cx: &mut TabCtx) {
        let g = self.handle.read().unwrap_or_else(|e| e.into_inner()); if !g.godot_sync { return; } let Some(d) = g.godot_dir.as_ref() else { return };
        if !d.is_dir() { notify(Level::Warn, format!("{} sync skipped: {} no longer exists", crate::unity::name(), d.display())); return; }
        if (crate::unity::is_unity() && d.ancestors().any(|a| a.join("project.godot").exists())) || (!crate::unity::is_unity() && crate::unity::project_root(d).is_some()) { notify(Level::Warn, format!("Sync skipped: {} is not a {} project folder. Export the bundle again to choose one", d.display(), crate::unity::name())); return; }
        match self.write_bundle(&g, cx.shared, d) { Ok(n) => notify(Level::Success, format!("Synced {n} files to {}", d.display())), Err(e) => notify(Level::Error, format!("{} sync failed: {e}", crate::unity::name())) }
    }
    fn commands(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = TOOLS.iter().map(|t| (format!("Tool: {}", t.name()), format!("tool:{}", t.name()))).collect();
        for (l, id) in [("Four views", "quad"), ("Frame selection", "frame"), ("History", "history"), ("UV editor", "uv"), ("Isolate selection", "isolate"), ("Undo", "undo"), ("Redo", "redo"), ("Rename", "rename"), ("Toggle wireframe", "wire"), ("Toggle snap", "snap"), ("Recalculate normals", "recalc"), ("Fill", "fill"), ("Bridge edge loops", "bridge"), ("Dissolve", "dissolve")] { v.push((l.to_string(), id.to_string())); } v
    }
    fn run_command(&mut self, id: &str) { self.pending = Some(id.to_string()); }
    fn test_scenario(&mut self, cx: &mut TabCtx) { self.scenario(cx); }
}
