//! Shared multi-selection helpers for the 3D tabs that pick without Build's GPU pass (Animate, World): Ctrl/Shift click, list ranges, marquee.
use super::{camera::Cam, model::*};
use super::super::egui::{self, Color32, Modifiers, Pos2, Rect, Stroke};
use glam::Vec2;

/// Click on `hit` (None = empty space): Ctrl/Cmd/Shift toggle, plain replaces; empty space clears unless additive.
pub fn click_ids(cur: &[ObjId], hit: Option<ObjId>, m: Modifiers) -> Vec<ObjId> {
    let add = m.shift || m.command || m.ctrl; let mut ids = cur.to_vec();
    let Some(id) = hit else { return if add { ids } else { vec![] } };
    if add { if let Some(i) = ids.iter().position(|x| *x == id) { ids.remove(i); } else { ids.push(id); } } else { ids = vec![id]; }
    ids
}
/// Outliner click: Shift = range from `anchor` over the visible `order`, Ctrl/Cmd = toggle, plain = replace. Updates the anchor.
pub fn list_click(cur: &[ObjId], order: &[ObjId], anchor: &mut Option<ObjId>, id: ObjId, m: Modifiers) -> Vec<ObjId> {
    if m.shift { if let (Some(a), Some(b)) = (anchor.and_then(|a| order.iter().position(|x| *x == a)), order.iter().position(|x| *x == id)) {
        let mut ids = if m.command || m.ctrl { cur.to_vec() } else { vec![] };
        for &o in &order[a.min(b)..=a.max(b)] { if o != id { ids.retain(|x| *x != o); ids.push(o); } } ids.retain(|x| *x != id); ids.push(id); return ids; } }
    *anchor = Some(id);
    if m.command || m.ctrl { return click_ids(cur, Some(id), m); }
    vec![id]
}
/// Objects (visible, unlocked) whose origin projects inside the local-space rect `r` of a viewport of `size`.
pub fn box_ids(scene: &BuildScene, cam: &Cam, size: Vec2, r: Rect, accept: &dyn Fn(&Object) -> bool) -> Vec<ObjId> {
    let (w, vis) = (scene.world_matrices(), scene.effective_visible());
    scene.objects.iter().enumerate().filter(|(i, o)| vis.get(*i).copied().unwrap_or(true) && !o.locked && accept(o)).filter(|(i, _)| { let (s, _, ok) = cam.project(w[*i].transform_point3(glam::Vec3::ZERO), size); ok && r.contains(Pos2::new(s.x, s.y)) }).map(|(_, o)| o.id).collect()
}
pub fn draw_marquee(p: &egui::Painter, a: Pos2, b: Pos2) { let r = Rect::from_two_pos(a, b); p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 140, 50, 30)); p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(255, 160, 70)), egui::StrokeKind::Inside); }
/// Union `ids` into `cur` (additive marquee) or replace.
pub fn merge(cur: &[ObjId], ids: Vec<ObjId>, additive: bool) -> Vec<ObjId> { let mut all = if additive { cur.to_vec() } else { vec![] }; for i in ids { if !all.contains(&i) { all.push(i); } } all }
