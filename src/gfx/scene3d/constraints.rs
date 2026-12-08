use super::model::{BuildScene, ObjId};
use crate::gfx::scene3d::animate::{
    clip::{Ease, Key, euler_of, quat_of},
    ik, layers,
};
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scl: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Ik,
    CopyRotation,
    CopyLocation,
    LimitRotation,
    DampedTrack,
    StretchTo,
    ChildOf,
}
impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Ik, Kind::CopyRotation, Kind::CopyLocation, Kind::LimitRotation, Kind::DampedTrack, Kind::StretchTo, Kind::ChildOf];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Ik => "Inverse kinematics",
            Kind::CopyRotation => "Copy rotation",
            Kind::CopyLocation => "Copy location",
            Kind::LimitRotation => "Limit rotation",
            Kind::DampedTrack => "Aim at",
            Kind::StretchTo => "Stretch to",
            Kind::ChildOf => "Child of",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Kind::Ik => "The bones above bend so this tip reaches the target",
            Kind::CopyRotation => "Turns the way the target turns",
            Kind::CopyLocation => "Goes where the target goes",
            Kind::LimitRotation => "Cannot turn further than these limits",
            Kind::DampedTrack => "One axis keeps pointing at the target",
            Kind::StretchTo => "Points at the target and stretches to reach it, keeping volume",
            Kind::ChildOf => "Follows the target as if parented to it. Can be switched off and animated by influence",
        }
    }
    pub fn needs_target(self) -> bool {
        self != Kind::LimitRotation
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Constraint {
    pub kind: Kind,
    pub target: Option<ObjId>,
    pub influence: f32,
    pub on: bool,
    pub axes: [bool; 3],
    pub invert: [bool; 3],
    pub offset: bool,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub chain: u32,
    pub pole: Option<ObjId>,
    pub pole_angle: f32,
    pub axis: u8,
    pub keep: Option<[f32; 16]>,
    pub rest_length: f32,
}
impl Default for Constraint {
    fn default() -> Self {
        Constraint {
            kind: Kind::Ik,
            target: None,
            influence: 1.0,
            on: true,
            axes: [true; 3],
            invert: [false; 3],
            offset: false,
            min: [-45.0; 3],
            max: [45.0; 3],
            chain: 2,
            pole: None,
            pole_angle: 0.0,
            axis: 1,
            keep: None,
            rest_length: 0.0,
        }
    }
}

pub const AXES: [(&str, Vec3); 6] =
    [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z), ("-X", Vec3::NEG_X), ("-Y", Vec3::NEG_Y), ("-Z", Vec3::NEG_Z)];

pub fn pose_of(scene: &BuildScene, id: ObjId) -> Option<Pose> {
    scene.obj(id).map(|o| Pose { pos: o.pos, rot: o.rot, scl: o.scl })
}
pub fn set_pose(scene: &mut BuildScene, id: ObjId, p: Pose) {
    if let Some(o) = scene.obj_mut(id) {
        o.pos = p.pos;
        o.rot = p.rot;
        o.scl = p.scl;
    }
}

fn close(a: Pose, b: Pose) -> bool {
    let near = |x: [f32; 3], y: [f32; 3]| x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 2e-5);
    near(a.pos, b.pos) && near(a.scl, b.scl) && quat_of(a.rot).dot(quat_of(b.rot)).abs() > 1.0 - 1e-7
}

fn list_of(scene: &BuildScene, id: ObjId) -> Vec<Constraint> {
    scene.obj(id).and_then(|o| o.rig.as_ref()).map_or(vec![], |r| r.constraints.clone())
}

fn writes(scene: &BuildScene, owner: ObjId) -> Vec<ObjId> {
    let mut out = vec![owner];
    for c in list_of(scene, owner) {
        if c.on && c.kind == Kind::Ik && c.target.is_some() {
            for b in ik::chain(scene, owner, c.chain.max(1) as usize) {
                if !out.contains(&b) {
                    out.push(b);
                }
            }
        }
    }
    out
}

fn ancestors(scene: &BuildScene, id: ObjId) -> Vec<ObjId> {
    let mut out = vec![];
    let mut at = scene.obj(id).and_then(|o| o.parent);
    while let Some(p) = at {
        if out.len() > 64 {
            break;
        }
        out.push(p);
        at = scene.obj(p).and_then(|o| o.parent);
    }
    out
}

fn order(scene: &BuildScene, owners: &[ObjId]) -> Vec<ObjId> {
    let written: Vec<HashSet<ObjId>> = owners.iter().map(|o| writes(scene, *o).into_iter().collect()).collect();
    let reads: Vec<HashSet<ObjId>> = owners
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let mut out = HashSet::new();
            for c in list_of(scene, *o) {
                for t in [c.target, c.pole].into_iter().flatten() {
                    out.insert(t);
                    out.extend(ancestors(scene, t));
                }
            }
            for w in &written[i] {
                out.extend(ancestors(scene, *w).into_iter().filter(|a| !written[i].contains(a)));
            }
            out
        })
        .collect();
    let mut left: Vec<usize> = (0..owners.len()).collect();
    left.sort_by_key(|i| ancestors(scene, owners[*i]).len());
    let mut out = vec![];
    while !left.is_empty() {
        let ready =
            left.iter().position(|&i| !left.iter().any(|&j| i != j && written[j].iter().any(|w| reads[i].contains(w)))).unwrap_or(0);
        out.push(owners[left.remove(ready)]);
    }
    out
}

fn parent_world(scene: &BuildScene, id: ObjId) -> Mat4 {
    scene.obj(id).and_then(|o| o.parent).map_or(Mat4::IDENTITY, |p| scene.world_of(p))
}
fn turn_of(m: Mat4) -> Quat {
    m.to_scale_rotation_translation().1.normalize()
}
fn at_of(m: Mat4) -> Vec3 {
    m.transform_point3(Vec3::ZERO)
}

fn set_world_turn(scene: &mut BuildScene, id: ObjId, q: Quat) {
    let local = turn_of(parent_world(scene, id)).inverse() * q;
    if let Some(o) = scene.obj_mut(id) {
        o.rot = euler_of(local.normalize());
    }
}
fn set_world_at(scene: &mut BuildScene, id: ObjId, p: Vec3) {
    let local = parent_world(scene, id).inverse().transform_point3(p);
    if let Some(o) = scene.obj_mut(id) {
        o.pos = local.to_array();
    }
}

fn point_pole(scene: &mut BuildScene, owner: ObjId, bones: &[ObjId], pole: Vec3, extra: f32) {
    if bones.len() < 2 {
        return;
    }
    let root = bones[bones.len() - 1];
    let middle = bones[(bones.len() - 1) / 2];
    let (a, e, m) = (at_of(scene.world_of(root)), ik::tail(scene, owner), at_of(scene.world_of(middle)));
    let Some(n) = (e - a).try_normalize() else { return };
    let flat = |p: Vec3| {
        let d = p - a;
        (d - n * d.dot(n)).try_normalize()
    };
    let (Some(now), Some(want)) = (flat(m), flat(pole)) else { return };
    let angle = now.cross(want).dot(n).atan2(now.dot(want)) + extra.to_radians();
    ik::turn(scene, root, a, Quat::from_axis_angle(n, angle));
}

fn apply(scene: &mut BuildScene, owner: ObjId, c: &Constraint) {
    let k = c.influence.clamp(0.0, 1.0);
    if !c.on || k <= 0.0 {
        return;
    }
    let target = c.target.filter(|t| *t != owner && scene.obj(*t).is_some()).map(|t| scene.world_of(t));
    if c.kind.needs_target() && target.is_none() {
        return;
    }
    let mine = scene.world_of(owner);
    match c.kind {
        Kind::CopyLocation => {
            let (from, here) = (at_of(target.unwrap_or_default()), at_of(mine));
            let mut out = here;
            for a in 0..3 {
                if c.axes[a] {
                    out[a] = if c.invert[a] { -from[a] } else { from[a] } + if c.offset { here[a] } else { 0.0 };
                }
            }
            set_world_at(scene, owner, here.lerp(out, k));
        }
        Kind::CopyRotation => {
            let (from, here) = (turn_of(target.unwrap_or_default()), turn_of(mine));
            let (f, h) = (from.to_euler(EulerRot::XYZ), here.to_euler(EulerRot::XYZ));
            let (f, h) = ([f.0, f.1, f.2], [h.0, h.1, h.2]);
            let mut out = h;
            for a in 0..3 {
                if c.axes[a] {
                    out[a] = if c.invert[a] { -f[a] } else { f[a] } + if c.offset { h[a] } else { 0.0 };
                }
            }
            let wanted = if c.axes == [true; 3] && c.invert == [false; 3] && !c.offset {
                from
            } else {
                Quat::from_euler(EulerRot::XYZ, out[0], out[1], out[2])
            };
            set_world_turn(scene, owner, here.slerp(wanted, k));
        }
        Kind::LimitRotation => {
            let Some(o) = scene.obj(owner) else { return };
            let rest = o.rig.as_ref().and_then(|r| r.rest).map_or(Quat::IDENTITY, |r| quat_of(r.rot));
            let now = quat_of(o.rot);
            let delta = (rest.inverse() * now).to_euler(EulerRot::XYZ);
            let mut d = [delta.0, delta.1, delta.2];
            for a in 0..3 {
                if c.axes[a] {
                    d[a] = d[a].clamp(c.min[a].min(c.max[a]).to_radians(), c.max[a].max(c.min[a]).to_radians());
                }
            }
            let limited = rest * Quat::from_euler(EulerRot::XYZ, d[0], d[1], d[2]);
            if let Some(o) = scene.obj_mut(owner) {
                o.rot = euler_of(now.slerp(limited, k).normalize());
            }
        }
        Kind::DampedTrack | Kind::StretchTo => {
            let goal = at_of(target.unwrap_or_default()) - at_of(mine);
            let Some(want) = goal.try_normalize() else { return };
            let axis = if c.kind == Kind::StretchTo { Vec3::Y } else { AXES[(c.axis as usize).min(5)].1 };
            let here = turn_of(mine);
            let aimed = Quat::from_rotation_arc((here * axis).normalize(), want) * here;
            set_world_turn(scene, owner, here.slerp(aimed, k));
            if c.kind == Kind::StretchTo {
                let Some(o) = scene.obj(owner) else { return };
                let rest = if c.rest_length > 1e-4 { c.rest_length } else { o.length };
                let held = parent_world(scene, owner).to_scale_rotation_translation().0.y.abs().max(1e-4);
                let ratio = (goal.length() / (rest.max(1e-4) * held)).clamp(0.05, 20.0);
                let stretched = 1.0 + (ratio - 1.0) * k;
                let side = 1.0 / stretched.sqrt();
                if let Some(o) = scene.obj_mut(owner) {
                    o.scl = [o.scl[0] * side, o.scl[1] * stretched, o.scl[2] * side];
                }
            }
        }
        Kind::ChildOf => {
            let followed = target.unwrap_or_default() * c.keep.map_or(Mat4::IDENTITY, |m| Mat4::from_cols_array(&m)) * mine;
            let (_, q, t) = followed.to_scale_rotation_translation();
            let (here_q, here_t) = (turn_of(mine), at_of(mine));
            set_world_turn(scene, owner, here_q.slerp(q.normalize(), k));
            set_world_at(scene, owner, here_t.lerp(t, k));
        }
        Kind::Ik => {
            let length = c.chain.max(1) as usize;
            let bones = ik::chain(scene, owner, length);
            if bones.is_empty() {
                return;
            }
            let before: Vec<Pose> = bones.iter().filter_map(|b| pose_of(scene, *b)).collect();
            let goal = at_of(target.unwrap_or_default());
            ik::reach(scene, owner, goal, length);
            if let Some(pole) = c.pole.filter(|p| !bones.contains(p) && scene.obj(*p).is_some()) {
                let p = at_of(scene.world_of(pole));
                point_pole(scene, owner, &bones, p, c.pole_angle);
            }
            if k < 1.0 {
                for (b, old) in bones.iter().zip(before) {
                    if let Some(o) = scene.obj_mut(*b) {
                        o.rot = euler_of(quat_of(old.rot).slerp(quat_of(o.rot), k).normalize());
                    }
                }
            }
        }
    }
}

pub fn solve(scene: &mut BuildScene) -> bool {
    let first = layers::drive(scene);
    if first {
        scene.touch_xf();
    }
    let held = hold(scene);
    if held {
        scene.touch_xf();
    }
    let after = held && layers::drive(scene);
    if after {
        scene.touch_xf();
    }
    first || held || after
}

fn hold(scene: &mut BuildScene) -> bool {
    let owners: Vec<ObjId> =
        scene.objects.iter().filter(|o| o.rig.as_ref().is_some_and(|r| !r.constraints.is_empty())).map(|o| o.id).collect();
    let tracked: Vec<ObjId> = scene.objects.iter().filter(|o| o.rig.as_ref().is_some_and(|r| r.solved.is_some())).map(|o| o.id).collect();
    if owners.is_empty() && tracked.is_empty() {
        return false;
    }
    let generation = scene.xgen;
    let mut part: Vec<ObjId> = vec![];
    for o in &owners {
        for w in writes(scene, *o) {
            if !part.contains(&w) {
                part.push(w);
            }
        }
    }
    let everyone: Vec<ObjId> = part.iter().copied().chain(tracked.iter().copied().filter(|t| !part.contains(t))).collect();
    let started: HashMap<ObjId, Pose> = everyone.iter().filter_map(|id| pose_of(scene, *id).map(|p| (*id, p))).collect();
    for id in &everyone {
        let Some(now) = started.get(id).copied() else { continue };
        let Some(o) = scene.obj_mut(*id) else { continue };
        let data = o.rig.get_or_insert_with(Default::default);
        let free = match (data.solved, data.free) {
            (Some(s), Some(f)) if close(s, now) => f,
            _ => now,
        };
        data.free = Some(free);
        o.pos = free.pos;
        o.rot = free.rot;
        o.scl = free.scl;
    }
    scene.touch_xf();
    for owner in order(scene, &owners) {
        for c in list_of(scene, owner) {
            apply(scene, owner, &c);
            scene.touch_xf();
        }
    }
    let mut moved = false;
    for id in &everyone {
        let Some(now) = pose_of(scene, *id) else { continue };
        let was = started.get(id).copied().unwrap_or(now);
        let keeps = part.contains(id);
        if !close(was, now) {
            moved = true;
        } else {
            set_pose(scene, *id, was);
        }
        let settled = pose_of(scene, *id);
        if let Some(data) = scene.obj_mut(*id).and_then(|o| o.rig.as_mut()) {
            if keeps {
                data.solved = settled;
            } else {
                data.solved = None;
                data.free = None;
            }
        }
    }
    if !moved {
        scene.xgen = generation;
    }
    moved
}

pub fn child_keep(scene: &BuildScene, target: ObjId) -> [f32; 16] {
    scene.world_of(target).inverse().to_cols_array()
}

pub fn any(scene: &BuildScene) -> bool {
    scene.objects.iter().any(|o| o.rig.as_ref().is_some_and(|r| r.constraints.iter().any(|c| c.on)))
}

pub fn baked(scene: &BuildScene) -> Option<BuildScene> {
    let layered = scene.anims.iter().any(|a| !a.strips.is_empty());
    let driven = scene.drivers.iter().any(|d| d.on);
    if (!any(scene) && !layered && !driven) || scene.anims.is_empty() {
        return None;
    }
    let owners: Vec<ObjId> =
        scene.objects.iter().filter(|o| o.rig.as_ref().is_some_and(|r| !r.constraints.is_empty())).map(|o| o.id).collect();
    let mut part: Vec<ObjId> = vec![];
    for o in &owners {
        for w in writes(scene, *o) {
            if !part.contains(&w) {
                part.push(w);
            }
        }
    }
    for id in layers::strip_targets(scene).into_iter().chain(scene.drivers.iter().filter(|d| d.on).map(|d| d.target)) {
        if scene.obj(id).is_some() && !part.contains(&id) {
            part.push(id);
        }
    }
    let mut out = scene.clone();
    for i in 0..scene.anims.len() {
        let a = &scene.anims[i];
        let fps = a.fps.max(1.0);
        let frames = ((a.length * fps).ceil() as u32).clamp(1, 3600);
        let mut keys: Vec<[Vec<Key>; 3]> = part.iter().map(|_| Default::default()).collect();
        let mut shapes: Vec<HashMap<String, Vec<Key>>> = part.iter().map(|_| Default::default()).collect();
        for f in 0..=frames {
            let t = (f as f32 / fps).min(a.length);
            let p = super::rendering::posed(scene, a.id, t);
            for (n, id) in part.iter().enumerate() {
                if let Some(o) = p.obj(*id) {
                    for m in &o.morphs {
                        if m.name.starts_with(super::physics::SIM_SHAPE) {
                            continue;
                        }
                        shapes[n].entry(m.name.clone()).or_default().push(Key::new(t, [m.weight, 0.0, 0.0], Ease::Linear));
                    }
                }
            }
            for (n, id) in part.iter().enumerate() {
                if let Some(pose) = pose_of(&p, *id) {
                    for (slot, v) in [pose.pos, pose.rot, pose.scl].into_iter().enumerate() {
                        keys[n][slot].push(Key { t, v, e: Ease::Linear, b: None });
                    }
                }
            }
        }
        for (id, [pos, rot, scl]) in part.iter().zip(keys) {
            let Some(rest) = pose_of(scene, *id) else { continue };
            let track = out.anims[i].tracks.entry(*id).or_default();
            let thin = |k: &[Key], r: bool, slack: f32| super::physics::thin_keys(k, r, slack);
            let rests = |k: &[Key], value: [f32; 3], r: bool| {
                k.iter().all(|key| {
                    if r {
                        quat_of(key.v).dot(quat_of(value)).abs() > 1.0 - 1e-6
                    } else {
                        Vec3::from(key.v).distance(Vec3::from(value)) < 1e-4
                    }
                })
            };
            track.pos = if rests(&pos, rest.pos, false) { vec![] } else { thin(&pos, false, 0.0005) };
            track.rot = if rests(&rot, rest.rot, true) { vec![] } else { thin(&rot, true, 0.001) };
            track.scl = if rests(&scl, rest.scl, false) { vec![] } else { thin(&scl, false, 0.0005) };
        }
        for (id, list) in part.iter().zip(shapes) {
            for (name, keys) in list {
                let rest = scene.obj(*id).and_then(|o| o.morphs.iter().find(|m| m.name == name)).map_or(0.0, |m| m.weight);
                if keys.iter().all(|k| (k.v[0] - rest).abs() < 1e-4) {
                    continue;
                }
                out.anims[i].tracks.entry(*id).or_default().morph.insert(name, super::physics::thin_keys(&keys, false, 0.001));
            }
        }
        out.anims[i].tracks.retain(|_, t| !t.is_empty());
    }
    for o in out.objects.iter_mut() {
        if let Some(r) = o.rig.as_mut() {
            r.constraints.clear();
            r.free = None;
            r.solved = None;
        }
    }
    out.drivers.clear();
    for a in out.anims.iter_mut() {
        a.strips.clear();
    }
    out.touch();
    Some(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/constraints/tests.rs"]
mod tests;
