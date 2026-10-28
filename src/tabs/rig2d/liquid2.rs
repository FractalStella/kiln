//! Liquid 2: the look (colours, gradient, subsurface, fresnel, specular, refraction, foam, streaks, noise, outline, texture, glow, presets), gravity-driven
//! Pour mode (ballistic drips along any gravity direction, viscosity resists) and Jet mode (a stream shot from the path's first vertex, the SOURCE, to its last
//! vertex, the TARGET, along a ballistic arc, with an impact splash, puddle, stains and ambient splatter). Pure functions of the parameters and the time `t`.
use super::liquid::Liquid;
use crate::rig::V2;
use serde::{Deserialize, Serialize};

pub const MAX_P: usize = 900;
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub enum Mode { #[default] Pour, Jet }
impl Mode { pub fn label(self) -> &'static str { match self { Mode::Pour => "Pour", Mode::Jet => "Jet" } } }

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Look {
    pub edge_col: [f32; 3], pub edge_mix: f32, pub hl_col: [f32; 3], pub drip_col: [f32; 3], pub drip_mix: f32,
    /// opacity at the thickest part relative to the rim (0 = uniform, 0.42 = classic)
    pub falloff: f32,
    pub sss_col: [f32; 3], pub sss: f32, pub fresnel: f32, pub fresnel_pow: f32,
    pub spec_pow: f32, pub light_dir: f32, pub light_h: f32, pub refract: f32,
    pub foam: f32, pub streaks: f32, pub noise: f32, pub noise_scale: f32, pub edge_soft: f32, pub profile: f32,
    pub outline: f32, pub outline_col: [f32; 3], pub glow: f32, pub glow_col: [f32; 3],
    pub tex: Option<u32>, pub tex_scale: f32, pub tex_strength: f32,
}
impl Default for Look {
    fn default() -> Self { Look { edge_col: [0.1, 0.3, 0.2], edge_mix: 0.0, hl_col: [1.0, 1.0, 1.0], drip_col: [0.35, 0.78, 0.55], drip_mix: 0.0, falloff: 0.42, sss_col: [0.5, 1.0, 0.7], sss: 0.0, fresnel: 0.0, fresnel_pow: 3.0,
        spec_pow: 38.0, light_dir: 125.0, light_h: 0.64, refract: 0.0, foam: 0.0, streaks: 0.0, noise: 0.0, noise_scale: 40.0, edge_soft: 1.0, profile: 1.0, outline: 0.0, outline_col: [0.05, 0.1, 0.08], glow: 0.0, glow_col: [0.4, 1.0, 0.6],
        tex: None, tex_scale: 1.0, tex_strength: 0.0 } }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Jet {
    /// seconds the head needs from SOURCE to TARGET, seconds the jet keeps emitting
    pub travel: f32, pub duration: f32,
    /// bursts instead of one continuous stream: bursts per second and the length of each (s)
    pub pulses: bool, pub rate: f32, pub burst: f32,
    /// extra arc height (px, + bulges against gravity); `gravity_arc` adds the height a ballistic shot needs under the current gravity
    pub arc_height: f32, pub gravity_arc: bool,
    /// radius at the head relative to the source (0 = same, 1 = a point); head bulb size
    pub taper: f32, pub bulb: f32,
    pub turbulence: f32, pub turb_freq: f32, pub breakup: f32,
    /// droplets thrown off along the stream per second and their sideways speed
    pub ambient: f32, pub ambient_speed: f32,
}
impl Default for Jet { fn default() -> Self { Jet { travel: 0.7, duration: 2.0, pulses: false, rate: 1.6, burst: 0.3, arc_height: 0.0, gravity_arc: true, taper: 0.3, bulb: 1.2, turbulence: 0.3, turb_freq: 2.0, breakup: 0.0, ambient: 0.0, ambient_speed: 60.0 } } }
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Splat {
    pub on: bool, pub count: u32, pub spread: f32, pub speed: f32, pub size: f32, pub size_var: f32, pub life: f32, pub dir_offset: f32,
    pub puddle: f32, pub puddle_r: f32, pub puddle_drips: u32, pub puddle_fade: f32,
    /// stains left behind by landing droplets (max per impact), seconds until they fade (0 = permanent), distance of the landing line past the target along gravity
    pub stains: u32, pub stain_fade: f32, pub floor: f32, pub seed: u32,
}
impl Default for Splat { fn default() -> Self { Splat { on: true, count: 16, spread: 120.0, speed: 260.0, size: 6.0, size_var: 0.6, life: 1.1, dir_offset: 0.0, puddle: 90.0, puddle_r: 9.0, puddle_drips: 2, puddle_fade: 0.0, stains: 4, stain_fade: 0.0, floor: 30.0, seed: 3 } } }

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct LiquidV2 {
    pub mode: Mode, pub look: Look, pub jet: Jet, pub splat: Splat,
    /// gravity direction in degrees (layer space, y up; -90 = down)
    pub gravity_dir: f32,
    /// drip length multiplier
    pub stretch: f32,
}
impl Default for LiquidV2 { fn default() -> Self { LiquidV2 { mode: Mode::Pour, look: Look::default(), jet: Jet::default(), splat: Splat::default(), gravity_dir: -90.0, stretch: 1.0 } } }
impl LiquidV2 {
    /// Pixel-size parameters scaled to the document.
    pub fn scaled(scale: f32) -> Self { let mut v = LiquidV2::default(); v.splat.speed *= scale; v.splat.size *= scale; v.splat.puddle *= scale; v.splat.puddle_r *= scale; v.splat.floor *= scale; v.jet.ambient_speed *= scale; v }
}

/// Look presets.
pub const PRESETS: [&str; 8] = ["Classic", "Water", "Milk", "Honey", "Slime", "Blood", "Oil", "Glow-goo"];
pub fn apply_preset(l: &mut Liquid, name: &str) {
    let keep = (l.v2.look.tex, l.v2.look.tex_scale); let mut k = Look::default(); k.tex = keep.0; k.tex_scale = keep.1;
    let (col, op, gloss, edge, visc): ([f32; 3], f32, f32, f32, f32) = match name {
        "Water" => { k.edge_col = [0.5, 0.8, 1.0]; k.edge_mix = 0.5; k.fresnel = 0.8; k.refract = 8.0; k.falloff = 0.7; k.spec_pow = 60.0; k.foam = 0.15; k.sss = 0.2; k.sss_col = [0.3, 0.7, 1.0]; ([0.45, 0.72, 0.95], 0.45, 1.4, 0.15, 0.1) }
        "Milk" => { k.edge_col = [0.85, 0.88, 0.95]; k.edge_mix = 0.6; k.falloff = 0.05; k.sss = 0.35; k.sss_col = [1.0, 0.95, 0.9]; k.spec_pow = 24.0; k.noise = 0.1; ([0.97, 0.97, 0.95], 0.97, 0.7, 0.1, 0.35) }
        "Honey" => { k.edge_col = [0.55, 0.25, 0.02]; k.edge_mix = 0.7; k.sss = 0.6; k.sss_col = [1.0, 0.65, 0.1]; k.fresnel = 0.3; k.refract = 5.0; k.falloff = 0.5; k.spec_pow = 50.0; k.streaks = 0.2; ([0.95, 0.62, 0.1], 0.88, 1.3, 0.3, 0.92) }
        "Slime" => { k.edge_col = [0.1, 0.45, 0.1]; k.edge_mix = 0.6; k.sss = 0.5; k.sss_col = [0.7, 1.0, 0.3]; k.foam = 0.5; k.noise = 0.25; k.drip_col = [0.5, 1.0, 0.3]; k.drip_mix = 0.5; k.spec_pow = 30.0; ([0.4, 0.85, 0.2], 0.9, 1.1, 0.4, 0.75) }
        "Blood" => { k.edge_col = [0.25, 0.0, 0.02]; k.edge_mix = 0.8; k.sss = 0.35; k.sss_col = [0.9, 0.05, 0.05]; k.drip_col = [0.5, 0.0, 0.03]; k.drip_mix = 0.4; k.falloff = 0.2; k.spec_pow = 70.0; k.streaks = 0.15; ([0.62, 0.02, 0.05], 0.95, 1.2, 0.35, 0.55) }
        "Oil" => { k.edge_col = [0.05, 0.03, 0.08]; k.edge_mix = 0.8; k.fresnel = 1.0; k.hl_col = [0.8, 0.9, 1.0]; k.refract = 6.0; k.falloff = 0.15; k.spec_pow = 90.0; k.noise = 0.3; k.noise_scale = 18.0; k.sss = 0.25; k.sss_col = [0.3, 0.9, 0.6]; ([0.07, 0.06, 0.08], 0.92, 1.8, 0.1, 0.8) }
        "Glow-goo" => { k.edge_col = [0.0, 0.5, 0.35]; k.edge_mix = 0.6; k.sss = 0.8; k.sss_col = [0.3, 1.0, 0.7]; k.glow = 0.9; k.glow_col = [0.3, 1.0, 0.65]; k.foam = 0.25; k.fresnel = 0.5; k.falloff = 0.3; ([0.2, 0.95, 0.6], 0.8, 0.9, 0.1, 0.7) }
        _ => ([0.35, 0.78, 0.55], 0.85, 1.0, 0.45, 0.55),
    };
    k.drip_col = if k.drip_mix > 0.0 { k.drip_col } else { col };
    l.color = col; l.opacity = op; l.gloss = gloss; l.edge_dark = edge; l.viscosity = visc; l.v2.look = k;
}

// ------------------------------------------------------------------ small helpers
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P { pub a: V2, pub b: V2, pub r0: f32, pub r1: f32, pub k: f32, pub kind: f32 }
fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
pub fn h(seed: u32, a: u32, b: u32, c: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B1) ^ a.wrapping_mul(0x85EB_CA77) ^ b.wrapping_mul(0xC2B2_AE3D) ^ c.wrapping_mul(0x27D4_EB2F); x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; x = x.wrapping_mul(0x297A_2D39); x ^= x >> 15; (x >> 8) as f32 / 16_777_216.0
}
fn add(a: V2, b: V2) -> V2 { [a[0] + b[0], a[1] + b[1]] } fn mul(a: V2, k: f32) -> V2 { [a[0] * k, a[1] * k] } fn sub(a: V2, b: V2) -> V2 { [a[0] - b[0], a[1] - b[1]] }
fn dot(a: V2, b: V2) -> f32 { a[0] * b[0] + a[1] * b[1] } fn lerp(a: V2, b: V2, t: f32) -> V2 { add(a, mul(sub(b, a), t)) }
/// Gravity unit vector in texture pixels (y down).
pub fn gdir(l: &Liquid) -> V2 { let a = l.v2.gravity_dir.to_radians(); [a.cos(), -a.sin()] }
/// Effective gravity relative to the classic look (1 = gravity 1 at viscosity 0.55): strength divided by the viscous resistance.
pub fn gfac(l: &Liquid) -> f32 { l.gravity.clamp(0.05, 6.0) / ((0.35 + 1.4 * l.viscosity.clamp(0.0, 1.0)) / 1.12) }
fn rot(v: V2, deg: f32) -> V2 { let (s, c) = deg.to_radians().sin_cos(); [v[0] * c - v[1] * s, v[0] * s + v[1] * c] }

struct Poly { pts: Vec<V2>, cum: Vec<f32> }
impl Poly {
    fn new(pts: Vec<V2>) -> Self { let mut cum = vec![0.0]; for w in pts.windows(2) { cum.push(cum.last().unwrap() + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])); } Poly { pts, cum } }
    fn len(&self) -> f32 { *self.cum.last().unwrap_or(&0.0) }
    fn at(&self, s: f32) -> V2 {
        if self.pts.is_empty() { return [0.0; 2]; } if self.pts.len() == 1 { return self.pts[0]; }
        let s = s.clamp(0.0, self.len()); let i = self.cum.iter().position(|c| *c >= s).unwrap_or(self.cum.len() - 1).max(1);
        let seg = (self.cum[i] - self.cum[i - 1]).max(1e-6); lerp(self.pts[i - 1], self.pts[i], (s - self.cum[i - 1]) / seg)
    }
}
fn noise_u(x: f32, seed: u32) -> f32 { let i = x.floor(); let f = x - i; let u = f * f * (3.0 - 2.0 * f); let a = h(seed, i as i32 as u32, 1, 0); let b = h(seed, (i + 1.0) as i32 as u32, 1, 0); a * (1.0 - u) + b * u }

// ------------------------------------------------------------------ bounds / timing
fn union(a: [f32; 4], b: [f32; 4]) -> [f32; 4] { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }
/// (x0, y0, x1, y1) in layer-local pixels, y up.
pub fn bounds(l: &Liquid) -> [f32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &l.path { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); }
    if x0 > x1 { return [-32.0, -32.0, 32.0, 32.0]; }
    let r = l.radius(); let gu = { let g = gdir(l); [g[0], -g[1]] };
    let mut pad = r * 2.4 + 16.0 + l.wobble * r * 0.5; let mut ext = l.sag.max(0.0) + l.fall.max(0.0);
    if l.v2.mode == Mode::Jet {
        let arc = arc_points(l, 24); for p in &arc { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); }
        let gs = 1000.0 * gfac(l).clamp(0.05, 6.0); let sp = &l.v2.splat;
        if sp.on {
            let (lm, v) = (sp.life * 1.4, sp.speed * 1.2); let up = v * v / (2.0 * gs);
            pad += (v * lm + up).min(1400.0) + sp.puddle * 0.6 + sp.size * 3.0;
            let down = if sp.stains > 0 { sp.floor.max(0.0) + sp.size * 4.0 + 20.0 } else { v * lm + 0.5 * gs * lm * lm };
            ext = ext.max(down).min(2400.0);
        }
        if l.v2.jet.ambient > 0.0 { let v = l.v2.jet.ambient_speed * 1.6; pad += v * 0.9 + 40.0; ext = ext.max(0.5 * gs * 0.81 + v * 0.9 + 40.0); }
        pad += l.v2.jet.turbulence * r * 1.2 + l.v2.look.glow * 24.0 + l.v2.look.outline;
    } else { pad += l.v2.look.glow * 24.0 + l.v2.look.outline; }
    let b = [x0 - pad, y0 - pad, x1 + pad, y1 + pad]; let moved = [b[0] + gu[0] * ext, b[1] + gu[1] * ext, b[2] + gu[0] * ext, b[3] + gu[1] * ext];
    union(b, moved)
}
/// A time at which the effect is well developed (still preview / baked frame of formats without animation).
pub fn settled_t(l: &Liquid) -> f32 { if l.v2.mode == Mode::Jet { l.start + l.v2.jet.travel + 0.55 } else { l.start + l.grow.max(0.0) + 2.4 } }
/// Length of the preview scrubber.
pub fn preview_len(l: &Liquid) -> f32 { if l.v2.mode == Mode::Jet { l.start + l.v2.jet.duration + l.v2.jet.travel + 6.0 } else { l.start + l.grow + 12.0 } }

// ------------------------------------------------------------------ Jet geometry
fn gj(l: &Liquid) -> f32 { 900.0 * gfac(l) }
fn arc_height(l: &Liquid) -> f32 { let j = &l.v2.jet; j.arc_height + if j.gravity_arc { 0.125 * gj(l) * j.travel * j.travel } else { 0.0 } }
/// Jet centre line (layer-local px, y up) sampled `n + 1` times from the SOURCE to the TARGET.
pub fn arc_points(l: &Liquid, n: usize) -> Vec<V2> {
    if l.path.len() < 2 { return vec![]; }
    let (s, t) = (l.path[0], *l.path.last().unwrap()); let g = gdir(l); let gu = [g[0], -g[1]]; let hh = arc_height(l);
    (0..=n).map(|i| { let u = i as f32 / n as f32; let p = lerp(s, t, u); add(p, mul(gu, -hh * 4.0 * u * (1.0 - u))) }).collect()
}

/// Drip helper shared by the Pour ribbon and the puddle: a viscous drip forming at `c` (surface point) and falling along gravity.
struct Dr { gd: V2, pd: V2, g_px: f32, visc: f32, amt: f32, r0: f32, wob: f32, seed: u32, stretch: f32, ram: f32, w: f32, h: f32 }
fn drip(d: &Dr, out: &mut Vec<P>, c: V2, ra: f32, tau: f32, per0: f32, ncyc: u32, iu: u32) {
    if tau < 0.0 { return; }
    let per = per0; let (t1, tn) = (0.62 * per, 0.07 * per); let k = (tau / per).floor() as i64;
    for j in (k - 2).max(0)..=k {
        let tj = tau - j as f32 * per; let ju = if ncyc > 0 { j as u32 % ncyc } else { j as u32 };
        let lmax = d.amt * d.r0 * (2.4 + 4.6 * h(d.seed, iu, ju, 4)) * (1.15 - 0.5 * d.visc) * d.stretch * (0.55 + 0.45 * d.ram);
        let rh = ra * (0.62 + 0.32 * h(d.seed, iu, ju, 5)) * (0.9 + 0.2 * d.amt); let xo = (h(d.seed, iu, ju, 6) - 0.5) * ra * 0.5;
        let a0 = add(add(c, mul(d.gd, ra * 0.62)), mul(d.pd, xo * 0.2));
        if tj < t1 + tn && j == k {
            let sp = (tj / t1).clamp(0.0, 1.0); let len = lmax * sp.powf(1.7);
            let head = add(add(a0, mul(d.pd, xo * sp)), mul(d.gd, len)); let hr = rh * (0.4 + 0.6 * smooth(sp * 1.3));
            let neck_f = if tj > t1 { 1.0 - (tj - t1) / tn } else { 1.0 }; let rn = (hr * 0.5).min(ra * 0.7) * (1.0 - 0.5 * sp) * neck_f.max(0.0);
            let mid = lerp(a0, head, 0.55);
            out.push(P { a: sub(a0, mul(d.gd, ra * 0.3)), b: mid, r0: ra * 0.85, r1: rn.max(0.3), k: 1.0, kind: 1.0 });
            out.push(P { a: mid, b: head, r0: rn.max(0.3), r1: hr, k: 1.0, kind: 1.0 }); out.push(P { a: head, b: head, r0: hr, r1: hr, k: 1.0, kind: 1.0 });
            let sw = add(c, mul(d.gd, ra * 0.3)); out.push(P { a: sw, b: add(sw, mul(d.gd, ra * 0.1)), r0: ra * (0.95 + 0.25 * sp), r1: ra * (0.95 + 0.25 * sp), k: 1.0, kind: 0.0 });
        }
        if tj >= t1 {
            let td = tj - t1; let v = 0.25 * d.g_px.sqrt() + d.g_px * td; let fall = 0.25 * d.g_px.sqrt() * td + 0.5 * d.g_px * td * td;
            let hc = add(add(a0, mul(d.pd, xo + d.wob * 0.2 * (td * 3.0 + ju as f32).sin())), mul(d.gd, lmax + fall));
            if hc[0] < -rh * 4.0 || hc[1] < -rh * 4.0 || hc[0] > d.w + rh * 4.0 || hc[1] > d.h + rh * 4.0 { continue; }
            let tail = (v * 0.045 * (1.2 - 0.6 * d.visc)).clamp(0.0, rh * 3.2);
            if td < tn * 2.2 + 0.02 * per && j == k { let f = (1.0 - td / (tn * 2.2 + 0.02 * per)).clamp(0.0, 1.0); out.push(P { a: a0, b: hc, r0: (ra * 0.4 * f).max(0.0), r1: rh * 0.45, k: 1.0, kind: 1.0 }); }
            out.push(P { a: sub(hc, mul(d.gd, tail)), b: hc, r0: rh * 0.12, r1: rh, k: 0.7, kind: 1.0 }); out.push(P { a: hc, b: hc, r0: rh, r1: rh, k: 0.7, kind: 1.0 });
        }
    }
}
fn dr_ctx(l: &Liquid, w: f32, hh: f32) -> Dr {
    let g = gdir(l); let gn = gfac(l); let ram = gn.sqrt().clamp(0.35, 2.5); let r0 = l.radius();
    Dr { gd: g, pd: [-g[1], g[0]], g_px: 53.6 * r0 * gn, visc: l.viscosity.clamp(0.0, 1.0), amt: l.amount.clamp(0.0, 2.0) * 0.45 + 0.55, r0, wob: l.wobble.max(0.0) * r0 * 0.35, seed: l.seed, stretch: l.v2.stretch.max(0.1), ram, w, h: hh }
}

pub fn prims(l: &Liquid, t: f32, w: f32, hh: f32) -> Vec<P> { let mut v = match l.v2.mode { Mode::Pour => pour(l, t, w, hh), Mode::Jet => jet(l, t, w, hh) }; v.truncate(MAX_P); v }

// ------------------------------------------------------------------ Pour
fn pour(l: &Liquid, t: f32, w: f32, hh: f32) -> Vec<P> {
    let mut out: Vec<P> = vec![]; if l.path.len() < 2 { return out; }
    let tx = |p: V2| -> V2 { [p[0] + w / 2.0, hh / 2.0 - p[1]] };
    let poly = Poly::new(l.path.iter().map(|p| tx(*p)).collect()); let total = poly.len().max(1.0);
    let d = dr_ctx(l, w, hh); let r0 = l.radius(); let visc = d.visc; let gn = gfac(l);
    let age = t - l.start; if age < 0.0 { return out; }
    let g = if l.grow <= 0.0 { 1.0 } else { let x = (age / l.grow).clamp(0.0, 1.0); 1.0 - (1.0 - x) * (1.0 - x) };
    let sag_t = l.sag * smooth((age - 0.15) / (0.8 + 2.2 * visc)) * (0.3 + 0.7 * gn.clamp(0.0, 2.5));
    let wob = d.wob; let phase = l.seed as f32 * 0.37; let wob_t = t * (1.35 - visc);
    let centre = |s: f32| -> V2 {
        let u = s / total; let p = poly.at(s); let env = (std::f32::consts::PI * u).sin().max(0.0);
        [p[0] + d.gd[0] * sag_t * env + wob * 0.5 * (std::f32::consts::TAU * (u * 1.7 - wob_t * 0.4) + phase).sin() * env, p[1] + d.gd[1] * sag_t * env + wob * (std::f32::consts::TAU * (u * 2.3 - wob_t * 0.6) + phase * 1.7).sin() * env]
    };
    let rad = |s: f32| -> f32 { let u = s / total; let n = noise_u(u * total / (r0 * 5.0) + phase, l.seed); r0 * (1.0 + l.thick_var * (n - 0.5) * 1.4) * (0.85 + 0.15 * (std::f32::consts::PI * u).sin()) };
    let vis = g * total;
    if vis > 0.5 {
        let nseg = ((vis / (r0 * 1.1)).ceil() as usize).clamp(3, 64); let mut prev = (centre(0.0), rad(0.0));
        for j in 1..=nseg { let s = vis * j as f32 / nseg as f32; let cur = (centre(s), rad(s)); out.push(P { a: prev.0, b: cur.0, r0: prev.1, r1: cur.1, k: 1.0, kind: 0.0 }); prev = cur; }
        if g < 1.0 { out.push(P { a: prev.0, b: prev.0, r0: prev.1 * 1.3, r1: prev.1 * 1.3, k: 1.0, kind: 0.0 }); }
        let c0 = centre(0.0); out.push(P { a: c0, b: c0, r0: rad(0.0) * 1.15, r1: rad(0.0) * 1.15, k: 1.0, kind: 0.0 });
    }
    let n = l.drips.min(super::liquid::MAX_DRIPS) as usize; let seed = l.seed;
    for i in 0..n {
        let iu = i as u32; let u = ((i as f32 + 0.15 + 0.7 * h(seed, iu, 0, 1)) / n as f32).clamp(0.02, 0.98); let s = u * total;
        let t_in = l.arrive(u) + (0.25 + 0.9 * h(seed, iu, 0, 2)) * (0.4 + visc); let tau = t - t_in; if tau < 0.0 { continue; }
        let mut per = (2.0 + 3.2 * visc) * (0.75 + 0.5 * h(seed, iu, 0, 3)) / l.drip_speed.max(0.05) / d.ram;
        if l.loop_len > 0.0 { per = l.loop_len / (l.loop_len / per).round().max(1.0); }
        let ncyc = if l.loop_len > 0.0 { (l.loop_len / per).round().max(1.0) as u32 } else { 0 };
        drip(&d, &mut out, centre(s), rad(s), tau, per, ncyc, iu);
    }
    out
}

// ------------------------------------------------------------------ Jet
fn slugs(l: &Liquid) -> Vec<(f32, f32)> {
    let j = &l.v2.jet; if !j.pulses { return vec![(l.start, j.duration.max(0.05))]; }
    let rate = j.rate.max(0.05); let n = ((j.duration * rate).floor() as usize + 1).min(40); (0..n).map(|k| (l.start + k as f32 / rate, j.burst.max(0.03))).collect()
}
/// Impact events (time, droplet count scale) at the target.
fn impacts(l: &Liquid) -> Vec<(f32, f32)> {
    let j = &l.v2.jet; let tt = j.travel.max(0.05);
    if j.pulses { slugs(l).into_iter().map(|(s, _)| (s + tt, 1.0)).collect() }
    else { let dt = 0.2; let n = ((j.duration / dt) as usize + 1).min(60); (0..n).map(|k| (l.start + tt + k as f32 * dt, 0.34)).collect() }
}
fn jet(l: &Liquid, t: f32, w: f32, hh: f32) -> Vec<P> {
    let mut out: Vec<P> = vec![]; if l.path.len() < 2 { return out; }
    let tx = |p: V2| -> V2 { [p[0] + w / 2.0, hh / 2.0 - p[1]] };
    let (s, tg) = (tx(l.path[0]), tx(*l.path.last().unwrap())); let j = &l.v2.jet; let sp = &l.v2.splat;
    let g = gdir(l); let pd = [-g[1], g[0]]; let tt = j.travel.max(0.05); let hgt = arc_height(l); let r0 = l.radius(); let gs = 1000.0 * gfac(l).clamp(0.05, 6.0);
    let pos = |u: f32| -> V2 { add(lerp(s, tg, u), mul(g, -hgt * 4.0 * u * (1.0 - u))) };
    let tang = |u: f32| -> V2 { let a = pos((u - 0.01).max(0.0)); let b = pos((u + 0.01).min(1.0)); let d = sub(b, a); let m = d[0].hypot(d[1]).max(1e-6); [d[0] / m, d[1] / m] };
    let plen = { let mut p = 0.0; let mut q = pos(0.0); for i in 1..=16 { let c = pos(i as f32 / 16.0); p += (c[0] - q[0]).hypot(c[1] - q[1]); q = c; } p.max(1.0) };
    let phase = l.seed as f32 * 0.37; let sl = slugs(l); let mut emitting = false;
    for (k, (st, dur)) in sl.iter().enumerate() {
        let age = t - st; if age < 0.0 { continue; } if age < *dur + 0.15 { emitting = true; }
        let (sh, stl) = ((age / tt).clamp(0.0, 1.0), ((age - dur) / tt).clamp(0.0, 1.0)); if stl >= 1.0 || sh <= stl + 1e-4 { continue; }
        let nseg = (((sh - stl) * plen / (r0 * 0.9)).ceil() as usize).clamp(3, 44);
        let rad = |u: f32| -> f32 { let n = noise_u(u * plen / (r0 * 4.0) + phase + k as f32 * 3.1, l.seed); let mut r = r0 * (1.0 - j.taper.clamp(0.0, 1.0) * u) * (0.9 + 0.2 * n);
            if j.breakup > 0.0 && u > 1.0 - j.breakup { let c = (std::f32::consts::PI * u * plen / (r0 * 5.0)).cos().abs(); r *= 0.3 + 0.7 * c; } r };
        let cen = |u: f32| -> V2 { let p = pos(u); let tn = tang(u); let nrm = [-tn[1], tn[0]]; let env = (std::f32::consts::PI * u).sin().max(0.0) * (0.25 + 0.75 * u);
            let lat = j.turbulence * r0 * 0.9 * (std::f32::consts::TAU * (u * j.turb_freq * plen / 220.0 - age * 2.3) + phase + k as f32).sin() * env; add(p, mul(nrm, lat)) };
        let mut prev = (cen(stl), rad(stl));
        for q in 1..=nseg { let u = stl + (sh - stl) * q as f32 / nseg as f32; let cur = (cen(u), rad(u)); out.push(P { a: prev.0, b: cur.0, r0: prev.1, r1: cur.1, k: if j.breakup > 0.0 && u > 1.0 - j.breakup { 0.35 } else { 1.0 }, kind: 0.0 }); prev = cur; }
        if sh < 1.0 { out.push(P { a: prev.0, b: prev.0, r0: prev.1 * j.bulb.max(0.5), r1: prev.1 * j.bulb.max(0.5), k: 1.0, kind: 0.0 }); }
        // ambient droplets thrown off this slug
        if j.ambient > 0.0 && out.len() < MAX_P - 40 {
            let dt = 1.0 / j.ambient.max(0.1); let total = ((dur + tt * 0.5) / dt) as i32 + 1; let first = (((age - 1.0) / dt).floor() as i32).max(0); let last = ((age / dt).floor() as i32).min(total);
            for q in first..=last.min(first + 30) {
                let qu = q as u32; let su = 0.1 + 0.8 * h(l.seed, qu, k as u32, 21); let te = st + su * tt + q as f32 * dt * 0.0 + (q as f32) * dt; let a = t - te; if a < 0.0 || a > 0.9 { continue; }
                let side = if h(l.seed, qu, k as u32, 22) > 0.5 { 1.0 } else { -1.0 }; let tn = tang(su); let nrm = [-tn[1], tn[0]];
                let vel = add(mul(tn, j.ambient_speed * 1.6), mul(nrm, side * j.ambient_speed * (0.5 + h(l.seed, qu, k as u32, 23))));
                let p0 = pos(su); let pp = add(add(p0, mul(vel, a)), mul(g, 0.5 * gs * a * a)); let vn = add(vel, mul(g, gs * a)); let vm = vn[0].hypot(vn[1]).max(1e-3);
                let r = r0 * (0.13 + 0.22 * h(l.seed, qu, k as u32, 24)) * (1.0 - smooth((a - 0.6) / 0.3)); if r < 0.4 { continue; }
                let tail = (vm * 0.03).clamp(0.0, r * 3.0); out.push(P { a: sub(pp, mul([vn[0] / vm, vn[1] / vm], tail)), b: pp, r0: r * 0.3, r1: r, k: 0.5, kind: 1.0 });
            }
        }
    }
    if emitting { out.push(P { a: s, b: s, r0: r0 * 1.15, r1: r0 * 1.15, k: 1.0, kind: 0.0 }); }
    if !sp.on { return out; }
    // ---- impact: puddle, droplets, stains
    let ev = impacts(l); let end_emit = sl.last().map_or(0.0, |(a, d)| a + d) + tt;
    if let Some((t0, _)) = ev.first().copied() { if t > t0 {
        let spread = 1.0 - (-(t - t0) / 0.4).exp(); let f = if sp.puddle_fade > 0.0 && t > end_emit { 1.0 - smooth((t - end_emit) / sp.puddle_fade) } else { 1.0 };
        let (wd, rp) = (sp.puddle * spread * f, sp.puddle_r * (0.35 + 0.65 * spread) * f);
        if rp > 0.5 { out.push(P { a: sub(tg, mul(pd, wd * 0.5)), b: add(tg, mul(pd, wd * 0.5)), r0: rp, r1: rp, k: 1.2, kind: 0.0 }); out.push(P { a: tg, b: tg, r0: rp * 1.3, r1: rp * 1.3, k: 1.2, kind: 0.0 }); }
        let d = dr_ctx(l, w, hh); let nd = sp.puddle_drips.min(8);
        for i in 0..nd { let iu = 200 + i; let u = (h(sp.seed, iu, 0, 1) - 0.5) * 0.8; let c = add(tg, mul(pd, u * wd)); let per = (2.0 + 3.2 * d.visc) * (0.75 + 0.5 * h(sp.seed, iu, 0, 3)) / d.ram;
            drip(&d, &mut out, c, (rp * 0.9).max(1.0), t - (t0 + 0.7 + i as f32 * 0.45), per, 0, iu); }
    } }
    let dir0 = [-g[0], -g[1]];
    for (ei, (te, scale)) in ev.iter().enumerate() {
        let a0 = t - te; if a0 < 0.0 || out.len() >= MAX_P - 40 { continue; }
        let n = ((sp.count as f32 * scale).round() as u32).max(if *scale < 1.0 { 3 } else { 1 }).min(60);
        for q in 0..n {
            let su = sp.seed.wrapping_add(ei as u32 * 7919); let life = sp.life * (0.6 + 0.8 * h(su, q, 1, 31));
            let ang = sp.dir_offset + (h(su, q, 1, 32) - 0.5) * sp.spread; let sd = rot(dir0, ang); let speed = sp.speed * (0.45 + 0.75 * h(su, q, 1, 33));
            let rd = (sp.size * (1.0 + (h(su, q, 1, 34) - 0.5) * 2.0 * sp.size_var.clamp(0.0, 0.95))).max(1.0); let vel = mul(sd, speed);
            let vg = dot(vel, g); let landing = { let fl = sp.floor; let disc = vg * vg + 2.0 * gs * fl; if disc >= 0.0 { let r = (-vg + disc.sqrt()) / gs; if r > 0.02 { Some(r) } else { None } } else { None } };
            let (a_end, lands) = match landing { Some(al) if al < life && sp.stains > 0 => (al, true), _ => (life, false) };
            if a0 <= a_end {
                let a = a0; let pp = add(add(tg, mul(vel, a)), mul(g, 0.5 * gs * a * a)); let vn = add(vel, mul(g, gs * a)); let vm = vn[0].hypot(vn[1]).max(1e-3);
                let r = if lands { rd } else { rd * (1.0 - smooth((a / life - 0.6) / 0.4)) }; if r < 0.4 { continue; }
                let tail = (vm * 0.025).clamp(0.0, r * 3.0); out.push(P { a: sub(pp, mul([vn[0] / vm, vn[1] / vm], tail)), b: pp, r0: r * 0.3, r1: r, k: 0.5, kind: 1.0 });
            } else if lands && q < sp.stains {
                let al = a_end; let pl = add(add(tg, mul(vel, al)), mul(g, 0.5 * gs * al * al)); let since = t - te - al;
                let grow = smooth(since / 0.12); let fade = if sp.stain_fade > 0.0 { 1.0 - smooth(since / sp.stain_fade) } else { 1.0 }; let rs = rd * 1.5 * grow * fade; if rs < 0.4 { continue; }
                let c = add(tg, mul(g, sp.floor)); let c = add(c, mul(pd, dot(sub(pl, tg), pd)));
                out.push(P { a: sub(c, mul(pd, rs * 1.3)), b: add(c, mul(pd, rs * 1.3)), r0: rs * 0.5, r1: rs * 0.5, k: 0.4, kind: 0.0 });
            }
        }
    }
    out
}

// ------------------------------------------------------------------ GPU packing
pub const HEADER_VEC4: usize = 16;
/// Uniform block for `liquid2.wgsl`: header of 16 vec4, then 2 vec4 per primitive. `refr_px` is the refraction strength in pixels.
pub fn pack(l: &Liquid, pr: &[P], size: (f32, f32), t: f32, blend_px: f32) -> Vec<f32> {
    let k = &l.v2.look; let n = pr.len().min(MAX_P); let mut v: Vec<f32> = Vec::with_capacity((HEADER_VEC4 + 2 * MAX_P) * 4);
    let g = gdir(l); let ld = k.light_dir.to_radians();
    v.extend_from_slice(&[size.0, size.1, f32::from_bits(n as u32), f32::from_bits(k.tex.is_some() as u32)]);
    v.extend_from_slice(&[l.color[0], l.color[1], l.color[2], l.opacity]);
    v.extend_from_slice(&[k.edge_col[0], k.edge_col[1], k.edge_col[2], k.edge_mix]);
    v.extend_from_slice(&[k.hl_col[0], k.hl_col[1], k.hl_col[2], l.gloss]);
    v.extend_from_slice(&[k.drip_col[0], k.drip_col[1], k.drip_col[2], k.drip_mix]);
    v.extend_from_slice(&[k.sss_col[0], k.sss_col[1], k.sss_col[2], k.sss]);
    v.extend_from_slice(&[k.glow_col[0], k.glow_col[1], k.glow_col[2], k.glow]);
    v.extend_from_slice(&[k.outline_col[0], k.outline_col[1], k.outline_col[2], k.outline]);
    v.extend_from_slice(&[blend_px, l.edge_dark, k.edge_soft.max(0.3), k.profile.clamp(0.3, 3.0)]);
    v.extend_from_slice(&[k.spec_pow.max(2.0), ld.cos(), -ld.sin(), k.light_h.clamp(0.1, 2.0)]);
    v.extend_from_slice(&[k.fresnel, k.fresnel_pow.max(0.5), k.falloff.clamp(0.0, 0.95), k.refract]);
    v.extend_from_slice(&[k.noise, k.noise_scale.max(2.0), k.foam, k.streaks]);
    v.extend_from_slice(&[k.tex_scale.max(0.02), k.tex_strength, t, l.seed as f32]);
    v.extend_from_slice(&[g[0], g[1], 0.0, 0.0]); v.extend_from_slice(&[0.0; 8]);
    v.truncate(HEADER_VEC4 * 4); while v.len() < HEADER_VEC4 * 4 { v.push(0.0); }
    for p in pr.iter().take(n) { v.extend_from_slice(&[p.a[0], p.a[1], p.b[0], p.b[1], p.r0, p.r1, p.k, p.kind]); }
    v.resize((HEADER_VEC4 + 2 * MAX_P) * 4, 0.0); v
}

/// CPU distance (px, negative inside) of the plain union of the primitives, for coarse picking.
pub fn sdf(prims: &[P], p: V2) -> f32 {
    let mut d = f32::MAX;
    for q in prims { let (ba, pa) = ([q.b[0] - q.a[0], q.b[1] - q.a[1]], [p[0] - q.a[0], p[1] - q.a[1]]); let hh = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-6)).clamp(0.0, 1.0);
        d = d.min((pa[0] - ba[0] * hh).hypot(pa[1] - ba[1] * hh) - (q.r0 + (q.r1 - q.r0) * hh)); }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    fn jetl() -> Liquid { let mut l = Liquid::new(vec![[-250.0, 120.0], [250.0, -100.0]], 1.0); l.v2.mode = Mode::Jet; l.recenter(); l }
    fn pourl() -> Liquid { let mut l = Liquid::new(vec![[-200.0, 0.0], [200.0, 0.0]], 1.0); l.recenter(); l }
    fn size(l: &Liquid) -> (f32, f32) { let b = bounds(l); ((b[2] - b[0]).ceil(), (b[3] - b[1]).ceil()) }
    fn lowest(l: &Liquid, t: f32) -> f32 { let (w, h) = size(l); prims(l, t, w, h).iter().map(|p| p.b[1].max(p.a[1])).fold(f32::MIN, f32::max) }
    #[test] fn deterministic() { let l = jetl(); let (w, h) = size(&l); assert_eq!(prims(&l, 1.3, w, h), prims(&l, 1.3, w, h)); let p = pourl(); let (w, h) = size(&p); assert_eq!(prims(&p, 3.0, w, h), prims(&p, 3.0, w, h)); }
    #[test] fn gravity_strength_changes_pour_motion() {
        let (mut lo, mut hi) = (pourl(), pourl()); lo.gravity = 0.3; hi.gravity = 3.0; lo.sag = 40.0; hi.sag = 40.0;
        let reach = |l: &Liquid| (0..120).map(|k| lowest(l, k as f32 * 0.05)).fold(f32::MIN, f32::max);
        // both are measured in a common frame: same texture, so compare the lowest drop in the same instants
        let (w, h) = size(&lo); let at = |l: &Liquid, t: f32| prims(l, t, w, h).iter().map(|p| p.b[1]).fold(f32::MIN, f32::max);
        let early: f32 = (0..60).map(|k| at(&hi, 1.0 + k as f32 * 0.05) - at(&lo, 1.0 + k as f32 * 0.05)).sum(); assert!(early > 0.0, "stronger gravity must drop further early on: {early}"); let _ = reach;
    }
    #[test] fn viscosity_resists_gravity() { let (mut a, mut b) = (pourl(), pourl()); a.viscosity = 0.1; b.viscosity = 0.95; assert!(gfac(&a) > gfac(&b) * 2.0); }
    #[test] fn gravity_direction_moves_drops_sideways_or_up() {
        let mut up = pourl(); up.v2.gravity_dir = 90.0; let (w, h) = size(&up); let ry = h / 2.0;
        let min_y = (0..200).map(|k| prims(&up, k as f32 * 0.05, w, h).iter().map(|p| p.a[1].min(p.b[1])).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min); assert!(min_y < ry - 60.0, "drips rise when gravity points up: {min_y} vs {ry}");
        let mut side = pourl(); side.v2.gravity_dir = 0.0; let (w, h) = size(&side); let max_x = (0..200).map(|k| prims(&side, k as f32 * 0.05, w, h).iter().map(|p| p.b[0]).fold(f32::MIN, f32::max)).fold(f32::MIN, f32::max); assert!(max_x > w / 2.0 + 200.0, "{max_x}");
    }
    #[test] fn jet_head_travels_from_source_to_target() {
        let l = jetl(); let (w, h) = size(&l); let b = bounds(&l); let tx = |p: V2| [p[0] - b[0], b[3] - p[1]]; let (s, e) = (tx(l.path[0]), tx(l.path[1]));
        let head = |t: f32| { let pr = prims(&l, t, w, h); pr.iter().filter(|p| p.kind == 0.0 && p.a == p.b && p.r0 > l.radius() * 0.4).map(|p| p.a).fold(None::<V2>, |m, p| Some(match m { Some(q) if (q[0] - s[0]) > (p[0] - s[0]) => q, _ => p })) };
        let (a, c) = (head(0.2).unwrap(), head(0.55).unwrap()); let d = |p: V2, q: V2| (p[0] - q[0]).hypot(p[1] - q[1]);
        assert!(d(a, s) < d(c, s), "head advances"); assert!(d(c, e) < d(a, e)); assert!(prims(&l, -0.5, w, h).is_empty());
        let after = prims(&l, l.start + l.v2.jet.travel + 0.4, w, h); assert!(after.iter().any(|p| p.kind == 1.0), "splash droplets after impact");
    }
    #[test] fn splash_droplets_fall_ballistically_and_stains_persist() {
        let mut l = jetl(); l.v2.splat.stains = 6; l.v2.splat.floor = 40.0; l.v2.jet.pulses = true; l.v2.jet.rate = 0.5; l.v2.jet.duration = 0.4; l.v2.splat.puddle = 0.0; l.v2.splat.puddle_r = 0.0; l.v2.splat.puddle_drips = 0;
        let (w, h) = size(&l); let ti = l.start + l.v2.jet.travel; let n = |t: f32| prims(&l, t, w, h).iter().filter(|p| p.kind == 1.0).count();
        assert!(n(ti + 0.3) > n(ti - 0.05), "{} {}", n(ti + 0.3), n(ti - 0.05)); let late = prims(&l, ti + 6.0, w, h); assert!(!late.is_empty() && late.iter().all(|p| p.kind == 0.0), "only permanent stains are left");
        let mut l2 = l.clone(); l2.v2.splat.stains = 0; assert!(prims(&l2, ti + 6.0, w, h).is_empty());
    }
    #[test] fn bounds_contain_everything_and_budget() {
        for l in [{ let mut j = jetl(); j.v2.splat.puddle_drips = 0; j }, pourl(), { let mut j = jetl(); j.v2.splat.puddle_drips = 0; j.v2.jet.ambient = 12.0; j.v2.jet.pulses = true; j.v2.jet.rate = 3.0; j }] {
            let b = bounds(&l); let (w, h) = ((b[2] - b[0]).ceil(), (b[3] - b[1]).ceil());
            for k in 0..300 { let t = k as f32 * 0.04; let pr = prims(&l, t, w, h); assert!(pr.len() <= MAX_P);
                for p in &pr { for q in [p.a, p.b] { let r = p.r0.max(p.r1); assert!(q[0] + r > -2.0 && q[0] - r < w + 2.0 && q[1] + r > -2.0 && (l.v2.mode == Mode::Pour || q[1] - r < h + 2.0), "{:?} outside {w}x{h} at t={t} mode {:?}", q, l.v2.mode); } } }
        }
    }
    #[test] fn old_json_loads_and_presets_differ() {
        let l = pourl(); let mut v = serde_json::to_value(&l).unwrap(); v.as_object_mut().unwrap().remove("v2"); let old: Liquid = serde_json::from_value(v).unwrap(); assert_eq!(old.v2, LiquidV2::default());
        let mut seen = vec![]; for n in PRESETS { let mut x = pourl(); apply_preset(&mut x, n); assert!(!seen.contains(&(x.color, x.v2.look.clone())), "{n}"); seen.push((x.color, x.v2.look.clone())); }
        assert_eq!(serde_json::from_str::<Liquid>(&serde_json::to_string(&jetl()).unwrap()).unwrap(), jetl());
    }
    #[test] fn pack_layout() { let l = pourl(); let v = pack(&l, &[], (10.0, 10.0), 0.0, 5.0); assert_eq!(v.len(), (HEADER_VEC4 + 2 * MAX_P) * 4); assert_eq!(v[3 * 4 + 3], l.gloss); }
}
