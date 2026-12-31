//! Moving, turning and scaling in Model and Level: the shared maths (`gfx3d::transform`) on their scene.
use super::*;
use crate::gfx::gfx3d::transform;
pub use crate::gfx::gfx3d::transform::{Orient, PropShape, basis_from_up, part_way, push_operator, type_number, typed_value};

pub fn soft_distances(m: &emesh::EMesh, chosen: &HashSet<u32>, radius: f32, connected: bool) -> Vec<(u32, f32)> {
    let links = connected.then(|| emesh::vert_links(m));
    let at = |v: u32| Vec3::from(m.verts[v as usize]);
    match &links {
        Some(links) => transform::reach_along(m.verts.len(), at, |v| links[v as usize].iter().copied(), chosen, radius),
        None => transform::reach_through(m.verts.len(), at, chosen, radius),
    }
}

impl BuildTab {
    pub(super) fn selection_normal(&self, scene: &BuildScene) -> Option<(Vec3, Vec3)> {
        let id = self.sel.active()?;
        let o = scene.obj(id)?;
        let w = scene.world_of(id);
        if self.sel.mode == Mode::Object {
            let q = w.to_scale_rotation_translation().1;
            return Some((q * Vec3::Y, q * Vec3::X));
        }
        let m = &o.mesh;
        let turn = w.inverse().transpose();
        let (normal, hint) = match self.sel.mode {
            Mode::Face => {
                let n: Vec3 = self.sel.faces.iter().filter_map(|&f| m.faces.get(f)).map(|f| emesh::newell_raw(&m.verts, f)).sum();
                let hint = self
                    .sel
                    .faces
                    .iter()
                    .next()
                    .and_then(|&f| m.faces.get(f))
                    .map(|f| Vec3::from(m.verts[f.v[1] as usize]) - Vec3::from(m.verts[f.v[0] as usize]));
                (n, hint)
            }
            _ => {
                let normals = meshplus::vertex_normals(m);
                let verts = self.sel.sel_verts(m);
                let n: Vec3 = verts.iter().map(|&v| normals[v as usize]).sum();
                let hint = self.sel.edges.iter().next().map(|e| Vec3::from(m.verts[e.1 as usize]) - Vec3::from(m.verts[e.0 as usize]));
                (n, hint)
            }
        };
        (normal.length_squared() > 1e-12).then(|| (turn.transform_vector3(normal), w.transform_vector3(hint.unwrap_or(Vec3::X))))
    }

    pub(super) fn orient_basis(&self, scene: &BuildScene, orient: Orient) -> [Vec3; 3] {
        let global = [Vec3::X, Vec3::Y, Vec3::Z];
        match orient {
            Orient::Global => global,
            Orient::Local => self.sel.active().filter(|i| scene.obj(*i).is_some()).map_or(global, |i| {
                let q = scene.world_of(i).to_scale_rotation_translation().1;
                [q * Vec3::X, q * Vec3::Y, q * Vec3::Z]
            }),
            Orient::Normal => self.selection_normal(scene).map_or(global, |(n, hint)| basis_from_up(n, hint)),
            Orient::View => {
                let forward = self.cam.forward();
                let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
                let up = right.cross(forward);
                [right, up, -forward]
            }
            Orient::Cursor => {
                let q = self.mk.cursor_turn;
                [q * Vec3::X, q * Vec3::Y, q * Vec3::Z]
            }
        }
    }

    pub(super) fn gizmo_basis(&self, scene: &BuildScene) -> [Vec3; 3] {
        if self.kind == Kind::Model {
            self.orient_basis(scene, self.mk.orient)
        } else {
            self.orient_basis(scene, if self.local_space { Orient::Local } else { Orient::Global })
        }
    }

    pub(super) fn resize_proportional(&mut self, scene: &mut BuildScene, steps: i32) {
        if steps == 0 {
            return;
        }
        self.soft_radius = (self.soft_radius * 1.15f32.powi(-steps)).clamp(0.01, 1000.0);
        let chosen_radius = self.soft_radius;
        let Some(g) = &mut self.gdrag else { return };
        if let DragKind::Verts { id, vs, soft, soft_part, .. } = &mut g.kind {
            let Some(start) = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(*id)) else { return };
            let w = scene.world_of(*id);
            let Some(o) = scene.obj_mut(*id) else { return };
            let mesh = o.mesh_mut();
            for (i, _, _) in soft.iter() {
                if let Some(p) = start.mesh.verts.get(*i as usize) {
                    mesh.verts[*i as usize] = *p;
                    if let Some(&j) = soft_part.get(i) {
                        if let Some(p) = start.mesh.verts.get(j as usize) {
                            mesh.verts[j as usize] = *p;
                        }
                    }
                }
            }
            let chosen: HashSet<u32> = vs.iter().copied().collect();
            *soft = soft_distances(&start.mesh, &chosen, chosen_radius, self.mk.prop_connected)
                .into_iter()
                .map(|(i, d)| {
                    (i, w.transform_point3(Vec3::from(start.mesh.verts[i as usize])), self.mk.prop_shape.weight(d, chosen_radius, i))
                })
                .collect();
            *soft_part = if start.sym_x && !soft.is_empty() {
                let ids: Vec<u32> = soft.iter().map(|x| x.0).collect();
                emesh::mirror_partners(&start.mesh, &ids, 0)
            } else {
                HashMap::new()
            };
            scene.touch_xf();
        }
    }

    pub(super) fn soft_objects(&self, scene: &BuildScene, moving: &HashSet<ObjId>) -> Vec<(ObjId, Mat4, Mat4, f32)> {
        if !self.soft_on || self.kind != Kind::Model {
            return vec![];
        }
        let from: Vec<Vec3> = moving.iter().filter(|i| scene.obj(**i).is_some()).map(|&i| scene.world_of(i).w_axis.truncate()).collect();
        let radius = self.soft_radius.max(0.001);
        let shown = self.in_view(scene);
        scene
            .objects
            .iter()
            .enumerate()
            .filter(|(i, o)| !moving.contains(&o.id) && shown[*i] && !o.locked && o.parent.is_none())
            .filter_map(|(i, o)| {
                let w = scene.world_of(o.id);
                let at = w.w_axis.truncate();
                let d = from.iter().map(|p| p.distance(at)).fold(f32::MAX, f32::min);
                let weight = self.mk.prop_shape.weight(d, radius, i as u32);
                (weight > 0.0).then_some((o.id, w, Mat4::IDENTITY, weight))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/xform/tests.rs"]
mod tests;
