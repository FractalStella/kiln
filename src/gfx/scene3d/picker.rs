//! The shared picker (`gfx3d::pick`) for Model's and Level's scene.
use super::{emesh::EMesh, helpers::bone_width, model::*, modifiers};
use crate::gfx::gfx3d::{
    camera::Cam,
    pick::{self, Bodies, MeshBvh, Shape},
};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::borrow::Cow;

pub type PickHit = pick::PickHit<ObjId>;

#[derive(Default)]
pub struct Picker {
    shared: pick::Picker<ObjId>,
    /// The object in Edit mode: it is picked as it is modelled, without modifiers or bones.
    pub rest: Option<ObjId>,
}

fn mesh_bvh(m: &EMesh, verts: &[[f32; 3]]) -> MeshBvh {
    let tris = m.visible_triangles();
    let at = |v: u32| Vec3::from(verts[v as usize]);
    MeshBvh::new(tris.par_iter().map(|&(_, a, b, c)| [at(a), at(b), at(c)]).collect(), tris.iter().map(|t| t.0).collect())
}
fn hmix(h: &mut u64, v: u64) {
    *h = (*h ^ v).wrapping_mul(0x100000001b3).rotate_left(5);
}

struct SceneBodies<'a> {
    scene: &'a BuildScene,
    world: &'a [Mat4],
    rest: Option<ObjId>,
}
impl SceneBodies<'_> {
    fn resting(&self, o: &Object) -> bool {
        self.rest == Some(o.id)
    }
    fn skin(&self, i: usize) -> Option<Vec<Mat4>> {
        if self.resting(&self.scene.objects[i]) { None } else { self.scene.skin_matrices(i, self.world) }
    }
    fn deformed(&self, o: &Object) -> bool {
        o.is_mesh() && (o.active_morphs().next().is_some() || (!self.resting(o) && (o.valid_skin().is_some() || !o.mods.is_empty())))
    }
}
impl Bodies for SceneBodies<'_> {
    type Id = ObjId;
    fn count(&self) -> usize {
        self.scene.objects.len()
    }
    fn id(&self, i: usize) -> ObjId {
        self.scene.objects[i].id
    }
    fn world(&self, i: usize) -> Mat4 {
        self.world[i]
    }
    fn shape(&self, i: usize) -> Shape {
        let o = &self.scene.objects[i];
        match o.kind {
            ObjKind::Mesh if o.mesh.faces.is_empty() => Shape::Wires,
            ObjKind::Mesh => Shape::Surface,
            ObjKind::Bone => Shape::Bone { length: o.length, width: bone_width },
            _ => Shape::Marker,
        }
    }
    fn key(&self, i: usize) -> u64 {
        let o = &self.scene.objects[i];
        let mut h = o.rev;
        if !self.deformed(o) {
            return h;
        }
        if !self.resting(o) {
            hmix(&mut h, modifiers::sig(o, false, false));
        }
        for (k, m) in o.active_morphs().enumerate() {
            hmix(&mut h, k as u64 + 1);
            hmix(&mut h, m.weight.to_bits() as u64);
        }
        for f in self.skin(i).iter().flatten().flat_map(|m| m.to_cols_array()) {
            hmix(&mut h, f.to_bits() as u64);
        }
        h
    }
    fn bounds(&self, i: usize) -> Option<(Vec3, Vec3)> {
        let o = &self.scene.objects[i];
        if o.is_mesh() && !o.mesh.verts.is_empty() {
            // Without faces there is no surface to ask, so a deformed one goes by its points as they are modelled.
            let as_modelled = !self.deformed(o) || o.mesh.faces.is_empty();
            return as_modelled.then(|| o.mesh.bounds()).map(|b| (b.min, b.max));
        }
        Some(if o.kind == ObjKind::Bone {
            let wide = o.length.max(0.3);
            (Vec3::new(-0.15, 0.0, -0.15) * wide, Vec3::new(0.15, o.length, 0.15) * wide.max(1.0))
        } else {
            (Vec3::splat(-0.35), Vec3::splat(0.35))
        })
    }
    fn surface(&self, i: usize) -> MeshBvh {
        let o = &self.scene.objects[i];
        let shown = if self.resting(o) { Cow::Borrowed(o) } else { modifiers::shown(o, false, false) };
        match deformed_verts(&shown, self.skin(i).as_deref()) {
            Some(verts) => mesh_bvh(&shown.mesh, &verts),
            None => mesh_bvh(&shown.mesh, &shown.mesh.verts),
        }
    }
    fn wires(&self, i: usize) -> Vec<(Vec3, Vec3)> {
        let mesh = &self.scene.objects[i].mesh;
        let at = |v: u32| mesh.verts.get(v as usize).map(|p| Vec3::from(*p));
        // A loose point is a wire to itself: it gets a little length so that a ray can pass beside it.
        let ends = |w: &[u32; 2]| Some((at(w[0])?, at(w[1])? + if w[0] == w[1] { Vec3::splat(1e-4) } else { Vec3::ZERO }));
        mesh.wires.iter().filter_map(ends).collect()
    }
    fn edited_key(&self, i: usize) -> Option<u64> {
        let o = &self.scene.objects[i];
        (!self.resting(o) && modifiers::sig(o, false, false) != 0).then_some(o.rev)
    }
    fn edited_surface(&self, i: usize) -> MeshBvh {
        let mesh = &self.scene.objects[i].mesh;
        mesh_bvh(mesh, &mesh.verts)
    }
}

impl Picker {
    pub fn invalidate(&mut self) {
        self.shared.invalidate();
    }
    /// The clicks that follow come through this camera, in a view `height` points high.
    pub fn look_through(&mut self, cam: &Cam, height: f32) {
        self.shared.look_through(cam, height);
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
        let bodies = SceneBodies { scene, world, rest: self.rest };
        self.shared.pick(&bodies, (o, d), &|i| vis[i] && !scene.objects[i].locked && accept(&scene.objects[i]))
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
        let bodies = SceneBodies { scene, world, rest: self.rest };
        let open = |i: usize| vis[i] && !scene.objects[i].locked && accept(&scene.objects[i]);
        self.shared.pick_select(&bodies, (o, d), &|i| scene.objects[i].is_mesh() && open(i), &|i| {
            helpers && !scene.objects[i].is_mesh() && open(i) && !skip.contains(&scene.objects[i].id)
        })
    }
    /// The middle of the mesh between where the ray goes in at `hit` and where it comes out: where a bone belongs.
    pub fn inside(&mut self, scene: &BuildScene, hit: &PickHit, d: Vec3) -> Vec3 {
        let Some(i) = scene.idx(hit.id) else { return hit.point };
        self.shared.inside(&SceneBodies { scene, world: &scene.world_matrices(), rest: self.rest }, i, hit, d)
    }
    pub fn pick_object(&mut self, scene: &BuildScene, id: ObjId, o: Vec3, d: Vec3) -> Option<PickHit> {
        let i = scene.idx(id)?;
        let ob = &scene.objects[i];
        if !ob.is_mesh() || ob.mesh.faces.is_empty() {
            return None;
        }
        let bodies = SceneBodies { scene, world: &scene.world_matrices(), rest: self.rest };
        self.shared.pick_one(&bodies, i, (o, d))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/picker/tests.rs"]
mod tests;
