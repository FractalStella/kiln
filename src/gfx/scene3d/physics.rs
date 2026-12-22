use super::*;
use super::{
    emesh::{Face, VGroup},
    rendering::posed,
    simulate as sim,
};
use crate::gfx::scene3d::animate::clip::{Anim, Ease, Key, euler_of};
use anyhow::Context as _;
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    mpsc,
};

pub const SIM_SHAPE: &str = "sim ";
const GONE: f32 = 0.0001;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Role {
    #[default]
    Off,
    Falls,
    Solid,
    Cloth,
    Soft,
}
impl Role {
    pub const ALL: [(Role, &'static str, &'static str); 5] = [
        (Role::Off, "None", "Not part of the simulation"),
        (Role::Falls, "Falls", "A rigid body: tumbles, bounces and stacks"),
        (Role::Solid, "Solid", "Never moved by the simulation, but things hit it. It can be animated"),
        (Role::Cloth, "Cloth", "Hangs, drapes and folds"),
        (Role::Soft, "Soft body", "Squashes and springs back to its shape"),
    ];
    pub fn bends(self) -> bool {
        matches!(self, Role::Cloth | Role::Soft)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HairFrom {
    pub source: ObjId,
    pub hair: sim::Hair,
    pub faces: Vec<u32>,
    pub density: String,
    pub tubes: bool,
}
impl Default for HairFrom {
    fn default() -> Self {
        HairFrom { source: 0, hair: Default::default(), faces: vec![], density: String::new(), tubes: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Phys {
    pub role: Role,
    pub round: bool,
    pub bounce: f32,
    pub friction: f32,
    pub weight: f32,
    pub throw: [f32; 3],
    pub spin: [f32; 3],
    pub fabric: sim::Fabric,
    pub soft: sim::Fabric,
    pub pin: String,
    pub hair: Option<HairFrom>,
    pub particle: bool,
}
impl Default for Phys {
    fn default() -> Self {
        Phys {
            role: Role::Off,
            round: false,
            bounce: 0.2,
            friction: 0.6,
            weight: 1.0,
            throw: [0.0; 3],
            spin: [0.0; 3],
            fabric: Default::default(),
            soft: sim::Fabric { shape: 0.4, pressure: 1.0, bend: 0.1, stiffness: 0.8, ..Default::default() },
            pin: String::new(),
            hair: None,
            particle: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct World {
    pub gravity: [f32; 3],
    pub wind: [f32; 3],
    pub floor: bool,
    pub floor_height: f32,
    pub seconds: f32,
    pub fps: f32,
    pub every: u32,
}
impl Default for World {
    fn default() -> Self {
        World { gravity: [0.0, -9.81, 0.0], wind: [0.0; 3], floor: true, floor_height: 0.0, seconds: 2.0, fps: 30.0, every: 2 }
    }
}
impl World {
    pub fn plain(&self) -> bool {
        *self == World::default()
    }
    pub fn air(&self) -> sim::Air {
        sim::Air { gravity: Vec3::from(self.gravity), wind: Vec3::from(self.wind), floor: self.floor.then_some(self.floor_height) }
    }
    pub fn frames(&self) -> u32 {
        ((self.seconds * self.fps).round() as u32).clamp(1, 900)
    }
}

fn role_of(o: &Object) -> Role {
    o.phys.as_ref().map_or(Role::Off, |p| p.role)
}

pub fn thin_keys(keys: &[Key], rotation: bool, slack: f32) -> Vec<Key> {
    if keys.len() < 3 {
        return keys.to_vec();
    }
    let fits = |from: usize, to: usize| {
        (from + 1..to).all(|i| {
            let u = (keys[i].t - keys[from].t) / (keys[to].t - keys[from].t).max(1e-6);
            if rotation {
                let q = crate::gfx::scene3d::animate::clip::quat_of;
                q(keys[from].v).slerp(q(keys[to].v), u).angle_between(q(keys[i].v)) <= slack
            } else {
                Vec3::from(keys[from].v).lerp(Vec3::from(keys[to].v), u).distance(Vec3::from(keys[i].v)) <= slack
            }
        })
    };
    let mut out = vec![keys[0]];
    let mut from = 0;
    for to in 2..keys.len() {
        if !fits(from, to) {
            from = to - 1;
            out.push(keys[from]);
        }
    }
    out.push(keys[keys.len() - 1]);
    out
}

struct Shape {
    local: emesh::EMesh,
}
impl Shape {
    fn of(scene: &BuildScene, i: usize) -> Shape {
        let full = scene.with_modifiers(true);
        let s = full.as_ref().unwrap_or(scene);
        let mut local = (*s.objects[i].mesh).clone();
        local.faces.retain(|f| !f.hidden);
        Shape { local }
    }
    fn placed(&self, frame: &BuildScene, i: usize, world: &[Mat4]) -> emesh::EMesh {
        let o = &frame.objects[i];
        let mut m = self.local.clone();
        if o.mesh.verts.len() == m.verts.len() {
            let skins = frame.skin_matrices(i, world);
            if let Some(v) = model::deformed_verts(o, skins.as_deref()) {
                m.verts = v;
            }
        }
        for p in m.verts.iter_mut() {
            *p = world[i].transform_point3(Vec3::from(*p)).to_array();
        }
        m
    }
}

fn clip_for(scene: &mut BuildScene, chosen: Option<u32>, w: &World) -> u32 {
    let length = w.frames() as f32 / w.fps.max(1.0);
    if let Some(a) = chosen.and_then(|id| scene.anims.iter_mut().find(|a| a.id == id)) {
        a.length = a.length.max(length);
        return a.id;
    }
    if let Some(a) = scene.anims.iter_mut().find(|a| a.name == "simulation") {
        a.length = length;
        a.fps = w.fps;
        return a.id;
    }
    let id = scene.anims.iter().map(|a| a.id + 1).max().unwrap_or(1);
    let mut a = Anim::new(id, "simulation");
    a.length = length;
    a.fps = w.fps;
    a.looped = false;
    scene.anims.push(a);
    id
}

pub fn clear_bake(scene: &mut BuildScene, clip: Option<u32>) -> usize {
    let moved: HashSet<ObjId> = scene.objects.iter().filter(|o| role_of(o) == Role::Falls).map(|o| o.id).collect();
    let bent: HashSet<ObjId> = scene.objects.iter().filter(|o| role_of(o).bends()).map(|o| o.id).collect();
    let mut cleared = 0;
    for a in scene.anims.iter_mut() {
        if clip.is_some_and(|c| c != a.id) {
            continue;
        }
        let prefix = format!("{SIM_SHAPE}{}.", a.id);
        for (id, t) in a.tracks.iter_mut() {
            if moved.contains(id) && (!t.pos.is_empty() || !t.rot.is_empty()) {
                t.pos.clear();
                t.rot.clear();
                cleared += 1;
            }
            if bent.contains(id) {
                let before = t.morph.len();
                t.morph.retain(|n, _| !n.starts_with(&prefix));
                if t.morph.len() != before {
                    cleared += 1;
                }
            }
        }
        a.tracks.retain(|_, t| !t.is_empty());
    }
    let ids: Vec<u32> = scene.anims.iter().map(|a| a.id).filter(|id| clip.map_or(true, |c| c == *id)).collect();
    for o in scene.objects.iter_mut() {
        if role_of(o).bends() {
            let before = o.morphs.len();
            o.morphs.retain(|m| !ids.iter().any(|id| m.name.starts_with(&format!("{SIM_SHAPE}{id}."))));
            if before != o.morphs.len() {
                o.rev = model::next_gen();
            }
        }
    }
    scene.touch();
    cleared
}

fn bake_rigid(scene: &mut BuildScene, anim: u32, w: &World, tick: &dyn Fn(f32) -> bool) -> usize {
    let frames = w.frames();
    let fps = w.fps.max(1.0);
    let rest = posed(scene, anim, 0.0);
    let matrices = rest.world_matrices();
    let shown = rest.effective_visible();
    let (mut bodies, mut who, mut offsets) = (vec![], vec![], vec![]);
    for (i, o) in rest.objects.iter().enumerate() {
        let role = role_of(o);
        if !matches!(role, Role::Falls | Role::Solid) || !shown[i] || !o.is_mesh() {
            continue;
        }
        let shape = Shape::of(&rest, i);
        if shape.local.verts.is_empty() {
            continue;
        }
        let set = o.phys.clone().unwrap_or_default();
        let (mut body, _) = sim::Body::from_mesh(&shape.local, matrices[i], role == Role::Falls, set.round);
        body.bounce = set.bounce;
        body.friction = set.friction;
        body.mass *= set.weight.max(0.001);
        if role == Role::Falls {
            body.velocity = Vec3::from(set.throw);
            body.spin = Vec3::from(set.spin) * std::f32::consts::PI / 180.0;
        }
        let b = shape.local.bounds();
        let (scale, _, _) = matrices[i].to_scale_rotation_translation();
        offsets.push((b.min + b.max) * 0.5 * scale);
        bodies.push(body);
        who.push(i);
    }
    if !bodies.iter().any(|b| b.moves) {
        return 0;
    }
    let parents: Vec<Option<usize>> =
        who.iter().map(|&i| rest.objects[i].parent.and_then(|p| rest.objects.iter().position(|o| o.id == p))).collect();
    let mut tracks: Vec<(Vec<Key>, Vec<Key>)> = vec![Default::default(); bodies.len()];
    let steps = 10u32;
    let dt = 1.0 / fps / steps as f32;
    let mut record = |bodies: &[sim::Body], time: f32, frame: &BuildScene| {
        let now = frame.world_matrices();
        for k in 0..bodies.len() {
            let b = &bodies[k];
            if !b.moves {
                continue;
            }
            let i = who[k];
            let (scale, _, _) = matrices[i].to_scale_rotation_translation();
            let origin = b.at - b.turn * offsets[k];
            let held = parents[k].map_or(Mat4::IDENTITY, |p| now[p]);
            let local = held.inverse() * Mat4::from_scale_rotation_translation(scale, b.turn, origin);
            let (_, q, t) = local.to_scale_rotation_translation();
            tracks[k].0.push(Key { t: time, v: t.to_array(), e: Ease::Linear, b: None });
            tracks[k].1.push(Key { t: time, v: euler_of(q), e: Ease::Linear, b: None });
        }
    };
    record(&bodies, 0.0, &rest);
    let animated: HashSet<ObjId> =
        scene.anims.iter().find(|a| a.id == anim).map(|a| a.tracks.keys().copied().collect()).unwrap_or_default();
    let follows = |s: &BuildScene, mut i: usize| {
        for _ in 0..64 {
            if animated.contains(&s.objects[i].id) {
                return true;
            }
            match s.objects[i].parent.and_then(|p| s.objects.iter().position(|o| o.id == p)) {
                Some(p) => i = p,
                None => return false,
            }
        }
        false
    };
    let guided: Vec<usize> = (0..bodies.len()).filter(|&k| !bodies[k].moves && follows(&rest, who[k])).collect();
    for f in 1..=frames {
        let time = f as f32 / fps;
        let frame = if guided.is_empty() { None } else { Some(posed(scene, anim, time)) };
        let goals: Vec<(usize, Vec3, Quat, Vec3, Quat)> = frame
            .as_ref()
            .map(|s| {
                let now = s.world_matrices();
                guided
                    .iter()
                    .map(|&k| {
                        let (scale, turn, shift) = now[who[k]].to_scale_rotation_translation();
                        let (rest_scale, _, _) = matrices[who[k]].to_scale_rotation_translation();
                        let at = shift + turn * (offsets[k] * scale / rest_scale.max(Vec3::splat(1e-4)));
                        (k, bodies[k].at, bodies[k].turn, at, turn)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for s in 1..=steps {
            let u = s as f32 / steps as f32;
            for (k, from, from_turn, to, to_turn) in &goals {
                bodies[*k].at = from.lerp(*to, u);
                bodies[*k].turn = from_turn.slerp(*to_turn, u);
                bodies[*k].velocity = (*to - *from) * fps;
                let (axis, angle) = (*to_turn * from_turn.inverse()).to_axis_angle();
                bodies[*k].spin = axis * if angle > std::f32::consts::PI { angle - std::f32::consts::TAU } else { angle } * fps;
            }
            sim::step_bodies(&mut bodies, &w.air(), dt);
        }
        record(&bodies, time, frame.as_ref().unwrap_or(&rest));
        if !tick(f as f32 / frames as f32) {
            return 0;
        }
    }
    let mut moved = 0;
    let ids: Vec<ObjId> = who.iter().map(|&i| rest.objects[i].id).collect();
    if let Some(a) = scene.anims.iter_mut().find(|a| a.id == anim) {
        for (k, (pos, rot)) in tracks.into_iter().enumerate() {
            if pos.is_empty() {
                continue;
            }
            let track = a.tracks.entry(ids[k]).or_default();
            track.pos = thin_keys(&pos, false, 0.002);
            track.rot = thin_keys(&rot, true, 0.004);
            moved += 1;
        }
    }
    moved
}

fn bake_bendy(scene: &mut BuildScene, anim: u32, id: ObjId, w: &World, tick: &dyn Fn(f32) -> bool) -> bool {
    let frames = w.frames();
    let fps = w.fps.max(1.0);
    let rest = posed(scene, anim, 0.0);
    let Some(i) = rest.objects.iter().position(|o| o.id == id) else { return false };
    let o = &rest.objects[i];
    let set = o.phys.clone().unwrap_or_default();
    let base = (*o.mesh).clone();
    if base.verts.is_empty() {
        return false;
    }
    let weights: Vec<f32> = base.groups.iter().find(|g| g.name == set.pin).map(|g| g.dense(base.verts.len())).unwrap_or_default();
    let shown = rest.effective_visible();
    let others: Vec<(usize, Shape)> = rest
        .objects
        .iter()
        .enumerate()
        .filter(|(k, o)| *k != i && shown[*k] && o.is_mesh() && matches!(role_of(o), Role::Solid | Role::Falls))
        .map(|(k, _)| (k, Shape::of(&rest, k)))
        .collect();
    let skinning = |frame: &BuildScene, world: &[Mat4]| -> Vec<Mat4> {
        let o = &frame.objects[i];
        let to_world = world[i];
        match (frame.skin_matrices(i, world), o.valid_skin()) {
            (Some(mats), Some(skin)) => (0..o.mesh.verts.len())
                .map(|v| {
                    let (mut sum, mut total) = (Mat4::ZERO, 0.0);
                    for k in 0..4 {
                        if skin.w[v][k] > 0.0 {
                            if let Some(m) = mats.get(skin.j[v][k] as usize) {
                                sum += *m * skin.w[v][k];
                                total += skin.w[v][k];
                            }
                        }
                    }
                    if total > 1e-6 { to_world * (sum * (1.0 / total)) } else { to_world }
                })
                .collect(),
            _ => vec![to_world; o.mesh.verts.len()],
        }
    };
    let start_world = rest.world_matrices();
    let start = skinning(&rest, &start_world);
    let shaped = |frame: &BuildScene| -> Vec<[f32; 3]> {
        let o = &frame.objects[i];
        let mut v = o.mesh.verts.clone();
        for key in o.active_morphs().filter(|k| !k.name.starts_with(SIM_SHAPE)) {
            for (p, (target, b)) in v.iter_mut().zip(key.verts.iter().zip(&o.mesh.verts)) {
                for c in 0..3 {
                    p[c] += key.weight * (target[c] - b[c]);
                }
            }
        }
        v
    };
    let rest_shape = shaped(&rest);
    let mut in_world = base.clone();
    for (v, p) in in_world.verts.iter_mut().enumerate() {
        *p = start[v].transform_point3(Vec3::from(rest_shape[v])).to_array();
    }
    let obstacles_at = |frame: &BuildScene| {
        let world = frame.world_matrices();
        sim::Obstacles::new(&others.iter().map(|(k, s)| s.placed(frame, *k, &world)).collect::<Vec<_>>())
    };
    let moving = scene.anims.iter().find(|a| a.id == anim).is_some_and(|a| !a.tracks.is_empty());
    let still = obstacles_at(&rest);
    let fabric = if set.role == Role::Soft { set.soft } else { set.fabric };
    let mut cancelled = false;
    let result = sim::run_cloth_driven(&in_world, &weights, &w.air(), &fabric, &still, frames, fps, &mut |f| {
        if !tick(f as f32 / frames as f32) {
            cancelled = true;
            return None;
        }
        if !moving {
            return Some(sim::Drive::default());
        }
        let frame = posed(scene, anim, f as f32 / fps);
        let world = frame.world_matrices();
        let mats = skinning(&frame, &world);
        let shape = shaped(&frame);
        let pins = weights
            .iter()
            .any(|w| *w > 0.0)
            .then(|| shape.iter().enumerate().map(|(v, p)| mats[v].transform_point3(Vec3::from(*p))).collect());
        Some(sim::Drive { obstacles: Some(obstacles_at(&frame)), pins })
    });
    if cancelled || result.len() < 2 {
        return false;
    }
    let every = w.every.clamp(1, 30) as usize;
    let mut picks: Vec<usize> = (every..result.len()).step_by(every).collect();
    if picks.last() != Some(&(result.len() - 1)) {
        picks.push(result.len() - 1);
    }
    let mut shapes = vec![];
    for &f in &picks {
        let frame = if moving { posed(scene, anim, f as f32 / fps) } else { rest.clone() };
        let world = frame.world_matrices();
        let mats = skinning(&frame, &world);
        let animated = shaped(&frame);
        let verts: Vec<[f32; 3]> = result[f]
            .iter()
            .enumerate()
            .map(|(v, p)| {
                let local = mats[v].inverse().transform_point3(Vec3::from(*p));
                let extra = Vec3::from(animated[v]) - Vec3::from(base.verts[v]);
                (local - extra).to_array()
            })
            .collect();
        shapes.push((f as f32 / fps, verts));
    }
    let prefix = format!("{SIM_SHAPE}{anim}.");
    let names: Vec<String> = (0..shapes.len()).map(|k| format!("{prefix}{:03}", k + 1)).collect();
    if let Some(o) = scene.obj_mut(id) {
        o.morphs.retain(|m| !m.name.starts_with(&prefix));
        for (name, (_, verts)) in names.iter().zip(&shapes) {
            o.morphs.push(Morph { name: name.clone(), weight: 0.0, verts: verts.clone() });
        }
        o.rev = model::next_gen();
    }
    if let Some(a) = scene.anims.iter_mut().find(|a| a.id == anim) {
        let track = a.tracks.entry(id).or_default();
        track.morph.retain(|n, _| !n.starts_with(&prefix));
        let key = |t: f32, v: f32| Key { t, v: [v, 0.0, 0.0], e: Ease::Linear, b: None };
        for k in 0..shapes.len() {
            let mut keys = vec![key(if k == 0 { 0.0 } else { shapes[k - 1].0 }, 0.0), key(shapes[k].0, 1.0)];
            if k + 1 < shapes.len() {
                keys.push(key(shapes[k + 1].0, 0.0));
            }
            track.morph.insert(names[k].clone(), keys);
        }
    }
    true
}

pub fn bake(scene: &mut BuildScene, chosen: Option<u32>, w: &World, tick: &dyn Fn(f32) -> bool) -> anyhow::Result<(u32, String)> {
    let falls = scene.objects.iter().filter(|o| role_of(o) == Role::Falls && o.is_mesh()).count();
    let bendy: Vec<ObjId> = scene.objects.iter().filter(|o| role_of(o).bends() && o.is_mesh()).map(|o| o.id).collect();
    if falls == 0 && bendy.is_empty() {
        return Err(anyhow::anyhow!("Give at least one object the role Falls, Cloth or Soft body"));
    }
    for id in &bendy {
        if scene.obj(*id).is_some_and(|o| o.mesh.verts.len() > 6000) {
            return Err(anyhow::anyhow!(
                "{} has more than 6000 vertices: simulate a simpler mesh and add Subdivision as a modifier",
                scene.obj(*id).map_or("", |o| o.name.as_str())
            ));
        }
    }
    let anim = clip_for(scene, chosen, w);
    clear_bake(scene, Some(anim));
    let parts = (usize::from(falls > 0) + bendy.len()) as f32;
    let mut done = 0.0;
    let mut told = vec![];
    if falls > 0 {
        let n = bake_rigid(scene, anim, w, &|p| tick(p / parts));
        told.push(format!("{n} rigid"));
        done += 1.0;
    }
    let mut soft = 0;
    for id in bendy {
        if bake_bendy(scene, anim, id, w, &|p| tick((done + p) / parts)) {
            soft += 1;
        }
        done += 1.0;
    }
    if soft > 0 {
        told.push(format!("{soft} cloth or soft"));
    }
    scene.touch();
    Ok((
        anim,
        format!(
            "Baked {} into the clip \"{}\"",
            told.join(" and "),
            scene.anims.iter().find(|a| a.id == anim).map_or("", |a| a.name.as_str())
        ),
    ))
}

pub fn keep_pose(scene: &mut BuildScene, anim: u32, time: f32) -> usize {
    let frame = posed(scene, anim, time);
    let mut kept = 0;
    let ids: Vec<(ObjId, Role)> =
        scene.objects.iter().map(|o| (o.id, role_of(o))).filter(|(_, r)| *r == Role::Falls || r.bends()).collect();
    for (id, role) in ids {
        let Some(f) = frame.obj(id) else { continue };
        if role == Role::Falls {
            let (pos, rot) = (f.pos, f.rot);
            if let Some(o) = scene.obj_mut(id) {
                o.pos = pos;
                o.rot = rot;
                kept += 1;
            }
            continue;
        }
        let verts: Vec<[f32; 3]> = {
            let mut v = f.mesh.verts.clone();
            for key in f.active_morphs() {
                for (p, (target, b)) in v.iter_mut().zip(key.verts.iter().zip(&f.mesh.verts)) {
                    for c in 0..3 {
                        p[c] += key.weight * (target[c] - b[c]);
                    }
                }
            }
            v
        };
        if let Some(o) = scene.obj_mut(id) {
            let moved: Vec<[f32; 3]> = verts.iter().zip(&o.mesh.verts).map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]]).collect();
            for m in o.morphs.iter_mut() {
                for (p, d) in m.verts.iter_mut().zip(&moved) {
                    for c in 0..3 {
                        p[c] += d[c];
                    }
                }
            }
            o.mesh_mut().verts = verts;
            kept += 1;
        }
    }
    clear_bake(scene, Some(anim));
    kept
}

fn tubes_from(lines: &emesh::EMesh, segments: usize, width: f32, material: Option<u32>) -> emesh::EMesh {
    let mut out = emesh::EMesh::default();
    for strand in lines.verts.chunks_exact(segments + 1) {
        let base = out.verts.len() as u32;
        let points: Vec<Vec3> = strand.iter().map(|p| Vec3::from(*p)).collect();
        let first = (points[1] - points[0]).normalize_or_zero();
        let side = if first == Vec3::ZERO { Vec3::X } else { first.any_orthonormal_vector() };
        for (s, p) in points.iter().enumerate() {
            let along = if s + 1 < points.len() { points[s + 1] - *p } else { *p - points[s - 1] }.normalize_or_zero();
            let a = (side - along * side.dot(along)).normalize_or_zero();
            let b = along.cross(a);
            let r = width * 0.5 * (1.0 - s as f32 / segments as f32 * 0.85);
            for k in 0..3 {
                let angle = k as f32 / 3.0 * std::f32::consts::TAU;
                out.verts.push((*p + (a * angle.cos() + b * angle.sin()) * r).to_array());
            }
        }
        for s in 0..segments as u32 {
            for k in 0..3u32 {
                let at = |ring: u32, k: u32| base + ring * 3 + k % 3;
                let mut f = Face::new(vec![at(s, k), at(s, k + 1), at(s + 1, k + 1), at(s + 1, k)], material);
                let (u0, u1, v0, v1) =
                    (k as f32 / 3.0, (k + 1) as f32 / 3.0, 1.0 - s as f32 / segments as f32, 1.0 - (s + 1) as f32 / segments as f32);
                f.uv = vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
                f.tx.auto = false;
                out.faces.push(f);
            }
        }
    }
    out
}

pub fn grow(scene: &mut BuildScene, from: &HairFrom, target: Option<ObjId>) -> anyhow::Result<ObjId> {
    let source =
        scene.obj(from.source).filter(|o| o.is_mesh() && !o.mesh.faces.is_empty()).context("The surface this grew from is gone")?;
    let mesh = source.mesh.clone();
    let skin = source.valid_skin().cloned();
    let name = format!("{} hair", source.name);
    let material = match target.and_then(|t| scene.obj(t)).and_then(|o| o.mesh.faces.first()).and_then(|f| f.m) {
        Some(m) => Some(m),
        None => Some(match scene.materials.iter().find(|m| m.name == "hair") {
            Some(m) => m.id,
            None => {
                let id = scene.new_material("hair", None);
                if let Some(m) = scene.mat_mut(id) {
                    m.color = [0.23, 0.14, 0.08];
                    m.roughness = 0.65;
                    m.double_sided = true;
                }
                id
            }
        }),
    };
    let faces: HashSet<usize> = from.faces.iter().map(|f| *f as usize).filter(|f| *f < mesh.faces.len()).collect();
    let density: Option<Vec<f32>> = mesh.groups.iter().find(|g: &&VGroup| g.name == from.density).map(|g| g.dense(mesh.verts.len()));
    let style = sim::Hair { cards: from.hair.cards && !from.tubes, ..from.hair };
    let mut made = sim::grow_hair(&mesh, &faces, density.as_deref(), &style, material);
    if from.tubes {
        made = tubes_from(&made, style.segments.clamp(1, 32) as usize, from.hair.width * 0.35, material);
    }
    if made.verts.is_empty() {
        return Err(anyhow::anyhow!("No hair grew: check the chosen faces and the density group"));
    }
    let weights = skin.map(|s| {
        let tree: Vec<Vec3> = mesh.verts.iter().map(|p| Vec3::from(*p)).collect();
        let near: Vec<usize> = {
            use rayon::prelude::*;
            made.verts
                .par_iter()
                .map(|p| {
                    let p = Vec3::from(*p);
                    (0..tree.len()).min_by(|a, b| tree[*a].distance_squared(p).total_cmp(&tree[*b].distance_squared(p))).unwrap_or(0)
                })
                .collect()
        };
        model::Skin {
            joints: s.joints.clone(),
            ibm: s.ibm.clone(),
            j: near.iter().map(|&v| s.j[v]).collect(),
            w: near.iter().map(|&v| s.w[v]).collect(),
        }
    });
    let id = match target.filter(|t| scene.obj(*t).is_some()) {
        Some(t) => t,
        None => {
            let id = scene.add_mesh_object(&name, Default::default());
            if let Some(o) = scene.obj_mut(id) {
                o.parent = Some(from.source);
            }
            id
        }
    };
    if let Some(o) = scene.obj_mut(id) {
        o.mesh = Arc::new(made);
        o.rev = model::next_gen();
        o.skin = weights;
        o.morphs.clear();
        let mut set = o.phys.take().map(|p| *p).unwrap_or_default();
        set.hair = Some(from.clone());
        o.phys = Some(Box::new(set));
    }
    scene.touch();
    Ok(id)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scatter {
    pub burst: sim::Burst,
    pub instance: Option<ObjId>,
    pub moving: bool,
    pub join: bool,
    pub align: bool,
}
impl Default for Scatter {
    fn default() -> Self {
        Scatter { burst: sim::Burst::default(), instance: None, moving: false, join: false, align: true }
    }
}

fn stood(normal: Vec3, align: bool, spin: f32) -> Quat {
    let up = if align { Quat::from_rotation_arc(Vec3::Y, normal.try_normalize().unwrap_or(Vec3::Y)) } else { Quat::IDENTITY };
    up * Quat::from_rotation_y(spin)
}

pub fn scatter(
    scene: &mut BuildScene,
    emitter: ObjId,
    set: &Scatter,
    w: &World,
    chosen: Option<u32>,
) -> anyhow::Result<(ObjId, Option<u32>, usize)> {
    let source =
        scene.obj(emitter).filter(|o| o.is_mesh() && !o.mesh.faces.is_empty()).context("Select the surface the particles come from")?;
    let thing_id = set.instance.filter(|i| *i != emitter).context("Choose the object to copy")?;
    let thing = scene.obj(thing_id).filter(|o| o.is_mesh() && !o.mesh.verts.is_empty()).context("The object to copy needs a mesh")?;
    let (shape, size, smooth) = (thing.mesh.clone(), Vec3::from(thing.scl), thing.smooth);
    let count = set.burst.count.clamp(1, if set.join { 2000 } else { 400 });
    if set.join && shape.faces.len() as u64 * u64::from(count) > 200_000 {
        return Err(anyhow::anyhow!("That joins into more than 200 000 faces: use fewer or a simpler object"));
    }
    let roots = sim::particle_roots(&source.mesh, count, set.burst.seed);
    if roots.is_empty() {
        return Err(anyhow::anyhow!("The surface has no area"));
    }
    let emitter_name = source.name.clone();
    let matrices = scene.world_matrices();
    let at = scene.objects.iter().position(|o| o.id == emitter).unwrap_or(0);
    let place =
        |m: Mat4, root: (Vec3, Vec3)| (m.transform_point3(root.0), m.inverse().transpose().transform_vector3(root.1).normalize_or_zero());
    let still: Vec<(Vec3, Quat, f32)> = roots
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (p, n) = place(matrices[at], *r);
            let spin = super::meshplus::noise(set.burst.seed, i as u32, 131) * std::f32::consts::TAU;
            (
                p,
                stood(n, set.align, spin),
                set.burst.size * (1.0 - super::meshplus::noise(set.burst.seed, i as u32, 137) * set.burst.size_random),
            )
        })
        .collect();
    if set.join {
        let mut all = emesh::EMesh::default();
        for (p, q, k) in &still {
            let mut copy = (*shape).clone();
            let m = Mat4::from_scale_rotation_translation(size * *k, *q, *p);
            for v in copy.verts.iter_mut() {
                *v = m.transform_point3(Vec3::from(*v)).to_array();
            }
            copy.seams.clear();
            copy.marks.clear();
            copy.groups.clear();
            copy.wires.clear();
            super::emesh::append_mesh(&mut all, &copy, &|p| p, false);
        }
        let id = scene.add_mesh_object(&format!("{emitter_name} scatter"), all);
        if let Some(o) = scene.obj_mut(id) {
            o.smooth = smooth;
            let mut p = Phys::default();
            p.particle = true;
            o.phys = Some(Box::new(p));
        }
        scene.touch();
        return Ok((id, None, still.len()));
    }
    let holder = scene.add_object(&format!("{emitter_name} particles"), ObjKind::Empty);
    if let Some(o) = scene.obj_mut(holder) {
        let mut p = Phys::default();
        p.particle = true;
        o.phys = Some(Box::new(p));
    }
    let anim = set.moving.then(|| clip_for(scene, chosen, w));
    let mut children = vec![];
    for (i, (p, q, k)) in still.iter().enumerate() {
        let id = scene.add_mesh_object(&format!("particle {}", i + 1), (*shape).clone());
        if let Some(o) = scene.obj_mut(id) {
            o.parent = Some(holder);
            o.pos = p.to_array();
            o.rot = euler_of(*q);
            o.scl = (size * *k).to_array();
            o.smooth = smooth;
        }
        scene.link_shape(thing_id, id);
        children.push(id);
    }
    if let Some(anim) = anim {
        let frames = w.frames();
        let fps = w.fps.max(1.0);
        let air = w.air();
        let born: Vec<f32> = (0..roots.len())
            .map(|i| if set.burst.emit_for <= 0.0 { 0.0 } else { i as f32 / roots.len() as f32 * set.burst.emit_for })
            .collect();
        let world_roots: Vec<(Vec3, Vec3)> = roots
            .iter()
            .zip(&born)
            .map(|(r, b)| {
                let frame = posed(scene, anim, *b);
                let i = frame.objects.iter().position(|o| o.id == emitter).unwrap_or(0);
                place(frame.world_matrices()[i], *r)
            })
            .collect();
        let mut keys: Vec<[Vec<Key>; 3]> = (0..roots.len()).map(|_| Default::default()).collect();
        for f in 0..=frames {
            let t = f as f32 / fps;
            for (i, piece) in sim::particles_at(&world_roots, &set.burst, &air, t).into_iter().enumerate() {
                let (at, turn, k) = match piece {
                    Some(p) => (p.at, p.turn * still[i].1, p.scale),
                    None => (
                        if t < born[i] { world_roots[i].0 } else { keys[i][0].last().map_or(world_roots[i].0, |k| Vec3::from(k.v)) },
                        still[i].1,
                        GONE,
                    ),
                };
                let step = |v: [f32; 3]| Key { t, v, e: Ease::Linear, b: None };
                keys[i][0].push(step(at.to_array()));
                keys[i][1].push(step(euler_of(turn)));
                keys[i][2].push(step((size * k).max(Vec3::splat(GONE)).to_array()));
            }
        }
        if let Some(a) = scene.anims.iter_mut().find(|a| a.id == anim) {
            for (id, [pos, rot, scl]) in children.iter().zip(keys) {
                let track = a.tracks.entry(*id).or_default();
                track.pos = thin_keys(&pos, false, 0.003);
                track.rot = thin_keys(&rot, true, 0.01);
                track.scl = thin_keys(&scl, false, 0.002);
            }
        }
    }
    scene.touch();
    Ok((holder, anim, children.len()))
}

struct Job {
    from: mpsc::Receiver<anyhow::Result<(BuildScene, u32, String)>>,
    share: Arc<AtomicU32>,
    sgen: u64,
}

#[derive(Default)]
pub struct PhysState {
    pub clip: Option<u32>,
    pub preview: Option<f32>,
    pub playing: bool,
    pub scatter: Scatter,
    pub hair: HairFrom,
    pub status: String,
    job: Option<Job>,
    cache: Option<(u32, u64, (u64, u64), Arc<BuildScene>)>,
}
impl PhysState {
    pub fn preview_scene(&mut self, scene: &BuildScene) -> Option<Arc<BuildScene>> {
        let (Some(time), Some(anim)) = (self.preview, self.clip) else {
            self.cache = None;
            return None;
        };
        if !scene.anims.iter().any(|a| a.id == anim) {
            self.preview = None;
            return None;
        }
        let key = (time.to_bits(), u64::from(anim), (scene.sgen, scene.xgen));
        if self.cache.as_ref().is_some_and(|c| c.0 == key.0 && c.1 == key.1 && c.2 == key.2) {
            return self.cache.as_ref().map(|c| c.3.clone());
        }
        let made = Arc::new(posed(scene, anim, time));
        self.cache = Some((key.0, u64::from(anim), key.2, made.clone()));
        Some(made)
    }
}

fn number(ui: &mut egui::Ui, label: &str, widget: crate::theme::kit::DragValue<'_>, tip: &str) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 18.0], egui::Label::new(label).truncate());
        let r = ui.add(widget);
        if tip.is_empty() { r.changed() } else { r.on_hover_text(tip).changed() }
    })
    .inner
}
fn vector(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3], speed: f64, tip: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([60.0, 18.0], egui::Label::new(label).truncate()).on_hover_text(tip);
        let mut shown = [v[0], -v[2], v[1]];
        for (k, axis) in ["x ", "y ", "z "].iter().enumerate() {
            changed |= ui.add(crate::theme::kit::DragValue::new(&mut shown[k]).speed(speed).prefix(*axis).max_decimals(2)).changed();
        }
        if changed {
            *v = [shown[0], shown[2], -shown[1]];
        }
    });
    changed
}

impl BuildTab {
    fn poll_bake(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        let Some(job) = &self.phys.job else { return };
        match job.from.try_recv() {
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Err(mpsc::TryRecvError::Disconnected) => {
                self.phys.status = "The bake stopped".into();
                self.phys.job = None;
            }
            Ok(result) => {
                let sgen = job.sgen;
                self.phys.job = None;
                match result {
                    Err(e) => self.phys.status = format!("{e:#}"),
                    Ok(_) if scene.sgen != sgen => {
                        self.phys.status = "The model changed while baking, so nothing was applied. Bake again".into()
                    }
                    Ok((baked, anim, told)) => {
                        scene.anims = baked.anims;
                        for o in baked.objects {
                            if role_of(&o).bends() {
                                if let Some(real) = scene.obj_mut(o.id) {
                                    real.morphs = o.morphs;
                                    real.rev = model::next_gen();
                                }
                            }
                        }
                        scene.touch();
                        self.phys.clip = Some(anim);
                        self.phys.preview = Some(0.0);
                        self.phys.playing = true;
                        self.phys.status = told;
                        self.commit(scene, "bake simulation");
                    }
                }
            }
        }
    }

    pub(super) fn physics_tick(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        self.poll_bake(ctx, scene);
        if !self.phys.playing {
            return;
        }
        let Some(length) = self.phys.clip.and_then(|id| scene.anims.iter().find(|a| a.id == id)).map(|a| a.length) else {
            self.phys.playing = false;
            return;
        };
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let t = self.phys.preview.unwrap_or(0.0) + dt;
        self.phys.preview = Some(if t > length { 0.0 } else { t });
        ctx.request_repaint();
    }

    pub(super) fn physics_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        egui::CollapsingHeader::new("Physics and simulation").id_salt("model_physics").show(ui, |ui| {
            self.physics_object(ui, scene);
            egui::CollapsingHeader::new("World and bake")
                .id_salt("phys_world")
                .default_open(true)
                .show(ui, |ui| self.physics_world(ui, scene));
            egui::CollapsingHeader::new("Hair").id_salt("phys_hair").show(ui, |ui| self.physics_hair(ui, scene));
            egui::CollapsingHeader::new("Particles and scatter").id_salt("phys_scatter").show(ui, |ui| self.physics_scatter(ui, scene));
            if !self.phys.status.is_empty() {
                ui.small(&self.phys.status);
            }
        });
    }

    fn physics_object(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            ui.small("Select a mesh to give it a role");
            return;
        };
        let Some(o) = scene.obj(id) else { return };
        let mut set = o.phys.as_deref().cloned().unwrap_or_default();
        let before = set.clone();
        let groups: Vec<String> = o.mesh.groups.iter().filter(|g| !g.name.starts_with('.')).map(|g| g.name.clone()).collect();
        let mut done = false;
        ui.horizontal_wrapped(|ui| {
            for (r, label, tip) in Role::ALL {
                if crate::theme::kit::selectable_label(ui, set.role == r, label).on_hover_text(tip).clicked() {
                    set.role = r;
                    done = true;
                }
            }
        });
        match set.role {
            Role::Off => {}
            Role::Falls | Role::Solid => {
                done |= crate::theme::kit::checkbox(ui, &mut set.round, "Rolls like a ball").changed();
                number(
                    ui,
                    "Bounce",
                    crate::theme::kit::DragValue::new(&mut set.bounce).range(0.0..=1.0).speed(0.005),
                    "0 lands dead, 1 bounces back as high",
                );
                number(
                    ui,
                    "Friction",
                    crate::theme::kit::DragValue::new(&mut set.friction).range(0.0..=2.0).speed(0.005),
                    "How much it grips",
                );
                if set.role == Role::Falls {
                    number(
                        ui,
                        "Weight",
                        crate::theme::kit::DragValue::new(&mut set.weight).range(0.001..=1000.0).speed(0.02).prefix("× "),
                        "Compared with its size",
                    );
                    vector(ui, "Throw", &mut set.throw, 0.05, "Speed it starts with, metres per second");
                    vector(ui, "Spin", &mut set.spin, 2.0, "Turning speed it starts with, degrees per second");
                }
            }
            Role::Cloth | Role::Soft => {
                let soft = set.role == Role::Soft;
                if !soft {
                    ui.horizontal_wrapped(|ui| {
                        for (label, stiffness, bend, damping) in [
                            ("Cotton", 0.9, 0.2, 0.02),
                            ("Silk", 0.8, 0.04, 0.01),
                            ("Denim", 1.0, 0.55, 0.04),
                            ("Leather", 1.0, 0.8, 0.08),
                            ("Rubber", 0.45, 0.3, 0.03),
                        ] {
                            if crate::theme::btn_any(ui, label).clicked() {
                                set.fabric.stiffness = stiffness;
                                set.fabric.bend = bend;
                                set.fabric.damping = damping;
                                done = true;
                            }
                        }
                    });
                }
                let f = if soft { &mut set.soft } else { &mut set.fabric };
                number(
                    ui,
                    "Stiffness",
                    crate::theme::kit::DragValue::new(&mut f.stiffness).range(0.05..=1.0).speed(0.004),
                    "How much it resists stretching",
                );
                number(
                    ui,
                    "Bending",
                    crate::theme::kit::DragValue::new(&mut f.bend).range(0.0..=1.0).speed(0.004),
                    "How much it resists folding",
                );
                if soft {
                    number(
                        ui,
                        "Keeps shape",
                        crate::theme::kit::DragValue::new(&mut f.shape).range(0.0..=1.0).speed(0.004),
                        "How strongly it springs back",
                    );
                    number(
                        ui,
                        "Air inside",
                        crate::theme::kit::DragValue::new(&mut f.pressure).range(0.0..=3.0).speed(0.01),
                        "1 keeps its volume, more inflates it, 0 none",
                    );
                } else {
                    number(
                        ui,
                        "Inflate",
                        crate::theme::kit::DragValue::new(&mut f.pressure).range(0.0..=3.0).speed(0.01),
                        "For closed shapes: pillows and balloons. 0 off",
                    );
                }
                number(
                    ui,
                    "Damping",
                    crate::theme::kit::DragValue::new(&mut f.damping).range(0.0..=0.5).speed(0.002),
                    "How quickly movement dies out",
                );
                number(
                    ui,
                    "Thickness",
                    crate::theme::kit::DragValue::new(&mut f.thickness).range(0.001..=0.5).speed(0.002).suffix(" m"),
                    "Gap kept from solid things",
                );
                number(
                    ui,
                    "Grip",
                    crate::theme::kit::DragValue::new(&mut f.friction).range(0.0..=1.0).speed(0.005),
                    "How much it clings to what it touches",
                );
                number(
                    ui,
                    "Quality",
                    crate::theme::kit::DragValue::new(&mut f.substeps).range(1..=64).speed(0.1).suffix(" steps"),
                    "More steps, stiffer and slower",
                );
                ui.horizontal(|ui| {
                    ui.add_sized([110.0, 18.0], egui::Label::new("Pinned group"));
                    crate::theme::kit::ComboBox::from_id_salt("phys_pin")
                        .selected_text(if set.pin.is_empty() { "None" } else { &set.pin })
                        .show_ui(ui, |ui| {
                            if crate::theme::kit::selectable_label(ui, set.pin.is_empty(), "None").clicked() {
                                set.pin.clear();
                                done = true;
                            }
                            for g in &groups {
                                if crate::theme::kit::selectable_label(ui, &set.pin == g, g).clicked() {
                                    set.pin = g.clone();
                                    done = true;
                                }
                            }
                        });
                });
                if self.sel.mode != Mode::Object
                    && crate::theme::btn(ui, "Pin the selected vertices")
                        .on_hover_text("Makes a vertex group called pin and uses it")
                        .clicked()
                {
                    let verts = scene.obj(id).map(|o| self.sel.sel_verts(&o.mesh)).unwrap_or_default();
                    if verts.is_empty() {
                        self.phys.status = "Select the vertices to hold first".into();
                    } else if let Some(o) = scene.obj_mut(id) {
                        let m = o.mesh_mut();
                        m.groups.retain(|g| g.name != "pin");
                        let mut w: Vec<(u32, f32)> = verts.iter().map(|v| (*v, 1.0)).collect();
                        w.sort_by_key(|x| x.0);
                        m.groups.push(VGroup { name: "pin".into(), w });
                        set.pin = "pin".into();
                        done = true;
                    }
                }
            }
        }
        if set != before {
            if let Some(o) = scene.obj_mut(id) {
                o.phys = (set != Phys::default()).then(|| Box::new(set.clone()));
            }
            if self.sel.objs.len() > 1 && set.role != before.role {
                for other in self.sel.objs.clone() {
                    if other != id {
                        if let Some(o) = scene.obj_mut(other).filter(|o| o.is_mesh()) {
                            let mut p = o.phys.as_deref().cloned().unwrap_or_default();
                            p.role = set.role;
                            o.phys = Some(Box::new(p));
                        }
                    }
                }
            }
            scene.touch();
        }
        let released = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input();
        if done {
            self.commit(scene, "physics settings");
            self.phys_dirty = false;
        } else if set != before {
            self.phys_dirty = true;
        } else if self.phys_dirty && released {
            self.phys_dirty = false;
            self.commit(scene, "physics settings");
        }
    }

    fn physics_world(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let mut w = scene.sim_world;
        let before = w;
        vector(ui, "Gravity", &mut w.gravity, 0.05, "Metres per second squared");
        vector(ui, "Wind", &mut w.wind, 0.05, "Pushes cloth and falling things");
        ui.horizontal(|ui| {
            crate::theme::kit::checkbox(ui, &mut w.floor, "Ground");
            if w.floor {
                ui.add(crate::theme::kit::DragValue::new(&mut w.floor_height).speed(0.01).prefix("at ").suffix(" m"));
            }
        });
        number(
            ui,
            "Length",
            crate::theme::kit::DragValue::new(&mut w.seconds).range(0.1..=30.0).speed(0.05).suffix(" s"),
            "How long to simulate",
        );
        number(ui, "Frames per second", crate::theme::kit::DragValue::new(&mut w.fps).range(10.0..=60.0).speed(0.2), "");
        number(
            ui,
            "Cloth keyframe every",
            crate::theme::kit::DragValue::new(&mut w.every).range(1..=10).speed(0.05).suffix(" frames"),
            "Fewer shape keys make a smaller file",
        );
        if w != before {
            scene.sim_world = w;
            scene.touch();
        }
        let name = self
            .phys
            .clip
            .and_then(|id| scene.anims.iter().find(|a| a.id == id))
            .map_or("simulation (new or reused)".to_string(), |a| a.name.clone());
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 18.0], egui::Label::new("Into clip"))
                .on_hover_text("Animation already in the clip drives solid things and pinned cloth");
            crate::theme::kit::ComboBox::from_id_salt("phys_clip").selected_text(name).show_ui(ui, |ui| {
                if crate::theme::kit::selectable_label(ui, self.phys.clip.is_none(), "simulation (new or reused)").clicked() {
                    self.phys.clip = None;
                    self.phys.preview = None;
                }
                for a in &scene.anims {
                    if crate::theme::kit::selectable_label(ui, self.phys.clip == Some(a.id), &a.name).clicked() {
                        self.phys.clip = Some(a.id);
                    }
                }
            });
        });
        if let Some(job) = &self.phys.job {
            ui.add(crate::theme::look::progress(job.share.load(Ordering::Relaxed) as f32 / 1000.0).show_percentage());
            if crate::theme::btn(ui, "Stop").clicked() {
                self.phys.job = None;
                self.phys.status = "Stopped".into();
            }
            return;
        }
        ui.horizontal(|ui| {
            if crate::theme::primary_button(ui, "play", "Bake", "Simulates every object with a role and writes the result into the clip")
                .clicked()
            {
                let (send, from) = mpsc::channel();
                let share = Arc::new(AtomicU32::new(0));
                let told = share.clone();
                let mut copy = scene.clone();
                let world = scene.sim_world;
                let chosen = self.phys.clip;
                std::thread::spawn(move || {
                    let alive = std::cell::Cell::new(true);
                    let result = bake(&mut copy, chosen, &world, &|p| {
                        told.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
                        if Arc::strong_count(&told) < 2 {
                            alive.set(false);
                        }
                        alive.get()
                    });
                    if alive.get() {
                        let _ = send.send(result.map(|(anim, text)| (copy, anim, text)));
                    }
                });
                self.phys.preview = None;
                self.phys.playing = false;
                self.phys.job = Some(Job { from, share, sgen: scene.sgen });
                self.phys.status.clear();
            }
            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove bake").color(crate::theme::DANGER))
                .on_hover_text("Takes the simulated movement out of the clip")
                .clicked()
            {
                let n = clear_bake(scene, self.phys.clip);
                self.phys.preview = None;
                self.phys.playing = false;
                self.phys.status = if n == 0 { "There was no bake to remove".into() } else { "Removed the bake".into() };
                if n > 0 {
                    self.commit(scene, "remove bake");
                }
            }
        });
        if let Some(a) = self.phys.clip.and_then(|id| scene.anims.iter().find(|a| a.id == id)) {
            let (length, anim) = (a.length, a.id);
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, if self.phys.playing { "Pause" } else { "Play" }).clicked() {
                    self.phys.playing = !self.phys.playing;
                    if self.phys.preview.is_none() {
                        self.phys.preview = Some(0.0);
                    }
                }
                let mut t = self.phys.preview.unwrap_or(0.0);
                if ui.add(crate::theme::kit::Slider::new(&mut t, 0.0..=length).suffix(" s").max_decimals(2)).changed() {
                    self.phys.preview = Some(t);
                    self.phys.playing = false;
                }
            });
            if let Some(t) = self.phys.preview {
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Stop preview").clicked() {
                        self.phys.preview = None;
                        self.phys.playing = false;
                    }
                    if crate::theme::btn_any(ui, "Keep this frame")
                        .on_hover_text("Makes the shown frame the real shape and position, then removes the bake. Good for draping")
                        .clicked()
                    {
                        let n = keep_pose(scene, anim, t);
                        self.phys.preview = None;
                        self.phys.playing = false;
                        self.phys.status = format!("Kept the shape of {n} objects");
                        self.commit(scene, "keep simulated shape");
                    }
                });
            }
        }
    }

    fn physics_hair(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            ui.small("Select the surface to grow hair on, or hair to restyle");
            return;
        };
        let Some(o) = scene.obj(id) else { return };
        let existing = o.phys.as_ref().and_then(|p| p.hair.clone());
        let mut from = existing.clone().unwrap_or_else(|| HairFrom { source: id, faces: vec![], ..self.phys.hair.clone() });
        let source = scene.obj(from.source);
        let groups: Vec<String> =
            source.map(|o| o.mesh.groups.iter().filter(|g| !g.name.starts_with('.')).map(|g| g.name.clone()).collect()).unwrap_or_default();
        let before = from.clone();
        ui.horizontal(|ui| {
            if crate::theme::kit::selectable_label(ui, from.hair.cards && !from.tubes, "Cards")
                .on_hover_text("Flat strips, the game-ready way")
                .clicked()
            {
                from.hair.cards = true;
                from.tubes = false;
            }
            if crate::theme::kit::selectable_label(ui, from.tubes, "Strands").on_hover_text("Thin round tubes").clicked() {
                from.hair.cards = false;
                from.tubes = true;
            }
            if crate::theme::kit::selectable_label(ui, !from.hair.cards && !from.tubes, "Guide lines")
                .on_hover_text("Loose edges you can edit, then turn into curves")
                .clicked()
            {
                from.hair.cards = false;
                from.tubes = false;
            }
        });
        let h = &mut from.hair;
        number(ui, "Count", crate::theme::kit::DragValue::new(&mut h.count).range(1..=20000).speed(2.0), "");
        number(ui, "Length", crate::theme::kit::DragValue::new(&mut h.length).range(0.001..=20.0).speed(0.002).suffix(" m"), "");
        number(
            ui,
            "Width",
            crate::theme::kit::DragValue::new(&mut h.width).range(0.0005..=2.0).speed(0.0005).suffix(" m"),
            "At the root. Tips are thinner",
        );
        number(ui, "Segments", crate::theme::kit::DragValue::new(&mut h.segments).range(1..=32).speed(0.1), "");
        number(
            ui,
            "Droop",
            crate::theme::kit::DragValue::new(&mut h.droop).range(0.0..=3.0).speed(0.005),
            "How much gravity pulls it down",
        );
        number(ui, "Clump", crate::theme::kit::DragValue::new(&mut h.clump).range(0.0..=1.0).speed(0.005), "Pulls tips into locks");
        number(ui, "Curl", crate::theme::kit::DragValue::new(&mut h.curl).range(0.0..=2.0).speed(0.005), "");
        if h.curl > 0.0 {
            number(ui, "Curl turns", crate::theme::kit::DragValue::new(&mut h.curl_turns).range(0.1..=12.0).speed(0.02), "");
        }
        number(
            ui,
            "Frizz",
            crate::theme::kit::DragValue::new(&mut h.random).range(0.0..=1.5).speed(0.005),
            "Randomness in direction and length",
        );
        number(ui, "Seed", crate::theme::kit::DragValue::new(&mut h.seed).speed(0.1), "");
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 18.0], egui::Label::new("Density group"))
                .on_hover_text("Paint a vertex group to say where hair grows and how thickly");
            crate::theme::kit::ComboBox::from_id_salt("hair_density")
                .selected_text(if from.density.is_empty() { "Even" } else { &from.density })
                .show_ui(ui, |ui| {
                    if crate::theme::kit::selectable_label(ui, from.density.is_empty(), "Even").clicked() {
                        from.density.clear();
                    }
                    for g in &groups {
                        if crate::theme::kit::selectable_label(ui, &from.density == g, g).clicked() {
                            from.density = g.clone();
                        }
                    }
                });
        });
        self.phys.hair = HairFrom { source: 0, faces: vec![], density: String::new(), ..from.clone() };
        if existing.is_some() {
            if from != before {
                match grow(scene, &from, Some(id)) {
                    Ok(_) => self.hair_dirty = true,
                    Err(e) => self.phys.status = format!("{e:#}"),
                }
            }
            if self.hair_dirty && !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
                self.hair_dirty = false;
                self.commit(scene, "restyle hair");
            }
        } else {
            let edit = self.sel.mode == Mode::Face && !self.sel.faces.is_empty();
            if crate::theme::btn_any(ui, if edit { "Grow on the selected faces" } else { "Grow hair" }).clicked() {
                if edit {
                    from.faces = self.sel.faces.iter().map(|f| *f as u32).collect();
                    from.faces.sort_unstable();
                }
                match grow(scene, &from, None) {
                    Ok(new) => {
                        self.set_mode(scene, Mode::Object);
                        self.sel.objs = vec![new];
                        self.sel.rev = model::next_gen();
                        self.commit(scene, "grow hair");
                    }
                    Err(e) => self.phys.status = format!("{e:#}"),
                }
            }
        }
    }

    fn physics_scatter(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            ui.small("Select the surface the copies come from");
            return;
        };
        let choices: Vec<(ObjId, String)> = scene
            .objects
            .iter()
            .filter(|o| o.is_mesh() && o.id != id && !o.mesh.verts.is_empty() && o.instanced_from.is_none())
            .map(|o| (o.id, o.name.clone()))
            .collect();
        if choices.is_empty() {
            ui.small("Add a second object to copy: a leaf, a rock, a spark");
            return;
        }
        let set = &mut self.phys.scatter;
        let chosen = set.instance.and_then(|i| choices.iter().find(|c| c.0 == i)).map_or("Choose…", |c| c.1.as_str());
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 18.0], egui::Label::new("Copy this"));
            crate::theme::kit::ComboBox::from_id_salt("scatter_thing").selected_text(chosen).show_ui(ui, |ui| {
                for (i, n) in &choices {
                    if crate::theme::kit::selectable_label(ui, set.instance == Some(*i), n).clicked() {
                        set.instance = Some(*i);
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            if crate::theme::kit::selectable_label(ui, !set.moving, "Scattered still").clicked() {
                set.moving = false;
            }
            if crate::theme::kit::selectable_label(ui, set.moving, "Flying particles")
                .on_hover_text("Baked into the clip chosen under World and bake")
                .clicked()
            {
                set.moving = true;
                set.join = false;
            }
        });
        number(
            ui,
            "Count",
            crate::theme::kit::DragValue::new(&mut set.burst.count).range(1..=2000).speed(1.0),
            "Separate copies stop at 400; joined at 2000",
        );
        number(
            ui,
            "Size",
            crate::theme::kit::DragValue::new(&mut set.burst.size).range(0.001..=100.0).speed(0.005).prefix("× "),
            "Compared with the object being copied",
        );
        number(ui, "Size variety", crate::theme::kit::DragValue::new(&mut set.burst.size_random).range(0.0..=1.0).speed(0.005), "");
        crate::theme::kit::checkbox(ui, &mut set.align, "Stand on the surface");
        if set.moving {
            let b = &mut set.burst;
            number(
                ui,
                "Speed",
                crate::theme::kit::DragValue::new(&mut b.speed).range(0.0..=100.0).speed(0.02).suffix(" m/s"),
                "Along the surface normal",
            );
            number(ui, "Spread", crate::theme::kit::DragValue::new(&mut b.spread).range(0.0..=2.0).speed(0.005), "");
            number(
                ui,
                "Lifetime",
                crate::theme::kit::DragValue::new(&mut b.life).range(0.0..=60.0).speed(0.02).suffix(" s"),
                "0 lives for ever",
            );
            number(
                ui,
                "Emit over",
                crate::theme::kit::DragValue::new(&mut b.emit_for).range(0.0..=60.0).speed(0.02).suffix(" s"),
                "0 is a single burst",
            );
            number(ui, "Tumble", crate::theme::kit::DragValue::new(&mut b.tumble).range(0.0..=2000.0).speed(2.0).suffix(" °/s"), "");
            crate::theme::kit::checkbox(ui, &mut b.shrink, "Shrink away at the end");
        } else {
            crate::theme::kit::checkbox(ui, &mut set.join, "Join into one mesh")
                .on_hover_text("One object, one draw call. Separate copies stay linked to the original shape");
        }
        number(ui, "Seed", crate::theme::kit::DragValue::new(&mut set.burst.seed).speed(0.1), "");
        if ui
            .add_enabled(set.instance.is_some(), crate::theme::kit::Button::new("Make"))
            .on_disabled_hover_text("Choose the object to copy")
            .clicked()
        {
            let set = *set;
            let world = scene.sim_world;
            match scatter(scene, id, &set, &world, self.phys.clip) {
                Ok((made, anim, n)) => {
                    if anim.is_some() {
                        self.phys.clip = anim;
                        self.phys.preview = Some(0.0);
                        self.phys.playing = true;
                    }
                    self.set_mode(scene, Mode::Object);
                    self.sel.objs = vec![made];
                    self.sel.rev = model::next_gen();
                    self.phys.status = format!("Made {n} copies");
                    self.commit(scene, "scatter");
                }
                Err(e) => self.phys.status = format!("{e:#}"),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/physics/tests.rs"]
mod tests;
