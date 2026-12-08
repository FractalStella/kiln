use super::clip::*;
use crate::gfx::scene3d::model::{BuildScene, ObjId};
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip {
    pub clip: u32,
    pub start: f32,
    pub speed: f32,
    pub repeat: f32,
    pub weight: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub additive: bool,
    pub muted: bool,
    pub hold: bool,
}
impl Default for Strip {
    fn default() -> Self {
        Strip {
            clip: 0,
            start: 0.0,
            speed: 1.0,
            repeat: 1.0,
            weight: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            additive: false,
            muted: false,
            hold: false,
        }
    }
}

impl Strip {
    pub fn length(&self, source: &Anim) -> f32 {
        source.length * self.repeat.max(0.01) / self.speed.max(0.01)
    }
    pub fn at(&self, source: &Anim, t: f32) -> Option<(f32, f32)> {
        if self.muted {
            return None;
        }
        let long = self.length(source);
        let mut into = t - self.start;
        if into < -1e-5 {
            return None;
        }
        if into > long + 1e-5 {
            if !self.hold {
                return None;
            }
            into = long;
        }
        let run = into.clamp(0.0, long) * self.speed.max(0.01);
        let local = if run >= source.length * self.repeat.max(0.01) - 1e-5 {
            let rest = (source.length * self.repeat) % source.length.max(1e-5);
            if rest < 1e-4 { source.length } else { rest }
        } else if source.length > 1e-5 {
            run % source.length
        } else {
            0.0
        };
        let mut fade = 1.0f32;
        if self.fade_in > 1e-5 {
            fade = fade.min(into / self.fade_in);
        }
        if self.fade_out > 1e-5 && !self.hold {
            fade = fade.min((long - into) / self.fade_out);
        }
        Some((local, (self.weight * fade).clamp(0.0, 1.0)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub t: f32,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Value {
    pub pos: Option<[f32; 3]>,
    pub rot: Option<[f32; 3]>,
    pub scl: Option<[f32; 3]>,
    pub morph: BTreeMap<String, f32>,
}

pub fn uses(scene: &BuildScene, clip: u32, target: u32, depth: u32) -> bool {
    if clip == target {
        return true;
    }
    if depth > 6 {
        return true;
    }
    scene.anims.iter().find(|a| a.id == clip).is_some_and(|a| a.strips.iter().any(|s| uses(scene, s.clip, target, depth + 1)))
}

pub fn layered(scene: &BuildScene, anim: &Anim, t: f32, depth: u32) -> HashMap<ObjId, Value> {
    let mut out: HashMap<ObjId, Value> = HashMap::new();
    if depth > 4 {
        return out;
    }
    for strip in &anim.strips {
        let Some(source) = scene.anims.iter().find(|a| a.id == strip.clip && a.id != anim.id) else { continue };
        let Some((local, weight)) = strip.at(source, t) else { continue };
        if weight <= 0.0 {
            continue;
        }
        let now = sampled(scene, source, local, depth + 1);
        let first = if strip.additive { sampled(scene, source, 0.0, depth + 1) } else { HashMap::new() };
        for (id, value) in now {
            let Some(o) = scene.obj(id) else { continue };
            let slot = out.entry(id).or_default();
            let base = first.get(&id);
            let blend3 = |had: Option<[f32; 3]>, rest: [f32; 3], to: [f32; 3], from: Option<[f32; 3]>, mode: u8| -> [f32; 3] {
                let had = had.unwrap_or(rest);
                if strip.additive {
                    let from = from.unwrap_or(to);
                    match mode {
                        1 => {
                            let delta = quat_of(from).inverse() * quat_of(to);
                            euler_of((quat_of(had) * Quat::IDENTITY.slerp(delta, weight)).normalize())
                        }
                        2 => {
                            (Vec3::from(had) * Vec3::ONE.lerp(Vec3::from(to) / Vec3::from(from).max(Vec3::splat(1e-4)), weight)).to_array()
                        }
                        _ => (Vec3::from(had) + (Vec3::from(to) - Vec3::from(from)) * weight).to_array(),
                    }
                } else if weight >= 1.0 {
                    to
                } else if mode == 1 {
                    euler_of(quat_of(had).slerp(quat_of(to), weight))
                } else {
                    Vec3::from(had).lerp(Vec3::from(to), weight).to_array()
                }
            };
            if let Some(v) = value.pos {
                slot.pos = Some(blend3(slot.pos, o.pos, v, base.and_then(|b| b.pos), 0));
            }
            if let Some(v) = value.rot {
                slot.rot = Some(blend3(slot.rot, o.rot, v, base.and_then(|b| b.rot), 1));
            }
            if let Some(v) = value.scl {
                slot.scl = Some(blend3(slot.scl, o.scl, v, base.and_then(|b| b.scl), 2));
            }
            for (name, v) in value.morph {
                let had =
                    slot.morph.get(&name).copied().unwrap_or_else(|| o.morphs.iter().find(|m| m.name == name).map_or(0.0, |m| m.weight));
                let from = base.and_then(|b| b.morph.get(&name)).copied().unwrap_or(v);
                slot.morph.insert(name, if strip.additive { had + (v - from) * weight } else { had + (v - had) * weight });
            }
        }
    }
    out
}

pub fn sampled(scene: &BuildScene, anim: &Anim, t: f32, depth: u32) -> HashMap<ObjId, Value> {
    let mut out = layered(scene, anim, t, depth);
    for (&id, track) in &anim.tracks {
        let s = track.sample(t);
        let slot = out.entry(id).or_default();
        if s.pos.is_some() {
            slot.pos = s.pos;
        }
        if s.rot.is_some() {
            slot.rot = s.rot;
        }
        if s.scl.is_some() {
            slot.scl = s.scl;
        }
        for (name, w) in s.morph {
            slot.morph.insert(name, w);
        }
    }
    out
}

pub fn strip_targets(scene: &BuildScene) -> Vec<ObjId> {
    fn walk(scene: &BuildScene, anim: &Anim, depth: u32, out: &mut Vec<ObjId>) {
        if depth > 4 {
            return;
        }
        for s in &anim.strips {
            if let Some(a) = scene.anims.iter().find(|a| a.id == s.clip) {
                out.extend(a.tracks.keys().copied());
                walk(scene, a, depth + 1, out);
            }
        }
    }
    let mut out = vec![];
    for a in &scene.anims {
        walk(scene, a, 0, &mut out);
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Pos(u8),
    Rot(u8),
    Scl(u8),
    Morph(String),
}
impl Slot {
    pub fn label(&self) -> String {
        let a = |k: &u8| ["X", "Y", "Z"][(*k as usize).min(2)];
        match self {
            Slot::Pos(k) => format!("position {}", a(k)),
            Slot::Rot(k) => format!("rotation {}", a(k)),
            Slot::Scl(k) => format!("scale {}", a(k)),
            Slot::Morph(n) => format!("shape {n}"),
        }
    }
    pub fn read(&self, scene: &BuildScene, id: ObjId) -> Option<f32> {
        let o = scene.obj(id)?;
        Some(match self {
            Slot::Pos(k) => o.pos[(*k as usize).min(2)],
            Slot::Rot(k) => o.rot[(*k as usize).min(2)].to_degrees(),
            Slot::Scl(k) => o.scl[(*k as usize).min(2)],
            Slot::Morph(n) => o.morphs.iter().find(|m| &m.name == n)?.weight,
        })
    }
    pub fn write(&self, scene: &mut BuildScene, id: ObjId, v: f32) -> bool {
        let Some(old) = self.read(scene, id) else { return false };
        if (old - v).abs() < 1e-5 || !v.is_finite() {
            return false;
        }
        let Some(o) = scene.obj_mut(id) else { return false };
        match self {
            Slot::Pos(k) => o.pos[(*k as usize).min(2)] = v,
            Slot::Rot(k) => o.rot[(*k as usize).min(2)] = v.to_radians(),
            Slot::Scl(k) => o.scl[(*k as usize).min(2)] = v,
            Slot::Morph(n) => {
                if let Some(m) = o.morphs.iter_mut().find(|m| &m.name == n) {
                    m.weight = v;
                }
            }
        }
        true
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub target: ObjId,
    pub slot: Slot,
    pub source: ObjId,
    pub from: Slot,
    pub formula: String,
    pub on: bool,
}

pub fn formula(text: &str, x: f32) -> Option<f32> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.is_empty() || chars.len() > 400 {
        return None;
    }
    let mut at = 0;
    let v = sum(&chars, &mut at, f64::from(x), 0)?;
    (at == chars.len() && v.is_finite()).then_some(v as f32)
}
fn sum(s: &[char], at: &mut usize, x: f64, depth: u32) -> Option<f64> {
    let mut v = product(s, at, x, depth)?;
    while let Some(&op) = s.get(*at).filter(|c| matches!(c, '+' | '-')) {
        *at += 1;
        let n = product(s, at, x, depth)?;
        if op == '+' {
            v += n;
        } else {
            v -= n;
        }
    }
    Some(v)
}
fn product(s: &[char], at: &mut usize, x: f64, depth: u32) -> Option<f64> {
    let mut v = power(s, at, x, depth)?;
    while let Some(&op) = s.get(*at).filter(|c| matches!(c, '*' | '/' | '%')) {
        *at += 1;
        let n = power(s, at, x, depth)?;
        v = match op {
            '*' => v * n,
            '/' => v / n,
            _ => v.rem_euclid(n),
        };
    }
    Some(v)
}
fn power(s: &[char], at: &mut usize, x: f64, depth: u32) -> Option<f64> {
    let v = atom(s, at, x, depth)?;
    if s.get(*at) == Some(&'^') {
        *at += 1;
        return Some(v.powf(power(s, at, x, depth + 1)?));
    }
    Some(v)
}
fn atom(s: &[char], at: &mut usize, x: f64, depth: u32) -> Option<f64> {
    if depth > 32 {
        return None;
    }
    match *s.get(*at)? {
        '-' => {
            *at += 1;
            Some(-power(s, at, x, depth + 1)?)
        }
        '+' => {
            *at += 1;
            power(s, at, x, depth + 1)
        }
        '(' => {
            *at += 1;
            let v = sum(s, at, x, depth + 1)?;
            if s.get(*at) != Some(&')') {
                return None;
            }
            *at += 1;
            Some(v)
        }
        c if c.is_ascii_alphabetic() => {
            let start = *at;
            while s.get(*at).is_some_and(|c| c.is_ascii_alphanumeric()) {
                *at += 1;
            }
            let word: String = s[start..*at].iter().collect();
            if word == "x" {
                return Some(x);
            }
            if word == "pi" {
                return Some(std::f64::consts::PI);
            }
            if s.get(*at) != Some(&'(') {
                return None;
            }
            *at += 1;
            let mut args = vec![sum(s, at, x, depth + 1)?];
            while s.get(*at) == Some(&',') {
                *at += 1;
                args.push(sum(s, at, x, depth + 1)?);
            }
            if s.get(*at) != Some(&')') {
                return None;
            }
            *at += 1;
            Some(match (word.as_str(), args.as_slice()) {
                ("sin", [a]) => a.to_radians().sin(),
                ("cos", [a]) => a.to_radians().cos(),
                ("tan", [a]) => a.to_radians().tan(),
                ("abs", [a]) => a.abs(),
                ("sqrt", [a]) => a.max(0.0).sqrt(),
                ("floor", [a]) => a.floor(),
                ("round", [a]) => a.round(),
                ("sign", [a]) => {
                    if *a == 0.0 {
                        0.0
                    } else {
                        a.signum()
                    }
                }
                ("min", [a, b]) => a.min(*b),
                ("max", [a, b]) => a.max(*b),
                ("clamp", [a, lo, hi]) => a.clamp(lo.min(*hi), hi.max(*lo)),
                ("map", [a, from, to, low, high]) => {
                    let u = if (to - from).abs() < 1e-12 { 0.0 } else { ((a - from) / (to - from)).clamp(0.0, 1.0) };
                    low + (high - low) * u
                }
                _ => return None,
            })
        }
        _ => {
            let start = *at;
            while s.get(*at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                *at += 1;
            }
            s[start..*at].iter().collect::<String>().parse().ok()
        }
    }
}

pub fn drive(scene: &mut BuildScene) -> bool {
    if scene.drivers.is_empty() {
        return false;
    }
    let list = scene.drivers.clone();
    let mut moved = false;
    for _ in 0..3 {
        let mut again = false;
        for d in list.iter().filter(|d| d.on) {
            if d.source == d.target && d.slot == d.from {
                continue;
            }
            let Some(x) = d.from.read(scene, d.source) else { continue };
            let Some(v) = formula(&d.formula, x) else { continue };
            if d.slot.write(scene, d.target, v) {
                again = true;
                moved = true;
            }
        }
        if !again {
            break;
        }
    }
    moved
}

pub fn motion_path(scene: &BuildScene, anim: &Anim, id: ObjId, tip: bool) -> (Vec<Vec3>, Vec<(Vec3, f32)>) {
    let fps = anim.fps.max(1.0);
    let frames = ((anim.length * fps).round() as u32).clamp(1, 480);
    let at = |t: f32| -> Option<Vec3> {
        let p = crate::gfx::scene3d::posed_at(scene, anim.id, t);
        let o = p.obj(id)?;
        let local = if tip && o.kind == crate::gfx::scene3d::model::ObjKind::Bone { Vec3::Y * o.length } else { Vec3::ZERO };
        Some(p.world_of(id).transform_point3(local))
    };
    let line = (0..=frames).filter_map(|f| at(anim.length * f as f32 / frames as f32)).collect();
    let mut times: Vec<f32> = anim.tracks.values().flat_map(|t| t.pos.iter().chain(&t.rot).chain(&t.scl)).map(|k| k.t).collect();
    times.sort_by(f32::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let keys = times.into_iter().take(200).filter_map(|t| at(t).map(|p| (p, t))).collect();
    (line, keys)
}

pub fn outline(scene: &BuildScene, ids: &[ObjId], budget: usize) -> Vec<[Vec3; 2]> {
    let world = scene.world_matrices();
    let mut out = vec![];
    let mut chosen: Vec<usize> = vec![];
    for (i, o) in scene.objects.iter().enumerate() {
        let picked = ids.contains(&o.id) || o.skin.as_ref().is_some_and(|s| s.joints.iter().any(|j| ids.contains(j)));
        if picked {
            chosen.push(i);
        }
    }
    for i in chosen {
        let o = &scene.objects[i];
        let m: Mat4 = world[i];
        if o.kind == crate::gfx::scene3d::model::ObjKind::Bone {
            out.push([m.transform_point3(Vec3::ZERO), m.transform_point3(Vec3::Y * o.length)]);
            continue;
        }
        if !o.is_mesh() {
            continue;
        }
        let skins = scene.skin_matrices(i, &world);
        let verts = crate::gfx::scene3d::model::deformed_verts(o, skins.as_deref()).unwrap_or_else(|| o.mesh.verts.clone());
        let edges = o.mesh.all_edges();
        let total = edges.len();
        if total == 0 {
            continue;
        }
        let mut list: Vec<(u32, u32)> = edges.into_iter().collect();
        list.sort_unstable();
        let every = total.div_ceil(budget.max(1)).max(1);
        for e in list.into_iter().step_by(every) {
            out.push([m.transform_point3(Vec3::from(verts[e.0 as usize])), m.transform_point3(Vec3::from(verts[e.1 as usize]))]);
        }
    }
    out.truncate(budget * 2);
    out
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/scene3d/animate/layers/tests.rs"]
mod tests;
