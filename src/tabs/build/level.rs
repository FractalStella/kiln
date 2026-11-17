//! Level editing like TrenchBroom / Hammer: doors and windows cut into walls in one click (with an optional door leaf or glass),
//! and face handles that reshape a brush or room by dragging one side (snapped to the grid) in any view, top view included.
use super::*;
use egui::{Pos2, Rect};
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OpenKind { Door, Window, Passage }
#[derive(Clone, Debug)]
pub struct Opening { pub kind: OpenKind, pub w: f32, pub h: f32, pub sill: f32, pub fill: bool }
impl Default for Opening { fn default() -> Self { Opening { kind: OpenKind::Door, w: 0.9, h: 2.1, sill: 0.0, fill: true } } }
impl Opening {
    pub fn set_kind(&mut self, k: OpenKind) { self.kind = k; match k { OpenKind::Door => { self.w = 0.9; self.h = 2.1; self.sill = 0.0; } OpenKind::Window => { self.w = 1.2; self.h = 1.1; self.sill = 0.9; } OpenKind::Passage => { self.w = 1.6; self.h = 2.4; self.sill = 0.0; } } }
}
/// A face handle being dragged: object, axis, side (+1 / -1), the mesh and world matrix at the start, start coordinate on the axis.
#[derive(Clone)]
pub struct BrushDrag { id: ObjId, axis: usize, side: f32, mesh: Arc<emesh::EMesh>, w: Mat4, from: f32, mn: Vec3, mx: Vec3 }

fn unit_box() -> emesh::EMesh { let mut m = emesh::make_box(1.0, 1.0, 1.0); let b = m.bounds(); let c = (b.min + b.max) * 0.5; let s = (b.max - b.min).max(Vec3::splat(1e-4)); for p in m.verts.iter_mut() { *p = ((emesh::v3(*p) - c) / s).to_array(); } m }
fn box_lines(out: &mut Vec<HVert>, m: Mat4, c: [f32; 4]) {
    let k = |x: f32, y: f32, z: f32| m.transform_point3(Vec3::new(x, y, z) * 0.5);
    let p = [k(-1., -1., -1.), k(1., -1., -1.), k(1., 1., -1.), k(-1., 1., -1.), k(-1., -1., 1.), k(1., -1., 1.), k(1., 1., 1.), k(-1., 1., 1.)];
    for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7)] { helpers::line(out, p[a], p[b], c); }
}
/// Closest point parameter on the line `o + d * t` to the ray.
fn line_ray(o: Vec3, d: Vec3, ray: (Vec3, Vec3)) -> Option<f32> {
    let (p, r) = ray; let w = o - p; let (a, b, c, dd, e) = (d.dot(d), d.dot(r), r.dot(r), d.dot(w), r.dot(w)); let den = a * c - b * b; if den.abs() < 1e-8 { return None; } Some((b * e - c * dd) / den)
}

impl BuildTab {
    /// Where an opening goes on the wall under the pointer: its box (x along the wall, y up, z through) and the wall's id.
    fn opening_at(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<(ObjId, Mat4, Vec3, Vec3)> {
        let h = self.tool_mesh(scene, ray)?; let n = Vec3::new(h.normal.x, 0.0, h.normal.z); if n.length() < 0.5 { return None; } let n = n.normalize();
        if scene.obj(h.id).is_some_and(|o| o.cutter) { return None; }
        let t = Vec3::Y.cross(n).normalize(); let floor = scene.obj(h.id).map_or(0.0, |o| ops::world_box(o, scene.world_of(h.id)).0.y);
        let g = (scene.grid * 0.5).max(0.05); let along = h.point.dot(t); let snapped = if self.snap { (along / g).round() * g } else { along };
        let o = &self.opening; let c = h.point + t * (snapped - along); let c = Vec3::new(c.x, floor + o.sill + o.h * 0.5, c.z);
        let m = Mat4::from_cols((t * o.w).extend(0.0), (Vec3::Y * o.h).extend(0.0), (n * 1.0).extend(0.0), c.extend(1.0));
        Some((h.id, m, t, n))
    }
    /// Door / window tool: hover shows the opening on the wall, a click cuts it (and adds the door leaf or glass when ticked).
    pub(super) fn opening_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Object); let Some(p) = ptr else { return };
        let Some((target, m, t, n)) = self.opening_at(scene, self.ray(rect, p)) else { self.hud = "Point at a wall".into(); return };
        box_lines(&mut self.transient.lines_top, m, [1.0, 0.45, 0.2, 1.0]);
        let o = self.opening.clone(); self.hud = format!("{} {:.2} x {:.2} m{}", match o.kind { OpenKind::Door => "Door", OpenKind::Window => "Window", OpenKind::Passage => "Opening" }, o.w, o.h, if o.sill > 0.0 { format!(", {:.2} m up", o.sill) } else { String::new() });
        if !(pressed && hovered) { return; }
        let id = scene.add_mesh_object("Opening", unit_box()); if let Some(c) = scene.obj_mut(id) { c.set_local(m); c.cutter = true; c.cutter_target = Some(target); }
        self.sel.mode = Mode::Object; self.sel.clear_sub(); self.sel.set_objs(vec![id], scene);
        self.run(scene, |s, sel| ops::apply_cutters(s, sel)); self.picker.invalidate();
        if o.fill && o.kind != OpenKind::Passage {
            let c = m.w_axis.truncate(); let (name, thick) = if o.kind == OpenKind::Door { ("Door", 0.05) } else { ("Window glass", 0.02) };
            let leaf = Mat4::from_cols((t * (o.w - 0.01)).extend(0.0), (Vec3::Y * (o.h - 0.01)).extend(0.0), (n * thick).extend(0.0), c.extend(1.0));
            let id = scene.add_mesh_object(name, unit_box()); if let Some(ob) = scene.obj_mut(id) { ob.set_local(leaf); } self.sel.set_objs(vec![id], scene); scene.touch(); self.commit(scene, if o.kind == OpenKind::Door { "add door" } else { "add window" });
        }
    }
    pub(super) fn opening_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("Door / window").strong());
            for (k, l, tip) in [(OpenKind::Door, "Door", "0.9 x 2.1 m from the floor"), (OpenKind::Window, "Window", "1.2 x 1.1 m, 0.9 m above the floor"), (OpenKind::Passage, "Opening", "An empty doorway / arch-free gap")] { if ui.selectable_label(self.opening.kind == k, l).on_hover_text(tip).clicked() { self.opening.set_kind(k); } }
            ui.separator(); ui.label("Width"); ui.add(crate::theme::drag_value(&mut self.opening.w).speed(0.01).range(0.1..=20.0).suffix(" m"));
            ui.label("Height"); ui.add(crate::theme::drag_value(&mut self.opening.h).speed(0.01).range(0.1..=20.0).suffix(" m"));
            ui.label("From floor"); ui.add(crate::theme::drag_value(&mut self.opening.sill).speed(0.01).range(0.0..=20.0).suffix(" m"));
            if self.opening.kind != OpenKind::Passage { ui.checkbox(&mut self.opening.fill, if self.opening.kind == OpenKind::Door { "Add a door" } else { "Add glass" }).on_hover_text("A separate object in the opening (export it as a door you can animate)"); }
            ui.small("Click a wall to cut it");
        });
    }

    /// Face handles on the selected brush (Level, Select tool, whole objects): drag one to move that side; returns true while it owns the pointer.
    pub(super) fn brush_handles(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool, down: bool, painter: &egui::Painter) -> bool {
        if self.kind != Kind::Level || self.tool != Tool::Select || self.sel.mode != Mode::Object || self.sel.objs.len() != 1 || self.grab { self.bdrag = None; return false; }
        let id = self.sel.objs[0]; let Some(o) = scene.obj(id).filter(|o| o.is_mesh() && !o.locked && !o.mesh.verts.is_empty()) else { self.bdrag = None; return false };
        let (mn, mx) = ops::world_box(o, scene.world_of(id)); let c = (mn + mx) * 0.5; let size = rect.size(); let fwd = self.cam.forward();
        let mut handles: Vec<(usize, f32, Pos2)> = vec![];
        for axis in 0..3 { let mut ax = Vec3::ZERO; ax[axis] = 1.0; if self.cam.is_ortho() && fwd.dot(ax).abs() > 0.9 { continue; }
            for side in [-1.0f32, 1.0] { let mut q = c; q[axis] = if side > 0.0 { mx[axis] } else { mn[axis] }; let (s, _, vis) = self.cam.project(q, Vec2::new(size.x, size.y)); if vis { handles.push((axis, side, rect.min + egui::vec2(s.x, s.y))); } } }
        let hot = ptr.and_then(|p| handles.iter().find(|h| h.2.distance(p) < 9.0).copied());
        for (axis, side, at) in &handles { let on = self.bdrag.as_ref().is_some_and(|d| d.axis == *axis && d.side == *side) || hot.is_some_and(|h| h.0 == *axis && h.1 == *side);
            let col = [egui::Color32::from_rgb(230, 90, 80), egui::Color32::from_rgb(110, 200, 110), egui::Color32::from_rgb(90, 140, 240)][*axis];
            painter.rect_filled(Rect::from_center_size(*at, egui::vec2(if on { 12.0 } else { 9.0 }, if on { 12.0 } else { 9.0 })), 2.0, if on { crate::theme::EMBER_HI } else { col }); }
        if let Some(d) = self.bdrag.clone() {
            if !down { scene.touch(); self.picker.invalidate(); self.commit(scene, "resize brush"); self.bdrag = None; return true; }
            if let Some(p) = ptr { let mut dir = Vec3::ZERO; dir[d.axis] = 1.0; let mut o0 = (d.mn + d.mx) * 0.5; o0[d.axis] = 0.0;
                if let Some(at) = line_ray(o0, dir, self.ray(rect, p)) { let g = scene.grid.max(0.01); let mut delta = at - d.from; if self.snap { delta = (delta / g).round() * g; }
                    let ext = d.mx[d.axis] - d.mn[d.axis]; delta = if d.side > 0.0 { delta.max(-(ext - g)) } else { delta.min(ext - g) };
                    let mid = (d.mn[d.axis] + d.mx[d.axis]) * 0.5; let half = ext * 0.5; let inv = d.w.inverse();
                    let mut m = (*d.mesh).clone(); for v in m.verts.iter_mut() { let mut wp = d.w.transform_point3(emesh::v3(*v)); let off = (wp[d.axis] - mid) * d.side; if off > half * 0.5 { wp[d.axis] += delta; } *v = inv.transform_point3(wp).to_array(); }
                    if let Some(o) = scene.obj_mut(d.id) { *o.mesh_mut() = m; } scene.touch(); self.hud = format!("{} {:+.2} m  ·  size {:.2} m", ["Width", "Height", "Depth"][d.axis], delta * d.side, ext + delta * d.side); } }
            return true;
        }
        if let Some((axis, side, _)) = hot { if hovered { ui_cursor(painter, axis); }
            if pressed && hovered { let p = ptr.unwrap_or_default(); let mut dir = Vec3::ZERO; dir[axis] = 1.0; let mut o0 = c; o0[axis] = 0.0;
                let from = line_ray(o0, dir, self.ray(rect, p)).unwrap_or(if side > 0.0 { mx[axis] } else { mn[axis] });
                let o = scene.obj(id).unwrap(); self.bdrag = Some(BrushDrag { id, axis, side, mesh: o.mesh.clone(), w: scene.world_of(id), from, mn, mx }); }
            return true; }
        false
    }
}
fn ui_cursor(p: &egui::Painter, axis: usize) { p.ctx().set_cursor_icon(if axis == 1 { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal }); }
