//! Bone physics: a per-bone angular spring (jiggle) with gravity, wind, chain propagation, rotation limits and pinning.
//! The simulation is deterministic (fixed 120 Hz steps from a pre-roll) and cached per animation, exactly like the jiggle FX; looping clips are
//! pre-rolled for whole loops with a loop-periodic wind so the result is seamless. `Doc::eval_pose` applies the cached rotation offsets, so the
//! preview, the sprite sheets / GIF / video and the baked glTF clips all see the same motion.
use super::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct BonePhys {
    pub on: bool, pub pin: bool,
    pub stiffness: f32, pub damping: f32, pub mass: f32,
    /// angular acceleration scale of gravity and its direction in degrees (-90 = down)
    pub gravity: f32, pub gravity_dir: f32,
    pub wind: f32, pub wind_dir: f32, pub wind_speed: f32, pub turbulence: f32,
    /// 0 = the bone reacts to its parent's animated motion only, 1 = it follows its parent's simulated (physical) motion
    pub chain: f32,
    pub limit: bool, pub lim_min: f32, pub lim_max: f32,
    /// how strongly the global wind (Scene / Environment) pushes this bone; 0 = unaffected
    pub wind_mul: f32,
}
impl Default for BonePhys {
    fn default() -> Self { BonePhys { on: false, pin: false, stiffness: 60.0, damping: 5.0, mass: 1.0, gravity: 0.0, gravity_dir: -90.0, wind: 0.0, wind_dir: 0.0, wind_speed: 0.8, turbulence: 0.4, chain: 0.7, limit: false, lim_min: -60.0, lim_max: 60.0, wind_mul: 1.0 } }
}
impl BonePhys { pub fn active(&self) -> bool { self.on && !self.pin } }

pub const PRESETS: &[(&str, &str)] = &[("Jiggle chain", "Springy follow-through down the whole chain"), ("Hair / tail", "Heavy, hanging, swaying with a light breeze"), ("Cloth sway", "Soft, slow, wind-driven sway")];
/// The preset for a bone at `depth` (0 = the selected bone) of the chain; deeper bones are softer and swing more.
pub fn preset(name: &str, depth: usize) -> BonePhys {
    let d = depth as f32; let base = BonePhys { on: true, ..Default::default() };
    match name {
        "Jiggle chain" => BonePhys { stiffness: (70.0 - d * 8.0).max(20.0), damping: 4.5, mass: 1.0, chain: 0.7, ..base },
        "Hair / tail" => BonePhys { stiffness: (28.0 - d * 3.0).max(8.0), damping: 2.6, mass: 1.0, gravity: 45.0, gravity_dir: -90.0, wind: 10.0, wind_dir: 0.0, wind_speed: 0.7, turbulence: 0.5, chain: 0.9, limit: true, lim_min: -75.0, lim_max: 75.0, ..base },
        "Cloth sway" => BonePhys { stiffness: (16.0 - d * 1.5).max(6.0), damping: 1.6, mass: 1.2, gravity: 14.0, gravity_dir: -90.0, wind: 22.0, wind_dir: 0.0, wind_speed: 0.55, turbulence: 0.6, chain: 0.6, limit: true, lim_min: -50.0, lim_max: 50.0, ..base },
        _ => base,
    }
}

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(true) };
    static TEST: Cell<Option<(u32, f32)>> = const { Cell::new(None) };
    static SIMS: RefCell<HashMap<u32, PSim>> = RefCell::new(HashMap::new());
}
/// Turn physics off / on for this thread's pose evaluation (the editor switches it off while a bone gizmo is being dragged).
pub fn set_enabled(on: bool) { ENABLED.with(|e| e.set(on)); }
pub fn enabled() -> bool { ENABLED.with(|e| e.get()) }
/// Bend preview used by the weight brush: (bone id, degrees) applied when posing with `anim == None` at a negative time.
pub fn set_pose_test(t: Option<(u32, f32)>) { TEST.with(|e| e.set(t)); }
pub fn pose_test() -> Option<(u32, f32)> { TEST.with(|e| e.get()) }
pub fn clear() { SIMS.with(|s| s.borrow_mut().clear()); }

const DT: f32 = 1.0 / 120.0; const MAX_STEPS: usize = 120 * 300;
struct PSim { sig: u64, bones: Vec<u32>, state: Vec<(f32, f32)>, steps: usize, traj: Vec<f32> }   // traj: steps x bones, local rotation offset in degrees
fn wrap(a: f32) -> f32 { (a + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI }
fn ang(m: &Aff) -> f32 { m[1].atan2(m[0]) }
struct Fnv(u64);
impl Fnv { fn f(&mut self, v: f32) { self.u(v.to_bits() as u64) } fn u(&mut self, v: u64) { self.0 = (self.0 ^ v).wrapping_mul(0x100000001b3); } }

/// Loop-periodic wind: sums of sines whose frequencies are whole cycles per loop (free-running when the clip does not loop).
pub fn wind_amp(speed: f32, turb: f32, seed: f32, t: f32, period: Option<f32>) -> f32 {
    let (f1, f2, f3) = match period { Some(l) => { let c = |m: f32| (speed * m * l).round().max(1.0) / l; (c(1.0), c(2.3), c(3.7)) } None => (speed, speed * 2.3, speed * 3.7) };
    let base = 0.6 + 0.4 * (TAU * f1 * t + seed).sin();
    let gust = 0.6 * (TAU * f2 * t + seed * 1.7).sin() + 0.4 * (TAU * f3 * t + seed * 2.9).sin();
    base * (1.0 + turb * 0.8 * gust)
}

impl Doc {
    fn phys_sig(&self, a: &Anim) -> u64 {
        let mut h = Fnv(0xcbf29ce484222325); h.u(a.id as u64); h.f(a.length); h.u(a.looping as u64);
        for b in &self.bones { h.u(b.id as u64); h.u(b.parent.map_or(u64::MAX, |p| p as u64)); for v in [b.x, b.y, b.rot, b.sx, b.sy, b.len] { h.f(v); }
            let p = &b.phys; h.u(p.on as u64 | (p.pin as u64) << 1 | (p.limit as u64) << 2); for v in [p.stiffness, p.damping, p.mass, p.gravity, p.gravity_dir, p.wind, p.wind_dir, p.wind_speed, p.turbulence, p.chain, p.lim_min, p.lim_max, p.wind_mul] { h.f(v); }
            if let Some(tr) = a.bones.get(&b.id) { for ch in Chan::ALL { for k in tr.chan(ch) { for v in [k.t, k.v, k.hl[0], k.hl[1], k.hr[0], k.hr[1]] { h.f(v); } h.u(k.e as u64 | (k.ht as u64) << 8); } } } }
        for v in self.ext.scene.env.fields() { h.f(v); }
        let mut env_keys: Vec<(&String, &Vec<Key>)> = a.params.iter().filter(|(k, _)| k.starts_with("env:")).collect(); env_keys.sort_by(|x, y| x.0.cmp(y.0));
        for (n, ks) in env_keys { for c in n.bytes() { h.u(c as u64); } for k in ks { for v in [k.t, k.v, k.hl[0], k.hl[1], k.hr[0], k.hr[1]] { h.f(v); } h.u(k.e as u64 | (k.ht as u64) << 8); } }
        h.0
    }
    /// Simulated local rotation offsets (degrees) of every active physics bone at time `t`, or None when no bone has physics.
    pub fn phys_dev(&self, a: &Anim, t: f32) -> Option<HashMap<u32, f32>> {
        if !enabled() || !self.bones.iter().any(|b| b.phys.active()) { return None; }
        let sig = self.phys_sig(a); let l = a.length; let looping = a.looping && l > 0.0;
        let pre = if looping { l * (1.5 / l).max(2.0).ceil() } else { 1.0 };
        let fi = ((t.max(0.0) + pre) / DT).max(0.0); let i0 = fi.floor() as usize; let frac = fi - i0 as f32;
        let need = (i0 + 2).min(MAX_STEPS);
        let mut sim = SIMS.with(|s| s.borrow_mut().remove(&a.id)).filter(|s| s.sig == sig);
        if sim.is_none() {
            // topological order (parents first)
            let ids: Vec<u32> = self.bones.iter().filter(|b| b.phys.active()).map(|b| b.id).collect();
            sim = Some(PSim { sig, state: vec![(f32::NAN, 0.0); ids.len()], bones: ids, steps: 0, traj: vec![] });
        }
        let mut sim = sim.unwrap();
        let order = self.bone_order(); let seed_of = |id: u32| (id % 97) as f32 * 0.7;
        while sim.steps < need {
            let step = sim.steps; let sim_t = step as f32 * DT - pre;
            let tt = if looping { sim_t.rem_euclid(l) } else { sim_t.max(0.0) };
            let bp = self.eval_bones(Some(a), tt, None);
            let mut fin: HashMap<u32, Aff> = HashMap::new(); let mut row = vec![0.0f32; sim.bones.len()];
            for &id in &order {
                let b = self.bones.iter().find(|b| b.id == id).unwrap(); let me = &bp[&id];
                let par = b.parent.filter(|p| bp.contains_key(p)); let pf = par.map_or(IDENT, |p| fin[&p]);
                let slot = sim.bones.iter().position(|x| *x == id); let mut dev_local = 0.0f32;
                if let Some(si) = slot {
                    let ph = &b.phys; let rot = me.prot.to_radians();
                    let base = match par { Some(p) => { let pa = ang(&bp[&p].world); pa + ph.chain.clamp(0.0, 1.0) * wrap(ang(&pf) - pa) } None => 0.0 };
                    let target = base + rot;
                    let (mut phi, mut om) = sim.state[si]; if phi.is_nan() { phi = target; om = 0.0; }
                    let (sn, cs) = phi.sin_cos(); let m = ph.mass.max(0.05);
                    let g = ph.gravity_dir.to_radians(); let cross_g = cs * g.sin() - sn * g.cos();
                    let w = ph.wind_dir.to_radians(); let cross_w = cs * w.sin() - sn * w.cos();
                    let wf = ph.wind * wind_amp(ph.wind_speed, ph.turbulence, seed_of(id), tt, if looping { Some(l) } else { None });
                    let env = self.ext.scene.env.at(Some(a), tt); let (we, ge) = env.forces(phi, tt, if looping { Some(l) } else { None }, ph.wind_mul); let gmul = if env.on { env.gravity_mul } else { 1.0 };   // global wind + gravity (Scene / Environment)
                    let alpha = (ph.stiffness * wrap(target - phi) - ph.damping * om + wf * cross_w + we) / m + ph.gravity * gmul * cross_g + ge;
                    om += alpha * DT; phi += om * DT;
                    let mut dev = wrap(phi - target);
                    if ph.limit { let (lo, hi) = (ph.lim_min.min(ph.lim_max).to_radians(), ph.lim_min.max(ph.lim_max).to_radians()); if dev < lo { dev = lo; om = 0.0; } else if dev > hi { dev = hi; om = 0.0; } phi = target + dev; }
                    sim.state[si] = (phi, om);
                    dev_local = wrap(phi - (ang(&pf) + rot)).to_degrees();
                    row[si] = dev_local;
                }
                let local = trs(me.x, me.y, me.prot + dev_local, me.sx, me.sy); fin.insert(id, mul(&pf, &local));
            }
            sim.traj.extend_from_slice(&row); sim.steps += 1;
        }
        let nb = sim.bones.len(); let last = sim.steps.saturating_sub(1);
        let (ia, ib) = (i0.min(last), (i0 + 1).min(last));
        let out = sim.bones.iter().enumerate().map(|(k, id)| (*id, sim.traj[ia * nb + k] + (sim.traj[ib * nb + k] - sim.traj[ia * nb + k]) * frac)).collect();
        SIMS.with(|s| s.borrow_mut().insert(a.id, sim)); Some(out)
    }
    /// bone ids, parents before children
    pub fn bone_order(&self) -> Vec<u32> {
        let mut out: Vec<u32> = vec![]; let mut seen = std::collections::HashSet::new();
        fn visit(d: &Doc, id: u32, depth: usize, seen: &mut std::collections::HashSet<u32>, out: &mut Vec<u32>) {
            if !seen.insert(id) { return; } let Some(b) = d.bones.iter().find(|b| b.id == id) else { return };
            if depth < 64 { if let Some(p) = b.parent { visit(d, p, depth + 1, seen, out); } } out.push(id);
        }
        for b in &self.bones { visit(self, b.id, 0, &mut seen, &mut out); } out
    }
    /// descendants of `id` (excluding itself) with their depth below it
    pub fn bone_descendants(&self, id: u32) -> Vec<(u32, usize)> {
        let mut out = vec![]; let mut stack = vec![(id, 0usize)];
        while let Some((b, d)) = stack.pop() { for c in self.bones.iter().filter(|c| c.parent == Some(b)) { if out.len() > 4096 { return out; } out.push((c.id, d + 1)); stack.push((c.id, d + 1)); } }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc() -> Doc {
        let mut d = Doc { width: 100, height: 100, nodes: vec![], roots: vec![], notes: vec![], bones: vec![], anims: vec![], next_id: 100, ext: Default::default(), fx: Default::default() };
        let b = |id: u32, parent: Option<u32>| Bone { id, name: format!("b{id}"), parent, x: if parent.is_some() { 50.0 } else { 0.0 }, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, len: 50.0, phys: BonePhys::default() };
        d.bones = vec![b(1, None), b(2, Some(1)), b(3, Some(2))]; let mut a = Anim::new(7, "wave"); a.length = 2.0;
        let tr = a.bones.entry(1).or_default(); tr.rot = vec![Key::new(0.0, 0.0, Ease::Smooth), Key::new(1.0, 40.0, Ease::Smooth), Key::new(2.0, 0.0, Ease::Smooth)]; d.anims.push(a); d
    }
    #[test] fn off_by_default_and_no_effect() { let d = doc(); let a = &d.anims[0]; assert!(d.phys_dev(a, 0.5).is_none()); }
    #[test] fn deterministic_and_lags_behind_the_animation() {
        let mut d = doc(); for id in [2, 3] { d.bones.iter_mut().find(|b| b.id == id).unwrap().phys = preset("Jiggle chain", id as usize - 2); }
        let a = d.anims[0].clone(); let p1 = d.eval_pose(Some(&a), 0.7); clear(); let p2 = d.eval_pose(Some(&a), 0.7);
        assert_eq!(p1.bones[&3].world, p2.bones[&3].world, "same result after a cache clear");
        // evaluating in another order must not change anything
        clear(); let _ = d.eval_pose(Some(&a), 1.9); let p3 = d.eval_pose(Some(&a), 0.7); assert_eq!(p1.bones[&3].world, p3.bones[&3].world);
        let none = { let mut d2 = doc(); d2.anims[0] = a.clone(); d2.eval_pose(Some(&a), 0.7) };
        assert!((p1.bones[&3].world[5] - none.bones[&3].world[5]).abs() > 0.5, "physics must move the tip");
        assert!((p1.bones[&2].prot - 0.0).abs() < 1e-4 && p1.bones[&2].rot != 0.0);
    }
    #[test] fn looping_clip_is_seamless_and_gravity_hangs_down() {
        let mut d = doc(); for id in [2, 3] { d.bones.iter_mut().find(|b| b.id == id).unwrap().phys = preset("Hair / tail", 0); }
        let a = d.anims[0].clone(); let (s, e) = (d.eval_pose(Some(&a), 0.0), d.eval_pose(Some(&a), 2.0));
        assert!((s.bones[&3].world[5] - e.bones[&3].world[5]).abs() < 4.0 && (s.bones[&3].world[4] - e.bones[&3].world[4]).abs() < 4.0, "loop seam: {:?} vs {:?}", s.bones[&3].world, e.bones[&3].world);
        assert!(wind_amp(1.0, 0.5, 0.3, 0.25, Some(2.0)).is_finite());
        assert!((wind_amp(0.9, 0.7, 1.0, 0.3, Some(2.0)) - wind_amp(0.9, 0.7, 1.0, 2.3, Some(2.0))).abs() < 1e-3, "wind is periodic over the loop");
    }
    #[test] fn limits_clamp_and_pin_disables() {
        let mut d = doc(); { let b = d.bones.iter_mut().find(|b| b.id == 2).unwrap(); b.phys = BonePhys { on: true, stiffness: 5.0, gravity: 300.0, limit: true, lim_min: -10.0, lim_max: 10.0, ..Default::default() }; }
        let a = d.anims[0].clone(); for i in 0..20 { let t = i as f32 * 0.1; let p = d.eval_pose(Some(&a), t); let dev = p.bones[&2].rot - p.bones[&2].prot; assert!(dev.abs() <= 10.5, "t {t}: dev {dev}"); }
        d.bones.iter_mut().find(|b| b.id == 2).unwrap().phys.pin = true; assert!(d.phys_dev(&a, 0.3).is_none());
    }
    #[test] fn global_wind_pushes_simulated_bones_only_and_respects_the_multiplier() {
        let mut d = doc(); for id in [2, 3] { d.bones.iter_mut().find(|b| b.id == id).unwrap().phys = BonePhys { on: true, ..Default::default() }; }
        let a = d.anims[0].clone(); let calm = d.eval_pose(Some(&a), 1.2).bones[&3].world;
        d.ext.scene.env.strength = 200.0; d.ext.scene.env.dir = 90.0; clear();
        let windy = d.eval_pose(Some(&a), 1.2).bones[&3].world; assert!((windy[5] - calm[5]).abs() > 1.0, "wind must move the tip: {calm:?} vs {windy:?}");
        clear(); let again = d.eval_pose(Some(&a), 1.2).bones[&3].world; assert_eq!(windy, again, "deterministic");
        for id in [2, 3] { d.bones.iter_mut().find(|b| b.id == id).unwrap().phys.wind_mul = 0.0; } clear();
        let immune = d.eval_pose(Some(&a), 1.2).bones[&3].world; assert!((immune[5] - calm[5]).abs() < 1e-3, "wind_mul 0 ignores the global wind");
        d.bones.iter_mut().find(|b| b.id == 2).unwrap().phys.wind_mul = 1.0; d.ext.scene.env.on = false; clear();
        let off = d.eval_pose(Some(&a), 1.2).bones[&3].world; assert!((off[5] - calm[5]).abs() < 1e-3, "global switch off");
        // a keyed strength track replaces the base value: constant keys give exactly the un-keyed result, and the tracks take part in the cache signature
        d.ext.scene.env.on = true; d.bones.iter_mut().find(|b| b.id == 2).unwrap().phys.wind_mul = 1.0; d.ext.scene.env.strength = 300.0; clear();
        let plain = d.eval_pose(Some(&a), 1.0).bones[&3].world; d.ext.scene.env.strength = 0.0;
        d.anims[0].params.insert("env:strength".into(), vec![Key::new(0.0, 300.0, Ease::Linear), Key::new(2.0, 300.0, Ease::Linear)]); let a2 = d.anims[0].clone();
        let keyed = d.eval_pose(Some(&a2), 1.0).bones[&3].world; for i in 0..6 { assert!((plain[i] - keyed[i]).abs() < 1e-2, "{plain:?} vs {keyed:?}"); }
        d.anims[0].params.insert("env:strength".into(), vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 0.0, Ease::Linear)]); let a3 = d.anims[0].clone();
        let none = d.eval_pose(Some(&a3), 1.0).bones[&3].world; assert!((none[5] - plain[5]).abs() > 1.0, "editing the keys invalidates the cached simulation");
    }
    #[test] fn old_bones_deserialize() { let b: Bone = serde_json::from_str(r#"{"id":1,"name":"a","parent":null,"x":0,"y":0,"rot":0,"sx":1,"sy":1,"len":10}"#).unwrap(); assert!(!b.phys.on && b.phys.stiffness > 0.0); }
}
