//! Scene-level rig data that sits next to the layer tree and the bones:
//!  - **Attach**: a layer / group rigidly follows a bone (like parenting a sprite to a bone in Spine / Moho), without skinning.
//!  - **Env**: one global wind + gravity that adds to every bone with physics (loop-aware; values keyable through `Anim::params` names `env:*`).
//!  - **Cameras**: special group nodes (position / rotation / scale keys are the node's own keys; zoom = 1 / scale) with a resolution, shake and follow.
//! Everything is serde-default (old projects load) and lives in `Ext::scene`, so undo snapshots, project files and the library snapshot carry it.
use super::*;
use std::{cell::{Cell, RefCell}, collections::BTreeMap, rc::Rc};

// ---------------------------------------------------------------- attach
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Attach { pub bone: u32, pub rot: bool, pub scale: bool }
impl Default for Attach { fn default() -> Self { Attach { bone: 0, rot: true, scale: true } } }

/// The frame a node attached to a bone lives in: the bone's world matrix with rotation and / or scale optionally removed.
pub fn attach_frame(bone_world: &Aff, a: &Attach) -> Aff {
    if a.rot && a.scale { return *bone_world; }
    let d = decompose(bone_world);
    trs(d.x, d.y, if a.rot { d.rot } else { 0.0 }, if a.scale { d.sx } else { 1.0 }, if a.scale { d.sy } else { 1.0 })
}

// ---------------------------------------------------------------- environment (wind + gravity)
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Env {
    pub on: bool,
    /// wind force (same units as a bone's own `wind`), direction in degrees (0 = right, 90 = up), gusts per second, irregularity, gust spikes, noise seed
    pub strength: f32, pub dir: f32, pub speed: f32, pub turbulence: f32, pub gust: f32, pub seed: f32,
    /// global gravity added to every simulated bone, plus a multiplier on the bones' own gravity
    pub gravity_on: bool, pub gravity: f32, pub gravity_dir: f32, pub gravity_mul: f32,
}
impl Default for Env {
    fn default() -> Self { Env { on: true, strength: 0.0, dir: 0.0, speed: 0.6, turbulence: 0.4, gust: 0.0, seed: 1.0, gravity_on: true, gravity: 0.0, gravity_dir: -90.0, gravity_mul: 1.0 } }
}
/// Keyable environment values: (key, `Anim::params` name, label, min, max).
pub const ENV_KEYS: [(&str, &str, &str, f32, f32); 7] = [
    ("strength", "env:strength", "Wind strength", 0.0, 300.0), ("dir", "env:dir", "Wind direction", -180.0, 180.0), ("turbulence", "env:turbulence", "Wind turbulence", 0.0, 1.0), ("gust", "env:gust", "Wind gusts", 0.0, 3.0),
    ("gravity", "env:gravity", "Gravity strength", 0.0, 300.0), ("gravity_dir", "env:gravity_dir", "Gravity direction", -180.0, 180.0), ("gravity_mul", "env:gravity_mul", "Bone gravity x", 0.0, 4.0),
];
pub fn env_info(name: &str) -> Option<(&'static str, f32, f32)> { ENV_KEYS.iter().find(|k| k.1 == name).map(|k| (k.2, k.3, k.4)) }
impl Env {
    pub fn get(&self, key: &str) -> f32 { match key { "strength" => self.strength, "dir" => self.dir, "turbulence" => self.turbulence, "gust" => self.gust, "gravity" => self.gravity, "gravity_dir" => self.gravity_dir, "gravity_mul" => self.gravity_mul, _ => 0.0 } }
    pub fn set(&mut self, key: &str, v: f32) { match key { "strength" => self.strength = v, "dir" => self.dir = v, "turbulence" => self.turbulence = v, "gust" => self.gust = v, "gravity" => self.gravity = v, "gravity_dir" => self.gravity_dir = v, "gravity_mul" => self.gravity_mul = v, _ => {} } }
    /// every number that affects the simulation (for the physics cache signature)
    pub fn fields(&self) -> [f32; 12] { [self.on as u8 as f32, self.strength, self.dir, self.speed, self.turbulence, self.gust, self.seed, self.gravity_on as u8 as f32, self.gravity, self.gravity_dir, self.gravity_mul, 1.0] }
    /// the environment at time `t` of `anim` (keyed values override the base ones)
    pub fn at(&self, anim: Option<&Anim>, t: f32) -> Env {
        let mut e = self.clone();
        if let Some(a) = anim { for (k, name, _, _, _) in ENV_KEYS { if let Some(ks) = a.params.get(name).filter(|ks| !ks.is_empty()) { e.set(k, sample_keys(ks, t, self.get(k))); } } }
        e
    }
    /// Wind force multiplier at time `t`: the loop-periodic base gusting (`phys::wind_amp`) plus occasional stronger gust spikes (`gust` = spike height).
    pub fn wind_amp(&self, t: f32, period: Option<f32>) -> f32 {
        let base = phys::wind_amp(self.speed, self.turbulence, self.seed, t, period);
        if self.gust <= 0.0 { return base; }
        let f = match period { Some(l) => (self.speed * 0.37 * l).round().max(1.0) / l, None => self.speed * 0.37 };
        let s = (TAU * f * t + self.seed * 3.1).sin().max(0.0); base * (1.0 + self.gust * 2.0 * s * s * s)
    }
    /// Angular-acceleration contributions at one simulation step for a bone at angle `phi` (radians): (wind force, gravity acceleration), see `phys`.
    pub fn forces(&self, phi: f32, t: f32, period: Option<f32>, wind_mul: f32) -> (f32, f32) {
        if !self.on { return (0.0, 0.0); }
        let (sn, cs) = phi.sin_cos(); let w = self.dir.to_radians(); let g = self.gravity_dir.to_radians();
        let wind = self.strength * wind_mul * self.wind_amp(t, period) * (cs * w.sin() - sn * w.cos());
        let grav = if self.gravity_on { self.gravity * (cs * g.sin() - sn * g.cos()) } else { 0.0 };
        (wind, grav)
    }
}

// ---------------------------------------------------------------- cameras
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub enum FTarget { Node(usize), Bone(u32) }
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Follow { pub target: Option<FTarget>, /// smoothing time constant in seconds (0 = rigid)
    pub damping: f32 }
impl Default for Follow { fn default() -> Self { Follow { target: None, damping: 0.4 } } }
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Cam {
    /// output resolution in pixels
    pub w: u32, pub h: u32, pub safe: bool,
    /// shake / handheld: position amplitude (world px), rotation amplitude (degrees), speed (Hz), seed
    pub shake: f32, pub shake_rot: f32, pub shake_freq: f32, pub shake_seed: f32,
    pub follow: Follow,
}
impl Default for Cam { fn default() -> Self { Cam { w: 1920, h: 1080, safe: true, shake: 0.0, shake_rot: 0.0, shake_freq: 1.5, shake_seed: 1.0, follow: Follow::default() } } }
impl Cam {
    /// Shake offset (dx, dy, rotation degrees) at `t`: sines at whole cycles per loop when `period` is given, so a looping clip stays seamless.
    pub fn shake_at(&self, t: f32, period: Option<f32>) -> [f32; 3] {
        if self.shake <= 0.0 && self.shake_rot <= 0.0 { return [0.0; 3]; }
        let fr = |m: f32| match period { Some(l) => (self.shake_freq * m * l).round().max(1.0) / l, None => self.shake_freq * m };
        let s = self.shake_seed; let w = |m: f32, ph: f32| 0.6 * (TAU * fr(m) * t + s * ph).sin() + 0.4 * (TAU * fr(m * 2.7) * t + s * ph * 1.9).sin();
        [self.shake * w(1.0, 1.3), self.shake * w(1.13, 2.9), self.shake_rot * w(0.87, 4.1)]
    }
}
pub const ASPECTS: [(&str, u32, u32); 6] = [("16:9  1920x1080", 1920, 1080), ("9:16  1080x1920", 1080, 1920), ("1:1  1080x1080", 1080, 1080), ("4:3  1440x1080", 1440, 1080), ("21:9  2560x1080", 2560, 1080), ("HD 720p  1280x720", 1280, 720)];

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Scene {
    /// node id -> bone it is rigidly attached to (BTreeMap keeps the undo snapshots stable)
    pub attach: BTreeMap<usize, Attach>,
    pub env: Env,
    /// camera node id -> camera properties
    pub cameras: BTreeMap<usize, Cam>,
    /// camera used by the exports and the Camera view (None = the first camera, or none)
    pub active_cam: Option<usize>,
    /// exports render through the active camera (off = auto bounds as before)
    pub cam_export: bool,
    /// Mirror links between two bones: editing one drives the other with mirrored values
    pub mirror: Vec<MirrorLink>,
}
impl Default for Scene { fn default() -> Self { Scene { attach: BTreeMap::new(), env: Env::default(), cameras: BTreeMap::new(), active_cam: None, cam_export: true, mirror: vec![] } } }

/// Two bones whose rotation and translation mirror each other: rotation (and x, for the vertical axis; y for the horizontal axis) is negated.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(default)]
pub struct MirrorLink { pub a: u32, pub b: u32, pub horizontal: bool }
impl MirrorLink {
    pub fn other(&self, id: u32) -> Option<u32> { if self.a == id { Some(self.b) } else if self.b == id { Some(self.a) } else { None } }
    /// The value the partner bone gets when a channel of its twin is set to `v` (`None` = channel is not mirrored).
    pub fn value(&self, c: Chan, v: f32) -> Option<f32> {
        match c { Chan::Rot => Some(-v), Chan::X => Some(if self.horizontal { v } else { -v }), Chan::Y => Some(if self.horizontal { -v } else { v }), Chan::Sx | Chan::Sy => Some(v), Chan::Alpha => None }
    }
}

/// A camera frame at one instant: `world` is the camera's matrix without scale (shake included); the frame is `w` x `h` world units centred on its origin.
#[derive(Clone, Copy, Debug)]
pub struct CamView { pub world: Aff, pub w: f32, pub h: f32, pub res: (u32, u32) }
impl CamView {
    /// world point -> output pixel for an output `out_w` px wide (y down)
    pub fn to_px(&self, p: V2, out_w: f32) -> V2 { let q = apply(&inv(&self.world), p[0], p[1]); let k = out_w / self.w.max(1e-6); [(q[0] + self.w / 2.0) * k, (self.h / 2.0 - q[1]) * k] }
    /// the four corners (top-left, top-right, bottom-right, bottom-left) in world space
    pub fn corners(&self) -> [V2; 4] { let (hw, hh) = (self.w / 2.0, self.h / 2.0); [apply(&self.world, -hw, hh), apply(&self.world, hw, hh), apply(&self.world, hw, -hh), apply(&self.world, -hw, -hh)] }
}

// ---------------------------------------------------------------- follow (damped tracking) cache
thread_local! {
    static IN_FOLLOW: Cell<bool> = const { Cell::new(false) };
    static TRAJ: RefCell<std::collections::HashMap<(usize, u32), (u64, Rc<Vec<V2>>, f32)>> = RefCell::new(Default::default());
}
pub fn clear_follow() { TRAJ.with(|t| t.borrow_mut().clear()); }
const FDT: f32 = 1.0 / 60.0;

impl Doc {
    pub fn attach_of(&self, id: Id) -> Option<&Attach> { self.ext.scene.attach.get(&id).filter(|a| self.bones.iter().any(|b| b.id == a.bone)) }
    /// the camera that exports and Camera view use
    pub fn active_camera(&self) -> Option<Id> {
        let ok = |i: &usize| self.ext.scene.cameras.contains_key(i) && *i < self.nodes.len() && self.is_live(*i);
        self.ext.scene.active_cam.filter(ok).or_else(|| self.ext.scene.cameras.keys().copied().find(ok))
    }
    /// is the node reachable from the roots (deleted nodes stay in `nodes`)?
    pub fn is_live(&self, id: Id) -> bool { let mut p = Some(id); let mut n = 0; while let Some(x) = p { if x >= self.nodes.len() { return false; } match self.nodes[x].parent { Some(q) => p = Some(q), None => return self.roots.contains(&x) } n += 1; if n > 256 { return false; } } false }

    /// Attach (`Some`) or detach (`None`) nodes. The node keeps its on-screen rest position (its local transform is rewritten relative to the new frame, keys follow).
    /// Returns (nodes changed, skipped names with the reason).
    pub fn set_attach(&mut self, ids: &[Id], to: Option<Attach>) -> (usize, Vec<String>) {
        let rest = self.eval_pose(None, 0.0); let mut done = 0; let mut skipped = vec![];
        for &id in ids {
            if id >= self.nodes.len() { continue; } let name = self.nodes[id].name.clone();
            if self.is_bound(id) { skipped.push(format!("{name} (skinned: Unbind it first, or use Attach on an unskinned layer)")); continue; }
            if self.ext.scene.cameras.contains_key(&id) && to.is_none() && !self.ext.scene.attach.contains_key(&id) { continue; }
            // a node cannot ride a bone that is driven by... itself: bones never depend on nodes, so no cycle is possible
            let new_pw = match &to { Some(a) => match rest.bones.get(&a.bone) { Some(b) => attach_frame(&b.world, a), None => { skipped.push(format!("{name} (bone not found)")); continue; } }, None => self.nodes[id].parent.map_or(IDENT, |p| rest.nodes[p].world) };
            let old_pw = rest.nodes[id].parent_world; let nw = rest.nodes[id].world;
            let l = decompose(&mul(&inv(&new_pw), &nw)); let m = mul(&inv(&new_pw), &old_pw);
            // keys are re-expressed in the new frame (as if the old frame had stayed at its rest position)
            for a in &mut self.anims { let Some(tr) = a.nodes.get_mut(&id) else { continue }; rebase_track(tr, &m, &self.nodes[id].xf); }
            let n = &mut self.nodes[id]; n.xf.x = l.x; n.xf.y = l.y; n.xf.rot = l.rot; n.xf.sx = l.sx; n.xf.sy = l.sy;
            match &to { Some(a) => { self.ext.scene.attach.insert(id, a.clone()); } None => { self.ext.scene.attach.remove(&id); } }
            done += 1;
        }
        bump_rev(); (done, skipped)
    }
    /// Camera at time `t` of `anim`: the node's world transform (keys, parents, attach and follow included) plus shake. None when `id` is not a camera.
    pub fn camera_view(&self, id: Id, anim: Option<&Anim>, t: f32) -> Option<CamView> {
        let cam = self.ext.scene.cameras.get(&id)?; if id >= self.nodes.len() { return None; }
        let pose = self.eval_pose(anim, t); Some(self.camera_view_in(&pose, id, cam, anim, t))
    }
    pub fn camera_view_in(&self, pose: &Pose, id: Id, cam: &Cam, anim: Option<&Anim>, t: f32) -> CamView {
        let w = pose.nodes[id].world; let d = decompose(&w); let s = d.sx.abs().max(1e-4);
        let period = anim.filter(|a| a.looping && a.length > 0.0).map(|a| a.length); let sh = cam.shake_at(t, period);
        CamView { world: trs(d.x + sh[0], d.y + sh[1], d.rot + sh[2], 1.0, 1.0), w: cam.w as f32 * s, h: cam.h as f32 * s, res: (cam.w, cam.h) }
    }
    /// Camera nodes with a follow target get their frame (parent_world) moved to the tracked point; call at the end of `eval_pose`.
    pub(crate) fn apply_camera_follow(&self, anim: Option<&Anim>, t: f32, nodes: &mut [NodePose]) {
        if self.ext.scene.cameras.is_empty() || IN_FOLLOW.with(|f| f.get()) { return; }
        for (&cid, cam) in &self.ext.scene.cameras {
            let Some(tg) = cam.follow.target else { continue }; if cid >= nodes.len() { continue; }
            let p = self.follow_pos(cid, &cam.follow, tg, anim, t);
            let pw = [1.0, 0.0, 0.0, 1.0, p[0], p[1]]; let x = nodes[cid].xf;
            nodes[cid].parent_world = pw; nodes[cid].world = mul(&pw, &trs(x.x, x.y, x.rot, x.sx, x.sy));
        }
    }
    fn follow_target_pos(&self, tg: FTarget, anim: Option<&Anim>, t: f32) -> V2 {
        IN_FOLLOW.with(|f| f.set(true)); let pose = self.eval_pose(anim, t); IN_FOLLOW.with(|f| f.set(false));
        match tg { FTarget::Node(n) => pose.nodes.get(n).map_or([0.0; 2], |p| [p.world[4], p.world[5]]),
            FTarget::Bone(b) => match (pose.bones.get(&b), self.bones.iter().find(|x| x.id == b)) { (Some(p), Some(bn)) => { let h = apply(&p.world, 0.0, 0.0); let e = apply(&p.world, bn.len, 0.0); [(h[0] + e[0]) / 2.0, (h[1] + e[1]) / 2.0] } _ => [0.0; 2] } }
    }
    fn follow_pos(&self, cid: Id, f: &Follow, tg: FTarget, anim: Option<&Anim>, t: f32) -> V2 {
        if f.damping <= 1e-3 || anim.is_none() { return self.follow_target_pos(tg, anim, t); }
        let a = anim.unwrap(); let looping = a.looping && a.length > 0.0; let pre = if looping { a.length } else { 0.0 };
        let sig = { let mut h = std::collections::hash_map::DefaultHasher::new(); use std::hash::{Hash, Hasher}; f.damping.to_bits().hash(&mut h); format!("{tg:?}").hash(&mut h); a.length.to_bits().hash(&mut h); looping.hash(&mut h); h.finish() };
        let cached = TRAJ.with(|c| c.borrow().get(&(cid, a.id)).filter(|e| e.0 == sig).map(|e| (e.1.clone(), e.2)));
        let (traj, pre) = match cached { Some(c) => c, None => {
            let n = (((a.length + pre) / FDT).ceil() as usize + 2).min(60 * 120); let k = 1.0 - (-FDT / f.damping).exp();
            let tt = |i: usize| { let s = i as f32 * FDT - pre; if looping { s.rem_euclid(a.length) } else { s.max(0.0) } };
            let mut pos = self.follow_target_pos(tg, anim, tt(0)); let mut v = Vec::with_capacity(n);
            for i in 0..n { let target = self.follow_target_pos(tg, anim, tt(i)); pos[0] += (target[0] - pos[0]) * k; pos[1] += (target[1] - pos[1]) * k; v.push(pos); }
            let rc = Rc::new(v); TRAJ.with(|c| c.borrow_mut().insert((cid, a.id), (sig, rc.clone(), pre))); (rc, pre) } };
        let fi = ((t.max(0.0) + pre) / FDT).max(0.0); let i0 = (fi.floor() as usize).min(traj.len() - 1); let i1 = (i0 + 1).min(traj.len() - 1); let u = (fi - i0 as f32).clamp(0.0, 1.0);
        [traj[i0][0] + (traj[i1][0] - traj[i0][0]) * u, traj[i0][1] + (traj[i1][1] - traj[i0][1]) * u]
    }
}

/// Re-express the TRS keys of a track through `m` (new frame <- old frame): every key time of any TRS channel gets all five channels re-keyed.
/// `base` is the node's rest transform (used for channels that have no key).
fn rebase_track(tr: &mut Track, m: &Aff, base: &Xf) {
    if !tr.animates_trs() { return; }
    let mut times: Vec<f32> = tr.x.iter().chain(&tr.y).chain(&tr.rot).chain(&tr.sx).chain(&tr.sy).map(|k| k.t).collect(); times.sort_by(|a, b| a.partial_cmp(b).unwrap()); times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    for t in times {
        let (x, y, r, sx, sy) = (sample_keys(&tr.x, t, base.x), sample_keys(&tr.y, t, base.y), sample_keys(&tr.rot, t, base.rot), sample_keys(&tr.sx, t, base.sx), sample_keys(&tr.sy, t, base.sy));
        let d = decompose(&mul(m, &trs(x, y, r, sx, sy)));
        // keep the continuous rotation (no 360 jumps relative to the old key)
        let rot = r + { let mut dr = d.rot - r; while dr > 180.0 { dr -= 360.0; } while dr < -180.0 { dr += 360.0; } dr };
        set_key(&mut tr.x, t, d.x); set_key(&mut tr.y, t, d.y); set_key(&mut tr.rot, t, rot); set_key(&mut tr.sx, t, d.sx); set_key(&mut tr.sy, t, d.sy);
    }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::doc::{Node, Kind};
    fn doc() -> Doc {
        let mut d = Doc { width: 100, height: 100, nodes: vec![], roots: vec![], notes: vec![], bones: vec![], anims: vec![], next_id: 100, ext: Default::default(), fx: Default::default() };
        d.bones = vec![Bone { id: 1, name: "b".into(), parent: None, x: 100.0, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, len: 50.0, phys: Default::default() }];
        d.nodes.push(Node { name: "g".into(), parent: None, hidden: false, xf: Xf { x: 130.0, y: 20.0, ..Default::default() }, kind: Kind::Group { children: vec![] } }); d.roots.push(0);
        let mut a = Anim::new(5, "a"); a.length = 2.0; a.bones.entry(1).or_default().rot = vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 90.0, Ease::Linear)]; d.anims.push(a); d
    }
    #[test] fn attach_keeps_rest_position_and_follows_the_bone() {
        let mut d = doc(); let before = d.eval_pose(None, 0.0).nodes[0].world;
        let (n, skipped) = d.set_attach(&[0], Some(Attach { bone: 1, ..Default::default() })); assert_eq!((n, skipped.len()), (1, 0));
        let a = d.eval_pose(None, 0.0).nodes[0].world; for i in 0..6 { assert!((a[i] - before[i]).abs() < 1e-3, "rest pose unchanged: {a:?} vs {before:?}"); }
        // bone rotates 90 degrees about (100, 0) at t = 2: the node at (130, 20) swings to (100 - 20, 30)
        let p = d.eval_pose(Some(&d.anims[0].clone()), 2.0).nodes[0].world; assert!((p[4] - 80.0).abs() < 1e-2 && (p[5] - 30.0).abs() < 1e-2, "{p:?}");
        // undo: detach keeps the position
        d.set_attach(&[0], None); let b = d.eval_pose(None, 0.0).nodes[0].world; for i in 0..6 { assert!((b[i] - before[i]).abs() < 1e-3); } assert!(d.ext.scene.attach.is_empty());
    }
    #[test] fn rotation_and_scale_toggles() {
        let mut d = doc(); d.set_attach(&[0], Some(Attach { bone: 1, rot: false, scale: true }));
        let p = d.eval_pose(Some(&d.anims[0].clone()), 2.0).nodes[0].world; assert!((p[4] - 130.0).abs() < 1e-2 && (p[5] - 20.0).abs() < 1e-2, "no rotation: node only translates with the bone head: {p:?}");
        assert!((p[0] - 1.0).abs() < 1e-3 && p[1].abs() < 1e-3, "orientation stays upright");
    }
    #[test] fn scene_roundtrips_through_json() {
        let mut s = Scene::default(); s.attach.insert(3, Attach { bone: 7, rot: false, scale: true }); s.env.strength = 42.0; s.cameras.insert(5, Cam { w: 1080, h: 1920, shake: 3.0, follow: Follow { target: Some(FTarget::Bone(2)), damping: 0.7 }, ..Default::default() }); s.active_cam = Some(5);
        let j = serde_json::to_string(&s).unwrap(); let b: Scene = serde_json::from_str(&j).unwrap(); assert_eq!(s, b);
    }
    #[test] fn old_scene_json_loads() { let s: Scene = serde_json::from_str("{}").unwrap(); assert!(s.cam_export && s.env.on && s.attach.is_empty()); let e: Env = serde_json::from_str(r#"{"strength":5}"#).unwrap(); assert_eq!(e.strength, 5.0); assert_eq!(e.gravity_mul, 1.0); }
    #[test] fn env_keys_override_and_wind_is_periodic() {
        let mut e = Env::default(); e.strength = 10.0; let mut a = Anim::new(1, "x"); a.length = 2.0; a.params.insert("env:strength".into(), vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 100.0, Ease::Linear)]);
        assert!((e.at(Some(&a), 1.0).strength - 50.0).abs() < 1e-3 && (e.at(None, 1.0).strength - 10.0).abs() < 1e-6);
        e.gust = 1.0; assert!((e.wind_amp(0.3, Some(2.0)) - e.wind_amp(2.3, Some(2.0))).abs() < 1e-3, "periodic over the loop incl. gust spikes");
        let (w, g) = e.forces(0.0, 0.5, None, 1.0); assert!(w.is_finite() && g == 0.0); e.on = false; assert_eq!(e.forces(0.0, 0.5, None, 1.0), (0.0, 0.0));
    }
    #[test] fn camera_maps_frame_to_output_and_shake_is_periodic() {
        let v = CamView { world: trs(10.0, 20.0, 0.0, 1.0, 1.0), w: 200.0, h: 100.0, res: (200, 100) };
        let c = v.to_px([10.0, 20.0], 200.0); assert!((c[0] - 100.0).abs() < 1e-3 && (c[1] - 50.0).abs() < 1e-3);
        let tl = v.to_px([-90.0, 70.0], 400.0); assert!(tl[0].abs() < 1e-3 && tl[1].abs() < 1e-3, "top-left corner of the frame is pixel (0,0): {tl:?}");
        let r = CamView { world: trs(0.0, 0.0, 90.0, 1.0, 1.0), w: 200.0, h: 100.0, res: (200, 100) }; let p = r.to_px([0.0, 100.0], 200.0); assert!((p[0] - 200.0).abs() < 1e-2 && (p[1] - 50.0).abs() < 1e-2, "a camera turned 90 degrees counter-clockwise sees world-up on its right edge: {p:?}");
        let cam = Cam { shake: 5.0, shake_rot: 2.0, ..Default::default() }; let (a, b) = (cam.shake_at(0.4, Some(3.0)), cam.shake_at(3.4, Some(3.0))); for i in 0..3 { assert!((a[i] - b[i]).abs() < 1e-3); }
        assert_eq!(Cam::default().shake_at(1.0, None), [0.0; 3]);
    }
    #[test] fn camera_follow_tracks_and_damping_lags() {
        let mut d = doc(); d.nodes.push(Node { name: "cam".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } }); d.roots.push(1);
        d.nodes.push(Node { name: "t".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } }); d.roots.push(2);
        d.anims[0].nodes.entry(2).or_default().x = vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 200.0, Ease::Linear)]; let a = d.anims[0].clone();
        d.ext.scene.cameras.insert(1, Cam { follow: Follow { target: Some(FTarget::Node(2)), damping: 0.0 }, ..Default::default() });
        let p = d.eval_pose(Some(&a), 1.0).nodes[1].world; assert!((p[4] - 100.0).abs() < 1e-2, "rigid follow: {p:?}");
        d.ext.scene.cameras.get_mut(&1).unwrap().follow.damping = 0.5; clear_follow();
        let q = d.eval_pose(Some(&a), 1.0).nodes[1].world; assert!(q[4] < 99.0 && q[4] > 40.0, "damped follow lags behind: {q:?}");
        let v = d.camera_view(1, Some(&a), 1.0).unwrap(); assert!((v.w - 1920.0).abs() < 1e-3);
    }
}
