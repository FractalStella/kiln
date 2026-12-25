//! Changes to a rig's document that more than one command needs.
use super::*;
use crate::gfx::rig2d::rig::{
    Bind, Track, VKey,
    drive::{Drive, Prop},
    sample_keys, set_key,
};

/// Moves a bone's keys into another parent's space: `m` takes a point of the old space to the new one, `base` is where
/// it rests, and `turn` is what the change adds to its angle. (A node's keys: `rebase_track`, which also mirrors.)
pub(super) fn keys_to_parent(tr: &mut Track, m: &Aff, base: V2, turn: f32) {
    if !tr.x.is_empty() || !tr.y.is_empty() {
        let mut times: Vec<f32> = tr.x.iter().chain(tr.y.iter()).map(|k| k.t).collect();
        times.sort_by(|p, q| p.total_cmp(q));
        times.dedup_by(|p, q| (*p - *q).abs() < 1e-4);
        let points: Vec<(f32, V2)> =
            times.iter().map(|t| (*t, apply(m, sample_keys(&tr.x, *t, base[0]), sample_keys(&tr.y, *t, base[1])))).collect();
        for (t, p) in points {
            set_key(&mut tr.x, t, p[0]);
            set_key(&mut tr.y, t, p[1]);
        }
    }
    for k in &mut tr.rot {
        k.v += turn;
    }
}

/// Shifts a node's or bone's position keys.
pub(super) fn shift_position(tr: &mut Track, by: V2) {
    for k in &mut tr.x {
        k.v += by[0];
    }
    for k in &mut tr.y {
        k.v += by[1];
    }
}

/// Takes `gone` bones out of a binding and shares their part among the bones left at each point, so painted weights
/// stay. `None` when no bone is left.
pub(super) fn without_bones(b: &Bind, points: usize, gone: &[u32]) -> Option<Bind> {
    let left: Vec<u32> = b.bones.iter().copied().filter(|x| !gone.contains(x)).collect();
    if left.is_empty() || points == 0 {
        return None;
    }
    let per = b.wt.len() / points;
    let mut out = Bind { bones: left, idx: b.idx.clone(), wt: b.wt.clone() };
    for p in 0..points {
        let range = p * per..(p + 1) * per;
        for k in range.clone() {
            let new = b.bones.get(b.idx[k] as usize).and_then(|bone| out.bones.iter().position(|x| x == bone));
            match new {
                Some(i) => out.idx[k] = i as u8,
                None => (out.idx[k], out.wt[k]) = (0, 0.0),
            }
        }
        let sum: f32 = out.wt[range.clone()].iter().sum();
        if sum > 1e-6 {
            out.wt[range].iter_mut().for_each(|w| *w /= sum);
        } else if per > 0 {
            // The point followed only bones that are gone.
            (out.idx[range.start], out.wt[range.start]) = (0, 1.0);
        }
    }
    Some(out)
}

/// What a mesh had at its points before they were made again.
pub(super) struct MeshData {
    points: Vec<V2>,
    bind: Option<Bind>,
    keys: Vec<(u32, Vec<VKey>)>,
}

/// The points of the old mesh nearest to `p`, with how much each counts.
fn nearest(points: &[V2], p: V2) -> Vec<(usize, f32)> {
    const COUNT: usize = 3;
    let mut near: Vec<(usize, f32)> = points.iter().enumerate().map(|(i, q)| (i, (q[0] - p[0]).hypot(q[1] - p[1]))).collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near.truncate(COUNT);
    let weights: Vec<f32> = near.iter().map(|n| 1.0 / (n.1 * n.1).max(1e-4)).collect();
    let sum: f32 = weights.iter().sum();
    near.iter().zip(weights).map(|(n, w)| (n.0, w / sum)).collect()
}

pub(super) fn mesh_data(doc: &Doc, id: Id) -> MeshData {
    MeshData {
        points: doc.rest_local(id),
        bind: doc.layer(id).and_then(|l| l.bind.clone()),
        keys: doc.anims.iter().filter_map(|a| a.nodes.get(&id).filter(|t| !t.ffd.is_empty()).map(|t| (a.id, t.ffd.clone()))).collect(),
    }
}

/// Carries painted weights, mesh keys and the mesh shapes of drives over to the new mesh of `id`, from the old points
/// nearest to each new one.
pub(super) fn carry_mesh(doc: &mut Doc, id: Id, old: &MeshData) {
    let points = doc.rest_local(id);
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
    let near: Vec<Vec<(usize, f32)>> = points.iter().map(|p| nearest(&old.points, *p)).collect();
    if let Some(b) = &old.bind {
        let per = b.wt.len() / old.points.len();
        let mut new = Bind { bones: b.bones.clone(), idx: vec![0; points.len() * per], wt: vec![0.0; points.len() * per] };
        for (p, from) in near.iter().enumerate() {
            let mut share = vec![0.0f32; b.bones.len()];
            for (q, w) in from {
                for k in q * per..(q + 1) * per {
                    if let Some(s) = share.get_mut(b.idx[k] as usize) {
                        *s += b.wt[k] * w;
                    }
                }
            }
            let mut best: Vec<usize> = (0..share.len()).collect();
            best.sort_by(|x, y| share[*y].total_cmp(&share[*x]));
            best.truncate(per);
            let sum: f32 = best.iter().map(|i| share[*i]).sum();
            for (k, i) in best.into_iter().enumerate() {
                new.idx[p * per + k] = i as u8;
                new.wt[p * per + k] = if sum > 1e-6 { share[i] / sum } else { 0.0 };
            }
        }
        if let Some(l) = doc.layer_mut(id) {
            l.bind = Some(new);
        }
    }
    for a in &mut doc.anims {
        let Some((_, keys)) = old.keys.iter().find(|(anim, _)| *anim == a.id) else { continue };
        let Some(track) = a.nodes.get_mut(&id) else { continue };
        track.ffd = keys.iter().map(|key| VKey { t: key.t, v: carry_offsets(&near, &key.v), e: key.e }).collect();
    }
    carry_binds(&mut doc.ext.rigx.drives, id, &near);
}

/// The offsets (x, y for each point) of the new points, mixed from the old points `near` each of them.
fn carry_offsets(near: &[Vec<(usize, f32)>], old: &[f32]) -> Vec<f32> {
    let at = |i: usize| old.get(i).copied().unwrap_or(0.0);
    near.iter().flat_map(|from| [0, 1].map(|axis| from.iter().map(|(q, w)| at(q * 2 + axis) * w).sum::<f32>())).collect()
}

/// The mesh shapes that drives hold for `id`.
fn carry_binds(drives: &mut [Drive], id: Id, near: &[Vec<(usize, f32)>]) {
    for bind in drives.iter_mut().flat_map(|d| &mut d.binds).filter(|b| b.prop == Prop::Ffd(id)) {
        for pt in &mut bind.pts {
            pt.v = carry_offsets(near, &pt.v);
        }
    }
}

/// The first of "anim1", "anim2"… that no clip has.
pub(super) fn free_clip_name(doc: &Doc) -> String {
    (1..).map(|n| format!("anim{n}")).find(|name| doc.anims.iter().all(|a| a.name != *name)).unwrap_or_default()
}

/// Removes the keys of a layer's effects, which would otherwise drive whatever effects take their places.
pub(super) fn drop_effect_keys(doc: &mut Doc, id: Id) {
    let prefix = crate::screenfx::rigdoc::prefix(id);
    for a in &mut doc.anims {
        a.params.retain(|k, _| !k.starts_with(&prefix));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/docops/tests.rs"]
mod tests;
