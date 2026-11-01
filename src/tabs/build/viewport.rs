//! Viewport: camera navigation, tool input, picking, previews, drawing the rendered image and egui overlays, keyboard shortcuts.
use super::*;
use egui::Align2;
use rayon::prelude::*;

fn axis_of(n: Vec3) -> usize { let a = n.abs(); if a.x >= a.y && a.x >= a.z { 0 } else if a.y >= a.z { 1 } else { 2 } }

impl BuildTab {
    pub(super) fn viewport(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone(); let ppp = ctx.pixels_per_point();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        self.vp_rect = rect; let hovered = resp.hovered(); let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let ptr = ctx.input(|i| i.pointer.latest_pos()); let mods = ctx.input(|i| i.modifiers);
        let (pressed, down, released) = ctx.input(|i| (i.pointer.button_pressed(PointerButton::Primary), i.pointer.primary_down(), i.pointer.button_released(PointerButton::Primary)));
        // ---- camera
        if resp.dragged_by(PointerButton::Secondary) { let d = resp.drag_delta(); if self.cam.view == ViewName::Persp { self.cam.orbit(d.x, d.y); } else { self.cam.pan(d.x, d.y, h); }
            if self.cam.view == ViewName::Persp && self.cam.through.is_none() {
                let k = |key| ctx.input(|i| i.key_down(key)); let mut mv = Vec3::ZERO;
                if k(Key::W) { mv.z += 1.0; } if k(Key::S) { mv.z -= 1.0; } if k(Key::D) { mv.x += 1.0; } if k(Key::A) { mv.x -= 1.0; } if k(Key::E) { mv.y += 1.0; } if k(Key::Q) { mv.y -= 1.0; }
                if mv != Vec3::ZERO { self.cam.fly(mv.normalize() * (if mods.shift { 24.0 } else { 8.0 }) * cx.dt.max(0.001)); ctx.request_repaint(); } }
            if self.block.is_some() { self.block = None; } }
        if resp.dragged_by(PointerButton::Middle) { let d = resp.drag_delta(); self.cam.pan(d.x, d.y, h); }
        if hovered { let sc = ctx.input(|i| i.smooth_scroll_delta.y); if sc != 0.0 && self.shelf_drag.is_none() { self.cam.zoom(sc); } }
        self.transient = HelperGeo::default(); self.hud.clear();
        // the mesh in edit mode is drawn undeformed (rest pose, matching the edit overlays): pick it the same way
        self.picker.rest = if self.sel.mode != Mode::Object { self.sel.active() } else { None };
        let in_rect = |p: Option<egui::Pos2>| p.filter(|p| rect.contains(*p));
        let aspect = w / h;
        // ---- shelf drag & drop
        if let Some(key) = self.shelf_drag.clone() {
            self.hud = "Drop to place - release over the viewport".into(); if let Some(p) = in_rect(ptr) { self.ghost_preview(scene, &key, self.ray(rect, p)); }
            if ctx.input(|i| i.pointer.any_released()) { if let Some(p) = in_rect(ptr) { self.drop_shelf(scene, cx, &key, self.ray(rect, p)); } self.shelf_drag = None; }
        }
        if self.modal.is_some() && !matches!(self.tool, Tool::Extrude | Tool::Inset | Tool::Bevel) { self.modal_cancel(scene); }
        // ---- primary button by tool
        self.vp_shift = ctx.input(|i| i.modifiers.shift);
        if self.mat_drag.is_some() { self.drop_preview(scene, rect, ptr); }
        if self.shelf_drag.is_none() && self.mat_drag.is_none() { match self.tool {
            Tool::Select | Tool::Pose => self.select_input(scene, rect, ppp, ptr, hovered, pressed, down, released, mods),
            Tool::Block | Tool::Room | Tool::Fog => self.block_input(scene, rect, ptr, hovered, pressed, down, released),
            Tool::Bone => self.bone_input(scene, rect, ptr, hovered, pressed, down, released),
            Tool::ModelPaint => self.mpaint_input(scene, cx, rect, ptr, hovered, pressed, down, released, mods),
            Tool::Knife => self.knife_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
            Tool::Hole => self.hole_input(scene, rect, in_rect(ptr), hovered, pressed, down),
            Tool::Extrude => self.face_drag_input(scene, rect, in_rect(ptr), hovered, pressed, down, tools::DragKind::Extrude),
            Tool::Inset => self.face_drag_input(scene, rect, in_rect(ptr), hovered, pressed, down, tools::DragKind::Inset),
            Tool::Bevel => self.bevel_input(scene, rect, ppp, in_rect(ptr), hovered, pressed, down),
            Tool::LoopCut => self.loop_input(scene, rect, ppp, in_rect(ptr), hovered, pressed),
            Tool::Subdivide => self.subdivide_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
            Tool::Collider => self.collider_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Merge => self.merge_input(scene, rect, ppp, in_rect(ptr), hovered, pressed, released),
            Tool::Separate => self.separate_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Mirror => self.mirror_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Linked => self.linked_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
            Tool::Light => if pressed && hovered { if let Some(p) = in_rect(ptr) { if let Some(pt) = self.point_under(scene, self.ray(rect, p)) { let k = self.light_kind; let pl = self.place(pt, 0.0); ops::add_entity(scene, &mut self.sel, k, &pl); self.commit(scene, "add light"); } } },
            Tool::Camera => if pressed && hovered { if let Some(p) = in_rect(ptr) { if let Some(pt) = self.point_under(scene, self.ray(rect, p)) { let q = Quat::from_mat4(&self.cam.view_matrix().inverse()); let e = q.to_euler(glam::EulerRot::XYZ); ops::add_camera(scene, &mut self.sel, pt, Vec3::new(e.0, e.1, e.2)); self.commit(scene, "add camera"); } } },
            Tool::TexPaint => if pressed && hovered { if let Some(p) = in_rect(ptr) { if let Some(hit) = self.pick_obj(scene, self.ray(rect, p)) { if let Some(fi) = hit.face {
                let mat = self.active_mat; if let Some(o) = scene.obj_mut(hit.id) { if o.is_mesh() { if mods.alt { if let Some(m) = o.mesh.faces[fi as usize].m { self.active_mat = Some(m); } } else {
                    let m = o.mesh_mut(); if mods.shift { for f in m.faces.iter_mut() { f.m = mat; } } else { m.faces[fi as usize].m = mat; } scene.touch(); self.commit(scene, "paint texture"); } } } } } } },
            Tool::VPaint => {
                if (pressed && hovered) || (self.painting && down) { if let Some(p) = in_rect(ptr) { if pressed { self.painting = true; } if let Some(hit) = self.pick_obj(scene, self.ray(rect, p)) { if scene.obj(hit.id).is_some_and(|o| o.is_mesh()) {
                    let target = if mods.alt { [1.0; 3] } else { render::lin3(self.paint_color) }; let st = self.paint_strength * if mods.shift { -1.0 } else { 1.0 }; let tgt = if mods.shift { [1.0; 3] } else { target };
                    ops::paint_at(scene, hit.id, hit.point, self.paint_radius, tgt, st.abs() * 0.5); } } } }
                if released && self.painting { self.painting = false; self.commit(scene, "vertex paint"); }
            }
        } }
        // ---- previews
        self.block_preview(scene);
        if let Some(b) = &self.bone { helpers::line(&mut self.transient.lines_top, b.head, b.tail, [1.0, 0.54, 0.16, 1.0]); self.hud = format!("bone {:.2}", b.head.distance(b.tail)); }
        // ---- render
        let px = ((w * ppp) as u32, (h * ppp) as u32);
        let fp = render::FrameParams { scene, shared: &*cx.shared, cam: &self.cam, px, view: &self.view, sel: &self.sel, work_y: self.work_y, hover: self.hover, transient: &self.transient };
        let tex = self.r.render(&fp); if self.r.animating() { ctx.request_repaint(); } for wn in render::take_warnings() { self.toast(wn); }
        if self.selftest == 1 && self.rendered { self.selftest = 2; ctx.request_repaint(); }
        else if self.selftest == 2 {
            self.selftest = 3; let vis = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, px.0 as f32, px.1 as f32], true); let n = scene.objects.iter().enumerate().filter(|(i, o)| o.is_mesh() && vis[*i]).count();
            let none = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, 3.0, 3.0], true).iter().filter(|b| **b).count(); let vis_only = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, px.0 as f32, px.1 as f32], false).iter().filter(|b| **b).count();
            println!("selftest: object box select by geometry: x-ray {n} meshes, visible-only {vis_only}, tiny corner rect {none}"); assert!(n > 5 && vis_only <= n && vis_only > 0);
            if std::env::var("KILN_SELALL").is_ok() { let ids: Vec<ObjId> = scene.objects.iter().filter(|o| o.is_mesh()).map(|o| o.id).collect(); self.sel.set_objs(ids, scene); } ctx.request_repaint();
        } else if self.selftest == 3 { self.selftest = 4; println!("selftest: outline edges for {} selected objects (no 48 cap): {}", self.sel.objs.len(), self.r.outline_edges()); if std::env::var("KILN_SELALL").is_ok() { assert!(self.sel.objs.len() > 20 && self.r.outline_edges() > 100); } }
        let painter = ui.painter_at(rect);
        if let Some(t) = tex { painter.image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); self.rendered = true; }
        // ---- gizmo
        if let Some((org, basis)) = self.gizmo_frame(scene) {
            let view = gizmo::GView { cam: &self.cam, size: Vec2::new(w, h), origin: org, basis }; let active = self.gdrag.as_ref().map(|g| g.d.handle);
            gizmo::draw(&painter, rect, self.gizmo_mode, &view, self.gizmo_hover, active);
        }
        if self.tool == Tool::Knife { self.knife_draw(scene, &painter, rect); }
        if let (Some(t), Some(p)) = (self.mat_drag, ptr) { if let Some(img) = (t != u32::MAX).then(|| self.thumb(&ctx, cx.shared, t)).flatten() { ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("mat_drag"))).image(img, Rect::from_center_size(p, vec2(44.0, 44.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(220)); } }
        if self.tool == Tool::Merge { self.merge_draw(scene, &painter, rect, in_rect(ptr)); }
        // ---- marquee + overlays
        if let (Some(s), Some(p)) = (self.box_start, ptr) { if self.gdrag.is_none() && down && s.distance(p) > 5.0 { let r = Rect::from_two_pos(s, p); painter.rect(r, 0.0, Color32::from_rgba_unmultiplied(255, 106, 26, 22), egui::Stroke::new(1.0, Color32::from_rgb(255, 106, 26)), egui::StrokeKind::Inside); } }
        let _ = aspect;
        if !self.hud.is_empty() { painter.text(rect.center_top() + vec2(0.0, 12.0), Align2::CENTER_TOP, &self.hud, egui::FontId::proportional(14.0), Color32::from_rgb(255, 200, 120)); }
        let (step, msg) = self.coach(scene);
        let cr = Rect::from_min_size(rect.left_bottom() + vec2(12.0, -52.0), vec2(w.min(560.0) - 24.0, 44.0));
        painter.rect_filled(cr, 4.0, Color32::from_black_alpha(150)); painter.text(cr.min + vec2(8.0, 4.0), Align2::LEFT_TOP, &step, egui::FontId::proportional(11.0), Color32::from_rgb(255, 130, 40));
        painter.text(cr.min + vec2(8.0, 20.0), Align2::LEFT_TOP, &msg, egui::FontId::proportional(11.5), Color32::from_gray(210));
        let st = if crate::theme::dev() { format!("{} objects  {} tris  {} draw groups   {}", scene.objects.len(), self.r.stats.tris, self.r.stats.draw_groups, if self.view.psx { "PSX" } else { "" }) } else { format!("{} objects · {} triangles{}", scene.objects.len(), self.r.stats.tris, if self.view.psx { " · PSX" } else { "" }) };
        painter.text(rect.right_bottom() - vec2(10.0, 8.0), Align2::RIGHT_BOTTOM, st, egui::FontId::monospace(10.5), Color32::from_gray(140));
        if let Some((t, at)) = &self.toast { if at.elapsed().as_secs_f32() < 3.0 { let r = Rect::from_center_size(rect.center_bottom() - vec2(0.0, 80.0), vec2(8.0 * t.len() as f32 + 24.0, 26.0)); painter.rect_filled(r, 5.0, Color32::from_black_alpha(200)); painter.text(r.center(), Align2::CENTER_CENTER, t, egui::FontId::proportional(13.0), Color32::WHITE); ctx.request_repaint_after(std::time::Duration::from_millis(500)); } else { self.toast = None; } }
    }

    /// Where the knife would land: a corner of the face under the cursor if close on screen, otherwise the nearest point on its edges (local space).
    fn knife_snap(&self, scene: &BuildScene, id: ObjId, hit: &picker::PickHit, rect: Rect, cursor: egui::Pos2, mid: bool) -> Option<Vec3> {
        let o = scene.obj(id)?; let f = o.mesh.faces.get(hit.face? as usize)?; let w = scene.world_of(id); let lp = w.inverse().transform_point3(hit.point); let size = Vec2::new(rect.width(), rect.height()); let cur = Vec2::new(cursor.x - rect.min.x, cursor.y - rect.min.y);
        let near = f.v.iter().map(|v| emesh::v3(o.mesh.verts[*v as usize])).map(|p| (self.cam.project(w.transform_point3(p), size).0.distance(cur), p)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        if near.0 < 12.0 { return Some(near.1); }
        let l = f.v.len(); (0..l).map(|i| { let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize])); let e = b - a; let t = if mid { 0.5 } else { ((lp - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0) }; let d = (a + e * ((lp - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0)).distance(lp); (d, a + e * t) }).min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
    }
    fn knife_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, mods: egui::Modifiers) {
        self.knife_hover = None; let Some(p) = ptr else { return }; let ray = self.ray(rect, p);
        let active = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()));
        let Some(id) = active else { if pressed && hovered { if let Some(h) = self.pick_obj(scene, ray) { if scene.obj(h.id).is_some_and(|o| o.is_mesh()) { self.sel.set_objs(vec![h.id], scene); self.set_mode(scene, Mode::Edge); } } } return };
        if self.sel.mode == Mode::Object { self.set_mode(scene, Mode::Edge); }
        if let Some(h) = self.picker.pick_object(scene, id, ray.0, ray.1) { self.knife_hover = self.knife_snap(scene, id, &h, rect, p, mods.shift); }
        if pressed && hovered { if let Some(h) = self.knife_hover { if self.knife.last().is_none_or(|l| l.distance(h) > 1e-5) { self.knife.push(h); } } }
        if !self.knife.is_empty() { self.hud = format!("Knife: {} points. Enter cuts, Esc cancels", self.knife.len()); }
    }
    /// While a texture is dragged over the view: outline what it would land on.
    fn drop_preview(&mut self, scene: &BuildScene, rect: Rect, ptr: Option<egui::Pos2>) {
        let Some(p) = ptr.filter(|p| rect.contains(*p)) else { return }; let Some(h) = self.pick_obj(scene, self.ray(rect, p)) else { return }; let Some(o) = scene.obj(h.id).filter(|o| o.is_mesh()) else { return };
        let w = scene.world_of(h.id); let shift = self.vp_shift; let c = [1.0, 0.62, 0.2, 1.0]; let mut wire = |f: &emesh::Face| { let l = f.v.len(); for i in 0..l { let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize])); helpers::line(&mut self.transient.lines_top, w.transform_point3(a), w.transform_point3(b), c); } };
        if shift { if let Some(f) = h.face.and_then(|f| o.mesh.faces.get(f as usize)) { wire(f); } } else { for f in &o.mesh.faces { wire(f); } }
        self.hud = if shift { format!("Drop on this face of {}", o.name) } else { format!("Drop on {} (Shift: one face)", o.name) };
    }
    fn knife_finish(&mut self, scene: &mut BuildScene) {
        let pts = std::mem::take(&mut self.knife); if pts.len() < 2 { self.toast("Knife: click at least two points"); return; }
        let Some(id) = self.sel.active() else { return }; if scene.obj(id).is_none() { return; } let eye = scene.world_of(id).inverse().transform_point3(self.cam.eye());
        self.run(scene, |s, sel| ops::knife(s, sel, &pts, eye));
    }
    fn knife_draw(&self, scene: &BuildScene, painter: &egui::Painter, rect: Rect) {
        let Some(id) = self.sel.active() else { return }; if scene.obj(id).is_none() { return; } let w = scene.world_of(id); let size = Vec2::new(rect.width(), rect.height());
        let sc = |p: Vec3| { let s = self.cam.project(w.transform_point3(p), size).0; pos2(rect.min.x + s.x, rect.min.y + s.y) }; let col = Color32::from_rgb(255, 200, 90); let mut prev: Option<egui::Pos2> = None;
        for p in self.knife.iter().chain(self.knife_hover.iter()) { let q = sc(*p); if let Some(a) = prev { painter.line_segment([a, q], egui::Stroke::new(1.5, col)); } painter.circle_filled(q, 3.5, col); prev = Some(q); }
    }

    fn coach(&self, scene: &BuildScene) -> (String, String) {
        let m = self.sel.mode; let n = self.sel.sub_count(); let o = self.sel.active().and_then(|i| scene.obj(i));
        match self.tool {
            Tool::Hole => ("HOLE".into(), "Pick a shape above. Drag on a surface to size the hole, or click to reuse the last size. Enter cuts.".into()),
            Tool::Extrude => ("EXTRUDE".into(), "Press a face and drag to pull it out or push it in. Shift-select several faces first to move them together.".into()),
            Tool::Inset => ("INSET".into(), "Press a face and drag to make a smaller face inside it. Esc cancels.".into()),
            Tool::Bevel => ("BEVEL".into(), "Press an edge and drag to round it off. Esc cancels.".into()),
            Tool::LoopCut => ("LOOP CUT".into(), "Hover an edge to preview the ring, click to cut it.".into()),
            Tool::Subdivide => ("SUBDIVIDE".into(), "Click a face to split it. Shift-click for the whole mesh. Smooth rounds the whole mesh.".into()),
            Tool::Collider => ("COLLIDER".into(), "Pick a type above, then click meshes to apply it. Green wire shows what collides.".into()),
            Tool::Fog => ("FOG WALL".into(), "Drag the footprint, move up and click for the height. Settings are in the EDIT tab.".into()),
            Tool::Merge => ("MERGE".into(), "Drag a vertex onto another, or click one then the other. Selected vertices go together. Esc cancels.".into()),
            Tool::Separate => ("SEPARATE".into(), "Click a connected part to make it its own object. Clicking a selected face splits off the selection.".into()),
            Tool::Mirror => ("MIRROR".into(), "Pick an axis above, then click a mesh. Symmetrize keeps the side you click and copies it across.".into()),
            Tool::Linked => ("SELECT LINKED".into(), "Click a part to select everything connected to it. Shift adds to the selection.".into()),
            Tool::Knife => ("KNIFE".into(), "Click points on edges (Shift = edge middle). Enter cuts, Esc cancels. Click a mesh first if none is selected.".into()),
            Tool::Block => ("BLOCK".into(), "Drag the footprint on the grid, then move up and click for height. Esc cancels.".into()),
            Tool::Room => ("ROOM".into(), "Drag to draw a hollow room (walls face inward), then click for the ceiling height.".into()),
            Tool::Bone => ("BONE".into(), "Drag to draw a bone. Press on the selected bone's tail to chain. Ctrl+P parents meshes to it.".into()),
            Tool::Pose => ("POSE".into(), "Click a bone and rotate it (W move, E rotate). I keys the selection.".into()),
            Tool::Light => (format!("LIGHT - {}", self.light_kind.to_uppercase()), "Click a surface to drop a light. Shift+L cycles omni / spot / sun.".into()),
            Tool::Camera => ("CAMERA".into(), "Click to place a camera facing where the view looks. Use 'Look through' in the inspector.".into()),
            Tool::TexPaint => ("TEXTURE BRUSH".into(), "Pick a texture below, click faces to paint. Shift = whole object, Alt = pick.".into()),
            Tool::ModelPaint => ("PAINT ON MODEL".into(), "Drag on the model to paint into its texture (GPU). Alt = pick colour, [ ] brush size, Ctrl+Z undo. Needs 'Make paintable' (LOOK tab).".into()),
            Tool::VPaint => ("VERTEX COLOR".into(), "Drag over a mesh to paint. Shift lightens, Alt resets. Colour in LOOK > Vertex color.".into()),
            Tool::Select => if o.is_some_and(|o| o.cutter) { ("HOLE SHAPE".into(), "Move (W), rotate (E) and scale (R) it into the mesh. Enter cuts the hole.".into()) } else if m == Mode::Object && self.sel.objs.is_empty() { ("START".into(), if scene.objects.len() > 1 { "Click an object, or drag a shape in from the shelf. B draws a block.".into() } else { "Press B and drag on the grid, or drag a shape in from the shelf.".into() }) }
                else if m == Mode::Object && o.is_some_and(|o| !o.is_mesh()) && self.sel.objs.len() == 1 { (o.map(|o| o.name.to_uppercase()).unwrap_or_default(), "Drag the arrows to move (W), rotate (E). Click it again to select what's behind it.".into()) }
                else if m == Mode::Object { (o.map(|o| o.name.to_uppercase()).unwrap_or_default(), "Drag the arrows to move (W), rotate (E), scale (R). Tab edits faces and vertices.".into()) }
                else if o.is_some_and(|o| o.valid_skin().is_some()) { (format!("{} MODE - SKINNED MESH", m.label()), "Shown in rest pose while editing (skinning resumes in object mode). Weights follow the edit.".into()) }
                else if n == 0 { (format!("{} MODE", m.label()), "Click elements (drag for a box). Shift adds. Tab returns to object mode.".into()) }
                else { (format!("{} {}", n, m.label()), "Drag the arrows to move. P splits the selection off.".into()) },
        }
    }

    fn drop_shelf(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, key: &str, ray: (Vec3, Vec3)) {
        let (o, d) = ray; let g = scene.grid;
        let (pt, y) = match self.pick_obj(scene, ray) { Some(h) => (h.point, if h.normal.y > 0.5 { h.point.y } else { ops::snap(h.point.y, g, self.snap) }), None => { if d.y.abs() < 1e-6 { return; } let t = (self.work_y - o.y) / d.y; if t <= 0.0 { return; } (o + d * t, self.work_y) } };
        let pl = ops::Place { x: pt.x, y, z: pt.z, rot_y: 0.0, snap: self.snap };
        self.tool = Tool::Select;
        if let Some(e) = key.strip_prefix("ent:") { ops::add_entity(scene, &mut self.sel, e, &pl); self.commit(scene, "add entity"); }
        else { let m = self.active_mat; if ops::add_primitive(scene, &mut self.sel, cx.shared, key, &pl, m).is_some() { self.commit(scene, "add shape"); } }
    }

    // ------------------------------------------------------------ select / gizmo input
    fn select_input(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool, mods: egui::Modifiers) {
        let (w, h) = (rect.width(), rect.height()); let size = Vec2::new(w, h);
        let frame = self.gizmo_frame(scene);
        let local = |p: egui::Pos2| Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        // gizmo hover
        self.gizmo_hover = None;
        if let (Some((org, basis)), Some(p), true) = (&frame, ptr, hovered && self.gdrag.is_none()) { let v = gizmo::GView { cam: &self.cam, size, origin: *org, basis: *basis }; self.gizmo_hover = gizmo::hit_test(self.gizmo_mode, &v, local(p)); }
        if pressed && hovered { if let Some(p) = ptr {
            if let (Some((org, basis)), Some(hd)) = (&frame, self.gizmo_hover) { let cam = self.cam.clone(); let v = gizmo::GView { cam: &cam, size, origin: *org, basis: *basis }; let ray = self.ray(rect, p); self.begin_gizmo(scene, hd, &v, ray, local(p)); }
            else { self.box_start = Some(p); }
        } }
        if down { if let (Some(p), true) = (ptr, self.gdrag.is_some()) { let ray = self.ray(rect, p); self.update_gizmo(scene, ray, local(p)); } }
        if released {
            if let Some(g) = self.gdrag.take() { if g.moved { if matches!(g.kind, DragKind::Verts { .. }) { scene.touch(); } self.commit(scene, "transform"); } }
            else if let (Some(s), Some(p)) = (self.box_start.take(), ptr) { if s.distance(p) > 5.0 { self.box_select(scene, rect, ppp, s, p, mods); } else { self.click_select(scene, rect, ppp, p, mods); } }
            self.box_start = None;
        }
        // hover highlight for sub-elements (GPU ID pass for verts/edges, BVH ray for faces)
        let want = self.tool == Tool::Select && self.sel.mode != Mode::Object && !down && self.gizmo_hover.is_none();
        match (want, ptr.filter(|p| rect.contains(*p) && hovered)) {
            (true, Some(p)) => { let key = (p.x, p.y); if self.last_hover_pos != Some(key) { self.last_hover_pos = Some(key); self.update_hover(scene, rect, ppp, p); } }
            _ => { if self.hover.vert.is_some() || self.hover.edge.is_some() || self.hover.face.is_some() { self.hover = Default::default(); } self.last_hover_pos = None; }
        }
    }
    fn update_hover(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) {
        let Some(id) = self.sel.active() else { return }; self.hover = Default::default();
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode {
            Mode::Vertex => self.hover.vert = self.r.pick_element(scene, id, render::PickKind::Vert, &self.cam, px, cur, 12.0 * ppp, self.view.xray),
            Mode::Edge => self.hover.edge = self.r.pick_element(scene, id, render::PickKind::Edge, &self.cam, px, cur, 9.0 * ppp, self.view.xray).and_then(|i| self.r.edge_of(id, i)),
            Mode::Face => { let ray = self.ray(rect, p); self.hover.face = self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face); }
            Mode::Object => {}
        }
    }
    fn click_select(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, p: egui::Pos2, mods: egui::Modifiers) {
        let (add, tog) = (mods.shift, mods.command || mods.ctrl); let ray = self.ray(rect, p);
        if self.sel.mode == Mode::Object {
            let (w, v) = (scene.world_matrices(), scene.effective_visible()); let pose = self.tool == Tool::Pose;
            let skip: Vec<ObjId> = if !add && !tog && !mods.alt && self.sel.objs.len() == 1 && scene.obj(self.sel.objs[0]).is_some_and(|o| !o.is_mesh()) { self.sel.objs.clone() } else { vec![] };
            // Alt-click = material eyedropper: meshes only (a bone in front must not swallow the click)
            if mods.alt { if let Some(m) = self.picker.pick(scene, &w, &v, ray.0, ray.1, &|o| o.is_mesh()).and_then(|h| h.face.and_then(|f| scene.obj(h.id).and_then(|o| o.mesh.faces.get(f as usize)).and_then(|f| f.m))) { self.active_mat = Some(m); } return; }
            let hv = self.view.helpers;
            let h = self.picker.pick_select(scene, &w, &v, ray.0, ray.1, &move |o| !pose || o.kind == ObjKind::Bone, &skip, hv).or_else(|| if skip.is_empty() { None } else { self.picker.pick_select(scene, &w, &v, ray.0, ray.1, &move |o| !pose || o.kind == ObjKind::Bone, &[], hv) });
            let Some(h) = h else { if !add && !tog { self.sel.set_objs(vec![], scene); } return };
            let mut ids = self.sel.objs.clone();
            if tog { if ids.contains(&h.id) { ids.retain(|i| *i != h.id); } else { ids.push(h.id); } } else if add { ids.retain(|i| *i != h.id); ids.push(h.id); } else { ids = vec![h.id]; }
            self.sel.set_objs(ids, scene); return;
        }
        let Some(id) = self.sel.active() else { return }; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        enum K { V(u32), E((u32, u32)), F(usize) }
        let k = match self.sel.mode {
            Mode::Vertex => self.r.pick_element(scene, id, render::PickKind::Vert, &self.cam, px, cur, 12.0 * ppp, self.view.xray).map(K::V),
            Mode::Edge => self.r.pick_element(scene, id, render::PickKind::Edge, &self.cam, px, cur, 9.0 * ppp, self.view.xray).and_then(|i| self.r.edge_of(id, i)).map(K::E),
            _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).map(|f| K::F(f as usize)),
        };
        let Some(k) = k else {
            if let Some(h) = self.pick_obj(scene, ray) { if h.id != id && scene.obj(h.id).is_some_and(|o| o.is_mesh()) { self.sel.set_objs(vec![h.id], scene); return; } }
            if !add && !tog { self.sel.clear_sub(); } self.sel.touch(); return;
        };
        if !add && !tog { self.sel.clear_sub(); }
        match k { K::V(v) => { if tog && self.sel.verts.contains(&v) { self.sel.verts.remove(&v); } else { self.sel.verts.insert(v); } }
            K::E(e) => { if tog && self.sel.edges.contains(&e) { self.sel.edges.remove(&e); } else { self.sel.edges.insert(e); } }
            K::F(f) => { if mods.alt { if let Some(m) = scene.obj(id).and_then(|o| o.mesh.faces[f].m) { self.active_mat = Some(m); } } if tog && self.sel.faces.contains(&f) { self.sel.faces.remove(&f); } else { self.sel.faces.insert(f); } } }
        self.sel.touch();
    }
    fn box_select(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, a: egui::Pos2, b: egui::Pos2, mods: egui::Modifiers) {
        let r = Rect::from_two_pos(a, b); let additive = mods.shift || mods.command || mods.ctrl; let size = Vec2::new(rect.width(), rect.height());
        if self.sel.mode == Mode::Object {
            // meshes: GPU pass over the real triangles (visible-only, or everything touched with x-ray / Alt held); other objects (lights, bones, markers...): their origin
            let w = scene.world_matrices(); let cam = &self.cam; let rel = Rect::from_min_max(pos2(r.min.x - rect.min.x, r.min.y - rect.min.y), pos2(r.max.x - rect.min.x, r.max.y - rect.min.y));
            let rp = [rel.min.x * ppp, rel.min.y * ppp, rel.max.x * ppp, rel.max.y * ppp]; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
            let hit = self.r.box_select_objects(scene, cam, px, rp, self.view.xray != mods.alt);
            let inside = |p: Vec3| { let (s, _, ok) = cam.project(p, size); ok && rel.contains(pos2(s.x, s.y)) };
            let hv = self.view.helpers; let ids: Vec<ObjId> = scene.objects.par_iter().enumerate().filter(|(_, o)| o.visible && !o.locked && (self.tool != Tool::Pose || o.kind == ObjKind::Bone) && (hv || o.is_mesh())).filter(|(i, o)| {
                if o.is_mesh() && !o.mesh.faces.is_empty() { hit.get(*i).copied().unwrap_or(false) } else { inside(w[*i].transform_point3(Vec3::ZERO)) } }).map(|(_, o)| o.id).collect();
            let mut all = if additive { self.sel.objs.clone() } else { vec![] }; for i in ids { if !all.contains(&i) { all.push(i); } } self.sel.set_objs(all, scene); return;
        }
        let Some(id) = self.sel.active() else { return }; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let rp = [(r.min.x - rect.min.x) * ppp, (r.min.y - rect.min.y) * ppp, (r.max.x - rect.min.x) * ppp, (r.max.y - rect.min.y) * ppp];
        let inside = self.r.box_select(scene, id, &self.cam, px, rp); let Some(o) = scene.obj(id) else { return };
        let vs: HashSet<u32> = inside.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i as u32).collect();
        if !additive { self.sel.clear_sub(); }
        match self.sel.mode { Mode::Vertex => self.sel.verts.extend(vs), Mode::Edge => self.sel.edges.extend(emesh::edges_of_verts(&o.mesh, &vs)), _ => self.sel.faces.extend(emesh::faces_of_verts(&o.mesh, &vs, true)) }
        self.sel.touch();
    }

    // ------------------------------------------------------------ block / room tool
    fn block_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool) {
        let g = scene.grid; let snap_on = self.snap; let snap = move |v: f32| if snap_on { (v / g).round() * g } else { v }; let room = self.tool == Tool::Room;
        let Some(p) = ptr else { return };
        if pressed && hovered {
            if let Some(b) = &self.block { if b.phase == 2 { self.block_commit(scene); return; } }
            let ray = self.ray(rect, p);
            let (n, ax, d) = if self.cam.view != ViewName::Persp { let n = self.cam.view.basis().0; let ax = axis_of(n); (n, ax, if self.cam.view == ViewName::Top { self.work_y } else { 0.0 }) }
                else if let Some(h) = self.pick_obj(scene, ray) { let ax = axis_of(h.normal); let mut n = Vec3::ZERO; n[ax] = if h.normal[ax] >= 0.0 { 1.0 } else { -1.0 }; (n, ax, snap(h.point[ax]) * n[ax]) } else { (Vec3::Y, 1, self.work_y) };
            let Some(pt) = ray_plane(ray, n * d, n) else { return }; let mut sp = Vec3::new(snap(pt.x), snap(pt.y), snap(pt.z)); sp[ax] = d * n[ax];
            self.block = Some(BlockSt { phase: 1, ax, n, d, p0: sp, p1: sp, h: 0.0, room });
        }
        let Some(mut b) = self.block.take() else { return }; let ray = self.ray(rect, p); let depth = if self.block_depth > 0.0 { self.block_depth } else { g * 4.0 };
        if b.phase == 1 && down { if let Some(pt) = ray_plane(ray, b.n * b.d, b.n) { let mut q = Vec3::new(snap(pt.x), snap(pt.y), snap(pt.z)); q[b.ax] = b.p0[b.ax]; b.p1 = q; } }
        if b.phase == 2 { let cd = self.cam.forward(); let side = cd - b.n * cd.dot(b.n); if side.length_squared() > 1e-4 { let side = side.normalize(); if let Some(pt) = ray_plane(ray, b.p1, side) { b.h = snap((pt - b.p1).dot(b.n)); if b.h.abs() < 1e-6 { b.h = g; } } } }
        if b.phase == 1 && released { let mut dv = b.p1 - b.p0; dv[b.ax] = 0.0; if dv.length() < g * 0.5 { return; } if self.cam.view == ViewName::Persp { b.phase = 2; b.h = depth.min(g * 2.0).max(g); } else { b.h = depth; self.block = Some(b); self.block_commit(scene); return; } }
        self.block = Some(b);
    }
    fn block_box(&self, scene: &BuildScene) -> Option<(Vec3, Vec3)> {
        let b = self.block.as_ref()?; let depth = if self.block_depth > 0.0 { self.block_depth } else { scene.grid * 4.0 };
        let s = if b.n[b.ax] >= 0.0 { 1.0 } else { -1.0 }; let c0 = b.p0[b.ax]; let hv = if b.phase >= 2 { b.h * s } else { s * depth * 0.0 + 0.0 }; let hv = if b.phase >= 2 { hv } else { s * depth.min(scene.grid * 4.0) * 0.0 + 0.0 };
        let (mut mn, mut mx) = (b.p0.min(b.p1), b.p0.max(b.p1)); let ext = if b.phase >= 2 { hv } else { s * 0.02 };
        mn[b.ax] = c0.min(c0 + ext); mx[b.ax] = c0.max(c0 + ext); Some((mn, mx))
    }
    fn block_preview(&mut self, scene: &BuildScene) {
        let Some((mn, mx)) = self.block_box(scene) else { return }; let o = [1.0, 0.42, 0.1, 1.0];
        helpers::wire_box(&mut self.transient.lines_top, mn, mx, o); helpers::fill_box(&mut self.transient.tris_top, mn, mx, [1.0, 0.42, 0.1, 0.18]);
        let s = mx - mn; self.hud = format!("{:.2} x {:.2} x {:.2}{}", s.x, s.y, s.z, if self.block.as_ref().is_some_and(|b| b.phase == 2) { "   click to confirm" } else { "" });
    }
    fn block_commit(&mut self, scene: &mut BuildScene) {
        let fog = self.tool == Tool::Fog;
        if let Some((mn, mx)) = self.block_box(scene) { let room = self.block.as_ref().is_some_and(|b| b.room); self.block = None; let m = self.active_mat; if ops::add_block(scene, &mut self.sel, mn, mx, room, m).is_some() { if fog { if let Some(id) = self.sel.active() { let nm = scene.unique_name("Fog", Some(id)); if let Some(o) = scene.obj_mut(id) { o.fog = Some(FogVol::default()); o.collision = Collision::None; o.name = nm; } scene.reindex(); scene.touch(); } } self.commit(scene, if fog { "draw fog wall" } else { "draw block" }); } } else { self.block = None; }
    }

    // ------------------------------------------------------------ bone tool
    fn bone_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool) {
        let Some(p) = ptr else { return }; let ray = self.ray(rect, p); let size = Vec2::new(rect.width(), rect.height());
        if pressed && hovered {
            let (mut head, mut parent) = (None, None);
            if let Some(a) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.kind == ObjKind::Bone) { let tail = scene.world_of(a.id).transform_point3(Vec3::Y * a.length); let (s, _, ok) = self.cam.project(tail, size); if ok && (s - Vec2::new(p.x - rect.min.x, p.y - rect.min.y)).length() < 24.0 { head = Some(tail); parent = Some(a.id); } }
            if head.is_none() { head = self.point_under(scene, ray); }
            if let Some(hd) = head { self.bone = Some(BoneSt { head: hd, parent, tail: hd, normal: -self.cam.forward() }); }
        }
        if down { if let Some(b) = &mut self.bone { if let Some(pt) = ray_plane(ray, b.head, b.normal) { b.tail = pt; } } }
        if released { if let Some(b) = self.bone.take() { if b.head.distance(b.tail) >= 0.05 { ops::add_bone(scene, &mut self.sel, b.head, b.tail, b.parent); self.commit(scene, "add bone"); } } }
    }

    // ------------------------------------------------------------ keyboard
    pub(super) fn handle_keys(&mut self, ctx: &egui::Context, scene: &mut BuildScene, cx: &mut TabCtx) {
        if ctx.text_edit_focused() { return; }
        // Tab (focus navigation) would otherwise park focus on the first button and kill every shortcut: drop non-text focus
        if let Some(id) = ctx.memory(|m| m.focused()) { ctx.memory_mut(|m| m.surrender_focus(id)); }
        // RMB held = fly mode: W/A/S/D/Q/E move the camera, they must not switch tools / select all
        if ctx.input(|i| i.pointer.secondary_down()) { return; }
        let (m, pressed): (egui::Modifiers, Vec<Key>) = ctx.input(|i| (i.modifiers, i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { Some(*key) } else { None }).collect()));
        let ctrl = m.command || m.ctrl;
        for k in pressed {
            if self.gdrag.is_some() && k != Key::Escape { continue; }
            if ctrl { match k {
                Key::Z => { if self.tool == Tool::ModelPaint && !m.shift && self.paint_undo(cx) { continue; } if m.shift { self.do_redo(scene) } else { self.do_undo(scene) } }
                Key::B => { let w = self.bevel_w; self.run(scene, |s, sel| ops::bevel(s, sel, w)); } Key::Y => self.do_redo(scene),
                Key::D => self.run(scene, |s, sel| ops::duplicate(s, sel)), Key::J => self.run(scene, |s, sel| ops::join(s, sel)), Key::P => self.run(scene, |s, sel| ops::parent_to_active(s, sel)),
                Key::A => ops::select_all(scene, &mut self.sel), Key::I => ops::invert(scene, &mut self.sel),
                Key::C => if self.sel.mode == Mode::Object { self.clip = self.sel.objs.iter().filter_map(|i| scene.obj(*i).cloned()).collect(); self.toast(format!("Copied {}", self.clip.len())); },
                Key::V => self.paste(scene), _ => {} } continue; }
            if m.shift && k == Key::D { self.run(scene, |s, sel| ops::duplicate(s, sel)); continue; }
            if m.alt && k == Key::A { ops::select_none(scene, &mut self.sel); continue; }
            if m.alt && k == Key::P { self.run(scene, |s, sel| ops::clear_parent(s, sel)); continue; }
            if m.alt && k == Key::H { for o in scene.objects.iter_mut() { o.visible = true; } scene.touch(); self.commit(scene, "unhide"); continue; }
            if m.shift && k == Key::L { if self.tool == Tool::Light { self.light_kind = match self.light_kind { "omni" => "spot", "spot" => "dir", _ => "omni" }; } else { self.set_tool(Tool::Light); } continue; }
            if m.shift && k == Key::K { self.set_tool(Tool::Camera); continue; }
            if m.shift && k == Key::E { self.set_tool(Tool::Extrude); continue; }
            if m.shift && k == Key::M { self.set_tool(Tool::Merge); continue; }
            if m.shift && k == Key::P { self.set_tool(Tool::Separate); continue; }
            if m.shift && k == Key::X { self.set_tool(Tool::Mirror); continue; }
            if m.shift && k == Key::B { self.set_tool(Tool::Bevel); continue; }
            if m.shift && k == Key::C { self.set_tool(Tool::Collider); continue; }
            if m.shift && k == Key::F { self.set_tool(Tool::Fog); continue; }
            if k == Key::I && self.tool == Tool::Pose { KEYS.lock().unwrap().extend(self.sel.objs.iter().copied()); self.toast("Keyed selection requested (Animate tab consumes it)"); continue; }
            let face_sel = self.sel.mode == Mode::Face && !self.sel.faces.is_empty();
            match k {
                Key::Num1 => self.set_mode(scene, Mode::Vertex), Key::Num2 => self.set_mode(scene, Mode::Edge), Key::Num3 => self.set_mode(scene, Mode::Face), Key::Num4 => self.set_mode(scene, Mode::Object),
                Key::W => { self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Translate; }
                Key::E => { if face_sel && self.tool == Tool::Select && m.shift { let d = self.extrude_dist; self.run(scene, |s, sel| ops::extrude(s, sel, d)); } else { self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Rotate; } }
                Key::R => { self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Scale; }
                Key::V => self.set_tool(Tool::Knife), Key::O => self.set_tool(Tool::Hole), Key::I => self.set_tool(Tool::Inset), Key::U => self.set_tool(Tool::Subdivide), Key::Enter => if self.tool == Tool::Knife { self.knife_finish(scene); } else if self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.cutter)) { self.cut_hole(scene); }, Key::B => self.set_tool(Tool::Block), Key::N => self.set_tool(Tool::Room), Key::J => self.set_tool(Tool::Bone), Key::T => self.set_tool(Tool::TexPaint), Key::C => self.set_tool(Tool::VPaint), Key::Q => self.set_tool(Tool::Select),
                Key::P => if face_sel { self.run(scene, |s, sel| ops::separate(s, sel)) } else { self.set_tool(Tool::Pose) },
                Key::A => ops::select_all(scene, &mut self.sel), Key::F | Key::Period => self.focus(scene),
                Key::X | Key::Delete | Key::Backspace => self.run(scene, |s, sel| ops::delete_selection(s, sel)),
                Key::L => if self.sel.sub_count() > 0 { ops::select_linked(scene, &mut self.sel); } else { self.set_tool(Tool::Linked); }, Key::Equals => ops::grow(scene, &mut self.sel), Key::K => self.set_tool(Tool::LoopCut),
                Key::G => self.snap = !self.snap,
                Key::Escape => { if self.merge_from.is_some() { self.merge_from = None; } else if self.modal.is_some() { self.modal_cancel(scene); } else if self.hole.drag.is_some() { self.hole.drag = None; } else if self.hole_return && self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.cutter)) { self.cancel_hole(scene); } else if !self.knife.is_empty() { self.knife.clear(); } else if self.block.is_some() { self.block = None; } else if self.bone.is_some() { self.bone = None; } else if self.tool != Tool::Select { self.set_tool(Tool::Select); } else { ops::select_none(scene, &mut self.sel); } }
                Key::Tab => { if self.sel.mode == Mode::Object { let m2 = self.last_edit_mode; self.set_mode(scene, m2); } else { self.last_edit_mode = self.sel.mode; self.set_mode(scene, Mode::Object); } }
                Key::OpenBracket | Key::CloseBracket if self.tool == Tool::ModelPaint => { self.mp.size = (self.mp.size + if k == Key::CloseBracket { 1.0 } else { -1.0 }).clamp(1.0, 32.0); }
                Key::M => self.set_tool(Tool::ModelPaint),
                Key::OpenBracket | Key::CloseBracket => { let l = [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0]; let i = l.iter().position(|v| (*v - scene.grid).abs() < 1e-4).unwrap_or(3) as i32 + if k == Key::CloseBracket { 1 } else { -1 }; scene.grid = l[i.clamp(0, 6) as usize]; self.commit(scene, "grid"); }
                Key::Num5 => self.cam.set_view(if self.cam.view == ViewName::Persp { ViewName::Top } else { ViewName::Persp }), Key::Num7 => self.cam.set_view(ViewName::Top), Key::Num9 => self.cam.set_view(ViewName::Front), Key::Num0 => self.cam.set_view(ViewName::Persp),
                Key::H => { for id in self.sel.objs.clone() { if let Some(o) = scene.obj_mut(id) { o.visible = false; } } scene.touch(); self.commit(scene, "hide"); }
                _ => {}
            }
        }
        let _ = cx;
    }
    /// Wireframe ghost of the shape being dragged from the shelf, snapped like the final placement (see `drop_shelf` / `ops::add_primitive`).
    fn ghost_preview(&mut self, scene: &BuildScene, key: &str, ray: (Vec3, Vec3)) {
        let (o, d) = ray; let g = scene.grid;
        let (pt, y) = match self.pick_obj(scene, ray) { Some(h) => (h.point, if h.normal.y > 0.5 { h.point.y } else { ops::snap(h.point.y, g, self.snap) }), None => { if d.y.abs() < 1e-6 { return; } let t = (self.work_y - o.y) / d.y; if t <= 0.0 { return; } (o + d * t, self.work_y) } };
        let (x, z) = (ops::snap(pt.x, g, self.snap), ops::snap(pt.z, g, self.snap)); let col = [1.0, 0.62, 0.2, 0.9];
        if key.starts_with("ent:") { let c = Vec3::new(x, y + 0.3, z); for a in [Vec3::X, Vec3::Y, Vec3::Z] { helpers::line(&mut self.transient.lines_top, c - a * 0.3, c + a * 0.3, col); } return; }
        if self.ghost.as_ref().is_none_or(|(k, _, _)| k != key) {
            let Some(m) = emesh::make_prim(key) else { return }; let et = emesh::EdgeTable::build(&m); let by = m.bounds().min.y;
            self.ghost = Some((key.to_string(), et.edges.iter().map(|e| (emesh::v3(m.verts[e.0 as usize]), emesh::v3(m.verts[e.1 as usize]))).collect(), by));
        }
        if let Some((_, edges, by)) = &self.ghost { let off = Vec3::new(x, y - *by, z); for (a, b) in edges { helpers::line(&mut self.transient.lines_top, *a + off, *b + off, col); }
            helpers::line(&mut self.transient.lines_top, Vec3::new(x, y, z), Vec3::new(x, y + 0.001, z), col); }
    }
    pub(super) fn set_tool(&mut self, t: Tool) { self.tool = t; self.merge_from = None; self.knife.clear(); self.hole.drag = None; self.hole_return = false; self.loop_prev = None; if t == Tool::Collider { self.view.colliders = true; } self.block = None; self.bone = None; if t == Tool::Pose { self.gizmo_mode = GizmoMode::Rotate; self.sel.mode = Mode::Object; self.sel.clear_sub(); self.sel.touch(); } self.hover = Default::default(); }
    pub(super) fn set_mode(&mut self, scene: &BuildScene, m: Mode) { if let Err(e) = ops::set_mode(scene, &mut self.sel, m) { self.toast(e); } self.hover = Default::default(); }
    fn paste(&mut self, scene: &mut BuildScene) {
        if self.clip.is_empty() { return; } let mut ids = vec![]; let g = scene.grid;
        let mut map = HashMap::new();
        for s in self.clip.clone() { let mut c = s.clone(); c.id = scene.alloc_obj_id(); c.name = scene.unique_name(&s.name, None); c.pos[0] += g; c.pos[2] += g; c.rev = next_gen(); map.insert(s.id, c.id); ids.push(c.id); scene.objects.push(c); scene.reindex(); }
        let extra = ops::dup_skeletons(scene, &ids, &mut map, Vec3::new(g, 0.0, g)); ids.extend(extra);
        scene.touch(); self.sel.mode = Mode::Object; self.sel.set_objs(ids, scene); self.commit(scene, "paste");
    }
}
fn ray_plane(ray: (Vec3, Vec3), p: Vec3, n: Vec3) -> Option<Vec3> { let den = ray.1.dot(n); if den.abs() < 1e-7 { return None; } let t = (p - ray.0).dot(n) / den; if t < 0.0 { None } else { Some(ray.0 + ray.1 * t) } }
