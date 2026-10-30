//! CPU ray picking with cached BVHs. Meshes get a triangle BVH (built lazily, in parallel, once per mesh revision), the scene is
//! culled with per-object world boxes (tested in parallel). Used on clicks / tool placement, never per mouse-move over big meshes.
use super::{bvh::*, model::*};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct PickHit { pub id: ObjId, pub face: Option<u32>, pub point: Vec3, pub normal: Vec3, pub t: f32 }

#[derive(Default)]
pub struct Picker { bvhs: HashMap<ObjId, (u64, Arc<MeshBvh>)>, bounds: HashMap<ObjId, (u64, Vec3, Vec3)> }

fn ray_segment_dist(o: Vec3, d: Vec3, a: Vec3, b: Vec3) -> (f32, f32) { // (distance, t along ray)
    let u = d; let v = b - a; let w = o - a; let (aa, bb, cc, dd, ee) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let den = aa * cc - bb * bb; let (mut s, mut t) = if den.abs() < 1e-9 { (0.0, ee / cc.max(1e-9)) } else { ((bb * ee - cc * dd) / den, (aa * ee - bb * dd) / den) };
    t = t.clamp(0.0, 1.0); s = ((bb * t - dd) / aa.max(1e-9)).max(0.0); ((o + u * s - (a + v * t)).length(), s)
}

impl Picker {
    pub fn invalidate(&mut self) { self.bvhs.clear(); self.bounds.clear(); }
    fn ensure_bounds(&mut self, scene: &BuildScene) {
        let missing: Vec<usize> = scene.objects.iter().enumerate().filter(|(_, o)| self.bounds.get(&o.id).map(|b| b.0 != o.rev).unwrap_or(true)).map(|(i, _)| i).collect();
        let nb: Vec<(ObjId, u64, Vec3, Vec3)> = missing.par_iter().map(|&i| { let o = &scene.objects[i];
            let (mn, mx) = if o.is_mesh() && !o.mesh.verts.is_empty() { let b = o.mesh.bounds(); (b.min, b.max) } else if o.kind == ObjKind::Bone { (Vec3::new(-0.15, 0.0, -0.15) * o.length.max(0.3), Vec3::new(0.15, o.length, 0.15) * o.length.max(0.3).max(1.0)) } else { (Vec3::splat(-0.35), Vec3::splat(0.35)) }; (o.id, o.rev, mn, mx) }).collect();
        for (id, r, a, b) in nb { self.bounds.insert(id, (r, a, b)); }
    }
    /// Closest object under the ray. `accept` filters objects (hidden/locked are always skipped). `world`/`vis` aligned with `scene.objects`.
    pub fn pick(&mut self, scene: &BuildScene, world: &[Mat4], vis: &[bool], o: Vec3, d: Vec3, accept: &(dyn Fn(&Object) -> bool + Sync)) -> Option<PickHit> {
        self.ensure_bounds(scene);
        let bounds = &self.bounds;
        let mut cands: Vec<(usize, f32)> = scene.objects.par_iter().enumerate().filter_map(|(i, ob)| {
            if !vis[i] || ob.locked || !accept(ob) { return None; }
            let (_, mn, mx) = bounds.get(&ob.id)?; let inv = world[i].inverse(); let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
            ray_aabb(*mn - Vec3::splat(1e-3), *mx + Vec3::splat(1e-3), lo, ld, f32::INFINITY).map(|t| (i, t))
        }).collect();
        cands.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        let mut best: Option<PickHit> = None;
        for (i, tn) in cands {
            if best.is_some_and(|b| tn > b.t) { break; }
            let ob = &scene.objects[i]; let w = world[i]; let inv = w.inverse(); let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
            let tmax = best.map(|b| b.t).unwrap_or(f32::INFINITY);
            let hit = match ob.kind {
                ObjKind::Mesh => {
                    if ob.mesh.faces.is_empty() { continue; }
                    let bv = match self.bvhs.get(&ob.id) { Some((r, b)) if *r == ob.rev => b.clone(), _ => { let b = Arc::new(MeshBvh::build(&ob.mesh)); self.bvhs.insert(ob.id, (ob.rev, b.clone())); b } };
                    bv.raycast(lo, ld, tmax).map(|h| PickHit { id: ob.id, face: Some(h.face), point: o + d * h.t, normal: w.transform_vector3(h.normal).normalize_or_zero(), t: h.t })
                }
                ObjKind::Bone => { let a = w.transform_point3(Vec3::ZERO); let b = w.transform_point3(Vec3::Y * ob.length); let (dist, t) = ray_segment_dist(o, d, a, b);
                    if dist < (0.14 * ob.length).clamp(0.05, 0.2) { Some(PickHit { id: ob.id, face: None, point: o + d * t, normal: Vec3::Y, t }) } else { None } }
                _ => { let c = w.transform_point3(Vec3::ZERO); let r = 0.3; let oc = o - c; let (bq, cq) = (oc.dot(d), oc.dot(oc) - r * r); let disc = bq * bq - cq; if disc < 0.0 { None } else { let t = -bq - disc.sqrt(); if t > 0.0 { Some(PickHit { id: ob.id, face: None, point: o + d * t, normal: Vec3::Y, t }) } else { None } } }
            };
            if let Some(h) = hit { if best.map(|b| h.t < b.t).unwrap_or(true) { best = Some(h); } }
        }
        best
    }
    /// Click selection: bones and other helpers (lights, markers, cameras) win over meshes even when they sit inside one, with a
    /// tolerance that grows with distance so thin bones stay clickable when zoomed out. `skip` = helpers to step past (click again
    /// on an already-selected bone to reach the next helper or the mesh around it).
    pub fn pick_select(&mut self, scene: &BuildScene, world: &[Mat4], vis: &[bool], o: Vec3, d: Vec3, accept: &(dyn Fn(&Object) -> bool + Sync), skip: &[ObjId]) -> Option<PickHit> {
        let dn = d.normalize_or_zero(); let mut best: Option<(f32, PickHit)> = None;
        for (i, ob) in scene.objects.iter().enumerate() {
            if ob.is_mesh() || !vis[i] || ob.locked || !accept(ob) || skip.contains(&ob.id) { continue; }
            let w = world[i]; let a = w.transform_point3(Vec3::ZERO);
            let (dist, t, rad) = if ob.kind == ObjKind::Bone { let b = w.transform_point3(Vec3::Y * ob.length); let (dist, s) = ray_segment_dist(o, dn, a, b); (dist, s, (0.14 * ob.length).clamp(0.05, 0.2)) }
                else { let s = (a - o).dot(dn).max(0.0); ((o + dn * s - a).length(), s, 0.3) };
            let tol = rad.max(t * 0.018); if dist > tol { continue; }
            let score = dist / tol + t * 1e-3; // nearest to the cursor first, depth breaks ties
            if best.as_ref().is_none_or(|b| score < b.0) { best = Some((score, PickHit { id: ob.id, face: None, point: o + dn * t, normal: Vec3::Y, t: t / d.length().max(1e-9) })); }
        }
        if let Some((_, h)) = best { return Some(h); }
        self.pick(scene, world, vis, o, d, &|ob| ob.is_mesh() && accept(ob))
    }
    /// Raycast against one object only (used for paint tools / face hover on the active mesh).
    pub fn pick_object(&mut self, scene: &BuildScene, id: ObjId, o: Vec3, d: Vec3) -> Option<PickHit> {
        let ob = scene.obj(id)?; if !ob.is_mesh() || ob.mesh.faces.is_empty() { return None; }
        let w = scene.world_of(id); let inv = w.inverse(); let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
        let bv = match self.bvhs.get(&id) { Some((r, b)) if *r == ob.rev => b.clone(), _ => { let b = Arc::new(MeshBvh::build(&ob.mesh)); self.bvhs.insert(id, (ob.rev, b.clone())); b } };
        bv.raycast(lo, ld, f32::INFINITY).map(|h| PickHit { id, face: Some(h.face), point: o + d * h.t, normal: w.transform_vector3(h.normal).normalize_or_zero(), t: h.t })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabs::build::emesh::make_box;
    #[test] fn picks_nearest_box() {
        let mut s = BuildScene::default(); let a = s.add_mesh_object("a", make_box(2.0, 2.0, 2.0)); let b = s.add_mesh_object("b", make_box(2.0, 2.0, 2.0)); s.obj_mut(b).unwrap().pos = [0.0, 0.0, -5.0];
        let w = s.world_matrices(); let vis = s.effective_visible(); let mut p = Picker::default();
        let h = p.pick(&s, &w, &vis, Vec3::new(0.0, 0.0, 10.0), Vec3::NEG_Z, &|_| true).unwrap(); assert_eq!(h.id, a); assert!((h.t - 9.0).abs() < 1e-3 && h.face.is_some());
        let h = p.pick(&s, &w, &vis, Vec3::new(0.0, 0.0, -20.0), Vec3::Z, &|_| true).unwrap(); assert_eq!(h.id, b);
        assert!(p.pick(&s, &w, &vis, Vec3::new(5.0, 0.0, 10.0), Vec3::NEG_Z, &|_| true).is_none());
    }
}
