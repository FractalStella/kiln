//! Liquid layers: a viscous ribbon of liquid along a path that grows from start to end, sags, and sends down drips.
//! Everything here is a pure, stateless function of the parameters and the time `t` (deterministic previews and exports): `prims` turns
//! the parameters into a handful of tapered capsules (target pixels, y down) that the GPU shader blends into a glossy metaball-like surface.
use crate::gpu::procs::{Prim, MAX_PRIMS};
use crate::rig::{hash, V2};
use serde::{Deserialize, Serialize};

pub const MAX_DRIPS: u32 = 24;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Liquid {
    /// Path in layer-local pixels (y up, origin = layer centre). Two points = a straight stroke; more = a polyline.
    pub path: Vec<V2>,
    pub color: [f32; 3], pub opacity: f32, pub gloss: f32, pub edge_dark: f32,
    /// Ribbon radius in px, and how much it varies along the path (0..1).
    pub thickness: f32, pub thick_var: f32,
    /// Amount of liquid (scales ribbon, drip length and drop size), viscosity (slows and thickens everything), drip count / speed.
    pub amount: f32, pub viscosity: f32, pub drips: u32, pub drip_speed: f32,
    pub gravity: f32, pub sag: f32, pub wobble: f32,
    /// Seconds to grow from the first to the last path point, when the effect starts, and an optional seamless loop length (0 = free running).
    pub grow: f32, pub start: f32, pub loop_len: f32,
    /// How far (px) drops may fall below the lowest point of the path.
    pub fall: f32, pub seed: u32,
}
impl Liquid {
    pub fn new(path: Vec<V2>, scale: f32) -> Self {
        Liquid { path, color: [0.35, 0.78, 0.55], opacity: 0.85, gloss: 1.0, edge_dark: 0.45, thickness: 13.0 * scale, thick_var: 0.35, amount: 1.0, viscosity: 0.55, drips: 5, drip_speed: 1.0, gravity: 1.0, sag: 18.0 * scale, wobble: 0.5, grow: 1.5, start: 0.0, loop_len: 0.0, fall: 260.0 * scale, seed: 7 }
    }
    fn amt(&self) -> f32 { 0.55 + 0.45 * self.amount.max(0.0) }
    /// Ribbon radius scale including the amount of liquid.
    pub fn radius(&self) -> f32 { self.thickness.max(1.0) * self.amt() }
    pub fn path_len(&self) -> f32 { self.path.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum() }
    /// Bounding box (x0, y0, x1, y1; local y up) of everything the effect can draw, padded.
    pub fn bounds(&self) -> [f32; 4] {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &self.path { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); }
        if x0 > x1 { return [-32.0, -32.0, 32.0, 32.0]; }
        let r = self.radius(); let pad = r * 2.4 + 16.0 + self.wobble * r * 0.5;
        [x0 - pad, y0 - self.sag.max(0.0) - self.fall.max(0.0) - pad, x1 + pad, y1 + pad]
    }
    /// Pixel size of the layer texture.
    pub fn size(&self) -> (u32, u32) { let b = self.bounds(); (((b[2] - b[0]).ceil() as u32).clamp(8, 4096), ((b[3] - b[1]).ceil() as u32).clamp(8, 4096)) }
    /// Centre of the bounds in local coordinates; `recenter` moves the path so that this becomes the origin and returns the shift.
    pub fn centre(&self) -> V2 { let b = self.bounds(); [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0] }
    pub fn recenter(&mut self) -> V2 { let c = self.centre(); for p in &mut self.path { p[0] -= c[0]; p[1] -= c[1]; } c }
    /// A time at which the drips are well developed (used for the still preview in SETUP mode and as the baked frame of formats without animation).
    pub fn settled_t(&self) -> f32 { self.start + self.grow.max(0.0) + 2.4 }
    /// Time (s) after `start` at which the front of the ribbon has reached fraction `u` of the path.
    pub fn arrive(&self, u: f32) -> f32 { self.start + self.grow.max(0.0) * (1.0 - (1.0 - u.clamp(0.0, 1.0)).sqrt()) }
}

fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
fn rnd(seed: u32, a: u32, b: u32, c: u32) -> f32 { hash(seed as f32 * 0.713 + a as f32 * 12.9898 + b as f32 * 78.233 + c as f32 * 37.719) }

struct Poly { pts: Vec<V2>, cum: Vec<f32> }
impl Poly {
    fn new(pts: Vec<V2>) -> Self { let mut cum = vec![0.0]; for w in pts.windows(2) { cum.push(cum.last().unwrap() + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])); } Poly { pts, cum } }
    fn len(&self) -> f32 { *self.cum.last().unwrap_or(&0.0) }
    fn at(&self, s: f32) -> V2 {
        if self.pts.is_empty() { return [0.0; 2]; } if self.pts.len() == 1 { return self.pts[0]; }
        let s = s.clamp(0.0, self.len()); let i = self.cum.iter().position(|c| *c >= s).unwrap_or(self.cum.len() - 1).max(1);
        let (a, b) = (self.pts[i - 1], self.pts[i]); let seg = (self.cum[i] - self.cum[i - 1]).max(1e-6); let u = (s - self.cum[i - 1]) / seg;
        [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]
    }
}

/// The liquid at time `t` as capsules in layer-texture pixels (y down; `w`, `h` = texture size).
pub fn prims(l: &Liquid, t: f32, w: f32, h: f32) -> Vec<Prim> {
    let mut out: Vec<Prim> = vec![];
    if l.path.len() < 2 { return out; }
    // layer-local (y up, centre origin) -> texture px (y down)
    let tx = |p: V2| -> V2 { [p[0] + w / 2.0, h / 2.0 - p[1]] };
    let poly = Poly::new(l.path.iter().map(|p| tx(*p)).collect()); let total = poly.len().max(1.0);
    let r0 = l.radius(); let visc = l.viscosity.clamp(0.0, 1.0);
    let age = t - l.start; if age < 0.0 { return out; }
    let g = if l.grow <= 0.0 { 1.0 } else { let x = (age / l.grow).clamp(0.0, 1.0); 1.0 - (1.0 - x) * (1.0 - x) };
    let sag_t = l.sag * smooth((age - 0.15) / (0.8 + 2.2 * visc));
    let wob = l.wobble.max(0.0) * r0 * 0.35;
    let phase = l.seed as f32 * 0.37;
    let wob_t = t * (1.35 - visc);
    // centre line with sag (pinned at both ends) and wobble
    let centre = |s: f32| -> V2 {
        let u = s / total; let p = poly.at(s);
        let env = (std::f32::consts::PI * u).sin().max(0.0);
        [p[0] + wob * 0.5 * (std::f32::consts::TAU * (u * 1.7 - wob_t * 0.4) + phase).sin() * env,
         p[1] + sag_t * env + wob * (std::f32::consts::TAU * (u * 2.3 - wob_t * 0.6) + phase * 1.7).sin() * env]
    };
    let rad = |s: f32| -> f32 {
        let u = s / total; let n = noise_u(u * total / (r0 * 5.0) + phase, l.seed);
        r0 * (1.0 + l.thick_var * (n - 0.5) * 1.4) * (0.85 + 0.15 * (std::f32::consts::PI * u).sin())
    };
    let vis = g * total;
    if vis > 0.5 {
        let nseg = ((vis / (r0 * 1.1)).ceil() as usize).clamp(3, 64);
        let mut prev = (centre(0.0), rad(0.0));
        for j in 1..=nseg {
            let s = vis * j as f32 / nseg as f32; let cur = (centre(s), rad(s));
            out.push(Prim { a: prev.0, b: cur.0, r0: prev.1, r1: cur.1, k: 1.0 });
            prev = cur;
        }
        if g < 1.0 { out.push(Prim { a: prev.0, b: prev.0, r0: prev.1 * 1.3, r1: prev.1 * 1.3, k: 1.0 }); }   // the bulging front
        let c0 = centre(0.0); out.push(Prim { a: c0, b: c0, r0: rad(0.0) * 1.15, r1: rad(0.0) * 1.15, k: 1.0 });
    }
    // drips
    let n = l.drips.min(MAX_DRIPS) as usize; let seed = l.seed;
    let g_px = 60.0 * l.radius() * l.gravity.max(0.01) / (0.35 + 1.4 * visc);
    for i in 0..n {
        let iu = i as u32;
        let u = ((i as f32 + 0.15 + 0.7 * rnd(seed, iu, 0, 1)) / n as f32).clamp(0.02, 0.98);
        let s = u * total; let t_in = l.arrive(u) + (0.25 + 0.9 * rnd(seed, iu, 0, 2)) * (0.4 + visc);
        let tau = t - t_in; if tau < 0.0 { continue; }
        let mut per = (2.0 + 3.2 * visc) * (0.75 + 0.5 * rnd(seed, iu, 0, 3)) / l.drip_speed.max(0.05);
        if l.loop_len > 0.0 { per = l.loop_len / (l.loop_len / per).round().max(1.0); }
        let ncyc = if l.loop_len > 0.0 { (l.loop_len / per).round().max(1.0) as u32 } else { 0 };
        let k = (tau / per).floor() as i64; let c = centre(s);
        let ra = rad(s);
        let (t1, tn) = (0.62 * per, 0.07 * per);
        for j in (k - 2).max(0)..=k {
            let tj = tau - j as f32 * per; let ju = if ncyc > 0 { j as u32 % ncyc } else { j as u32 };
            let lmax = l.amt() * r0 * (2.4 + 4.6 * rnd(seed, iu, ju, 4)) * (1.15 - 0.5 * visc);
            let rh = ra * (0.62 + 0.32 * rnd(seed, iu, ju, 5)) * (0.9 + 0.2 * l.amt());
            let xo = (rnd(seed, iu, ju, 6) - 0.5) * ra * 0.5;
            let ya = c[1] + ra * 0.62; let xa = c[0] + xo * 0.2;
            if tj < t1 + tn && j == k {
                let sp = (tj / t1).clamp(0.0, 1.0); let len = lmax * sp.powf(1.7);
                let head_c = [xa + xo * sp, ya + len]; let hr = rh * (0.4 + 0.6 * smooth(sp * 1.3));
                let neck_f = if tj > t1 { 1.0 - (tj - t1) / tn } else { 1.0 };
                let rn = (hr * 0.5).min(ra * 0.7) * (1.0 - 0.5 * sp) * neck_f.max(0.0);
                let mid = [xa + (head_c[0] - xa) * 0.55, ya + (head_c[1] - ya) * 0.55];
                out.push(Prim { a: [xa, ya - ra * 0.3], b: mid, r0: ra * 0.85, r1: rn.max(0.3), k: 1.0 });
                out.push(Prim { a: mid, b: head_c, r0: rn.max(0.3), r1: hr, k: 1.0 });
                out.push(Prim { a: head_c, b: head_c, r0: hr, r1: hr, k: 1.0 });
                out.push(Prim { a: [c[0], c[1] + ra * 0.3], b: [c[0], c[1] + ra * 0.4], r0: ra * (0.95 + 0.25 * sp), r1: ra * (0.95 + 0.25 * sp), k: 1.0 });
            }
            if tj >= t1 {
                let td = tj - t1; let v = 0.25 * g_px.sqrt() + g_px * td; let fall = 0.25 * g_px.sqrt() * td + 0.5 * g_px * td * td;
                let hc = [xa + xo + wob * 0.2 * (td * 3.0 + ju as f32).sin(), ya + lmax + fall];
                if hc[1] - rh > h { continue; }
                let tail = (v * 0.045 * (1.2 - 0.6 * visc)).clamp(0.0, rh * 3.2);
                // while the neck is still attached the drop stays joined to the ribbon by a thinning thread
                if td < tn * 2.2 + 0.02 * per && j == k {
                    let f = (1.0 - td / (tn * 2.2 + 0.02 * per)).clamp(0.0, 1.0);
                    out.push(Prim { a: [xa, ya], b: hc, r0: (ra * 0.4 * f).max(0.0), r1: rh * 0.45, k: 1.0 });
                }
                out.push(Prim { a: [hc[0], hc[1] - tail], b: hc, r0: rh * 0.12, r1: rh, k: 0.7 });
                out.push(Prim { a: hc, b: hc, r0: rh, r1: rh, k: 0.7 });
            }
        }
    }
    if out.len() > MAX_PRIMS { out.truncate(MAX_PRIMS); }
    out
}
fn noise_u(x: f32, seed: u32) -> f32 { let i = x.floor(); let f = x - i; let u = f * f * (3.0 - 2.0 * f); let a = hash(i + seed as f32 * 3.1); let b = hash(i + 1.0 + seed as f32 * 3.1); a * (1.0 - u) + b * u }

/// CPU distance field (px, negative inside, plain union of the capsules) at one point: used for the coarse click-pick mask.
pub fn sdf(prims: &[Prim], p: V2) -> f32 {
    let mut d = f32::MAX;
    for q in prims { let (ba, pa) = ([q.b[0] - q.a[0], q.b[1] - q.a[1]], [p[0] - q.a[0], p[1] - q.a[1]]); let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-6)).clamp(0.0, 1.0);
        d = d.min((pa[0] - ba[0] * h).hypot(pa[1] - ba[1] * h) - (q.r0 + (q.r1 - q.r0) * h)); }
    d
}
/// 1/8-resolution alpha of the settled liquid, for `PickMask`.
pub fn pick_alpha(l: &Liquid, w: u32, h: u32) -> Vec<u8> {
    let pr = prims(l, l.settled_t(), w as f32, h as f32); let (pw, ph) = ((w + 7) / 8, (h + 7) / 8);
    (0..pw * ph).map(|k| { let (i, j) = (k % pw, k / pw); if sdf(&pr, [i as f32 * 8.0 + 4.0, j as f32 * 8.0 + 4.0]) < 4.0 { 255 } else { 0 } }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lq() -> Liquid { let mut l = Liquid::new(vec![[-200.0, 0.0], [200.0, 0.0]], 1.0); l.recenter(); l }
    #[test] fn deterministic() { let l = lq(); let (w, h) = l.size(); assert_eq!(prims(&l, 3.3, w as f32, h as f32), prims(&l, 3.3, w as f32, h as f32)); }
    #[test] fn grows_from_start_to_end() {
        let l = lq(); let (w, h) = (w_(&l), h_(&l));
        let ry = h / 2.0 - l.path[0][1]; let reach = |t: f32| prims(&l, t, w, h).iter().filter(|p| p.r0 > l.radius() * 0.5 && p.b[1] - ry > -l.radius() * 2.0 && p.b[1] - ry < l.sag + l.radius() * 2.0).map(|p| p.b[0]).fold(f32::MIN, f32::max);
        let (a, b, c) = (reach(0.3), reach(0.9), reach(1.6)); assert!(a < b && b < c, "{a} {b} {c}");
        assert!(prims(&l, -1.0, w, h).is_empty());
    }
    fn w_(l: &Liquid) -> f32 { l.size().0 as f32 } fn h_(l: &Liquid) -> f32 { l.size().1 as f32 }
    #[test] fn drips_fall_and_leave_below_the_path() {
        let l = lq(); let (w, h) = (w_(&l), h_(&l)); let mut lowest = f32::MIN;
        for k in 0..400 { let t = k as f32 * 0.025; for p in prims(&l, t, w, h) { lowest = lowest.max(p.b[1] + p.r1); } }
        assert!(lowest > h / 2.0 - l.path[0][1] + l.sag + l.radius() * 2.0, "drops never fall: {lowest}"); assert!(lowest < h + l.radius() * 6.0);
    }
    #[test] fn drops_detach() {
        // a detached drop has a primitive that is not connected (far, in y) from the ribbon centre line
        let l = lq(); let (w, h) = (w_(&l), h_(&l));
        let ribbon_y = h / 2.0 - l.path[0][1] + l.sag;
        let found = (0..400).any(|k| { let t = k as f32 * 0.025; prims(&l, t, w, h).iter().any(|p| p.a == p.b && p.a[1] > ribbon_y + l.radius() * 6.0) }); assert!(found);
    }
    #[test] fn bounds_contain_everything() {
        let l = lq(); let (w, h) = (w_(&l), h_(&l));
        for k in 0..400 { let t = k as f32 * 0.025; for p in prims(&l, t, w, h) { for q in [p.a, p.b] { assert!(q[0] - p.r0.max(p.r1) > -2.0 && q[0] + p.r0.max(p.r1) < w + 2.0, "x out of bounds at {t}: {q:?}"); assert!(q[1] - p.r0.max(p.r1) > -2.0, "top out at {t}"); } } }
    }
    #[test] fn loop_len_is_seamless() {
        let mut l = lq(); l.loop_len = 4.0; l.grow = 0.5; l.wobble = 0.0; let (w, h) = (w_(&l), h_(&l));
        let a = prims(&l, 6.0, w, h); let b = prims(&l, 10.0, w, h); assert_eq!(a.len(), b.len());
        for (p, q) in a.iter().zip(&b) { assert!((p.a[1] - q.a[1]).abs() < 1.0 && (p.b[1] - q.b[1]).abs() < 1.0, "{p:?} {q:?}"); }
    }
    #[test] fn recenter_moves_bbox_to_origin() { let mut l = Liquid::new(vec![[100.0, 500.0], [300.0, 520.0]], 1.0); let c = l.recenter(); assert!(c[0] > 150.0 && c[1] < 500.0); let b = l.bounds(); assert!(((b[0] + b[2]) / 2.0).abs() < 1e-3 && ((b[1] + b[3]) / 2.0).abs() < 1e-3); }
    #[test] fn prim_budget() { let mut l = lq(); l.drips = 99; let (w, h) = (w_(&l), h_(&l)); for k in 0..200 { assert!(prims(&l, k as f32 * 0.05, w, h).len() <= MAX_PRIMS); } }
    #[test] fn old_json_roundtrip() { let l = lq(); let s = serde_json::to_string(&l).unwrap(); assert_eq!(serde_json::from_str::<Liquid>(&s).unwrap(), l); }
}
