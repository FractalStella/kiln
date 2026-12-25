// What hangs on the points of a mesh (painted weights, mesh keys, the mesh shapes of drives, moved points) carried over
// to the new points when the mesh is made again.
use super::{
    doc::*,
    rig::{
        drive::{Drive, Prop},
        *,
    },
};
use crate::gpu::Gpu;

/// For each new point the three points of the old mesh around it, with how much each counts.
type Around = [[(usize, f32); 3]];

/// What a mesh had at its points before they were made again.
pub struct MeshData {
    /// Where the points lie in the picture, before any was moved.
    points: Vec<V2>,
    tris: Vec<u32>,
    off: Vec<f32>,
    bind: Option<Bind>,
    keys: Vec<(u32, Vec<VKey>)>,
}

/// Where the points of a layer's mesh lie in its picture, before any was moved.
fn picture_points(doc: &Doc, id: Id) -> Vec<V2> {
    let off = |i: usize| doc.layer(id).and_then(|l| l.mesh.off.get(i).copied()).unwrap_or(0.0);
    doc.rest_local(id).iter().enumerate().map(|(k, p)| [p[0] - off(k * 2), p[1] - off(k * 2 + 1)]).collect()
}

impl MeshData {
    pub fn of(doc: &Doc, id: Id) -> MeshData {
        let layer = doc.layer(id);
        MeshData {
            points: picture_points(doc, id),
            tris: layer.map(|l| l.tris().into_owned()).unwrap_or_default(),
            off: layer.map(|l| l.mesh.off.clone()).unwrap_or_default(),
            bind: layer.and_then(|l| l.bind.clone()),
            keys: doc.anims.iter().filter_map(|a| a.nodes.get(&id).filter(|t| !t.ffd.is_empty()).map(|t| (a.id, t.ffd.clone()))).collect(),
        }
    }
    /// The same mesh for a picture whose pivot is `by` away from the old one.
    pub fn measured_from(mut self, by: V2) -> MeshData {
        self.points.iter_mut().for_each(|p| *p = [p[0] - by[0], p[1] - by[1]]);
        self
    }
}

/// The triangle of the old mesh that each new point lies in; the nearest old point where there is none.
fn around(old: &[V2], tris: &[u32], new: &[V2]) -> Vec<[(usize, f32); 3]> {
    let boxes: Vec<[f32; 4]> = tris
        .chunks_exact(3)
        .map(|t| {
            let (a, b, c) = (old[t[0] as usize], old[t[1] as usize], old[t[2] as usize]);
            [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1]), a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])]
        })
        .collect();
    let of = |q: &V2| {
        for (t, bx) in tris.chunks_exact(3).zip(&boxes) {
            if q[0] < bx[0] - 1e-3 || q[0] > bx[2] + 1e-3 || q[1] < bx[1] - 1e-3 || q[1] > bx[3] + 1e-3 {
                continue;
            }
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (p0, p1, p2) = (old[i0], old[i1], old[i2]);
            let d = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1]);
            if d.abs() < 1e-9 {
                continue;
            }
            let l0 = ((p1[1] - p2[1]) * (q[0] - p2[0]) + (p2[0] - p1[0]) * (q[1] - p2[1])) / d;
            let l1 = ((p2[1] - p0[1]) * (q[0] - p2[0]) + (p0[0] - p2[0]) * (q[1] - p2[1])) / d;
            let l2 = 1.0 - l0 - l1;
            if l0 >= -1e-4 && l1 >= -1e-4 && l2 >= -1e-4 {
                return [(i0, l0.max(0.0)), (i1, l1.max(0.0)), (i2, l2.max(0.0))];
            }
        }
        let far = |p: &V2| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
        let n = old.iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map_or(0, |x| x.0);
        [(n, 1.0), (n, 0.0), (n, 0.0)]
    };
    new.iter().map(of).collect()
}

/// `per` values for each new point, mixed from those of the old points.
fn mix(map: &Around, old: &[f32], per: usize) -> Vec<f32> {
    let at = |i: usize| old.get(i).copied().unwrap_or(0.0);
    map.iter().flat_map(|from| (0..per).map(move |c| from.iter().map(|(i, w)| at(i * per + c) * w).sum::<f32>())).collect()
}

fn mix_weights(map: &Around, b: &Bind, points: usize) -> Bind {
    let (per, bones) = (b.wt.len() / points, b.bones.len());
    let mut share = vec![0.0f32; points * bones];
    for (k, (bone, w)) in b.idx.iter().zip(&b.wt).enumerate() {
        if (*bone as usize) < bones && *w > 0.0 {
            share[k / per * bones + *bone as usize] += w;
        }
    }
    let mut new = Bind { bones: b.bones.clone(), idx: vec![0; map.len() * per], wt: vec![0.0; map.len() * per] };
    for (p, share) in mix(map, &share, bones).chunks_exact(bones).enumerate() {
        let mut best: Vec<usize> = (0..bones).collect();
        best.sort_by(|x, y| share[*y].total_cmp(&share[*x]));
        best.truncate(per);
        let sum: f32 = best.iter().map(|i| share[*i]).sum();
        for (k, i) in best.into_iter().enumerate().filter(|(_, i)| sum > 1e-6 && share[*i] > 0.0) {
            new.idx[p * per + k] = i as u8;
            new.wt[p * per + k] = share[i] / sum;
        }
    }
    new
}

/// The mesh shapes that drives hold for `id`.
fn mix_binds(drives: &mut [Drive], id: Id, map: &Around) {
    for bind in drives.iter_mut().flat_map(|d| &mut d.binds).filter(|b| b.prop == Prop::Ffd(id)) {
        for pt in &mut bind.pts {
            pt.v = mix(map, &pt.v, 2);
        }
    }
}

/// Carries painted weights, mesh keys and the mesh shapes of drives over to the new mesh of `id`.
pub fn carry_mesh(doc: &mut Doc, id: Id, old: &MeshData) {
    let points = picture_points(doc, id);
    if old.points.is_empty() {
        return;
    }
    if points == old.points {
        // The mesh came out the same, but making it dropped the weights or replaced them: put them back as they were.
        if let Some(l) = doc.layer_mut(id) {
            l.bind = old.bind.clone();
        }
        for a in &mut doc.anims {
            if let Some((_, keys)) = old.keys.iter().find(|(anim, _)| *anim == a.id) {
                a.nodes.entry(id).or_default().ffd = keys.clone();
            }
        }
        return;
    }
    let map = around(&old.points, &old.tris, &points);
    let whole = |b: &&Bind| !b.bones.is_empty() && b.wt.len() >= old.points.len();
    if let (Some(b), Some(l)) = (old.bind.as_ref().filter(whole), doc.layer_mut(id)) {
        l.bind = Some(mix_weights(&map, b, old.points.len()));
    }
    for a in &mut doc.anims {
        let Some((_, keys)) = old.keys.iter().find(|(anim, _)| *anim == a.id) else { continue };
        let Some(track) = a.nodes.get_mut(&id) else { continue };
        track.ffd = keys.iter().map(|key| VKey { t: key.t, v: mix(&map, &key.v, 2), e: key.e }).collect();
    }
    mix_binds(&mut doc.ext.rigx.drives, id, &map);
}

/// Carries over the points that were moved by hand, for a mesh that should keep its shape.
pub fn carry_shape(doc: &mut Doc, g: &Gpu, id: Id, old: &MeshData) {
    if old.off.iter().all(|v| *v == 0.0) {
        return;
    }
    let map = around(&old.points, &old.tris, &picture_points(doc, id));
    if let Some(l) = doc.layer_mut(id) {
        l.mesh.off = mix(&map, &old.off, 2);
        l.rebuild_geo(g);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/rig2d/mesh_carry/tests.rs"]
mod tests;
