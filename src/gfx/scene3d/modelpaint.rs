use super::{atlas, emesh::*, model::*, picker::PickHit};
pub use crate::gfx::gfx3d::render::paint::Dab;
use crate::modules::Shared;
use glam::Vec3;
use std::collections::HashSet;

pub fn make_paintable(scene: &mut BuildScene, shared: &mut Shared, ids: &[ObjId], size: u32, name: &str) -> anyhow::Result<(MatId, u32)> {
    let ids: HashSet<ObjId> =
        ids.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())).collect();
    if ids.is_empty() {
        return Err(anyhow::anyhow!("Select one or more meshes first"));
    }
    let size = size.clamp(16, 2048);
    let (w, h) = (size, size);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for p in px.chunks_exact_mut(4) {
        p.copy_from_slice(&[0xc9, 0xc1, 0xae, 255]);
    }
    let tex = shared.add_texture(name, w, h, px);
    let tname = shared.texture(tex).map(|t| t.name.clone()).unwrap_or(name.into());
    let mat = scene.new_material(&tname, Some(tex));
    let n = {
        let mut refs: Vec<&mut Object> = scene.objects.iter_mut().filter(|o| ids.contains(&o.id)).collect();
        let mut items: Vec<(&mut EMesh, P3)> = refs
            .iter_mut()
            .map(|o| {
                let s = o.scl;
                (o.mesh_mut(), s)
            })
            .collect();
        let n = atlas::unwrap_atlas(&mut items, size, 1.0);
        for (m, _) in items.iter_mut() {
            for f in m.faces.iter_mut() {
                f.m = Some(mat);
            }
        }
        n
    };
    scene.touch();
    let _ = n;
    Ok((mat, tex))
}

#[derive(Clone, Copy, Debug)]
pub struct TexHit {
    pub tex: u32,
    pub x: f32,
    pub y: f32,
    pub w: u32,
    pub h: u32,
    pub face: usize,
    pub obj: ObjId,
}

pub fn face_uvs(o: &Object, fi: usize, tex_dims: Option<(u32, u32)>, texel: f32) -> Vec<[f32; 2]> {
    let f = &o.mesh.faces[fi];
    if f.tx.auto {
        let (w, h) = tex_dims.unwrap_or((64, 64));
        project_face(&o.mesh, f, o.scl, w, h, texel)
    } else {
        f.uv.clone()
    }
}
pub fn uv_at(scene: &BuildScene, shared: &Shared, hit: &PickHit) -> Option<TexHit> {
    let o = scene.obj(hit.id)?;
    let fi = hit.face? as usize;
    let f = o.mesh.faces.get(fi)?;
    let m = scene.mat(f.m?)?;
    let t = shared.texture(m.tex?)?;
    let lp = scene.world_of(hit.id).inverse().transform_point3(hit.point);
    let uv = face_uvs(o, fi, Some((t.w, t.h)), scene.texel);
    let (mut best, mut bb) = (f32::NEG_INFINITY, [1.0, 0.0, 0.0]);
    let mut tri = (0usize, 1usize, 2usize);
    for i in 1..f.v.len().saturating_sub(1) {
        let (a, b, c) = (v3(o.mesh.verts[f.v[0] as usize]), v3(o.mesh.verts[f.v[i] as usize]), v3(o.mesh.verts[f.v[i + 1] as usize]));
        let (e1, e2, d) = (b - a, c - a, lp - a);
        let (d11, d12, d22, d1, d2) = (e1.dot(e1), e1.dot(e2), e2.dot(e2), d.dot(e1), d.dot(e2));
        let det = d11 * d22 - d12 * d12;
        if det.abs() < 1e-14 {
            continue;
        }
        let (s, t) = ((d1 * d22 - d2 * d12) / det, (d2 * d11 - d1 * d12) / det);
        let bary = [1.0 - s - t, s, t];
        let mn = bary[0].min(bary[1]).min(bary[2]);
        if mn > best {
            best = mn;
            bb = bary;
            tri = (0, i, i + 1);
        }
    }
    let u = bb[0] * uv[tri.0][0] + bb[1] * uv[tri.1][0] + bb[2] * uv[tri.2][0];
    let v = bb[0] * uv[tri.0][1] + bb[1] * uv[tri.1][1] + bb[2] * uv[tri.2][1];
    Some(TexHit { tex: t.id, x: u * t.w as f32, y: (1.0 - v) * t.h as f32, w: t.w, h: t.h, face: fi, obj: hit.id })
}

pub fn mirror_ray(hit: &PickHit, cx: f32) -> (Vec3, Vec3) {
    let mut p = hit.point;
    let mut n = hit.normal;
    p.x = 2.0 * cx - p.x;
    n.x = -n.x;
    (p + n * 0.15, -n)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/modelpaint/tests.rs"]
mod tests;
