use super::constraints::{self as cons, Constraint, Pose, pose_of, set_pose};
use super::*;
use crate::gfx::scene3d::animate::{
    clip::{euler_of, quat_of},
    ik,
};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

pub const SHAPES: [&str; 6] = ["Octahedron", "Stick", "Box", "Ring", "Ball", "Custom object"];
pub const COLOURS: [[f32; 3]; 8] = [
    [0.25, 0.72, 0.66],
    [0.9, 0.36, 0.3],
    [0.35, 0.6, 0.95],
    [0.55, 0.8, 0.3],
    [0.95, 0.72, 0.25],
    [0.75, 0.45, 0.9],
    [0.95, 0.55, 0.75],
    [0.75, 0.75, 0.75],
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RigData {
    pub rest: Option<Pose>,
    pub connected: bool,
    pub group: Option<u32>,
    pub shape: u8,
    pub custom: Option<ObjId>,
    pub constraints: Vec<Constraint>,
    pub free: Option<Pose>,
    pub solved: Option<Pose>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoneGroup {
    pub id: u32,
    pub name: String,
    pub colour: [f32; 3],
    pub hidden: bool,
}

pub fn is_bone(s: &BuildScene, id: ObjId) -> bool {
    s.obj(id).is_some_and(|o| o.kind == ObjKind::Bone)
}
pub fn data(s: &BuildScene, id: ObjId) -> RigData {
    s.obj(id).and_then(|o| o.rig.as_deref()).cloned().unwrap_or_default()
}
pub fn data_mut(s: &mut BuildScene, id: ObjId) -> Option<&mut RigData> {
    s.obj_mut(id).map(|o| &mut **o.rig.get_or_insert_with(Default::default))
}
pub fn children(s: &BuildScene, id: ObjId) -> Vec<ObjId> {
    s.objects.iter().filter(|o| o.parent == Some(id) && o.kind == ObjKind::Bone).map(|o| o.id).collect()
}
pub fn bones_in(s: &BuildScene, ids: &[ObjId]) -> Vec<ObjId> {
    ids.iter().copied().filter(|i| is_bone(s, *i)).collect()
}
pub fn head(s: &BuildScene, id: ObjId) -> Vec3 {
    s.world_of(id).transform_point3(Vec3::ZERO)
}
pub fn tail(s: &BuildScene, id: ObjId) -> Vec3 {
    ik::tail(s, id)
}
pub fn group_of<'a>(s: &'a BuildScene, o: &model::Object) -> Option<&'a BoneGroup> {
    let id = o.rig.as_ref()?.group?;
    s.bone_groups.iter().find(|g| g.id == id)
}
pub fn hidden(s: &BuildScene, o: &model::Object) -> bool {
    o.kind == ObjKind::Bone && group_of(s, o).is_some_and(|g| g.hidden)
}

fn depth(s: &BuildScene, id: ObjId) -> usize {
    let mut n = 0;
    let mut at = s.obj(id).and_then(|o| o.parent);
    while let Some(p) = at {
        n += 1;
        if n > 64 {
            break;
        }
        at = s.obj(p).and_then(|o| o.parent);
    }
    n
}

pub fn rebind(s: &mut BuildScene) {
    let world = s.world_matrices();
    let at: HashMap<ObjId, Mat4> = s.objects.iter().enumerate().map(|(i, o)| (o.id, world[i])).collect();
    for i in 0..s.objects.len() {
        let mesh_world = world[i];
        let Some(skin) = s.objects[i].skin.as_mut() else { continue };
        let fresh: Vec<[f32; 16]> = skin
            .joints
            .iter()
            .enumerate()
            .map(|(k, j)| {
                at.get(j).map_or_else(
                    || skin.ibm.get(k).copied().unwrap_or(Mat4::IDENTITY.to_cols_array()),
                    |w| (w.inverse() * mesh_world).to_cols_array(),
                )
            })
            .collect();
        if fresh != skin.ibm {
            skin.ibm = fresh;
            s.objects[i].rev = model::next_gen();
        }
    }
    s.touch();
}

pub fn bind_pose(s: &BuildScene, id: ObjId) -> Option<Pose> {
    if let Some(r) = s.obj(id).and_then(|o| o.rig.as_ref()).and_then(|r| r.rest) {
        return Some(r);
    }
    let bound = |bone: ObjId| -> Option<Mat4> {
        s.objects.iter().enumerate().find_map(|(_, o)| {
            let skin = o.skin.as_ref()?;
            let k = skin.joints.iter().position(|j| *j == bone)?;
            Some(s.world_of(o.id) * Mat4::from_cols_array(skin.ibm.get(k)?).inverse())
        })
    };
    let mine = bound(id)?;
    let parent = s.obj(id).and_then(|o| o.parent);
    let held = parent.map_or(Mat4::IDENTITY, |p| bound(p).unwrap_or_else(|| s.world_of(p)));
    let (scale, turn, shift) = (held.inverse() * mine).to_scale_rotation_translation();
    Some(Pose { pos: shift.to_array(), rot: euler_of(turn.normalize()), scl: scale.to_array() })
}

pub fn set_rest(s: &mut BuildScene, ids: &[ObjId]) {
    for id in ids {
        if let Some(p) = pose_of(s, *id) {
            if let Some(d) = data_mut(s, *id) {
                d.rest = Some(p);
                d.free = None;
                d.solved = None;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clear {
    All,
    Rotation,
    Location,
    Scale,
}

pub fn clear_pose(s: &mut BuildScene, ids: &[ObjId], what: Clear) -> usize {
    let mut ordered = ids.to_vec();
    ordered.sort_by_key(|i| depth(s, *i));
    let goals: Vec<(ObjId, Pose)> = ordered.iter().filter_map(|id| bind_pose(s, *id).map(|r| (*id, r))).collect();
    let mut n = 0;
    for (id, rest) in goals {
        let Some(mut now) = pose_of(s, id) else { continue };
        let before = now;
        if matches!(what, Clear::All | Clear::Location) {
            now.pos = rest.pos;
        }
        if matches!(what, Clear::All | Clear::Rotation) {
            now.rot = rest.rot;
        }
        if matches!(what, Clear::All | Clear::Scale) {
            now.scl = rest.scl;
        }
        if now != before {
            set_pose(s, id, now);
            n += 1;
        }
    }
    s.touch();
    n
}

pub fn all_bones(s: &BuildScene) -> Vec<ObjId> {
    s.objects.iter().filter(|o| o.kind == ObjKind::Bone).map(|o| o.id).collect()
}

pub fn apply_as_rest(s: &mut BuildScene) -> usize {
    let world = s.world_matrices();
    let mut meshes = 0;
    for i in 0..s.objects.len() {
        let Some(mats) = s.skin_matrices(i, &world) else { continue };
        let Some(skin) = s.objects[i].skin.clone() else { continue };
        let bend = |v: usize, p: [f32; 3]| -> [f32; 3] {
            let (mut sum, mut total) = (Vec3::ZERO, 0.0);
            for k in 0..4 {
                if skin.w[v][k] > 0.0 {
                    if let Some(m) = mats.get(skin.j[v][k] as usize) {
                        sum += m.transform_point3(Vec3::from(p)) * skin.w[v][k];
                        total += skin.w[v][k];
                    }
                }
            }
            if total > 1e-6 { (sum / total).to_array() } else { p }
        };
        let o = &mut s.objects[i];
        for m in o.morphs.iter_mut() {
            for (v, p) in m.verts.iter_mut().enumerate() {
                *p = bend(v, *p);
            }
        }
        let mesh = o.mesh_mut();
        for (v, p) in mesh.verts.iter_mut().enumerate() {
            *p = bend(v, *p);
        }
        meshes += 1;
    }
    let bones = all_bones(s);
    set_rest(s, &bones);
    rebind(s);
    meshes
}

pub fn flip_name(name: &str) -> Option<String> {
    let (stem, number) = match name.rsplit_once('.') {
        Some((a, b)) if !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()) => (a, format!(".{b}")),
        _ => (name, String::new()),
    };
    for (a, b) in [
        (".L", ".R"),
        ("_L", "_R"),
        ("-L", "-R"),
        (".l", ".r"),
        ("_l", "_r"),
        (" L", " R"),
        ("Left", "Right"),
        ("left", "right"),
        ("LEFT", "RIGHT"),
    ] {
        for (from, to) in [(a, b), (b, a)] {
            if let Some(base) = stem.strip_suffix(from) {
                return Some(format!("{base}{to}{number}"));
            }
        }
    }
    for (a, b) in [("L_", "R_"), ("l_", "r_"), ("Left", "Right"), ("left", "right")] {
        for (from, to) in [(a, b), (b, a)] {
            if let Some(rest) = stem.strip_prefix(from) {
                return Some(format!("{to}{rest}{number}"));
            }
        }
    }
    None
}

pub fn side_names(s: &mut BuildScene, ids: &[ObjId]) -> usize {
    let wanted: Vec<(ObjId, String)> = bones_in(s, ids)
        .into_iter()
        .filter_map(|id| {
            let name = s.obj(id)?.name.clone();
            if flip_name(&name).is_some() {
                return None;
            }
            let x = (head(s, id).x + tail(s, id).x) * 0.5;
            if x.abs() < 0.005 {
                return None;
            }
            Some((id, format!("{name}.{}", if x > 0.0 { "L" } else { "R" })))
        })
        .collect();
    let n = wanted.len();
    for (id, name) in wanted {
        rename(s, id, &name);
    }
    s.touch();
    n
}

fn rename(s: &mut BuildScene, id: ObjId, name: &str) {
    let name = s.unique_name(name, Some(id));
    if let Some(o) = s.obj_mut(id) {
        o.name = name;
    }
    s.reindex();
}

pub fn flip_names(s: &mut BuildScene, ids: &[ObjId]) -> usize {
    let wanted: Vec<(ObjId, String)> = bones_in(s, ids).into_iter().filter_map(|id| flip_name(&s.obj(id)?.name).map(|n| (id, n))).collect();
    let n = wanted.len();
    for (i, (id, _)) in wanted.iter().enumerate() {
        if let Some(o) = s.obj_mut(*id) {
            o.name = format!("__flip{i}");
        }
    }
    s.reindex();
    for (id, name) in wanted {
        rename(s, id, &name);
    }
    s.touch();
    n
}

fn mirror(m: Mat4) -> Mat4 {
    let flip = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    flip * m * flip
}

pub fn counterpart(s: &BuildScene, id: ObjId) -> Option<ObjId> {
    let o = s.obj(id)?;
    if let Some(name) = flip_name(&o.name) {
        if let Some(other) = s.objects.iter().find(|x| x.id != id && x.kind == ObjKind::Bone && x.name == name) {
            return Some(other.id);
        }
    }
    let flipped = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    let (h, t) = (flipped(head(s, id)), flipped(tail(s, id)));
    s.objects
        .iter()
        .find(|x| x.id != id && x.kind == ObjKind::Bone && head(s, x.id).distance(h) < 0.002 && tail(s, x.id).distance(t) < 0.002)
        .map(|x| x.id)
}

fn holding(s: &mut BuildScene, moving: ObjId, change: impl FnOnce(&mut BuildScene)) {
    let kids: Vec<(ObjId, Mat4)> = s.objects.iter().filter(|o| o.parent == Some(moving)).map(|o| (o.id, s.world_of(o.id))).collect();
    change(s);
    s.touch();
    let held = s.world_of(moving);
    for (kid, w) in kids {
        if let Some(o) = s.obj_mut(kid) {
            o.set_local(held.inverse() * w);
        }
    }
    s.touch();
}

fn place_world(s: &mut BuildScene, id: ObjId, world: Mat4) {
    let held = s.obj(id).and_then(|o| o.parent).map_or(Mat4::IDENTITY, |p| s.world_of(p));
    if let Some(o) = s.obj_mut(id) {
        o.set_local(held.inverse() * world);
    }
}

pub fn reshape(s: &mut BuildScene, id: ObjId, new_head: Vec3, new_tail: Vec3) {
    if !is_bone(s, id) {
        return;
    }
    let length = new_head.distance(new_tail);
    if length < 1e-4 {
        return;
    }
    let (_, turn, _) = s.world_of(id).to_scale_rotation_translation();
    let q = Quat::from_rotation_arc((turn * Vec3::Y).normalize(), (new_tail - new_head) / length) * turn;
    let joined: Vec<(ObjId, Vec3)> = children(s, id).into_iter().filter(|c| data(s, *c).connected).map(|c| (c, tail(s, c))).collect();
    holding(s, id, |s| {
        place_world(s, id, Mat4::from_rotation_translation(q.normalize(), new_head));
        if let Some(o) = s.obj_mut(id) {
            o.length = length;
            o.scl = [1.0; 3];
        }
    });
    for (child, end) in joined {
        reshape(s, child, new_tail, end);
    }
}

pub fn edit_bone(s: &mut BuildScene, id: ObjId, new_head: Vec3, new_tail: Vec3, x_mirror: bool) {
    let partner = if x_mirror { counterpart(s, id) } else { None };
    let d = data(s, id);
    if d.connected {
        if let Some(p) = s.obj(id).and_then(|o| o.parent).filter(|p| is_bone(s, *p)) {
            let h = head(s, p);
            reshape(s, p, h, new_head);
        }
    }
    reshape(s, id, new_head, new_tail);
    if let Some(other) = partner {
        let f = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
        let d = data(s, other);
        if d.connected {
            if let Some(p) = s.obj(other).and_then(|o| o.parent).filter(|p| is_bone(s, *p) && *p != id) {
                let h = head(s, p);
                reshape(s, p, h, f(new_head));
            }
        }
        reshape(s, other, f(new_head), f(new_tail));
    }
}

pub fn finish_edit(s: &mut BuildScene) {
    let bones = all_bones(s);
    set_rest(s, &bones);
    rebind(s);
}

pub fn extrude(s: &mut BuildScene, from: ObjId, to: Vec3, x_mirror: bool) -> Vec<ObjId> {
    if !is_bone(s, from) {
        return vec![];
    }
    let start = tail(s, from);
    if start.distance(to) < 1e-4 {
        return vec![];
    }
    let partner = if x_mirror { counterpart(s, from) } else { None };
    let name = s.obj(from).map_or_else(|| "Bone".to_string(), |o| o.name.clone());
    let make = |s: &mut BuildScene, parent: ObjId, a: Vec3, b: Vec3, name: &str| -> ObjId {
        let id = s.add_object(name, ObjKind::Bone);
        let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or_zero());
        let group = data(s, parent).group;
        if let Some(o) = s.obj_mut(id) {
            o.parent = Some(parent);
            o.length = a.distance(b);
        }
        s.touch();
        place_world(s, id, Mat4::from_rotation_translation(q, a));
        if let Some(d) = data_mut(s, id) {
            d.connected = true;
            d.group = group;
        }
        s.touch();
        id
    };
    let mut out = vec![make(s, from, start, to, &name)];
    let flipped = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    if x_mirror && to.x.abs() > 0.005 {
        let parent = partner.or_else(|| (start.x.abs() < 0.005).then_some(from));
        if let Some(parent) = parent {
            side_names(s, &out);
            let mirrored_name = s.obj(out[0]).and_then(|o| flip_name(&o.name)).unwrap_or_else(|| name.clone());
            let a = flipped(start);
            out.push(make(s, parent, a, flipped(to), &mirrored_name));
        }
    }
    out
}

pub fn subdivide(s: &mut BuildScene, id: ObjId, pieces: u32) -> Vec<ObjId> {
    let pieces = pieces.clamp(2, 32) as usize;
    if !is_bone(s, id) {
        return vec![];
    }
    let (a, b) = (head(s, id), tail(s, id));
    let name = s.obj(id).map(|o| o.name.clone()).unwrap_or_default();
    let (_, turn, _) = s.world_of(id).to_scale_rotation_translation();
    let kids = children(s, id);
    let joined: HashSet<ObjId> = kids.iter().copied().filter(|k| data(s, *k).connected).collect();
    let group = data(s, id).group;
    let length = a.distance(b) / pieces as f32;
    holding(s, id, |s| {
        if let Some(o) = s.obj_mut(id) {
            o.length = length;
        }
    });
    let mut out = vec![id];
    for k in 1..pieces {
        let at = a.lerp(b, k as f32 / pieces as f32);
        let new = s.add_object(&name, ObjKind::Bone);
        let parent = out[k - 1];
        if let Some(o) = s.obj_mut(new) {
            o.parent = Some(parent);
            o.length = length;
        }
        s.touch();
        place_world(s, new, Mat4::from_rotation_translation(turn.normalize(), at));
        if let Some(d) = data_mut(s, new) {
            d.connected = true;
            d.group = group;
        }
        s.touch();
        out.push(new);
    }
    let last = out[pieces - 1];
    for kid in kids {
        s.set_parent(kid, Some(last));
        if let Some(d) = data_mut(s, kid) {
            d.connected = joined.contains(&kid);
        }
    }
    let world = s.world_matrices();
    for i in 0..s.objects.len() {
        let Some(skin) = s.objects[i].skin.as_ref() else { continue };
        let Some(slot) = skin.joints.iter().position(|j| *j == id) else { continue };
        let mesh_world = world[i];
        let verts = s.objects[i].mesh.verts.clone();
        let first = skin.joints.len() as u16;
        let Some(skin) = s.objects[i].skin.as_mut() else { continue };
        for &new in &out[1..] {
            skin.joints.push(new);
            skin.ibm.push(Mat4::IDENTITY.to_cols_array());
        }
        let index = |k: usize| if k == 0 { slot as u16 } else { first + (k - 1) as u16 };
        let along = b - a;
        for (v, p) in verts.iter().enumerate().take(skin.j.len()) {
            let Some(had) = (0..4).find(|&k| skin.j[v][k] == slot as u16 && skin.w[v][k] > 0.0) else { continue };
            let weight = skin.w[v][had];
            let t = ((mesh_world.transform_point3(Vec3::from(*p)) - a).dot(along) / along.length_squared().max(1e-8)).clamp(0.0, 1.0)
                * pieces as f32
                - 0.5;
            let low = t.floor().clamp(0.0, pieces as f32 - 1.0) as usize;
            let high = (low + 1).min(pieces - 1);
            let blend = (t - low as f32).clamp(0.0, 1.0);
            let mut slots: Vec<(u16, f32)> =
                (0..4).filter(|&k| k != had && skin.w[v][k] > 0.0).map(|k| (skin.j[v][k], skin.w[v][k])).collect();
            slots.push((index(low), weight * (1.0 - blend)));
            if high != low {
                slots.push((index(high), weight * blend));
            } else if let Some(x) = slots.last_mut() {
                x.1 = weight;
            }
            slots.sort_by(|a, b| b.1.total_cmp(&a.1));
            slots.truncate(4);
            let total: f32 = slots.iter().map(|x| x.1).sum::<f32>().max(1e-6);
            for k in 0..4 {
                let (j, w) = slots.get(k).copied().unwrap_or((0, 0.0));
                skin.j[v][k] = j;
                skin.w[v][k] = w / total;
            }
        }
    }
    finish_edit(s);
    out
}

pub fn duplicate_bones(s: &mut BuildScene, ids: &[ObjId]) -> Vec<ObjId> {
    let mut ordered = bones_in(s, ids);
    ordered.sort_by_key(|i| depth(s, *i));
    let mut map: HashMap<ObjId, ObjId> = HashMap::new();
    let mut out = vec![];
    for id in ordered {
        let Some(o) = s.obj(id).cloned() else { continue };
        let new = s.add_object(&o.name, ObjKind::Bone);
        if let Some(n) = s.obj_mut(new) {
            n.pos = o.pos;
            n.rot = o.rot;
            n.scl = o.scl;
            n.length = o.length;
            n.parent = o.parent.map(|p| map.get(&p).copied().unwrap_or(p));
            n.rig = o.rig.clone();
        }
        map.insert(id, new);
        out.push(new);
        s.touch();
    }
    for new in &out {
        if let Some(d) = data_mut(s, *new) {
            d.free = None;
            d.solved = None;
            for c in d.constraints.iter_mut() {
                for t in [&mut c.target, &mut c.pole] {
                    if let Some(v) = t {
                        if let Some(n) = map.get(v) {
                            *v = *n;
                        }
                    }
                }
            }
        }
    }
    s.touch();
    out
}

pub fn delete_bones(s: &mut BuildScene, ids: &HashSet<ObjId>) {
    let heir: HashMap<ObjId, Option<ObjId>> = ids
        .iter()
        .filter(|i| is_bone(s, **i))
        .map(|&id| {
            let mut at = s.obj(id).and_then(|o| o.parent);
            let mut n = 0;
            while let Some(p) = at {
                if !ids.contains(&p) || n > 64 {
                    break;
                }
                at = s.obj(p).and_then(|o| o.parent);
                n += 1;
            }
            (id, at.filter(|p| is_bone(s, *p)))
        })
        .collect();
    if heir.is_empty() {
        return;
    }
    let world = s.world_matrices();
    for i in 0..s.objects.len() {
        let Some(skin) = s.objects[i].skin.as_ref() else { continue };
        if !skin.joints.iter().any(|j| heir.contains_key(j)) {
            continue;
        }
        let mut joints = skin.joints.clone();
        let mut ibm = skin.ibm.clone();
        for h in heir.values().flatten() {
            if !joints.contains(h) && !heir.contains_key(h) {
                joints.push(*h);
                ibm.push((s.world_of(*h).inverse() * world[i]).to_cols_array());
            }
        }
        let keep: Vec<usize> = (0..joints.len()).filter(|&k| !heir.contains_key(&joints[k])).collect();
        let to_new: Vec<Option<u16>> = (0..joints.len())
            .map(|k| {
                let target = match heir.get(&joints[k]) {
                    Some(h) => h.and_then(|h| joints.iter().position(|j| *j == h)),
                    None => Some(k),
                };
                target.and_then(|t| keep.iter().position(|x| *x == t)).map(|x| x as u16)
            })
            .collect();
        let Some(skin) = s.objects[i].skin.as_mut() else { continue };
        for v in 0..skin.j.len() {
            let mut slots: Vec<(u16, f32)> = vec![];
            for k in 0..4 {
                if skin.w[v][k] > 0.0 {
                    if let Some(n) = to_new.get(skin.j[v][k] as usize).copied().flatten() {
                        match slots.iter_mut().find(|x| x.0 == n) {
                            Some(x) => x.1 += skin.w[v][k],
                            None => slots.push((n, skin.w[v][k])),
                        }
                    }
                }
            }
            let total: f32 = slots.iter().map(|x| x.1).sum();
            for k in 0..4 {
                let (j, w) = slots.get(k).copied().unwrap_or((0, 0.0));
                skin.j[v][k] = j;
                skin.w[v][k] = if total > 1e-6 { w / total } else { 0.0 };
            }
        }
        skin.joints = keep.iter().map(|&k| joints[k]).collect();
        skin.ibm = keep.iter().map(|&k| ibm.get(k).copied().unwrap_or(Mat4::IDENTITY.to_cols_array())).collect();
        if skin.joints.is_empty() {
            s.objects[i].skin = None;
        }
        s.objects[i].rev = model::next_gen();
    }
    let gone: HashSet<ObjId> = heir.keys().copied().collect();
    for a in s.anims.iter_mut() {
        for g in &gone {
            a.tracks.remove(g);
        }
    }
    for o in s.objects.iter_mut() {
        if let Some(r) = o.rig.as_mut() {
            r.constraints.retain(|c| !c.target.is_some_and(|t| gone.contains(&t)));
            for c in r.constraints.iter_mut() {
                if c.pole.is_some_and(|p| gone.contains(&p)) {
                    c.pole = None;
                }
            }
        }
    }
    let orphans: Vec<ObjId> = s.objects.iter().filter(|o| o.parent.is_some_and(|p| gone.contains(&p))).map(|o| o.id).collect();
    s.delete_objects(&gone);
    for o in orphans {
        if let Some(d) = s.obj_mut(o).and_then(|o| o.rig.as_mut()) {
            d.connected = false;
        }
    }
}

pub fn parent_bones(s: &mut BuildScene, ids: &[ObjId], to: ObjId, connect: bool) -> usize {
    let mut n = 0;
    for id in bones_in(s, ids) {
        if id == to {
            continue;
        }
        if !s.set_parent(id, Some(to)) {
            continue;
        }
        if let Some(d) = data_mut(s, id) {
            d.connected = connect;
        }
        if connect {
            let (h, t) = (tail(s, to), tail(s, id));
            if h.distance(t) > 1e-3 {
                reshape(s, id, h, t);
            }
        }
        n += 1;
    }
    n
}

pub fn unparent(s: &mut BuildScene, ids: &[ObjId], keep_link: bool) -> usize {
    let mut n = 0;
    for id in bones_in(s, ids) {
        let had = s.obj(id).and_then(|o| o.parent).is_some();
        let connected = data(s, id).connected;
        if keep_link {
            if connected {
                if let Some(d) = data_mut(s, id) {
                    d.connected = false;
                }
                n += 1;
            }
        } else if had {
            s.set_parent(id, None);
            if let Some(d) = data_mut(s, id) {
                d.connected = false;
            }
            n += 1;
        }
    }
    s.touch();
    n
}

pub fn roll(s: &mut BuildScene, id: ObjId, radians: f32) {
    if !is_bone(s, id) {
        return;
    }
    let world = s.world_of(id);
    let (_, turn, shift) = world.to_scale_rotation_translation();
    let q = turn * Quat::from_rotation_y(radians);
    holding(s, id, |s| place_world(s, id, Mat4::from_rotation_translation(q.normalize(), shift)));
}

pub fn roll_toward(s: &mut BuildScene, id: ObjId, up: Vec3) -> bool {
    if !is_bone(s, id) {
        return false;
    }
    let (_, turn, _) = s.world_of(id).to_scale_rotation_translation();
    let y = turn * Vec3::Y;
    let want = up - y * up.dot(y);
    let Some(want) = want.try_normalize() else { return false };
    let z = turn * Vec3::Z;
    let angle = z.cross(want).dot(y).atan2(z.dot(want));
    roll(s, id, angle);
    true
}

pub fn symmetrize(s: &mut BuildScene, ids: &[ObjId]) -> usize {
    let chosen = if ids.is_empty() { all_bones(s) } else { bones_in(s, ids) };
    let mut sources: Vec<ObjId> = chosen.into_iter().filter(|id| head(s, *id).x.abs() > 0.005 || tail(s, *id).x.abs() > 0.005).collect();
    if ids.is_empty() {
        sources.retain(|id| (head(s, *id).x + tail(s, *id).x) > 0.0);
    }
    sources.sort_by_key(|i| depth(s, *i));
    side_names(s, &sources);
    let mut made: HashMap<ObjId, ObjId> = HashMap::new();
    for id in &sources {
        let Some(o) = s.obj(*id).cloned() else { continue };
        let Some(name) = flip_name(&o.name) else { continue };
        let other = s.objects.iter().find(|x| x.kind == ObjKind::Bone && x.name == name).map(|x| x.id);
        let other = other.unwrap_or_else(|| {
            let new = s.add_object(&name, ObjKind::Bone);
            s.touch();
            new
        });
        let parent = o.parent.map(|p| {
            made.get(&p)
                .copied()
                .or_else(|| s.obj(p).and_then(|x| flip_name(&x.name)).and_then(|n| s.objects.iter().find(|x| x.name == n).map(|x| x.id)))
                .unwrap_or(p)
        });
        let world = mirror(s.world_of(*id));
        let mut rig = o.rig.clone();
        if let Some(r) = rig.as_mut() {
            r.free = None;
            r.solved = None;
            for c in r.constraints.iter_mut() {
                for t in [&mut c.target, &mut c.pole] {
                    if let Some(v) = *t {
                        if let Some(flipped) =
                            s.obj(v).and_then(|x| flip_name(&x.name)).and_then(|n| s.objects.iter().find(|x| x.name == n).map(|x| x.id))
                        {
                            *t = Some(flipped);
                        }
                    }
                }
                c.pole_angle = -c.pole_angle;
                let (min, max) = (c.min, c.max);
                c.min = [min[0], -max[1], -max[2]];
                c.max = [max[0], -min[1], -min[2]];
            }
        }
        holding(s, other, |s| {
            if let Some(x) = s.obj_mut(other) {
                x.parent = parent;
                x.length = o.length;
                x.rig = rig;
            }
            s.touch();
            place_world(s, other, world);
        });
        made.insert(*id, other);
    }
    finish_edit(s);
    made.len()
}

#[derive(Clone, Debug)]
pub struct PoseCopy {
    pub name: String,
    pub turn: Quat,
    pub shift: Vec3,
    pub scale: Vec3,
}

fn parent_rest_turn(s: &BuildScene, id: ObjId) -> Quat {
    let mut chain = vec![];
    let mut at = s.obj(id).and_then(|o| o.parent);
    while let Some(p) = at {
        if chain.len() > 64 {
            break;
        }
        chain.push(p);
        at = s.obj(p).and_then(|o| o.parent);
    }
    chain.iter().rev().fold(Quat::IDENTITY, |q, p| q * quat_of(bind_pose(s, *p).or_else(|| pose_of(s, *p)).unwrap_or_default().rot))
}

pub fn copy_pose(s: &BuildScene, ids: &[ObjId]) -> Vec<PoseCopy> {
    let chosen = {
        let c = bones_in(s, ids);
        if c.is_empty() { all_bones(s) } else { c }
    };
    chosen
        .into_iter()
        .filter_map(|id| {
            let (now, rest) = (pose_of(s, id)?, bind_pose(s, id).or_else(|| pose_of(s, id))?);
            let held = parent_rest_turn(s, id);
            let local = quat_of(now.rot) * quat_of(rest.rot).inverse();
            Some(PoseCopy {
                name: s.obj(id)?.name.clone(),
                turn: held * local * held.inverse(),
                shift: held * (Vec3::from(now.pos) - Vec3::from(rest.pos)),
                scale: Vec3::from(now.scl) / Vec3::from(rest.scl).max(Vec3::splat(1e-4)),
            })
        })
        .collect()
}

pub fn paste_pose(s: &mut BuildScene, clip: &[PoseCopy], flipped: bool) -> Vec<ObjId> {
    let mut out = vec![];
    let jobs: Vec<(ObjId, Pose)> = clip
        .iter()
        .filter_map(|c| {
            let name = if flipped { flip_name(&c.name).unwrap_or_else(|| c.name.clone()) } else { c.name.clone() };
            let id = s.objects.iter().find(|o| o.kind == ObjKind::Bone && o.name == name)?.id;
            let rest = bind_pose(s, id).or_else(|| pose_of(s, id))?;
            let (turn, shift) = if flipped {
                (Quat::from_xyzw(c.turn.x, -c.turn.y, -c.turn.z, c.turn.w), Vec3::new(-c.shift.x, c.shift.y, c.shift.z))
            } else {
                (c.turn, c.shift)
            };
            let held = parent_rest_turn(s, id);
            let local = held.inverse() * turn * held * quat_of(rest.rot);
            Some((
                id,
                Pose {
                    pos: (Vec3::from(rest.pos) + held.inverse() * shift).to_array(),
                    rot: euler_of(local.normalize()),
                    scl: (Vec3::from(rest.scl) * c.scale).to_array(),
                },
            ))
        })
        .collect();
    for (id, pose) in jobs {
        set_pose(s, id, pose);
        out.push(id);
    }
    s.touch();
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grab {
    Tip(ObjId),
    Head(ObjId),
    Extrude(ObjId),
}

#[derive(Default)]
pub struct RigState {
    pub x_mirror: bool,
    pub pieces: u32,
    pub roll: f32,
    pub clip: Vec<PoseCopy>,
    pub grab: Option<(Grab, Vec3)>,
    pub follow: Option<Vec<ObjId>>,
    pub new_group: String,
    dirty: bool,
}

impl BuildTab {
    pub(super) fn bone_edit(&mut self, scene: &mut BuildScene, label: &str, change: impl FnOnce(&mut BuildScene, &mut Sel)) {
        change(scene, &mut self.sel);
        finish_edit(scene);
        self.sel.validate(scene);
        self.sel.touch();
        self.commit(scene, label);
    }

    pub(super) fn start_extrude(&mut self, scene: &mut BuildScene) {
        let Some(from) = self.sel.active().filter(|i| is_bone(scene, *i)) else {
            self.toast("Select a bone to extrude from its tip");
            return;
        };
        let length = scene.obj(from).map_or(0.5, |o| o.length);
        let ahead = tail(scene, from) + (tail(scene, from) - head(scene, from)).normalize_or_zero() * length;
        let made = extrude(scene, from, ahead, self.rg.x_mirror);
        if made.is_empty() {
            return;
        }
        self.sel.set_objs(vec![made[0]], scene);
        self.rg.follow = Some(made);
        self.set_tool(Tool::Bone);
        self.toast("Move to aim the new bone, click to place it, Esc cancels");
    }

    pub(super) fn bone_follow(&mut self, scene: &mut BuildScene, rect: egui::Rect, pointer: Option<egui::Pos2>, clicked: bool) -> bool {
        let Some(made) = self.rg.follow.clone() else { return false };
        let Some(first) = made.first().copied().filter(|i| is_bone(scene, *i)) else {
            self.rg.follow = None;
            return false;
        };
        if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
            let ray = self.ray(rect, p);
            let start = head(scene, first);
            if let Some(at) = viewport::ray_plane(ray, tail(scene, first), -self.cam.forward()) {
                reshape(scene, first, start, at);
                if let Some(other) = made.get(1) {
                    let f = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
                    reshape(scene, *other, f(start), f(at));
                }
            }
            if clicked {
                self.rg.follow = None;
                finish_edit(scene);
                self.commit(scene, "extrude bone");
            }
        }
        true
    }

    pub(super) fn cancel_follow(&mut self, scene: &mut BuildScene) -> bool {
        let Some(made) = self.rg.follow.take() else { return false };
        let parent = made.first().and_then(|m| scene.obj(*m)).and_then(|o| o.parent);
        delete_bones(scene, &made.into_iter().collect());
        if let Some(p) = parent {
            self.sel.set_objs(vec![p], scene);
        }
        self.sel.validate(scene);
        true
    }

    pub(super) fn rig_key(&mut self, k: egui::Key, m: egui::Modifiers, scene: &mut BuildScene) -> bool {
        use egui::Key;
        let posing = self.tool == Tool::Pose;
        let boning = self.tool == Tool::Bone;
        if !posing && !boning {
            return false;
        }
        if k == Key::Escape && self.rg.follow.is_some() {
            self.cancel_follow(scene);
            return true;
        }
        let chosen = bones_in(scene, &self.sel.objs);
        let ctrl = m.command || m.ctrl;
        if boning {
            match k {
                Key::E if !ctrl && !m.alt => {
                    self.start_extrude(scene);
                    return true;
                }
                Key::D if m.shift && !ctrl => {
                    if !chosen.is_empty() {
                        let new = duplicate_bones(scene, &chosen);
                        self.sel.set_objs(new, scene);
                        finish_edit(scene);
                        self.commit(scene, "duplicate bones");
                    }
                    return true;
                }
                Key::X | Key::Delete | Key::Backspace if !ctrl && !chosen.is_empty() => {
                    self.bone_edit(scene, "delete bones", |s, sel| {
                        delete_bones(s, &chosen.iter().copied().collect());
                        sel.objs.clear();
                    });
                    return true;
                }
                Key::P if ctrl => {
                    if let Some(active) = self.sel.active().filter(|i| is_bone(scene, *i)) {
                        if chosen.len() > 1 {
                            let connect = !m.shift;
                            self.bone_edit(scene, "parent bones", |s, _| {
                                parent_bones(s, &chosen, active, connect);
                            });
                            self.toast(if connect { "Parented and connected" } else { "Parented, keeping the offset" });
                            return true;
                        }
                    }
                    return false;
                }
                Key::P if m.alt => {
                    self.bone_edit(scene, "clear parent", |s, _| {
                        unparent(s, &chosen, m.shift);
                    });
                    return true;
                }
                _ => {}
            }
        }
        if posing {
            let targets = chosen.clone();
            let what = match k {
                Key::R if m.alt => Some(Clear::Rotation),
                Key::G if m.alt => Some(Clear::Location),
                Key::S if m.alt => Some(Clear::Scale),
                _ => None,
            };
            if let Some(what) = what {
                let ids = if targets.is_empty() { all_bones(scene) } else { targets };
                let n = clear_pose(scene, &ids, what);
                if n > 0 {
                    self.commit(scene, "clear pose");
                }
                self.toast(if n == 0 { "Already at rest".to_string() } else { format!("Cleared {n}") });
                return true;
            }
            if ctrl && k == Key::C && !targets.is_empty() {
                self.rg.clip = copy_pose(scene, &targets);
                self.toast(format!("Copied the pose of {} bones", self.rg.clip.len()));
                return true;
            }
            if ctrl && k == Key::V && !self.rg.clip.is_empty() {
                let clip = self.rg.clip.clone();
                let n = paste_pose(scene, &clip, m.shift).len();
                if n > 0 {
                    self.commit(scene, "paste pose");
                }
                self.toast(format!("Pasted {n} bones{}", if m.shift { ", mirrored" } else { "" }));
                return true;
            }
        }
        false
    }

    pub(super) fn rig_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active() else { return };
        if scene.obj(id).is_none() {
            return;
        }
        let bone = is_bone(scene, id);
        if bone {
            egui::CollapsingHeader::new("Skeleton")
                .id_salt("rig_skeleton")
                .default_open(self.tool == Tool::Bone)
                .show(ui, |ui| self.skeleton_ui(ui, scene, id));
        }
        if bone || matches!(self.tool, Tool::Pose) {
            egui::CollapsingHeader::new("Pose")
                .id_salt("rig_pose")
                .default_open(self.tool == Tool::Pose)
                .show(ui, |ui| self.pose_ui(ui, scene));
        }
        let has = scene.obj(id).and_then(|o| o.rig.as_ref()).is_some_and(|r| !r.constraints.is_empty());
        let title = if has { format!("Constraints ({})", data(scene, id).constraints.len()) } else { "Constraints".to_string() };
        egui::CollapsingHeader::new(title).id_salt("rig_constraints").show(ui, |ui| self.constraint_ui(ui, scene, id));
        if bone {
            egui::CollapsingHeader::new("Bone group and shape").id_salt("rig_groups").show(ui, |ui| self.group_ui(ui, scene, id));
        }
    }

    fn skeleton_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, id: ObjId) {
        if self.tool != Tool::Bone {
            ui.horizontal_wrapped(|ui| {
                ui.small("Skeleton edits do not bend the mesh.");
                if crate::theme::btn(ui, "Use the Bone tool").clicked() {
                    self.set_tool(Tool::Bone);
                }
            });
        }
        crate::theme::kit::checkbox(ui, &mut self.rg.x_mirror, "Mirror edits across X")
            .on_hover_text("Changes to one side are repeated on the matching bone of the other side");
        let chosen = bones_in(scene, &self.sel.objs);
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Extrude").on_hover_text("E with the Bone tool: a new bone from the tip").clicked() {
                self.start_extrude(scene);
            }
            if crate::theme::btn(ui, "Duplicate").on_hover_text("Shift+D").clicked() {
                let new = duplicate_bones(scene, &chosen);
                self.sel.set_objs(new, scene);
                finish_edit(scene);
                self.commit(scene, "duplicate bones");
            }
            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER))
                .on_hover_text("X. Painted weights move to the parent bone")
                .clicked()
            {
                self.bone_edit(scene, "delete bones", |s, sel| {
                    delete_bones(s, &chosen.iter().copied().collect());
                    sel.objs.clear();
                });
            }
        });
        if !is_bone(scene, id) {
            return;
        }
        ui.horizontal(|ui| {
            if self.rg.pieces < 2 {
                self.rg.pieces = 2;
            }
            if crate::theme::btn(ui, "Subdivide into").clicked() {
                let n = self.rg.pieces;
                let mut made = vec![];
                self.bone_edit(scene, "subdivide bone", |s, _| {
                    made = subdivide(s, id, n);
                });
                if !made.is_empty() {
                    self.sel.set_objs(made, scene);
                }
            }
            ui.add(crate::theme::kit::DragValue::new(&mut self.rg.pieces).range(2..=32).speed(0.05));
        });
        if chosen.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Parent to active, connected").on_hover_text("Ctrl+P").clicked() {
                    self.bone_edit(scene, "parent bones", |s, _| {
                        parent_bones(s, &chosen, id, true);
                    });
                }
                if crate::theme::btn(ui, "Keep offset").on_hover_text("Ctrl+Shift+P").clicked() {
                    self.bone_edit(scene, "parent bones", |s, _| {
                        parent_bones(s, &chosen, id, false);
                    });
                }
            });
        }
        let parent = scene.obj(id).and_then(|o| o.parent).filter(|p| is_bone(scene, *p));
        if let Some(p) = parent {
            let name = scene.obj(p).map(|o| o.name.clone()).unwrap_or_default();
            let connected = data(scene, id).connected;
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Parent: {name}"));
                let mut on = connected;
                if crate::theme::kit::checkbox(ui, &mut on, "Connected").changed() {
                    self.bone_edit(scene, "connect bone", |s, _| {
                        if on {
                            parent_bones(s, &[id], p, true);
                        } else {
                            unparent(s, &[id], true);
                        }
                    });
                }
                if crate::theme::btn(ui, "Clear parent").on_hover_text("Alt+P").clicked() {
                    self.bone_edit(scene, "clear parent", |s, _| {
                        unparent(s, &[id], false);
                    });
                }
            });
        }
        let (h, t) = (head(scene, id), tail(scene, id));
        let (mut sh, mut st) = (self.shown_point(h), self.shown_point(t));
        let mut moved = false;
        for (label, v) in [("Head", &mut sh), ("Tip", &mut st)] {
            ui.horizontal(|ui| {
                ui.add_sized([34.0, 18.0], egui::Label::new(label));
                for (k, a) in ["x ", "y ", "z "].iter().enumerate() {
                    moved |= ui.add(crate::theme::kit::DragValue::new(&mut v[k]).speed(0.01).prefix(*a).max_decimals(3)).changed();
                }
            });
        }
        if moved {
            let (h, t) = (self.real_point(sh), self.real_point(st));
            edit_bone(scene, id, h, t, self.rg.x_mirror);
            finish_edit(scene);
            self.rg.dirty = true;
        }
        ui.horizontal(|ui| {
            ui.label("Roll");
            let r = ui
                .add(crate::theme::kit::DragValue::new(&mut self.rg.roll).speed(1.0).suffix("°"))
                .on_hover_text("Turns the bone about its own length. Drag to add or take away");
            if r.changed() {
                let by = self.rg.roll.to_radians();
                self.rg.roll = 0.0;
                roll(scene, id, by);
                if self.rg.x_mirror {
                    if let Some(o) = counterpart(scene, id) {
                        roll(scene, o, -by);
                    }
                }
                finish_edit(scene);
                self.rg.dirty = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.small("Point the roll toward:");
            for (label, up) in [("front", Vec3::Z), ("up", Vec3::Y), ("side", Vec3::X), ("view", -self.cam.forward())] {
                if crate::theme::btn_any(ui, label).clicked() {
                    let list = bones_in(scene, &self.sel.objs);
                    self.bone_edit(scene, "recalculate roll", |s, _| {
                        for b in list {
                            roll_toward(s, b, up);
                        }
                    });
                }
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Add .L / .R").on_hover_text("Names the selected bones by which side they are on").clicked() {
                let n = side_names(scene, &chosen);
                if n > 0 {
                    self.commit(scene, "name bone sides");
                }
                self.toast(format!("Named {n} bones"));
            }
            if crate::theme::btn(ui, "Swap .L and .R").clicked() {
                let n = flip_names(scene, &chosen);
                if n > 0 {
                    self.commit(scene, "flip bone names");
                }
            }
            if crate::theme::btn(ui, "Symmetrize").on_hover_text("Builds or updates the other side from the selected bones").clicked() {
                let list = chosen.clone();
                let mut n = 0;
                self.bone_edit(scene, "symmetrize skeleton", |s, _| {
                    n = symmetrize(s, &list);
                });
                self.toast(format!("Mirrored {n} bones"));
            }
        });
        let released = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input();
        if self.rg.dirty && released {
            self.rg.dirty = false;
            self.commit(scene, "edit bone");
        }
    }

    pub(super) fn shown_point(&self, p: Vec3) -> [f32; 3] {
        if self.view.zup { [p.x, -p.z, p.y] } else { p.to_array() }
    }
    pub(super) fn real_point(&self, p: [f32; 3]) -> Vec3 {
        if self.view.zup { Vec3::new(p[0], p[2], -p[1]) } else { Vec3::from(p) }
    }

    fn pose_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let chosen = bones_in(scene, &self.sel.objs);
        let scope = if chosen.is_empty() { all_bones(scene) } else { chosen.clone() };
        ui.small(if chosen.is_empty() { "Applies to every bone" } else { "Applies to the selected bones" });
        ui.horizontal_wrapped(|ui| {
            for (label, what, tip) in [
                ("Clear pose", Clear::All, "Back to the rest pose"),
                ("Rotation", Clear::Rotation, "Alt+R"),
                ("Location", Clear::Location, "Alt+G"),
                ("Scale", Clear::Scale, "Alt+S"),
            ] {
                if crate::theme::btn_any(ui, label).on_hover_text(tip).clicked() {
                    let n = clear_pose(scene, &scope, what);
                    if n > 0 {
                        self.commit(scene, "clear pose");
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Copy").on_hover_text("Ctrl+C with the Pose tool").clicked() {
                self.rg.clip = copy_pose(scene, &chosen);
                self.toast(format!("Copied the pose of {} bones", self.rg.clip.len()));
            }
            let has = !self.rg.clip.is_empty();
            if ui
                .add_enabled(has, crate::theme::kit::Button::new("Paste"))
                .on_disabled_hover_text("Copy a pose first")
                .on_hover_text("Ctrl+V")
                .clicked()
            {
                let clip = self.rg.clip.clone();
                if !paste_pose(scene, &clip, false).is_empty() {
                    self.commit(scene, "paste pose");
                }
            }
            if ui
                .add_enabled(has, crate::theme::kit::Button::new("Paste mirrored"))
                .on_disabled_hover_text("Copy a pose first")
                .on_hover_text("Ctrl+Shift+V: onto the other side")
                .clicked()
            {
                let clip = self.rg.clip.clone();
                if !paste_pose(scene, &clip, true).is_empty() {
                    self.commit(scene, "paste mirrored pose");
                }
            }
        });
        if crate::theme::btn_any(ui, "Make this pose the rest pose")
            .on_hover_text("The mesh keeps its current shape and the skeleton starts from here")
            .clicked()
        {
            let n = apply_as_rest(scene);
            self.commit(scene, "apply pose as rest");
            self.toast(format!("New rest pose, {n} meshes updated"));
        }
    }

    fn constraint_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, id: ObjId) {
        let mut list = data(scene, id).constraints;
        let before = list.clone();
        let names: Vec<(ObjId, String)> = scene.objects.iter().filter(|o| o.id != id).map(|o| (o.id, o.name.clone())).collect();
        let others: Vec<ObjId> = self.sel.objs.iter().copied().filter(|o| *o != id).collect();
        let mut remove = None;
        let mut raise = None;
        let mut commit = false;
        for (n, c) in list.iter_mut().enumerate() {
            ui.push_id(n, |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    commit |= crate::theme::kit::checkbox(ui, &mut c.on, c.kind.label()).on_hover_text(c.kind.what()).changed();
                    if n > 0 && crate::theme::kit::small_button(ui, "up").clicked() {
                        raise = Some(n);
                    }
                    if crate::theme::kit::small_button(ui, "remove").clicked() {
                        remove = Some(n);
                    }
                });
                let pick = |ui: &mut egui::Ui, salt: &str, label: &str, value: &mut Option<ObjId>| -> bool {
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.add_sized([60.0, 18.0], egui::Label::new(label));
                        let now = value.and_then(|v| names.iter().find(|x| x.0 == v)).map_or("None", |x| x.1.as_str());
                        crate::theme::kit::ComboBox::from_id_salt(salt).selected_text(now).height(240.0).show_ui(ui, |ui| {
                            if crate::theme::kit::selectable_label(ui, value.is_none(), "None").clicked() {
                                *value = None;
                                changed = true;
                            }
                            for (v, name) in &names {
                                if crate::theme::kit::selectable_label(ui, *value == Some(*v), name).clicked() {
                                    *value = Some(*v);
                                    changed = true;
                                }
                            }
                        });
                    });
                    changed
                };
                if c.kind.needs_target() && pick(ui, "target", "Target", &mut c.target) {
                    commit = true;
                    if c.kind == cons::Kind::ChildOf {
                        c.keep = c.target.map(|t| cons::child_keep(scene, t));
                    }
                    if c.kind == cons::Kind::StretchTo {
                        c.rest_length = c.target.map_or(0.0, |t| scene.world_of(t).transform_point3(Vec3::ZERO).distance(head(scene, id)));
                    }
                }
                ui.add(crate::theme::kit::Slider::new(&mut c.influence, 0.0..=1.0).text("influence"));
                match c.kind {
                    cons::Kind::Ik => {
                        ui.horizontal(|ui| {
                            ui.add_sized([60.0, 18.0], egui::Label::new("Chain"));
                            ui.add(crate::theme::kit::DragValue::new(&mut c.chain).range(1..=16).speed(0.05).suffix(" bones"));
                        });
                        commit |= pick(ui, "pole", "Pole", &mut c.pole);
                        if c.pole.is_some() {
                            ui.horizontal(|ui| {
                                ui.add_sized([60.0, 18.0], egui::Label::new("Pole turn"));
                                ui.add(crate::theme::kit::DragValue::new(&mut c.pole_angle).speed(1.0).suffix("°"));
                            });
                        }
                    }
                    cons::Kind::CopyLocation | cons::Kind::CopyRotation => {
                        ui.horizontal(|ui| {
                            ui.label("Axes");
                            for (k, l) in ["X", "Y", "Z"].iter().enumerate() {
                                commit |= crate::theme::kit::checkbox(ui, &mut c.axes[k], *l).changed();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Invert");
                            for (k, l) in ["X", "Y", "Z"].iter().enumerate() {
                                commit |= crate::theme::kit::checkbox(ui, &mut c.invert[k], *l).changed();
                            }
                        });
                        commit |= crate::theme::kit::checkbox(ui, &mut c.offset, "Add to its own value").changed();
                    }
                    cons::Kind::LimitRotation => {
                        for (k, l) in ["X", "Y", "Z"].iter().enumerate() {
                            ui.horizontal(|ui| {
                                commit |= crate::theme::kit::checkbox(ui, &mut c.axes[k], *l).changed();
                                ui.add_enabled(
                                    c.axes[k],
                                    crate::theme::kit::DragValue::new(&mut c.min[k]).range(-180.0..=180.0).speed(1.0).suffix("°"),
                                )
                                .on_disabled_hover_text("Tick this axis to set its limit");
                                ui.label("to");
                                ui.add_enabled(
                                    c.axes[k],
                                    crate::theme::kit::DragValue::new(&mut c.max[k]).range(-180.0..=180.0).speed(1.0).suffix("°"),
                                )
                                .on_disabled_hover_text("Tick this axis to set its limit");
                            });
                        }
                    }
                    cons::Kind::DampedTrack => {
                        ui.horizontal(|ui| {
                            ui.label("Axis");
                            for (k, (l, _)) in cons::AXES.iter().enumerate() {
                                if crate::theme::kit::selectable_label(ui, c.axis as usize == k, *l).clicked() {
                                    c.axis = k as u8;
                                    commit = true;
                                }
                            }
                        });
                    }
                    cons::Kind::StretchTo => {
                        ui.horizontal(|ui| {
                            ui.add_sized([60.0, 18.0], egui::Label::new("Rest"));
                            ui.add(crate::theme::kit::DragValue::new(&mut c.rest_length).range(0.0..=1000.0).speed(0.01).suffix(" m"))
                                .on_hover_text("The distance at which it is not stretched");
                        });
                    }
                    cons::Kind::ChildOf => {
                        ui.horizontal(|ui| {
                            if crate::theme::btn(ui, "Set inverse").on_hover_text("Stay where it is now and follow from here").clicked() {
                                c.keep = c.target.map(|t| cons::child_keep(scene, t));
                                commit = true;
                            }
                            if crate::theme::btn(ui, "Clear inverse").clicked() {
                                c.keep = None;
                                commit = true;
                            }
                        });
                    }
                }
            });
        }
        if let Some(n) = remove {
            list.remove(n);
            commit = true;
        }
        if let Some(n) = raise {
            list.swap(n, n - 1);
            commit = true;
        }
        let mut add = None;
        crate::theme::kit::ComboBox::from_id_salt("add_constraint").selected_text("Add a constraint…").show_ui(ui, |ui| {
            for k in cons::Kind::ALL {
                if crate::theme::kit::selectable_label(ui, false, k.label()).on_hover_text(k.what()).clicked() {
                    add = Some(k);
                }
            }
        });
        if let Some(kind) = add {
            let target = others.last().copied();
            let mut c = Constraint { kind, target, ..Default::default() };
            if kind == cons::Kind::ChildOf {
                c.keep = target.map(|t| cons::child_keep(scene, t));
            }
            if kind == cons::Kind::StretchTo {
                c.rest_length = target.map_or(0.0, |t| scene.world_of(t).transform_point3(Vec3::ZERO).distance(head(scene, id)));
            }
            list.push(c);
            commit = true;
        }
        if list.is_empty() {
            ui.small("To aim at something, select it too (Shift+click) before adding");
        }
        if list != before {
            if let Some(d) = data_mut(scene, id) {
                d.constraints = list;
            }
            scene.touch();
            if !commit {
                self.rg.dirty = true;
            }
        }
        let released = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input();
        if commit {
            cons::solve(scene);
            self.rg.dirty = false;
            self.commit(scene, "constraint");
        } else if self.rg.dirty && released {
            self.rg.dirty = false;
            self.commit(scene, "constraint");
        }
    }

    fn group_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, id: ObjId) {
        let chosen = bones_in(scene, &self.sel.objs);
        let mine = data(scene, id).group;
        let mut assign: Option<Option<u32>> = None;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if crate::theme::kit::selectable_label(ui, mine.is_none(), "No group").clicked() {
                assign = Some(None);
            }
            for g in &scene.bone_groups {
                if crate::theme::kit::selectable_label(ui, mine == Some(g.id), egui::RichText::new(&g.name).color(colour32(g.colour)))
                    .on_hover_text("Puts the selected bones in this group")
                    .clicked()
                {
                    assign = Some(Some(g.id));
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.rg.new_group).desired_width(120.0).hint_text("New group name"));
            if crate::theme::btn(ui, "Add group").clicked() {
                let gid = scene.bone_groups.iter().map(|g| g.id + 1).max().unwrap_or(1);
                let name = if self.rg.new_group.trim().is_empty() { format!("Group {gid}") } else { self.rg.new_group.trim().to_string() };
                scene.bone_groups.push(BoneGroup { id: gid, name, colour: COLOURS[(gid as usize) % COLOURS.len()], hidden: false });
                self.rg.new_group.clear();
                assign = Some(Some(gid));
            }
        });
        let mut drop_group = None;
        for g in scene.bone_groups.iter_mut() {
            ui.horizontal(|ui| {
                changed |= crate::theme::color_rgb(ui, &mut g.colour).changed();
                ui.add_sized([100.0, 18.0], egui::Label::new(&g.name).truncate());
                let mut shown = !g.hidden;
                if crate::theme::kit::checkbox(ui, &mut shown, "shown").changed() {
                    g.hidden = !shown;
                    changed = true;
                }
                if crate::theme::kit::small_button(ui, "select").clicked() {
                    self.rg.new_group = format!("\u{1}{}", g.id);
                }
                if crate::theme::kit::small_button(ui, "remove").clicked() {
                    drop_group = Some(g.id);
                }
            });
        }
        if let Some(pick) = self.rg.new_group.strip_prefix('\u{1}').and_then(|v| v.parse::<u32>().ok()) {
            self.rg.new_group.clear();
            let ids: Vec<ObjId> =
                scene.objects.iter().filter(|o| o.rig.as_ref().is_some_and(|r| r.group == Some(pick))).map(|o| o.id).collect();
            self.sel.set_objs(ids, scene);
        }
        if let Some(gid) = drop_group {
            scene.bone_groups.retain(|g| g.id != gid);
            for o in scene.objects.iter_mut() {
                if let Some(r) = o.rig.as_mut() {
                    if r.group == Some(gid) {
                        r.group = None;
                    }
                }
            }
            changed = true;
        }
        if let Some(g) = assign {
            for b in &chosen {
                if let Some(d) = data_mut(scene, *b) {
                    d.group = g;
                }
            }
            changed = true;
        }
        ui.separator();
        let now = data(scene, id);
        let mut shape = now.shape;
        let mut custom = now.custom;
        ui.horizontal(|ui| {
            ui.add_sized([60.0, 18.0], egui::Label::new("Shape"));
            crate::theme::kit::ComboBox::from_id_salt("bone_shape").selected_text(SHAPES[(shape as usize).min(5)]).show_ui(ui, |ui| {
                for (k, l) in SHAPES.iter().enumerate() {
                    if crate::theme::kit::selectable_label(ui, shape as usize == k, *l).clicked() {
                        shape = k as u8;
                    }
                }
            });
        });
        if shape == 5 {
            let meshes: Vec<(ObjId, String)> = scene.objects.iter().filter(|o| o.is_mesh()).map(|o| (o.id, o.name.clone())).collect();
            ui.horizontal(|ui| {
                ui.add_sized([60.0, 18.0], egui::Label::new("Object"));
                let now = custom.and_then(|v| meshes.iter().find(|x| x.0 == v)).map_or("Choose a mesh", |x| x.1.as_str());
                crate::theme::kit::ComboBox::from_id_salt("bone_custom").selected_text(now).show_ui(ui, |ui| {
                    for (v, n) in &meshes {
                        if crate::theme::kit::selectable_label(ui, custom == Some(*v), n).clicked() {
                            custom = Some(*v);
                        }
                    }
                });
            });
            ui.small("Drawn as lines, scaled by the bone's length. Hide the mesh itself with H");
        }
        if shape != now.shape || custom != now.custom {
            for b in &chosen {
                if let Some(d) = data_mut(scene, *b) {
                    d.shape = shape;
                    d.custom = custom;
                }
            }
            changed = true;
        }
        if changed {
            scene.touch();
            self.rg.dirty = true;
        }
        if self.rg.dirty && !ui.input(|i| i.pointer.any_down()) {
            self.rg.dirty = false;
            self.commit(scene, "bone groups");
        }
    }
}

fn colour32(c: [f32; 3]) -> egui::Color32 {
    egui::Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/rig/tests.rs"]
mod tests;
