//! Animation clip data model + sampling (pure logic, no UI / GPU). Clips live in `BuildScene::anims`.
//!
//! A clip has one [`Track`] per animated object; a track has keyed channels for position / rotation (Euler XYZ radians) / scale and one
//! scalar channel per shape key (`v[0]` = weight). Every key carries the easing of the segment that *starts* at it.
use crate::tabs::build::model::ObjId;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Ease { #[default] Linear, Smooth, In, Out, Step }
impl Ease {
    pub const ALL: [Ease; 5] = [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Step];
    pub fn label(self) -> &'static str { match self { Ease::Linear => "linear", Ease::Smooth => "smooth", Ease::In => "ease in", Ease::Out => "ease out", Ease::Step => "step" } }
    pub fn apply(self, t: f32) -> f32 { match self { Ease::Linear => t, Ease::Smooth => t * t * (3.0 - 2.0 * t), Ease::In => t * t, Ease::Out => 1.0 - (1.0 - t) * (1.0 - t), Ease::Step => 0.0 } }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key { pub t: f32, pub v: [f32; 3], #[serde(default)] pub e: Ease }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg(test)] pub enum Kind { Pos, Rot, Scl }
/// A keyed channel of a track.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Chan { Pos, Rot, Scl, Morph(String) }
impl Chan {
    pub fn label(&self) -> String { match self { Chan::Pos => "position".into(), Chan::Rot => "rotation".into(), Chan::Scl => "scale".into(), Chan::Morph(n) => format!("shape: {n}") } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Track {
    #[serde(default)] pub pos: Vec<Key>, #[serde(default)] pub rot: Vec<Key>, #[serde(default)] pub scl: Vec<Key>,
    #[serde(default)] pub morph: BTreeMap<String, Vec<Key>>,
}
impl Track {
    pub fn chan(&self, c: &Chan) -> Option<&Vec<Key>> { match c { Chan::Pos => Some(&self.pos), Chan::Rot => Some(&self.rot), Chan::Scl => Some(&self.scl), Chan::Morph(n) => self.morph.get(n) } }
    pub fn chan_mut(&mut self, c: &Chan) -> &mut Vec<Key> { match c { Chan::Pos => &mut self.pos, Chan::Rot => &mut self.rot, Chan::Scl => &mut self.scl, Chan::Morph(n) => self.morph.entry(n.clone()).or_default() } }
    /// Channels that currently have at least one key, in display order.
    pub fn chans(&self) -> Vec<Chan> {
        let mut v = vec![]; if !self.pos.is_empty() { v.push(Chan::Pos); } if !self.rot.is_empty() { v.push(Chan::Rot); } if !self.scl.is_empty() { v.push(Chan::Scl); }
        v.extend(self.morph.iter().filter(|(_, k)| !k.is_empty()).map(|(n, _)| Chan::Morph(n.clone()))); v
    }
    pub fn is_empty(&self) -> bool { self.pos.is_empty() && self.rot.is_empty() && self.scl.is_empty() && self.morph.values().all(|k| k.is_empty()) }
    pub fn prune(&mut self) { self.morph.retain(|_, k| !k.is_empty()); }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Anim {
    pub id: u32, pub name: String, pub length: f32, pub fps: f32, #[serde(rename = "loop")] pub looped: bool,
    pub tracks: BTreeMap<ObjId, Track>,
    /// sounds played at times of the clip (exported to Godot with the runtime script)
    #[serde(default)] pub sfx: Vec<crate::sfx::SfxEvent>,
}
impl Anim {
    pub fn new(id: u32, name: &str) -> Self { Anim { id, name: name.into(), length: 2.0, fps: 30.0, looped: true, tracks: BTreeMap::new(), sfx: vec![] } }
    pub fn key_count(&self) -> usize { self.tracks.values().map(|t| t.pos.len() + t.rot.len() + t.scl.len() + t.morph.values().map(|k| k.len()).sum::<usize>()).sum() }
    /// Snap a time to the clip's frame grid and clamp to `0..=length`.
    pub fn snap(&self, t: f32) -> f32 { let f = 1.0 / self.fps.max(1.0); ((t / f).round() * f).clamp(0.0, self.length) }
    /// Sample every channel of `id` at `t`.
    pub fn sample(&self, id: ObjId, t: f32) -> Sampled { self.tracks.get(&id).map(|tr| tr.sample(t)).unwrap_or_default() }
    /// Advance a playhead by `dt`; returns (new time, still playing).
    pub fn advance(&self, t: f32, dt: f32) -> (f32, bool) {
        let n = t + dt; if n <= self.length { return (n, true); }
        if self.looped && self.length > 1e-4 { (n % self.length, true) } else { (self.length, false) }
    }
    /// Remove empty tracks (after deleting keys / objects).
    pub fn prune(&mut self) { for t in self.tracks.values_mut() { t.prune(); } self.tracks.retain(|_, t| !t.is_empty()); }
    /// The exported glTF animation name: `-loop` suffix for looping clips (Godot's importer turns that into a looping Animation).
    pub fn export_name(&self) -> String {
        let n = crate::tabs::build::glb::slug(&self.name); let l = n.to_ascii_lowercase();
        if self.looped && !(l.ends_with("-loop") || l.ends_with("_loop")) { format!("{n}-loop") } else { n }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sampled { pub pos: Option<[f32; 3]>, pub rot: Option<[f32; 3]>, pub scl: Option<[f32; 3]>, pub morph: Vec<(String, f32)> }
impl Track {
    pub fn sample(&self, t: f32) -> Sampled {
        Sampled { pos: sample_keys(&self.pos, t, false), rot: sample_keys(&self.rot, t, true), scl: sample_keys(&self.scl, t, false),
            morph: self.morph.iter().filter_map(|(n, k)| sample_keys(k, t, false).map(|v| (n.clone(), v[0]))).collect() }
    }
}

pub fn quat_of(e: [f32; 3]) -> Quat { Quat::from_euler(EulerRot::XYZ, e[0], e[1], e[2]) }
pub fn euler_of(q: Quat) -> [f32; 3] { let (x, y, z) = q.to_euler(EulerRot::XYZ); [x, y, z] }

/// Interpolate the segment `a -> b` at normalised time `u` (already eased by the caller).
fn lerp_key(a: [f32; 3], b: [f32; 3], u: f32, rot: bool) -> [f32; 3] {
    if rot { let (qa, qb) = (quat_of(a), quat_of(b)); euler_of(qa.slerp(qb, u)) } else { Vec3::from(a).lerp(Vec3::from(b), u).to_array() }
}
/// Sample a sorted key list. Clamps outside the key range. `rot` interpolates Euler keys through quaternions.
pub fn sample_keys(keys: &[Key], t: f32, rot: bool) -> Option<[f32; 3]> {
    let (first, last) = (keys.first()?, keys.last()?);
    if t <= first.t { return Some(first.v); } if t >= last.t { return Some(last.v); }
    if keys.len() < 2 || !t.is_finite() { return Some(first.v); }
    let i = keys.partition_point(|k| k.t <= t).saturating_sub(1).min(keys.len() - 2); let (a, b) = (&keys[i], &keys[i + 1]);
    if a.e == Ease::Step { return Some(a.v); }
    let u = a.e.apply((t - a.t) / (b.t - a.t).max(1e-9)); Some(lerp_key(a.v, b.v, u, rot))
}

/// Insert / overwrite a key at `t` keeping the list sorted. Returns the index.
pub fn set_key(keys: &mut Vec<Key>, t: f32, v: [f32; 3], e: Option<Ease>) -> usize {
    if let Some(i) = keys.iter().position(|k| (k.t - t).abs() < 1e-4) { keys[i].v = v; if let Some(e) = e { keys[i].e = e; } return i; }
    let i = keys.partition_point(|k| k.t < t); keys.insert(i, Key { t, v, e: e.unwrap_or_default() }); i
}
pub fn sort_keys(keys: &mut Vec<Key>) { keys.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal)); }

/// Identity of a key independent of list order: object, channel and time in milliseconds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyId { pub obj: ObjId, pub chan: Chan, pub ms: i32 }
pub fn ms(t: f32) -> i32 { (t * 1000.0).round() as i32 }

/// A copied key (time relative to the earliest copied key).
#[derive(Clone, Debug)]
pub struct ClipKey { pub obj: ObjId, pub chan: Chan, pub dt: f32, pub key: Key }

impl Anim {
    pub fn copy_keys(&self, sel: &std::collections::HashSet<KeyId>) -> Vec<ClipKey> {
        let mut out = vec![];
        for id in sel { if let Some(k) = self.tracks.get(&id.obj).and_then(|t| t.chan(&id.chan)).and_then(|ks| ks.iter().find(|k| ms(k.t) == id.ms)) { out.push(ClipKey { obj: id.obj, chan: id.chan.clone(), dt: k.t, key: *k }); } }
        let t0 = out.iter().map(|c| c.dt).fold(f32::INFINITY, f32::min); for c in out.iter_mut() { c.dt -= t0; } out
    }
    /// Paste at `t` (optionally onto another object when exactly one object was copied). Returns the pasted ids.
    pub fn paste_keys(&mut self, clip: &[ClipKey], t: f32, onto: Option<ObjId>) -> Vec<KeyId> {
        let objs: std::collections::BTreeSet<ObjId> = clip.iter().map(|c| c.obj).collect(); let retarget = if objs.len() == 1 { onto } else { None };
        let mut ids = vec![];
        for c in clip { let obj = retarget.unwrap_or(c.obj); let tt = self.snap(t + c.dt); let keys = self.tracks.entry(obj).or_default().chan_mut(&c.chan); set_key(keys, tt, c.key.v, Some(c.key.e)); ids.push(KeyId { obj, chan: c.chan.clone(), ms: ms(tt) }); }
        ids
    }
    /// Move the selected keys by `dt` seconds (snapped by the caller). Keys that would land on an unselected key replace it. Returns the new selection.
    pub fn move_keys(&mut self, sel: &std::collections::HashSet<KeyId>, dt: f32) -> std::collections::HashSet<KeyId> {
        let mut out = std::collections::HashSet::new(); let len = self.length;
        let groups: std::collections::BTreeSet<(ObjId, Chan)> = sel.iter().map(|k| (k.obj, k.chan.clone())).collect();
        for (obj, chan) in groups {
            let Some(tr) = self.tracks.get_mut(&obj) else { continue }; let keys = tr.chan_mut(&chan);
            let (moving, mut stay): (Vec<Key>, Vec<Key>) = keys.drain(..).partition(|k| sel.contains(&KeyId { obj, chan: chan.clone(), ms: ms(k.t) }));
            for mut k in moving { k.t = (k.t + dt).clamp(0.0, len); stay.retain(|s| (s.t - k.t).abs() > 1e-4); out.insert(KeyId { obj, chan: chan.clone(), ms: ms(k.t) }); stay.push(k); }
            sort_keys(&mut stay); *keys = stay;
        }
        out
    }
    pub fn delete_keys(&mut self, sel: &std::collections::HashSet<KeyId>) {
        for id in sel { if let Some(tr) = self.tracks.get_mut(&id.obj) { tr.chan_mut(&id.chan).retain(|k| ms(k.t) != id.ms); } }
        self.prune();
    }
    pub fn set_ease(&mut self, sel: &std::collections::HashSet<KeyId>, e: Ease) {
        for id in sel { if let Some(tr) = self.tracks.get_mut(&id.obj) { for k in tr.chan_mut(&id.chan).iter_mut() { if ms(k.t) == id.ms { k.e = e; } } } }
    }
    /// All distinct key times, for "jump to next / previous key".
    pub fn key_times(&self) -> Vec<f32> {
        let mut v: Vec<f32> = self.tracks.values().flat_map(|t| t.pos.iter().chain(&t.rot).chain(&t.scl).chain(t.morph.values().flatten())).map(|k| k.t).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v.dedup_by(|a, b| (*a - *b).abs() < 1e-4); v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn k(t: f32, x: f32, e: Ease) -> Key { Key { t, v: [x, 0.0, 0.0], e } }
    #[test] fn linear_and_clamp() {
        let ks = vec![k(0.0, 0.0, Ease::Linear), k(1.0, 10.0, Ease::Linear)];
        assert_eq!(sample_keys(&ks, -1.0, false).unwrap()[0], 0.0); assert_eq!(sample_keys(&ks, 5.0, false).unwrap()[0], 10.0); assert!((sample_keys(&ks, 0.25, false).unwrap()[0] - 2.5).abs() < 1e-5);
        assert!(sample_keys(&[], 0.0, false).is_none());
    }
    #[test] fn ease_and_step() {
        let ks = vec![k(0.0, 0.0, Ease::In), k(1.0, 10.0, Ease::Step), k(2.0, 20.0, Ease::Linear)];
        assert!((sample_keys(&ks, 0.5, false).unwrap()[0] - 2.5).abs() < 1e-5); assert_eq!(sample_keys(&ks, 1.9, false).unwrap()[0], 10.0);
    }
    #[test] fn rotation_slerps_through_quaternions() {
        let a = Key { t: 0.0, v: [0.0, 0.0, 0.0], e: Ease::Linear }; let b = Key { t: 1.0, v: [0.0, 1.6, 0.0], e: Ease::Linear };
        let m = sample_keys(&[a, b], 0.5, true).unwrap(); assert!((m[1] - 0.8).abs() < 1e-4, "{m:?}");
    }
    #[test] fn set_key_sorted_overwrite() {
        let mut v = vec![]; set_key(&mut v, 1.0, [1.0; 3], None); set_key(&mut v, 0.5, [2.0; 3], None); set_key(&mut v, 1.00001, [3.0; 3], Some(Ease::Out));
        assert_eq!(v.len(), 2); assert_eq!(v[0].t, 0.5); assert_eq!(v[1].v, [3.0; 3]); assert_eq!(v[1].e, Ease::Out);
    }
    #[test] fn loop_advance() {
        let mut a = Anim::new(1, "x"); a.length = 2.0; let (t, p) = a.advance(1.9, 0.3); assert!(p && (t - 0.2).abs() < 1e-5);
        a.looped = false; let (t, p) = a.advance(1.9, 0.3); assert!(!p && t == 2.0);
    }
    #[test] fn export_name_suffix() {
        let mut a = Anim::new(1, "Walk Cycle"); assert_eq!(a.export_name(), "Walk_Cycle-loop"); a.name = "run_loop".into(); assert_eq!(a.export_name(), "run_loop"); a.looped = false; a.name = "idle".into(); assert_eq!(a.export_name(), "idle");
    }
    #[test] fn copy_paste_move_delete() {
        let mut a = Anim::new(1, "c"); let tr = a.tracks.entry(7).or_default(); set_key(&mut tr.pos, 0.5, [1.0; 3], None); set_key(&mut tr.pos, 1.0, [2.0; 3], Some(Ease::Smooth));
        let sel: HashSet<KeyId> = [KeyId { obj: 7, chan: Chan::Pos, ms: 500 }, KeyId { obj: 7, chan: Chan::Pos, ms: 1000 }].into();
        let clip = a.copy_keys(&sel); assert_eq!(clip.len(), 2); assert!(clip.iter().any(|c| c.dt == 0.0));
        a.length = 4.0; let ids = a.paste_keys(&clip, 2.0, Some(9)); assert_eq!(ids.len(), 2); let t9 = &a.tracks[&9].pos; assert!((t9[0].t - 2.0).abs() < 1e-4 && (t9[1].t - 2.5).abs() < 1e-4 && t9[1].e == Ease::Smooth);
        let moved = a.move_keys(&sel, 0.25); assert_eq!(moved.len(), 2); assert!((a.tracks[&7].pos[0].t - 0.75).abs() < 1e-5);
        a.delete_keys(&moved); assert!(!a.tracks.contains_key(&7)); let kt = a.key_times(); assert!(kt.len() == 2 && (kt[0] - 2.0).abs() < 1e-4 && (kt[1] - 2.5).abs() < 1e-4);
    }
    #[test] fn serde_roundtrip() {
        let mut a = Anim::new(3, "w"); set_key(&mut a.tracks.entry(2).or_default().morph.entry("smile".into()).or_default(), 0.0, [0.5, 0.0, 0.0], None);
        let j = serde_json::to_string(&a).unwrap(); let b: Anim = serde_json::from_str(&j).unwrap(); assert_eq!(b.tracks[&2].morph["smile"][0].v[0], 0.5); assert_eq!(b.id, 3);
    }
}
