use super::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct BonePhys {
    pub on: bool,
    pub pin: bool,
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
    pub gravity: f32,
    pub gravity_dir: f32,
    pub wind: f32,
    pub wind_dir: f32,
    pub wind_speed: f32,
    pub turbulence: f32,
    pub chain: f32,
    pub limit: bool,
    pub lim_min: f32,
    pub lim_max: f32,
    pub wind_mul: f32,
}
impl Default for BonePhys {
    fn default() -> Self {
        BonePhys {
            on: false,
            pin: false,
            stiffness: 60.0,
            damping: 5.0,
            mass: 1.0,
            gravity: 0.0,
            gravity_dir: -90.0,
            wind: 0.0,
            wind_dir: 0.0,
            wind_speed: 0.8,
            turbulence: 0.4,
            chain: 0.7,
            limit: false,
            lim_min: -60.0,
            lim_max: 60.0,
            wind_mul: 1.0,
        }
    }
}
impl BonePhys {
    pub fn active(&self) -> bool {
        self.on && !self.pin
    }
}

pub const PRESETS: &[(&str, &str)] = &[
    ("Jiggle chain", "Springy follow-through down the whole chain"),
    ("Hair / tail", "Heavy, hanging, swaying with a light breeze"),
    ("Cloth sway", "Soft, slow, wind-driven sway"),
];
pub fn preset(name: &str, depth: usize) -> BonePhys {
    let d = depth as f32;
    let base = BonePhys { on: true, ..Default::default() };
    match name {
        "Jiggle chain" => BonePhys { stiffness: (70.0 - d * 8.0).max(20.0), damping: 4.5, mass: 1.0, chain: 0.7, ..base },
        "Hair / tail" => BonePhys {
            stiffness: (28.0 - d * 3.0).max(8.0),
            damping: 2.6,
            mass: 1.0,
            gravity: 45.0,
            gravity_dir: -90.0,
            wind: 10.0,
            wind_dir: 0.0,
            wind_speed: 0.7,
            turbulence: 0.5,
            chain: 0.9,
            limit: true,
            lim_min: -75.0,
            lim_max: 75.0,
            ..base
        },
        "Cloth sway" => BonePhys {
            stiffness: (16.0 - d * 1.5).max(6.0),
            damping: 1.6,
            mass: 1.2,
            gravity: 14.0,
            gravity_dir: -90.0,
            wind: 22.0,
            wind_dir: 0.0,
            wind_speed: 0.55,
            turbulence: 0.6,
            chain: 0.6,
            limit: true,
            lim_min: -50.0,
            lim_max: 50.0,
            ..base
        },
        _ => base,
    }
}

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(true) };
    static TEST: Cell<Option<(u32, f32)>> = const { Cell::new(None) };
    static SIMS: RefCell<HashMap<u32, PSim>> = RefCell::new(HashMap::new());
}
pub fn set_enabled(on: bool) {
    ENABLED.with(|e| e.set(on));
}
pub fn enabled() -> bool {
    ENABLED.with(|e| e.get())
}
pub fn set_pose_test(t: Option<(u32, f32)>) {
    TEST.with(|e| e.set(t));
}
pub fn pose_test() -> Option<(u32, f32)> {
    TEST.with(|e| e.get())
}
pub fn clear() {
    SIMS.with(|s| s.borrow_mut().clear());
}

const DT: f32 = 1.0 / 120.0;
/// Half an hour: later moments of a clip show the pose of this one.
const MAX_STEPS: usize = 120 * 1800;
/// How long a looping clip runs before its first moment, so the bones already swing as at its end. Long loops need no
/// whole round for that.
const RUN_UP: f32 = 30.0;
struct PSim {
    sig: u64,
    bones: Vec<u32>,
    state: Vec<(f32, f32)>,
    steps: usize,
    traj: Vec<f32>,
}
fn ang(m: &Aff) -> f32 {
    m[1].atan2(m[0])
}
struct Fnv(u64);
impl Fnv {
    fn f(&mut self, v: f32) {
        self.u(v.to_bits() as u64)
    }
    fn u(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x100000001b3);
    }
}

pub fn wind_amp(speed: f32, turb: f32, seed: f32, t: f32, period: Option<f32>) -> f32 {
    let (f1, f2, f3) = match period {
        Some(l) => {
            let c = |m: f32| (speed * m * l).round().max(1.0) / l;
            (c(1.0), c(2.3), c(3.7))
        }
        None => (speed, speed * 2.3, speed * 3.7),
    };
    let base = 0.6 + 0.4 * (TAU * f1 * t + seed).sin();
    let gust = 0.6 * (TAU * f2 * t + seed * 1.7).sin() + 0.4 * (TAU * f3 * t + seed * 2.9).sin();
    base * (1.0 + turb * 0.8 * gust)
}

impl Doc {
    fn phys_sig(&self, a: &Anim) -> u64 {
        let mut h = Fnv(0xcbf29ce484222325);
        h.u(a.id as u64);
        h.f(a.length);
        h.u(a.looping as u64);
        for b in &self.bones {
            h.u(b.id as u64);
            h.u(b.parent.map_or(u64::MAX, |p| p as u64));
            for v in [b.x, b.y, b.rot, b.sx, b.sy, b.len] {
                h.f(v);
            }
            let p = &b.phys;
            h.u(p.on as u64 | (p.pin as u64) << 1 | (p.limit as u64) << 2);
            for v in [
                p.stiffness,
                p.damping,
                p.mass,
                p.gravity,
                p.gravity_dir,
                p.wind,
                p.wind_dir,
                p.wind_speed,
                p.turbulence,
                p.chain,
                p.lim_min,
                p.lim_max,
                p.wind_mul,
            ] {
                h.f(v);
            }
            if let Some(tr) = a.bones.get(&b.id) {
                for ch in Chan::ALL {
                    for k in tr.chan(ch) {
                        for v in [k.t, k.v, k.hl[0], k.hl[1], k.hr[0], k.hr[1]] {
                            h.f(v);
                        }
                        h.u(k.e as u64 | (k.ht as u64) << 8);
                    }
                }
            }
        }
        for v in self.ext.scene.env.fields() {
            h.f(v);
        }
        let mut env_keys: Vec<(&String, &Vec<Key>)> = a.params.iter().filter(|(k, _)| k.starts_with("env:")).collect();
        env_keys.sort_by(|x, y| x.0.cmp(y.0));
        for (n, ks) in env_keys {
            for c in n.bytes() {
                h.u(c as u64);
            }
            for k in ks {
                for v in [k.t, k.v, k.hl[0], k.hl[1], k.hr[0], k.hr[1]] {
                    h.f(v);
                }
                h.u(k.e as u64 | (k.ht as u64) << 8);
            }
        }
        h.0
    }
    pub fn phys_dev(&self, a: &Anim, t: f32) -> Option<HashMap<u32, f32>> {
        if !enabled() || !self.bones.iter().any(|b| b.phys.active()) {
            return None;
        }
        let sig = self.phys_sig(a);
        let l = a.length;
        let looping = a.looping && l > 0.0;
        let pre = if looping { (l * (1.5 / l).max(2.0).ceil()).min(RUN_UP.max(l)) } else { 1.0 };
        let fi = ((t.max(0.0) + pre) / DT).max(0.0);
        let i0 = fi.floor() as usize;
        let frac = fi - i0 as f32;
        let need = (i0 + 2).min(MAX_STEPS);
        let mut sim = SIMS.with(|s| s.borrow_mut().remove(&a.id)).filter(|s| s.sig == sig);
        if sim.is_none() {
            let ids: Vec<u32> = self.bones.iter().filter(|b| b.phys.active()).map(|b| b.id).collect();
            sim = Some(PSim { sig, state: vec![(f32::NAN, 0.0); ids.len()], bones: ids, steps: 0, traj: vec![] });
        }
        let mut sim = sim.unwrap();
        let order = self.bone_order();
        let bones: HashMap<u32, &Bone> = self.bones.iter().map(|b| (b.id, b)).collect();
        let seed_of = |id: u32| (id % 97) as f32 * 0.7;
        while sim.steps < need {
            let step = sim.steps;
            let sim_t = step as f32 * DT - pre;
            let tt = if looping { sim_t.rem_euclid(l) } else { sim_t.max(0.0) };
            let bp = self.eval_bones(Some(a), tt, None);
            let mut fin: HashMap<u32, Aff> = HashMap::new();
            let mut row = vec![0.0f32; sim.bones.len()];
            for &id in &order {
                let b = bones[&id];
                let me = &bp[&id];
                let par = b.parent.filter(|p| bp.contains_key(p));
                let pf = par.map_or(IDENT, |p| fin[&p]);
                let slot = sim.bones.iter().position(|x| *x == id);
                let mut dev_local = 0.0f32;
                if let Some(si) = slot {
                    let ph = &b.phys;
                    let rot = me.prot.to_radians();
                    let base = match par {
                        Some(p) => {
                            let pa = ang(&bp[&p].world);
                            pa + ph.chain.clamp(0.0, 1.0) * crate::util::geom::short_turn(ang(&pf) - pa)
                        }
                        None => 0.0,
                    };
                    let target = base + rot;
                    let (mut phi, mut om) = sim.state[si];
                    if phi.is_nan() {
                        phi = target;
                        om = 0.0;
                    }
                    let (sn, cs) = phi.sin_cos();
                    let m = ph.mass.max(0.05);
                    let g = ph.gravity_dir.to_radians();
                    let cross_g = cs * g.sin() - sn * g.cos();
                    let w = ph.wind_dir.to_radians();
                    let cross_w = cs * w.sin() - sn * w.cos();
                    let wf = ph.wind * wind_amp(ph.wind_speed, ph.turbulence, seed_of(id), tt, if looping { Some(l) } else { None });
                    let env = self.ext.scene.env.at(Some(a), tt);
                    let (we, ge) = env.forces(phi, tt, if looping { Some(l) } else { None }, ph.wind_mul);
                    let gmul = if env.on { env.gravity_mul } else { 1.0 };
                    let alpha = (ph.stiffness * crate::util::geom::short_turn(target - phi) - ph.damping * om + wf * cross_w + we) / m
                        + ph.gravity * gmul * cross_g
                        + ge;
                    om += alpha * DT;
                    phi += om * DT;
                    let mut dev = crate::util::geom::short_turn(phi - target);
                    if ph.limit {
                        let (lo, hi) = (ph.lim_min.min(ph.lim_max).to_radians(), ph.lim_min.max(ph.lim_max).to_radians());
                        if dev < lo {
                            dev = lo;
                            om = 0.0;
                        } else if dev > hi {
                            dev = hi;
                            om = 0.0;
                        }
                        phi = target + dev;
                    }
                    sim.state[si] = (phi, om);
                    dev_local = crate::util::geom::short_turn(phi - (ang(&pf) + rot)).to_degrees();
                    row[si] = dev_local;
                }
                let local = trs(me.x, me.y, me.prot + dev_local, me.sx, me.sy);
                fin.insert(id, mul(&pf, &local));
            }
            sim.traj.extend_from_slice(&row);
            sim.steps += 1;
        }
        let nb = sim.bones.len();
        let last = sim.steps.saturating_sub(1);
        let (ia, ib) = (i0.min(last), (i0 + 1).min(last));
        let out = sim
            .bones
            .iter()
            .enumerate()
            .map(|(k, id)| (*id, sim.traj[ia * nb + k] + (sim.traj[ib * nb + k] - sim.traj[ia * nb + k]) * frac))
            .collect();
        SIMS.with(|s| s.borrow_mut().insert(a.id, sim));
        Some(out)
    }
    pub fn bone_order(&self) -> Vec<u32> {
        let mut out: Vec<u32> = vec![];
        let mut seen = std::collections::HashSet::new();
        fn visit(d: &Doc, id: u32, depth: usize, seen: &mut std::collections::HashSet<u32>, out: &mut Vec<u32>) {
            if !seen.insert(id) {
                return;
            }
            let Some(b) = d.bones.iter().find(|b| b.id == id) else { return };
            if depth < 64 {
                if let Some(p) = b.parent {
                    visit(d, p, depth + 1, seen, out);
                }
            }
            out.push(id);
        }
        for b in &self.bones {
            visit(self, b.id, 0, &mut seen, &mut out);
        }
        out
    }
    pub fn bone_descendants(&self, id: u32) -> Vec<(u32, usize)> {
        let mut out = vec![];
        let mut stack = vec![(id, 0usize)];
        while let Some((b, d)) = stack.pop() {
            for c in self.bones.iter().filter(|c| c.parent == Some(b)) {
                if out.len() > 4096 {
                    return out;
                }
                out.push((c.id, d + 1));
                stack.push((c.id, d + 1));
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/rig2d/rig/phys/tests.rs"]
mod tests;
