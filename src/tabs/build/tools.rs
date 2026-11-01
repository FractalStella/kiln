//! Direct-manipulation modelling tools: drag on the mesh instead of pressing panel buttons. Drags edit a preview rebuilt from the object as it was
//! at press, so Esc restores it exactly and only the release makes an undo step.
use super::*;
use egui::Pos2;

#[derive(Clone, Copy, PartialEq)]
pub enum DragKind { Extrude, Inset, Bevel }
pub struct Modal { kind: DragKind, base: Object, faces: HashSet<usize>, edges: HashSet<emesh::Edge>, start: Pos2, axis: Vec2, ppm: f32, amount: f32 }

pub struct HoleDrag { target: ObjId, p: Vec3, n: Vec3, t: Vec3, size: [f32; 2], start: Pos2 }
pub struct HoleTool { pub shape: &'static str, pub through: bool, pub depth: f32, pub size: [f32; 2], pub drag: Option<HoleDrag>, unit: Option<(&'static str, emesh::EMesh)> }
impl Default for HoleTool { fn default() -> Self { HoleTool { shape: "cylinder", through: true, depth: 0.5, size: [1.0, 1.0], drag: None, unit: None } } }
pub const HOLE_SHAPES: [(&str, &str); 7] = [("box", "Box"), ("cylinder", "Cylinder"), ("sphere", "Sphere"), ("cone", "Cone"), ("prism", "Triangle"), ("pyramid", "Pyramid"), ("wedge", "Wedge")];
/// A shape filling the unit cube around the origin.
fn unit_shape(key: &str) -> emesh::EMesh {
    let mut m = match key { "cylinder" => emesh::make_cylinder(0.5, 1.0, 24, true, true, None), "sphere" => emesh::make_sphere(0.5, 24, 16), k => emesh::make_prim(k).unwrap_or_else(|| emesh::make_box(1.0, 1.0, 1.0)) };
    let b = m.bounds(); let (c, s) = ((b.min + b.max) * 0.5, (b.max - b.min).max(Vec3::splat(1e-4))); for p in m.verts.iter_mut() { *p = ((emesh::v3(*p) - c) / s).to_array(); } m
}
fn on_plane(ray: (Vec3, Vec3), p: Vec3, n: Vec3) -> Option<Vec3> { let den = ray.1.dot(n); if den.abs() < 1e-7 { return None; } Some(ray.0 + ray.1 * ((p - ray.0).dot(n) / den)) }

impl BuildTab {
    fn tool_mesh(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<picker::PickHit> { self.pick_obj(scene, ray).filter(|h| scene.obj(h.id).is_some_and(|o| o.is_mesh() && !o.cutter && o.fog.is_none() && !o.locked)) }
    fn active_mesh(&self, scene: &BuildScene) -> Option<ObjId> { self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) }
    fn want_mode(&mut self, scene: &BuildScene, m: Mode) { if self.active_mesh(scene).is_some() && self.sel.mode != m { self.set_mode(scene, m); } }
    fn screen(&self, rect: Rect, p: Vec3) -> Vec2 { self.cam.project(p, Vec2::new(rect.width(), rect.height())).0 }

    pub(super) fn modal_cancel(&mut self, scene: &mut BuildScene) {
        if let Some(md) = self.modal.take() { if let Some(o) = scene.obj_mut(md.base.id) { *o = md.base; } scene.touch(); self.key = (scene.sgen, scene.xgen); }
        self.painting = false;
    }
    fn modal_apply(md: &Modal, scene: &mut BuildScene) {
        let mut m = (*md.base.mesh).clone(); let a = md.amount;
        match md.kind {
            DragKind::Extrude => emesh::extrude_faces(&mut m, &md.faces, a),
            DragKind::Inset => { emesh::inset_faces(&mut m, &md.faces, a.clamp(0.01, 0.95)); }
            DragKind::Bevel => { if bevel::bevel_edges(&mut m, &md.edges, a.max(0.001)).is_err() { return; } }
        }
        if let Some(o) = scene.obj_mut(md.base.id) { o.mesh = Arc::new(m); o.rev = model::next_gen(); o.morphs.clear(); } scene.touch();
    }
    /// A press started a drag: follow the pointer, finish on release. Returns true while one is running.
    fn modal_step(&mut self, scene: &mut BuildScene, ptr: Option<Pos2>, down: bool) -> bool {
        let Some(mut md) = self.modal.take() else { return false };
        if !down {
            if md.amount.abs() < 1e-3 { self.modal = Some(md); self.modal_cancel(scene); return true; }
            self.painting = false; let label = match md.kind { DragKind::Extrude => "extrude", DragKind::Inset => "inset", DragKind::Bevel => "bevel" };
            if md.kind == DragKind::Bevel { self.sel.clear_sub(); } self.sel.touch(); self.commit(scene, label); return true;
        }
        if let Some(p) = ptr { let d = Vec2::new(p.x - md.start.x, p.y - md.start.y);
            let a = match md.kind {
                DragKind::Extrude => { let v = d.dot(md.axis) / md.axis.length_squared().max(1e-6); ops::snap(v, scene.grid, self.snap) }
                DragKind::Inset => if d.length() < 4.0 { 0.0 } else { (d.length() / 240.0).min(0.95) },
                DragKind::Bevel => if d.length() < 4.0 { 0.0 } else { d.length() / md.ppm } };
            if a != md.amount { md.amount = a; if a.abs() >= 1e-3 { Self::modal_apply(&md, scene); } else if let Some(o) = scene.obj_mut(md.base.id) { o.mesh = md.base.mesh.clone(); o.rev = model::next_gen(); scene.touch(); } } }
        self.hud = match md.kind { DragKind::Extrude => format!("Extrude {:.3} m", md.amount), DragKind::Inset => format!("Inset {:.0}%", md.amount * 100.0), DragKind::Bevel => format!("Bevel {:.3} m", md.amount) };
        self.modal = Some(md); true
    }
    /// Extrude / Inset: press a face (it or the selection it belongs to) and drag.
    pub(super) fn face_drag_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool, down: bool, kind: DragKind) {
        if self.modal_step(scene, ptr, down) { return; } self.want_mode(scene, Mode::Face); let Some(p) = ptr else { return };
        let hit = self.tool_mesh(scene, self.ray(rect, p)); self.hover = Default::default(); let active = self.active_mesh(scene);
        if let Some(h) = &hit { if Some(h.id) == active && self.sel.mode == Mode::Face { self.hover.face = h.face; } }
        if !(pressed && hovered) { return; } let Some(h) = hit else { return }; let Some(f) = h.face else { return };
        if Some(h.id) != active { self.sel.set_objs(vec![h.id], scene); self.set_mode(scene, Mode::Face); }
        let f = f as usize; if !self.sel.faces.contains(&f) { self.sel.clear_sub(); self.sel.faces.insert(f); } self.sel.touch();
        let Some(base) = scene.obj(h.id).cloned() else { return }; let (a, b) = (self.screen(rect, h.point), self.screen(rect, h.point + h.normal));
        self.painting = true; self.modal = Some(Modal { kind, base, faces: self.sel.faces.clone(), edges: HashSet::new(), start: p, axis: b - a, ppm: 1.0, amount: 0.0 });
    }
    fn edge_under(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: Pos2) -> Option<emesh::Edge> {
        let id = self.active_mesh(scene)?; if self.sel.mode != Mode::Edge { return None; } let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        let i = self.r.pick_element(scene, id, render::PickKind::Edge, &self.cam, px, cur, 9.0 * ppp, self.view.xray)?; self.r.edge_of(id, i).map(|e| emesh::edge_key(e.0, e.1))
    }
    /// With no mesh active, a click picks one; true means the click was used for that.
    fn click_picks_mesh(&mut self, scene: &BuildScene, rect: Rect, p: Pos2, pressed: bool, mode: Mode) -> bool {
        if self.active_mesh(scene).is_some() { return false; }
        if pressed { if let Some(h) = self.tool_mesh(scene, self.ray(rect, p)) { self.sel.set_objs(vec![h.id], scene); self.set_mode(scene, mode); } } true
    }
    pub(super) fn bevel_input(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, ptr: Option<Pos2>, hovered: bool, pressed: bool, down: bool) {
        if self.modal_step(scene, ptr, down) { return; } self.want_mode(scene, Mode::Edge); let Some(p) = ptr else { return };
        if self.click_picks_mesh(scene, rect, p, pressed && hovered, Mode::Edge) { return; }
        let e = self.edge_under(scene, rect, ppp, p); self.hover = Default::default(); self.hover.edge = e;
        if !(pressed && hovered) { return; } let (Some(e), Some(id)) = (e, self.active_mesh(scene)) else { return };
        if !self.sel.edges.contains(&e) { self.sel.clear_sub(); self.sel.edges.insert(e); } self.sel.touch(); let Some(base) = scene.obj(id).cloned() else { return };
        let w = scene.world_of(id); let mid = w.transform_point3((emesh::v3(base.mesh.verts[e.0 as usize]) + emesh::v3(base.mesh.verts[e.1 as usize])) * 0.5); let right = self.cam.forward().cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let ppm = (self.screen(rect, mid + right) - self.screen(rect, mid)).length().max(1.0);
        self.painting = true; self.modal = Some(Modal { kind: DragKind::Bevel, base, faces: HashSet::new(), edges: self.sel.edges.clone(), start: p, axis: Vec2::ZERO, ppm, amount: 0.0 });
    }
    pub(super) fn loop_input(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Edge); let Some(p) = ptr else { return };
        if self.click_picks_mesh(scene, rect, p, pressed && hovered, Mode::Edge) { return; }
        let e = self.edge_under(scene, rect, ppp, p); self.hover = Default::default(); self.hover.edge = e; let (Some(e), Some(id)) = (e, self.active_mesh(scene)) else { return };
        let Some(o) = scene.obj(id) else { return }; let key = (e, o.rev, self.cut_n);
        if self.loop_prev.as_ref().is_none_or(|l| l.0 != key) { let mut m = (*o.mesh).clone(); let new = emesh::loop_cut(&mut m, e, self.cut_n); let mut seg = vec![];
            for f in &m.faces { let l = f.v.len(); for i in 0..l { let (a, b) = (f.v[i], f.v[(i + 1) % l]); if a < b && new.contains(&a) && new.contains(&b) { seg.push((emesh::v3(m.verts[a as usize]), emesh::v3(m.verts[b as usize]))); } } } self.loop_prev = Some((key, seg)); }
        let w = scene.world_of(id); if let Some((_, seg)) = &self.loop_prev { for (a, b) in seg { helpers::line(&mut self.transient.lines_top, w.transform_point3(*a), w.transform_point3(*b), [1.0, 0.78, 0.3, 1.0]); } }
        if pressed && hovered { let n = self.cut_n; self.run(scene, |s, sel| ops::loop_cut_edge(s, sel, e, n)); self.loop_prev = None; }
    }
    pub(super) fn subdivide_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool, mods: egui::Modifiers) {
        self.want_mode(scene, Mode::Face); let Some(p) = ptr else { return };
        let hit = self.tool_mesh(scene, self.ray(rect, p)); self.hover = Default::default(); let active = self.active_mesh(scene);
        if let Some(h) = &hit { if Some(h.id) == active && !self.subdiv_smooth && !mods.shift { self.hover.face = h.face; } }
        if !(pressed && hovered) { return; } let Some(h) = hit else { return }; if Some(h.id) != active { self.sel.set_objs(vec![h.id], scene); self.set_mode(scene, Mode::Face); }
        self.sel.clear_sub(); if !mods.shift && !self.subdiv_smooth { if let Some(f) = h.face { self.sel.faces.insert(f as usize); } }
        let sm = self.subdiv_smooth; self.run(scene, |s, sel| ops::subdivide(s, sel, sm)); self.picker.invalidate();
    }
    pub(super) fn collider_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Object); let Some(p) = ptr else { return }; if !(pressed && hovered) { return; }
        if let Some(h) = self.tool_mesh(scene, self.ray(rect, p)) { self.sel.set_objs(vec![h.id], scene); let (r, c) = self.col_pick; self.set_collision(scene, &[h.id], Some(r), Some(c)); }
    }
    pub(super) fn merge_input(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, ptr: Option<Pos2>, hovered: bool, pressed: bool, released: bool) {
        self.want_mode(scene, Mode::Vertex); let Some(p) = ptr else { return };
        if self.click_picks_mesh(scene, rect, p, pressed && hovered, Mode::Vertex) { return; } let Some(id) = self.active_mesh(scene) else { return }; if self.sel.mode != Mode::Vertex { return; }
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        let v = self.r.pick_element(scene, id, render::PickKind::Vert, &self.cam, px, cur, 12.0 * ppp, self.view.xray); self.hover = Default::default(); self.hover.vert = v;
        let onto = v.filter(|b| self.merge_from.is_some_and(|a| a != *b));
        if pressed && hovered && onto.is_none() { self.merge_from = v; return; }
        if (pressed && hovered) || released { if let (Some(a), Some(b)) = (self.merge_from, onto) {
            let mut from: HashSet<u32> = if self.sel.verts.contains(&a) { self.sel.verts.clone() } else { [a].into() }; from.remove(&b); self.merge_from = None; self.hover = Default::default();
            self.run(scene, |s, sel| ops::merge_into(s, sel, &from, b)); } }
    }
    pub(super) fn merge_draw(&self, scene: &BuildScene, painter: &egui::Painter, rect: Rect, ptr: Option<Pos2>) {
        let (Some(a), Some(p), Some(id)) = (self.merge_from, ptr, self.active_mesh(scene)) else { return }; let Some(o) = scene.obj(id) else { return }; let Some(v) = o.mesh.verts.get(a as usize) else { return };
        let s = self.screen(rect, scene.world_of(id).transform_point3(emesh::v3(*v))); let q = egui::pos2(rect.min.x + s.x, rect.min.y + s.y); let col = Color32::from_rgb(255, 200, 90); painter.line_segment([q, p], egui::Stroke::new(1.5, col)); painter.circle_filled(q, 4.0, col);
    }
    pub(super) fn separate_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Face); let Some(p) = ptr else { return }; let hit = self.tool_mesh(scene, self.ray(rect, p)); self.hover = Default::default(); let active = self.active_mesh(scene);
        if let Some(h) = &hit { if Some(h.id) == active && self.sel.mode == Mode::Face { self.hover.face = h.face; } }
        if !(pressed && hovered) { return; } let Some(h) = hit else { return }; let Some(f) = h.face else { return }; let f = f as usize;
        if Some(h.id) != active { self.sel.set_objs(vec![h.id], scene); self.set_mode(scene, Mode::Face); }
        let Some(o) = scene.obj(h.id) else { return }; let faces = if self.sel.faces.contains(&f) { self.sel.faces.clone() } else { emesh::connected_faces(&o.mesh, f) };
        if faces.len() >= o.mesh.faces.len() { self.toast("This mesh is one connected piece: select the faces to split off with the Select tool, then click one of them"); return; }
        self.sel.faces = faces; self.run(scene, |s, sel| ops::separate(s, sel));
    }
    pub(super) fn mirror_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Object); let Some(p) = ptr else { return }; let Some(h) = self.tool_mesh(scene, self.ray(rect, p)) else { return }; let axis = self.mirror_axis; let w = scene.world_of(h.id);
        if let Some(o) = scene.obj(h.id) { let (a, b) = BuildScene::local_bounds(o); let (u, v) = ((axis + 1) % 3, (axis + 2) % 3); let c = |x: f32, y: f32| { let mut q = Vec3::ZERO; q[u] = x; q[v] = y; w.transform_point3(q) }; let r = [c(a[u], a[v]), c(b[u], a[v]), c(b[u], b[v]), c(a[u], b[v])]; for i in 0..4 { helpers::line(&mut self.transient.lines_top, r[i], r[(i + 1) % 4], [0.45, 0.75, 1.0, 1.0]); } }
        if !(pressed && hovered) { return; } self.sel.set_objs(vec![h.id], scene);
        if self.mirror_sym { let d = w.inverse().transform_point3(h.point)[axis]; let dir = if d >= 0.0 { 1.0 } else { -1.0 }; self.run(scene, |s, sel| ops::symmetrize_axis(s, sel, axis, dir)); }
        else { let s = self.sel.clone(); self.run(scene, |sc, _| ops::mirror(sc, &s, axis)); }
    }
    pub(super) fn linked_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool, mods: egui::Modifiers) {
        if self.sel.mode == Mode::Object { self.want_mode(scene, Mode::Face); } let Some(p) = ptr else { return }; let hit = self.tool_mesh(scene, self.ray(rect, p)); self.hover = Default::default(); let active = self.active_mesh(scene);
        if let Some(h) = &hit { if Some(h.id) == active && self.sel.mode == Mode::Face { self.hover.face = h.face; } }
        if !(pressed && hovered) { return; } let Some(h) = hit else { return }; let Some(f) = h.face else { return };
        if Some(h.id) != active { self.sel.set_objs(vec![h.id], scene); if self.sel.mode == Mode::Object { self.set_mode(scene, Mode::Face); } }
        let Some(o) = scene.obj(h.id) else { return }; let fs = emesh::connected_faces(&o.mesh, f as usize); if !mods.shift { self.sel.clear_sub(); }
        match self.sel.mode { Mode::Vertex => self.sel.verts.extend(emesh::verts_of_faces(&o.mesh, &fs)), Mode::Edge => self.sel.edges.extend(emesh::edges_of_faces(&o.mesh, &fs)), _ => self.sel.faces.extend(fs) }
        self.sel.touch(); self.set_tool(Tool::Select);
    }
    fn hole_matrix(&self, scene: &BuildScene, target: ObjId, p: Vec3, n: Vec3, t: Vec3, size: [f32; 2]) -> Mat4 {
        let o = &self.hole; let b = t.cross(n); let (mut sx, mut sz) = (size[0], size[1]); if !matches!(o.shape, "box" | "wedge") { let u = sx.max(sz); sx = u; sz = u; }
        let diag = scene.obj(target).map_or(10.0, |ob| { let (a, c) = ops::world_box(ob, scene.world_of(target)); a.distance(c) }); let lift = diag * 0.01 + 0.01;
        let (sy, at) = if o.shape == "sphere" { (sx.max(sz), p) } else if o.through { (diag * 2.2, p) } else { (o.depth + lift, p - n * (o.depth - lift) * 0.5) };
        Mat4::from_cols((t * sx).extend(0.0), (n * sy).extend(0.0), (b * sz).extend(0.0), at.extend(1.0))
    }
    /// Hole: hover shows the shape on the surface; drag sizes it, a plain click uses the last size. Then it can still be moved, and Enter cuts.
    pub(super) fn hole_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool, down: bool) {
        if self.hole.unit.as_ref().is_none_or(|u| u.0 != self.hole.shape) { self.hole.unit = Some((self.hole.shape, unit_shape(self.hole.shape))); }
        self.want_mode(scene, Mode::Object); let Some(p) = ptr else { return }; let ray = self.ray(rect, p);
        if let Some(mut d) = self.hole.drag.take() {
            if let Some(q) = on_plane(ray, d.p, d.n) { let v = q - d.p; let b = d.t.cross(d.n); if p.distance(d.start) > 4.0 { d.size = if matches!(self.hole.shape, "box" | "wedge") { [(v.dot(d.t).abs() * 2.0).max(0.02), (v.dot(b).abs() * 2.0).max(0.02)] } else { [(v.length() * 2.0).max(0.02); 2] }; } }
            let m = self.hole_matrix(scene, d.target, d.p, d.n, d.t, d.size); self.hud = format!("Hole {:.2} x {:.2} m", d.size[0], d.size[1]);
            if down { self.draw_hole(m); self.hole.drag = Some(d); return; }
            self.hole.size = d.size; let Some((_, unit)) = &self.hole.unit else { return }; let id = scene.add_mesh_object("Hole", unit.clone());
            if let Some(o) = scene.obj_mut(id) { o.set_local(m); o.cutter = true; o.cutter_target = Some(d.target); }
            scene.touch(); self.sel.mode = Mode::Object; self.sel.clear_sub(); self.sel.set_objs(vec![id], scene); self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Translate; self.hole_return = true; self.commit(scene, "place hole"); return;
        }
        let Some(h) = self.tool_mesh(scene, ray) else { return }; let right = self.cam.forward().cross(Vec3::Y); let t = (right - h.normal * right.dot(h.normal)).try_normalize().unwrap_or_else(|| h.normal.any_orthonormal_vector());
        self.draw_hole(self.hole_matrix(scene, h.id, h.point, h.normal, t, self.hole.size));
        if pressed && hovered { self.hole.drag = Some(HoleDrag { target: h.id, p: h.point, n: h.normal, t, size: self.hole.size, start: p }); }
    }
    fn draw_hole(&mut self, m: Mat4) {
        let Some((_, u)) = &self.hole.unit else { return }; let c = [1.0, 0.28, 0.22, 1.0];
        for f in &u.faces { let l = f.v.len(); for i in 0..l { let (a, b) = (emesh::v3(u.verts[f.v[i] as usize]), emesh::v3(u.verts[f.v[(i + 1) % l] as usize])); helpers::line(&mut self.transient.lines_top, m.transform_point3(a), m.transform_point3(b), c); } }
    }
    /// Choices of the current tool, in a strip above the viewport. Nothing shows for tools that have none.
    pub(super) fn tool_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let cutter = self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| o.cutter);
        if cutter { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("HOLE").strong());
            if ui.button("Cut hole (Enter)").clicked() { self.cut_hole(scene); } if ui.button("Cancel (Esc)").clicked() { self.cancel_hole(scene); }
            ui.small("Move (W), rotate (E) or scale (R) the red shape first if you need to"); }); return; }
        match self.tool {
            Tool::Hole => { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("HOLE").strong());
                for (k, l) in HOLE_SHAPES { if ui.selectable_label(self.hole.shape == k, l).clicked() { self.hole.shape = k; } } ui.separator();
                for (k, l, tip) in [(true, "Through", "Goes all the way through the mesh you drew on"), (false, "Pocket", "Stops at this depth and leaves a floor")] { if ui.selectable_label(self.hole.through == k, l).on_hover_text(tip).clicked() { self.hole.through = k; } }
                if !self.hole.through { ui.add(egui::DragValue::new(&mut self.hole.depth).speed(0.01).range(0.01..=100.0).suffix(" m")); }
                if self.active_mesh(scene).is_some() { ui.separator(); if ui.button("Use selected mesh as the shape").on_hover_text("Any closed mesh works. It cuts every visible, unlocked mesh it touches").clicked() { self.run(scene, |s, sel| ops::set_cutter(s, sel, true)); } } }); }
            Tool::Subdivide => { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("SUBDIVIDE").strong());
                for (k, l, tip) in [(false, "Flat", "Splits the clicked face and keeps the shape. Shift-click for the whole mesh"), (true, "Smooth", "Rounds the whole mesh you click")] { if ui.selectable_label(self.subdiv_smooth == k, l).on_hover_text(tip).clicked() { self.subdiv_smooth = k; } } }); }
            Tool::Merge => { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("MERGE").strong()); ui.separator(); ui.label("by distance"); ui.add(egui::DragValue::new(&mut self.merge_eps).speed(0.005).range(0.0001..=10.0).suffix(" m"));
                if ui.button("Merge close vertices").on_hover_text("Fuses vertices closer than this: the selected ones, or the whole mesh if none are selected").clicked() { let e = self.merge_eps; self.run(scene, |s, sel| ops::weld(s, sel, e)); } }); }
            Tool::Mirror => { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("MIRROR").strong());
                for (k, l) in [(0usize, "X"), (1, "Y"), (2, "Z")] { if ui.selectable_label(self.mirror_axis == k, l).clicked() { self.mirror_axis = k; } } ui.separator();
                for (k, l, tip) in [(false, "Flip", "Flips the whole mesh across the blue plane"), (true, "Symmetrize", "Keeps the side you click and copies it to the other side")] { if ui.selectable_label(self.mirror_sym == k, l).on_hover_text(tip).clicked() { self.mirror_sym = k; } }
                if let Some(id) = self.active_mesh(scene) { ui.separator(); let mut on = scene.obj(id).is_some_and(|o| o.sym_x); if ui.checkbox(&mut on, "Mirror-X editing").on_hover_text("Moving a vertex also moves its partner on the other side of X").changed() { if let Some(o) = scene.obj_mut(id) { o.sym_x = on; } self.commit(scene, "mirror editing"); } } }); }
            Tool::LoopCut => { ui.horizontal(|ui| { ui.label(egui::RichText::new("LOOP CUT").strong()); ui.label("cuts"); ui.add(egui::DragValue::new(&mut self.cut_n).range(1..=8)); }); }
            Tool::Collider => { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("COLLIDER").strong());
                for (k, l, tip) in [(0u8, "None", "Plain model"), (1, "Mesh + collider", "Visible and solid (-col)"), (2, "Collider only", "Invisible and solid (-colonly)")] { if ui.selectable_label(self.col_pick.0 == k, l).on_hover_text(tip).clicked() { self.col_pick.0 = k; } } ui.separator();
                for (k, l, tip) in [(false, "Exact", "Matches every face"), (true, "Convex", "Simplified hull, cheaper and works on moving bodies")] { if ui.selectable_label(self.col_pick.1 == k, l).on_hover_text(tip).clicked() { self.col_pick.1 = k; } }
                ui.small("Click meshes to apply"); }); }
            Tool::Fog => { ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("FOG WALL").strong());
                if self.active_mesh(scene).is_some() && ui.button("Turn selected mesh into fog").clicked() { for id in self.sel.objs.clone() { if let Some(o) = scene.obj_mut(id) { if o.is_mesh() && o.fog.is_none() { o.fog = Some(FogVol::default()); o.collision = Collision::None; o.cutter = false; } } } scene.touch(); self.commit(scene, "fog wall"); } }); }
            _ => {}
        }
    }
    pub(super) fn cut_hole(&mut self, scene: &mut BuildScene) { let back = self.hole_return; self.run(scene, |s, sel| ops::apply_cutters(s, sel)); if back { self.set_tool(Tool::Hole); } self.picker.invalidate(); }
    /// Drop the selected hole shape without cutting.
    pub(super) fn cancel_hole(&mut self, scene: &mut BuildScene) { let back = self.hole_return; self.run(scene, |s, sel| ops::delete_selection(s, sel)); if back { self.set_tool(Tool::Hole); } }
}
