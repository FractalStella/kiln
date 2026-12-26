use super::{bvh::*, model::*};
use crate::gfx::gfx3d::camera::Cam;
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct PickHit {
    pub id: ObjId,
    pub face: Option<u32>,
    pub point: Vec3,
    pub normal: Vec3,
    pub t: f32,
}

/// How far beside a bone, wire, light or marker a click still takes it.
#[derive(Clone, Copy)]
struct Margin {
    fixed: f32,
    per_metre: f32,
}
impl Default for Margin {
    fn default() -> Self {
        Margin { fixed: 0.0, per_metre: 0.01 }
    }
}
impl Margin {
    const POINTS: f32 = 8.0;
    fn at(self, distance: f32) -> f32 {
        self.fixed + self.per_metre * distance
    }
}

#[derive(Default)]
pub struct Picker {
    margin: Margin,
    bvhs: HashMap<ObjId, (u64, Arc<MeshBvh>)>,
    base_bvhs: HashMap<ObjId, (u64, Arc<MeshBvh>)>,
    bounds: HashMap<ObjId, (u64, Vec3, Vec3)>,
    pub rest: Option<ObjId>,
}

fn ray_segment_dist(o: Vec3, d: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let u = d;
    let v = b - a;
    let w = o - a;
    let (aa, bb, cc, dd, ee) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let den = aa * cc - bb * bb;
    let t = if den.abs() < 1e-9 { ee / cc.max(1e-9) } else { (aa * ee - bb * dd) / den }.clamp(0.0, 1.0);
    let s = ((bb * t - dd) / aa.max(1e-9)).max(0.0);
    ((o + u * s - (a + v * t)).length(), s)
}
/// Half the width of the bone from `a` to `b` beside the point `p`.
fn bone_width(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
    super::helpers::bone_width(a.distance(b), along)
}
fn wire_hit(ob: &Object, w: &Mat4, o: Vec3, d: Vec3, margin: Margin) -> Option<PickHit> {
    let at = |v: u32| ob.mesh.verts.get(v as usize).map(|p| w.transform_point3(Vec3::from(*p)));
    ob.mesh
        .wires
        .iter()
        .filter_map(|pair| {
            let (a, mut b) = (at(pair[0])?, at(pair[1])?);
            if pair[0] == pair[1] {
                b = a + Vec3::splat(1e-4);
            }
            let (dist, t) = ray_segment_dist(o, d, a, b);
            let reach = margin.at(t * d.length());
            (dist <= reach).then(|| PickHit { id: ob.id, face: None, point: o + d * t, normal: Vec3::Y, t })
        })
        .min_by(|a, b| a.t.total_cmp(&b.t))
}
fn hmix(h: &mut u64, v: u64) {
    *h = (*h ^ v).wrapping_mul(0x100000001b3).rotate_left(5);
}

impl Picker {
    pub fn invalidate(&mut self) {
        self.bvhs.clear();
        self.base_bvhs.clear();
        self.bounds.clear();
    }
    fn deform_key(&self, scene: &BuildScene, world: &[Mat4], i: usize) -> (u64, Option<Vec<Mat4>>) {
        let o = &scene.objects[i];
        let mut h = o.rev;
        if self.rest != Some(o.id) {
            hmix(&mut h, super::modifiers::sig(o, false, false));
        }
        for (k, m) in o.active_morphs().enumerate() {
            hmix(&mut h, k as u64 + 1);
            hmix(&mut h, m.weight.to_bits() as u64);
        }
        let mats = if self.rest == Some(o.id) { None } else { scene.skin_matrices(i, world) };
        if let Some(ms) = &mats {
            for f in ms.iter().flat_map(|m| m.to_cols_array()) {
                hmix(&mut h, f.to_bits() as u64);
            }
        }
        (h, mats)
    }
    fn mesh_bvh(&mut self, scene: &BuildScene, world: &[Mat4], i: usize) -> Arc<MeshBvh> {
        let o = &scene.objects[i];
        let (key, mats) = self.deform_key(scene, world, i);
        if let Some((k, b)) = self.bvhs.get(&o.id) {
            if *k == key {
                return b.clone();
            }
        }
        let d = if self.rest == Some(o.id) { std::borrow::Cow::Borrowed(o) } else { super::modifiers::shown(o, false, false) };
        let mods = !matches!(d, std::borrow::Cow::Borrowed(_));
        let b = Arc::new(match deformed_verts(&d, mats.as_deref()) {
            Some(v) => {
                self.set_bounds(o.id, key, &v);
                MeshBvh::build_with(&d.mesh, &v)
            }
            None => {
                if mods {
                    self.set_bounds(o.id, key, &d.mesh.verts);
                }
                MeshBvh::build(&d.mesh)
            }
        });
        self.bvhs.insert(o.id, (key, b.clone()));
        b
    }
    fn set_bounds(&mut self, id: ObjId, key: u64, v: &[[f32; 3]]) {
        let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for p in v {
            mn = mn.min(Vec3::from(*p));
            mx = mx.max(Vec3::from(*p));
        }
        if v.is_empty() {
            mn = Vec3::ZERO;
            mx = Vec3::ZERO;
        }
        self.bounds.insert(id, (key, mn, mx));
    }
    fn ensure_bounds(&mut self, scene: &BuildScene, world: &[Mat4]) {
        let keys: Vec<(usize, u64, bool)> = (0..scene.objects.len())
            .map(|i| {
                let o = &scene.objects[i];
                let deformed = o.is_mesh()
                    && (o.active_morphs().next().is_some()
                        || (self.rest != Some(o.id) && (o.valid_skin().is_some() || !o.mods.is_empty())));
                (i, if deformed { self.deform_key(scene, world, i).0 } else { o.rev }, deformed)
            })
            .collect();
        let missing: Vec<(usize, u64, bool)> =
            keys.into_iter().filter(|(i, k, _)| self.bounds.get(&scene.objects[*i].id).map(|b| b.0 != *k).unwrap_or(true)).collect();
        for &(i, _, d) in &missing {
            if d {
                self.mesh_bvh(scene, world, i);
            }
        }
        let nb: Vec<(ObjId, u64, Vec3, Vec3)> = missing
            .par_iter()
            .filter(|m| !m.2)
            .map(|&(i, k, _)| {
                let o = &scene.objects[i];
                let (mn, mx) = if o.is_mesh() && !o.mesh.verts.is_empty() {
                    let b = o.mesh.bounds();
                    (b.min, b.max)
                } else if o.kind == ObjKind::Bone {
                    (Vec3::new(-0.15, 0.0, -0.15) * o.length.max(0.3), Vec3::new(0.15, o.length, 0.15) * o.length.max(0.3).max(1.0))
                } else {
                    (Vec3::splat(-0.35), Vec3::splat(0.35))
                };
                (o.id, k, mn, mx)
            })
            .collect();
        for (id, r, a, b) in nb {
            self.bounds.insert(id, (r, a, b));
        }
    }
    /// The clicks that follow come through this camera, in a view `height` points high.
    pub fn look_through(&mut self, cam: &Cam, height: f32) {
        let one = Margin::POINTS * cam.pixel_scale(cam.eye() + cam.forward(), height.max(1.0));
        self.margin = if cam.is_ortho() { Margin { fixed: one, per_metre: 0.0 } } else { Margin { fixed: 0.0, per_metre: one } };
    }
    pub fn pick(
        &mut self,
        scene: &BuildScene,
        world: &[Mat4],
        vis: &[bool],
        o: Vec3,
        d: Vec3,
        accept: &(dyn Fn(&Object) -> bool + Sync),
    ) -> Option<PickHit> {
        self.ensure_bounds(scene, world);
        let bounds = &self.bounds;
        let mut cands: Vec<(usize, f32)> = scene
            .objects
            .par_iter()
            .enumerate()
            .filter_map(|(i, ob)| {
                if !vis[i] || ob.locked || !accept(ob) {
                    return None;
                }
                let (_, mn, mx) = bounds.get(&ob.id)?;
                let inv = world[i].inverse();
                let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
                let pad = Vec3::splat(if ob.is_mesh() && ob.mesh.faces.is_empty() { 0.15 } else { 1e-3 });
                ray_aabb(*mn - pad, *mx + pad, lo, ld, f32::INFINITY).map(|t| (i, t))
            })
            .collect();
        cands.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut best: Option<PickHit> = None;
        for (i, tn) in cands {
            if best.is_some_and(|b| tn > b.t) {
                break;
            }
            let ob = &scene.objects[i];
            let w = world[i];
            let inv = w.inverse();
            let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
            let tmax = best.map(|b| b.t).unwrap_or(f32::INFINITY);
            let hit = match ob.kind {
                ObjKind::Mesh => {
                    if ob.mesh.faces.is_empty() {
                        if let Some(h) = wire_hit(ob, &w, o, d, self.margin) {
                            if best.map(|b| h.t < b.t).unwrap_or(true) {
                                best = Some(h);
                            }
                        }
                        continue;
                    }
                    let bv = self.mesh_bvh(scene, world, i);
                    bv.raycast(lo, ld, tmax).map(|h| {
                        let face = if self.rest != Some(ob.id) && super::modifiers::sig(ob, false, false) != 0 {
                            self.base_face(ob, lo, ld)
                        } else {
                            Some(h.face)
                        };
                        PickHit { id: ob.id, face, point: o + d * h.t, normal: w.transform_vector3(h.normal).normalize_or_zero(), t: h.t }
                    })
                }
                ObjKind::Bone => {
                    let a = w.transform_point3(Vec3::ZERO);
                    let b = w.transform_point3(Vec3::Y * ob.length);
                    let (dist, t) = ray_segment_dist(o, d, a, b);
                    if dist < bone_width(a, b, o + d * t) + self.margin.at(t * d.length()) {
                        Some(PickHit { id: ob.id, face: None, point: o + d * t, normal: Vec3::Y, t })
                    } else {
                        None
                    }
                }
                _ => {
                    let c = w.transform_point3(Vec3::ZERO);
                    let r = 0.3;
                    let oc = o - c;
                    let (bq, cq) = (oc.dot(d), oc.dot(oc) - r * r);
                    let disc = bq * bq - cq;
                    if disc < 0.0 {
                        None
                    } else {
                        let t = -bq - disc.sqrt();
                        if t > 0.0 { Some(PickHit { id: ob.id, face: None, point: o + d * t, normal: Vec3::Y, t }) } else { None }
                    }
                }
            };
            if let Some(h) = hit {
                if best.map(|b| h.t < b.t).unwrap_or(true) {
                    best = Some(h);
                }
            }
        }
        best
    }
    pub fn pick_select(
        &mut self,
        scene: &BuildScene,
        world: &[Mat4],
        vis: &[bool],
        o: Vec3,
        d: Vec3,
        accept: &(dyn Fn(&Object) -> bool + Sync),
        skip: &[ObjId],
        helpers: bool,
    ) -> Option<PickHit> {
        let mesh = self.pick(scene, world, vis, o, d, &|ob| ob.is_mesh() && accept(ob));
        if !helpers {
            return mesh;
        }
        let dn = d.normalize_or_zero();
        let dl = d.length().max(1e-9);
        let mut cands: Vec<(f32, PickHit, Vec3)> = vec![];
        for (i, ob) in scene.objects.iter().enumerate() {
            if ob.is_mesh() || !vis[i] || ob.locked || !accept(ob) || skip.contains(&ob.id) {
                continue;
            }
            let w = world[i];
            let a = w.transform_point3(Vec3::ZERO);
            let (dist, t, tol, at) = if ob.kind == ObjKind::Bone {
                let b = w.transform_point3(Vec3::Y * ob.length);
                let (dist, s) = ray_segment_dist(o, dn, a, b);
                let at = o + dn * s;
                (dist, s, bone_width(a, b, at) + self.margin.at(s), at)
            } else {
                let s = (a - o).dot(dn).max(0.0);
                ((o + dn * s - a).length(), s, 0.3f32.max(self.margin.at(s)), a)
            };
            if dist > tol {
                continue;
            }
            cands.push((dist / tol + t * 1e-3, PickHit { id: ob.id, face: None, point: o + dn * t, normal: Vec3::Y, t: t / dl }, at));
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        let occluder = mesh.and_then(|m| {
            let i = scene.idx(m.id)?;
            let (_, mn, mx) = self.bounds.get(&m.id)?;
            Some((m.t * dl, world[i].inverse(), *mn, *mx))
        });
        for (_, h, at) in cands {
            let Some((mt, inv, mn, mx)) = occluder else { return Some(h) };
            let ht = h.t * dl;
            let lp = inv.transform_point3(at);
            let pad = (mx - mn).max_element() * 0.02;
            if ht <= mt + (0.02 * mt).max(0.05) || (lp.cmpge(mn - pad).all() && lp.cmple(mx + pad).all()) {
                return Some(h);
            }
        }
        mesh
    }
    fn base_face(&mut self, o: &Object, lo: Vec3, ld: Vec3) -> Option<u32> {
        let b = match self.base_bvhs.get(&o.id) {
            Some((k, b)) if *k == o.rev => b.clone(),
            _ => {
                let b = Arc::new(MeshBvh::build(&o.mesh));
                self.base_bvhs.insert(o.id, (o.rev, b.clone()));
                b
            }
        };
        b.raycast(lo, ld, f32::INFINITY).map(|h| h.face)
    }
    /// The middle of the mesh between where the ray goes in at `hit` and where it comes out: where a bone belongs.
    pub fn inside(&mut self, scene: &BuildScene, hit: &PickHit, d: Vec3) -> Vec3 {
        let through = d.normalize_or_zero();
        let step = through * 1e-3;
        match self.pick_object(scene, hit.id, hit.point + step, through) {
            Some(out) => hit.point.lerp(out.point, 0.5),
            None => hit.point,
        }
    }
    pub fn pick_object(&mut self, scene: &BuildScene, id: ObjId, o: Vec3, d: Vec3) -> Option<PickHit> {
        let i = scene.idx(id)?;
        let ob = &scene.objects[i];
        if !ob.is_mesh() || ob.mesh.faces.is_empty() {
            return None;
        }
        let world = scene.world_matrices();
        let w = world[i];
        let inv = w.inverse();
        let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
        let bv = self.mesh_bvh(scene, &world, i);
        bv.raycast(lo, ld, f32::INFINITY).map(|h| PickHit {
            id,
            face: Some(h.face),
            point: o + d * h.t,
            normal: w.transform_vector3(h.normal).normalize_or_zero(),
            t: h.t,
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/picker/tests.rs"]
mod tests;
