use super::*;
use super::sculptmesh::{self as sm, Kind as BK};
use eframe::egui::Rect;
use glam::Vec3;

pub struct GrabSt { pub id: ObjId, pub set: Vec<(usize, f32, bool)>, pub base: Vec<(usize, [f32; 3])>, pub start_world: Vec3, pub plane_n: Vec3 }

impl BuildTab {
    pub(super) fn brush_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool, mods: egui::Modifiers, dt: f32) {
        let inr = ptr.filter(|p| rect.contains(*p)); let hit = inr.and_then(|p| { let ray = self.ray(rect, p); self.tool_mesh(scene, ray) });
        let b = self.brush.clone(); self.hud = format!("{} brush, size {:.2} m, strength {:.0}%{}   [ ] size", sm::KINDS.iter().find(|k| k.0 == b.kind).map_or("", |k| k.1), b.radius, b.strength * 100.0, if b.symmetry { ", mirrored" } else { "" });
        if let (Some(h), None) = (&hit, &self.grab_st) { let n = h.normal.normalize_or_zero(); let t = n.cross(if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize_or_zero(); let bt = n.cross(t); let r = b.radius;
            let pts: Vec<Vec3> = (0..=40).map(|k| { let a = k as f32 / 40.0 * std::f32::consts::TAU; h.point + n * 0.004 + (t * a.cos() + bt * a.sin()) * r }).collect(); for w in pts.windows(2) { helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.8, 0.3, 0.95]); }
            if b.symmetry { let m = |p: Vec3| Vec3::new(-p.x, p.y, p.z); for w in pts.windows(2) { helpers::line(&mut self.transient.lines_top, m(w[0]), m(w[1]), [1.0, 0.8, 0.3, 0.5]); } } }
        if pressed && hovered { if let Some(h) = &hit { self.painting = true;
            if b.kind == BK::Grab { let w = scene.world_of(h.id); let inv = w.inverse(); let lp = inv.transform_point3(h.point); let rl = b.radius / avg_scale(scene, h.id); let id = h.id;
                if let Some(o) = scene.obj(id) { let set = sm::grab_set(&o.mesh, lp, rl, b.symmetry); let base = set.iter().map(|(i, _, _)| (*i, o.mesh.verts[*i])).collect(); self.grab_st = Some(GrabSt { id, set, base, start_world: h.point, plane_n: self.cam.forward() }); } } } }
        if self.painting && down {
            if let Some(g) = &self.grab_st { if let Some(p) = inr { let (o, d) = self.ray(rect, p); let den = d.dot(g.plane_n);
                if den.abs() > 1e-5 { let t = (g.start_world - o).dot(g.plane_n) / den; let at = o + d * t; let w = scene.world_of(g.id); let delta = w.inverse().transform_vector3(at - g.start_world); let (id, set, base) = (g.id, g.set.clone(), g.base.clone());
                    if let Some(ob) = scene.obj_mut(id) { sm::grab_apply(ob.mesh_mut(), &base, &set, delta); } scene.touch(); } } }
            else if let Some(h) = &hit { let id = h.id; let w = scene.world_of(id); let lp = w.inverse().transform_point3(h.point); let rl = b.radius / avg_scale(scene, id); let amt = b.strength * dt.clamp(0.0, 0.05) * 2.0 * rl.max(0.05);
                if let Some(o) = scene.obj_mut(id) { sm::stroke(o.mesh_mut(), lp, rl, amt, b.kind, mods.shift, b.symmetry); } scene.touch(); }
        }
        if released && self.painting { self.painting = false; self.grab_st = None; self.commit(scene, "sculpt mesh"); }
        if hit.is_none() && !self.painting { if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) { if !o.is_mesh() { self.hud = "Pick a mesh object first (Select tool), then sculpt it. Subdivide it first for fine detail".into(); } } }
    }
    pub(super) fn brush_options(&mut self, ui: &mut egui::Ui, _scene: &mut BuildScene) {
        ui.horizontal(|ui| { for (k, l, tip) in sm::KINDS { if ui.selectable_label(self.brush.kind == k, l).on_hover_text(tip).clicked() { self.brush.kind = k; } }
            ui.separator(); ui.label("Size"); ui.add(crate::theme::drag_value(&mut self.brush.radius).speed(0.005).range(0.01..=5.0).suffix(" m")); ui.label("Strength"); ui.add(crate::theme::slider(&mut self.brush.strength, 0.02..=1.0).show_value(false)); crate::forge_ui::toggle(ui, &mut self.brush.symmetry, "Mirror X", "Also sculpt the opposite side"); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Shift = reverse · needs enough faces: Subdivide first"); });
    }
}
fn avg_scale(scene: &BuildScene, id: ObjId) -> f32 { scene.obj(id).map_or(1.0, |o| (o.scl[0] * o.scl[1] * o.scl[2]).abs().cbrt().max(1e-3)) }
