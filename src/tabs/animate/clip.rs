use crate::tabs::build::model::ObjId;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Ease { #[default] Linear, Smooth, In, Out, Step, Auto, Bezier }
impl Ease {
    pub const ALL: [Ease; 7] = [Ease::Auto, Ease::Bezier, Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Step];
    pub fn label(self) -> &'static str { match self { Ease::Linear => "linear", Ease::Smooth => "smooth", Ease::In => "ease in", Ease::Out => "ease out", Ease::Step => "step", Ease::Auto => "auto curve", Ease::Bezier => "handles" } }
    pub fn apply(self, t: f32) -> f32 { match self { Ease::Linear => t, Ease::Smooth => t * t * (3.0 - 2.0 * t), Ease::In => t * t, Ease::Out => 1.0 - (1.0 - t) * (1.0 - t), Ease::Step => 0.0, Ease::Auto => t * t * (3.0 - 2.0 * t), Ease::Bezier => t * t * (3.0 - 2.0 * t) } }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bez { pub before: [[f32; 2]; 3], pub after: [[f32; 2]; 3] }
impl Bez { pub fn flat(before: f32, after: f32) -> Bez { Bez { before: [[-before / 3.0, 0.0]; 3], after: [[after / 3.0, 0.0]; 3] } } }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key { pub t: f32, pub v: [f32; 3], #[serde(default)] pub e: Ease, #[serde(default, skip_serializing_if = "Option::is_none")] pub b: Option<Bez> }
impl Key { pub fn new(t: f32, v: [f32; 3], e: Ease) -> Key { Key { t, v, e, b: None } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg(test)] pub enum Kind { Pos, Rot, Scl }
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
    #[serde(default)] pub sfx: Vec<crate::sfx::SfxEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub strips: Vec<super::layers::Strip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub markers: Vec<super::layers::Marker>,
}
impl Anim {
    pub fn new(id: u32, name: &str) -> Self { Anim { id, name: name.into(), length: 2.0, fps: 30.0, looped: true, tracks: BTreeMap::new(), sfx: vec![], strips: vec![], markers: vec![] } }
    pub fn key_count(&self) -> usize { self.tracks.values().map(|t| t.pos.len() + t.rot.len() + t.scl.len() + t.morph.values().map(|k| k.len()).sum::<usize>()).sum() }
    pub fn snap(&self, t: f32) -> f32 { let f = 1.0 / self.fps.max(1.0); ((t / f).round() * f).clamp(0.0, self.length) }
    pub fn sample(&self, id: ObjId, t: f32) -> Sampled { self.tracks.get(&id).map(|tr| tr.sample(t)).unwrap_or_default() }
    pub fn advance(&self, t: f32, dt: f32) -> (f32, bool) {
        let n = t + dt; if n <= self.length { return (n, true); }
        if self.looped && self.length > 1e-4 { (n % self.length, true) } else { (self.length, false) }
    }
    pub fn prune(&mut self) { for t in self.tracks.values_mut() { t.prune(); } self.tracks.retain(|_, t| !t.is_empty()); }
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

fn lerp_key(a: [f32; 3], b: [f32; 3], u: f32, rot: bool) -> [f32; 3] {
    if rot { let (qa, qb) = (quat_of(a), quat_of(b)); euler_of(qa.slerp(qb, u)) } else { Vec3::from(a).lerp(Vec3::from(b), u).to_array() }
}
pub fn sample_keys(keys: &[Key], t: f32, rot: bool) -> Option<[f32; 3]> {
    let (first, last) = (keys.first()?, keys.last()?);
    if t <= first.t { return Some(first.v); } if t >= last.t { return Some(last.v); }
    if keys.len() < 2 || !t.is_finite() { return Some(first.v); }
    let i = keys.partition_point(|k| k.t <= t).saturating_sub(1).min(keys.len() - 2); let (a, b) = (&keys[i], &keys[i + 1]);
    if a.e == Ease::Step { return Some(a.v); }
    if a.e == Ease::Auto { return Some(curve_at(keys, i, t, rot)); }
    if a.e == Ease::Bezier { return Some(bezier_at(a, b, t, rot)); }
    let u = a.e.apply((t - a.t) / (b.t - a.t).max(1e-9)); Some(lerp_key(a.v, b.v, u, rot))
}

fn bezier_at(a: &Key, b: &Key, t: f32, rot: bool) -> [f32; 3] {
    let span = (b.t - a.t).max(1e-9); let want = (t - a.t).clamp(0.0, span);
    let mut out = [0.0; 3];
    for c in 0..3 {
        let p0 = a.v[c]; let p3 = if rot { near(b.v[c], p0) } else { b.v[c] };
        let first = a.b.map_or([span / 3.0, 0.0], |h| h.after[c]); let second = b.b.map_or([-span / 3.0, 0.0], |h| h.before[c]);
        let (x1, x2) = (first[0].clamp(0.0, span), (span + second[0]).clamp(0.0, span));
        let cubic = |u: f32, q0: f32, q1: f32, q2: f32, q3: f32| { let v = 1.0 - u; q0 * v * v * v + q1 * 3.0 * v * v * u + q2 * 3.0 * v * u * u + q3 * u * u * u };
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..28 { let mid = (low + high) * 0.5; if cubic(mid, 0.0, x1, x2, span) < want { low = mid; } else { high = mid; } }
        out[c] = cubic((low + high) * 0.5, p0, p0 + first[1], p3 + second[1], p3);
    }
    out
}

fn near(value: f32, to: f32) -> f32 { let turn = std::f32::consts::TAU; value - ((value - to) / turn).round() * turn }

fn curve_at(keys: &[Key], i: usize, t: f32, rot: bool) -> [f32; 3] {
    let (a, b) = (&keys[i], &keys[i + 1]);
    let span = (b.t - a.t).max(1e-9); let u = ((t - a.t) / span).clamp(0.0, 1.0);
    let mut out = [0.0; 3];
    for c in 0..3 {
        let step = |from: f32, to: f32| if rot { near(to, from) } else { to };
        let p1 = a.v[c]; let p2 = step(p1, b.v[c]);
        let before = i.checked_sub(1).map(|k| (keys[k].t, step(p1, keys[k].v[c])));
        let after = keys.get(i + 2).map(|k| (k.t, step(p2, k.v[c])));
        let slope = |here: f32, at: f32, left: Option<(f32, f32)>, right: Option<(f32, f32)>| match (left, right) {
            (Some((lt, l)), Some((rt, r))) => {
                if (here - l) * (r - here) <= 0.0 { return 0.0; }
                let s = (r - l) / (rt - lt).max(1e-9);
                let most = 3.0 * ((here - l) / (at - lt).max(1e-9)).abs().min(((r - here) / (rt - at).max(1e-9)).abs());
                s.clamp(-most, most)
            }
            _ => 0.0,
        };
        let m1 = slope(p1, a.t, before, Some((b.t, p2))); let m2 = slope(p2, b.t, Some((a.t, p1)), after);
        let (u2, u3) = (u * u, u * u * u);
        out[c] = p1 * (2.0 * u3 - 3.0 * u2 + 1.0) + m1 * span * (u3 - 2.0 * u2 + u) + p2 * (-2.0 * u3 + 3.0 * u2) + m2 * span * (u3 - u2);
    }
    out
}

pub fn set_key(keys: &mut Vec<Key>, t: f32, v: [f32; 3], e: Option<Ease>) -> usize {
    if let Some(i) = keys.iter().position(|k| (k.t - t).abs() < 1e-4) { keys[i].v = v; if let Some(e) = e { keys[i].e = e; } return i; }
    let i = keys.partition_point(|k| k.t < t); keys.insert(i, Key { t, v, e: e.unwrap_or_default(), b: None }); i
}
pub fn sort_keys(keys: &mut Vec<Key>) { keys.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal)); }

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyId { pub obj: ObjId, pub chan: Chan, pub ms: i32 }
pub fn ms(t: f32) -> i32 { (t * 1000.0).round() as i32 }

#[derive(Clone, Debug)]
pub struct ClipKey { pub obj: ObjId, pub chan: Chan, pub dt: f32, pub key: Key }

impl Anim {
    pub fn copy_keys(&self, sel: &std::collections::HashSet<KeyId>) -> Vec<ClipKey> {
        let mut out = vec![];
        for id in sel { if let Some(k) = self.tracks.get(&id.obj).and_then(|t| t.chan(&id.chan)).and_then(|ks| ks.iter().find(|k| ms(k.t) == id.ms)) { out.push(ClipKey { obj: id.obj, chan: id.chan.clone(), dt: k.t, key: *k }); } }
        let t0 = out.iter().map(|c| c.dt).fold(f32::INFINITY, f32::min); for c in out.iter_mut() { c.dt -= t0; } out
    }
    pub fn paste_keys(&mut self, clip: &[ClipKey], t: f32, onto: Option<ObjId>) -> Vec<KeyId> {
        let objs: std::collections::BTreeSet<ObjId> = clip.iter().map(|c| c.obj).collect(); let retarget = if objs.len() == 1 { onto } else { None };
        let mut ids = vec![];
        for c in clip { let obj = retarget.unwrap_or(c.obj); let tt = self.snap(t + c.dt); let keys = self.tracks.entry(obj).or_default().chan_mut(&c.chan); let at = set_key(keys, tt, c.key.v, Some(c.key.e)); keys[at].b = c.key.b; ids.push(KeyId { obj, chan: c.chan.clone(), ms: ms(tt) }); }
        ids
    }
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
    pub fn key_times(&self) -> Vec<f32> {
        let mut v: Vec<f32> = self.tracks.values().flat_map(|t| t.pos.iter().chain(&t.rot).chain(&t.scl).chain(t.morph.values().flatten())).map(|k| k.t).collect();
        v.sort_by(|a, b| a.total_cmp(b)); v.dedup_by(|a, b| (*a - *b).abs() < 1e-4); v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test] fn auto_curves_pass_through_every_key_and_never_overshoot() {
        let ks = vec![k(0.0, 0.0, Ease::Auto), k(1.0, 1.0, Ease::Auto), k(2.0, 4.0, Ease::Auto), k(3.0, 4.0, Ease::Auto), k(4.0, 0.0, Ease::Auto)];
        let x = |t: f32| sample_keys(&ks, t, false).unwrap()[0];
        for key in &ks { assert!((x(key.t) - key.v[0]).abs() < 1e-5); }
        for step in 0..=400 { let t = step as f32 / 100.0; assert!((-1e-4..=4.0001).contains(&x(t)), "no overshoot at {t}: {}", x(t)); }
        assert!((x(2.5) - 4.0).abs() < 1e-5, "a held pose stays held");
        let rise: Vec<f32> = (0..=200).map(|i| x(i as f32 / 100.0)).collect(); assert!(rise.windows(2).all(|w| w[1] >= w[0] - 1e-5), "a rising run only rises");
        let (before, after) = (x(0.99), x(1.01)); assert!(((x(1.0) - before) - (after - x(1.0))).abs() < 0.002, "no corner where the motion carries through");
        let turn = vec![k(0.0, 3.0, Ease::Auto), k(1.0, -3.0, Ease::Auto)]; let mid = sample_keys(&turn, 0.5, true).unwrap()[0]; assert!(mid.abs() > 3.0, "turns the short way: {mid}");
    }
    fn k(t: f32, x: f32, e: Ease) -> Key { Key { t, v: [x, 0.0, 0.0], e, b: None } }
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
        let a = Key { t: 0.0, v: [0.0, 0.0, 0.0], e: Ease::Linear, b: None }; let b = Key { t: 1.0, v: [0.0, 1.6, 0.0], e: Ease::Linear, b: None };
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
