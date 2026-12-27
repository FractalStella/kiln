use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap, f32::consts::TAU};

pub type Aff = [f32; 6];
pub const IDENT: Aff = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
pub fn mul(m: &Aff, n: &Aff) -> Aff {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}
pub fn trs(x: f32, y: f32, rot: f32, sx: f32, sy: f32) -> Aff {
    let r = rot.to_radians();
    let (s, c) = r.sin_cos();
    [c * sx, s * sx, -s * sy, c * sy, x, y]
}
pub fn inv(m: &Aff) -> Aff {
    let mut det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-9 {
        det = 1e-9;
    }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    [a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])]
}
pub fn apply(m: &Aff, x: f32, y: f32) -> [f32; 2] {
    [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
}
pub struct Trs {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
}
pub fn decompose(m: &Aff) -> Trs {
    let sx = m[0].hypot(m[1]).max(1e-9);
    let sy0 = m[2].hypot(m[3]).max(1e-9);
    let det = m[0] * m[3] - m[1] * m[2];
    Trs { x: m[4], y: m[5], rot: m[1].atan2(m[0]).to_degrees(), sx, sy: if det < 0.0 { -sy0 } else { sy0 } }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Xf {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub alpha: f32,
}
impl Default for Xf {
    fn default() -> Self {
        Xf { x: 0.0, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, alpha: 1.0 }
    }
}
pub mod curve;
pub mod drive;
pub mod meshgen;
pub mod phys;
pub mod scene;
pub mod tracks;
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Bone {
    pub id: u32,
    pub name: String,
    pub parent: Option<u32>,
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub len: f32,
    #[serde(default)]
    pub phys: phys::BonePhys,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Mesh {
    pub cols: u32,
    pub rows: u32,
    pub off: Vec<f32>,
    #[serde(default)]
    pub tight: bool,
    #[serde(default)]
    pub contour: bool,
    #[serde(default)]
    pub rest: Vec<f32>,
    #[serde(default)]
    pub tris: Vec<u32>,
    #[serde(default = "d_detail")]
    pub detail: f32,
    #[serde(default)]
    pub density: f32,
    #[serde(default = "d_margin")]
    pub margin: f32,
    #[serde(default)]
    pub shade: Shade,
    #[serde(skip)]
    pub keep: Vec<bool>,
    #[serde(skip)]
    pub uv: Vec<f32>,
    #[serde(skip)]
    pub idx: Vec<u32>,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Shade {
    pub on: bool,
    pub strength: f32,
    pub angle: f32,
    pub soft: f32,
}
impl Default for Shade {
    fn default() -> Self {
        Shade { on: false, strength: 0.6, angle: 135.0, soft: 6.0 }
    }
}
impl Shade {
    pub fn uniform(&self) -> [f32; 4] {
        if !self.on || self.strength <= 0.0 {
            return [0.0; 4];
        }
        let a = self.angle.to_radians();
        [self.strength, a.cos(), -a.sin(), self.soft.max(0.5)]
    }
}
fn d_detail() -> f32 {
    3.0
}
fn d_margin() -> f32 {
    2.0
}
impl Default for Mesh {
    fn default() -> Self {
        Mesh {
            cols: 0,
            rows: 0,
            off: vec![],
            tight: false,
            contour: false,
            rest: vec![],
            tris: vec![],
            detail: 3.0,
            density: 0.0,
            margin: 2.0,
            shade: Shade::default(),
            keep: vec![],
            uv: vec![],
            idx: vec![],
        }
    }
}
impl Mesh {
    #[cfg(test)]
    pub fn kept(&self, i: usize, j: usize) -> bool {
        self.keep.is_empty() || self.keep.get(j * self.cols as usize + i).copied().unwrap_or(true)
    }
    pub fn is_contour(&self) -> bool {
        self.contour && self.rest.len() >= 6 && self.tris.len() >= 3
    }
    pub fn n_verts(&self) -> usize {
        if self.is_contour() { self.rest.len() / 2 } else { (self.cols.max(1) as usize + 1) * (self.rows.max(1) as usize + 1) }
    }
    pub fn same_topo(&self, o: &Mesh) -> bool {
        self.is_contour() == o.is_contour()
            && self.cols == o.cols
            && self.rows == o.rows
            && self.tight == o.tight
            && (!self.is_contour() || (self.rest == o.rest && self.tris == o.tris))
    }
}
/// A layer names its bones by a number of one byte (`Bind::idx`). With more than 256 of them only the ones that move the
/// layer most stay; `near` (bones and shares of each point) is numbered again to match.
fn fewer_bones(ids: Vec<u32>, near: &mut [Vec<(usize, f32)>]) -> Vec<u32> {
    const MOST: usize = 256;
    if ids.len() <= MOST {
        return ids;
    }
    let mut share = vec![0.0f32; ids.len()];
    for (k, w) in near.iter().flatten() {
        share[*k] += w;
    }
    let mut kept: Vec<usize> = (0..ids.len()).collect();
    kept.sort_by(|a, b| share[*b].total_cmp(&share[*a]));
    kept.truncate(MOST);
    kept.sort_unstable();
    for c in near {
        c.retain_mut(|(k, _)| kept.binary_search(k).map(|at| *k = at).is_ok());
    }
    kept.into_iter().map(|k| ids[k]).collect()
}
pub fn grid_tris(cols: usize, rows: usize, keep: &[bool]) -> Vec<u32> {
    let mut idx = vec![];
    let keep = if keep.len() == cols * rows && keep.iter().any(|k| *k) { keep } else { &[][..] };
    for j in 0..rows {
        for i in 0..cols {
            if !keep.is_empty() && !keep[j * cols + i] {
                continue;
            }
            let a = (j * (cols + 1) + i) as u32;
            let (b, c, d) = (a + 1, a + cols as u32 + 1, a + cols as u32 + 2);
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    idx
}
pub fn grid_uv(cols: usize, rows: usize) -> Vec<f32> {
    let mut uv = Vec::with_capacity((cols + 1) * (rows + 1) * 2);
    for j in 0..=rows {
        for i in 0..=cols {
            uv.push(i as f32 / cols as f32);
            uv.push(j as f32 / rows as f32);
        }
    }
    uv
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Bind {
    pub bones: Vec<u32>,
    pub idx: Vec<u8>,
    pub wt: Vec<f32>,
}
impl Bind {
    pub fn used(&self) -> Vec<u32> {
        let mut on = vec![false; self.bones.len()];
        for (i, w) in self.idx.iter().zip(&self.wt) {
            if *w > 0.01 {
                if let Some(o) = on.get_mut(*i as usize) {
                    *o = true;
                }
            }
        }
        self.bones.iter().zip(on).filter(|(_, o)| *o).map(|(b, _)| *b).collect()
    }
}
pub fn display_name(raw: &str) -> &str {
    let s = match raw.split_once('|') {
        Some((p, rest)) if !p.is_empty() && p.len() <= 6 && p.chars().all(|c| c.is_ascii_alphabetic()) && !rest.is_empty() => rest,
        _ => raw,
    };
    match s.rfind("__") {
        Some(i) if i > 0 && s.len() - i >= 4 && s[i + 2..].chars().all(|c| c.is_ascii_digit()) => &s[..i],
        _ => s,
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Fx {
    pub id: u32,
    pub ty: String,
    pub on: bool,
    pub amount: f32,
    pub start: f32,
    pub end: f32,
    pub fade: f32,
    pub p: HashMap<String, f32>,
    pub color: [f32; 3],
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub enum Ease {
    Linear,
    Smooth,
    In,
    Out,
    Step,
    Bezier,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Default)]
pub enum Hnd {
    #[default]
    Auto,
    Free,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Key {
    pub t: f32,
    pub v: f32,
    pub e: Ease,
    #[serde(default)]
    pub hl: [f32; 2],
    #[serde(default)]
    pub hr: [f32; 2],
    #[serde(default)]
    pub ht: Hnd,
}
impl Key {
    pub fn new(t: f32, v: f32, e: Ease) -> Key {
        Key { t, v, e, hl: [0.0; 2], hr: [0.0; 2], ht: Hnd::Auto }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct VKey {
    pub t: f32,
    pub v: Vec<f32>,
    pub e: Ease,
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Track {
    pub x: Vec<Key>,
    pub y: Vec<Key>,
    pub rot: Vec<Key>,
    pub sx: Vec<Key>,
    pub sy: Vec<Key>,
    pub alpha: Vec<Key>,
    pub ffd: Vec<VKey>,
    #[serde(default)]
    pub vis: Vec<Key>,
    #[serde(default)]
    pub sw: Vec<Key>,
}
impl Track {
    pub fn chan(&self, c: Chan) -> &Vec<Key> {
        match c {
            Chan::X => &self.x,
            Chan::Y => &self.y,
            Chan::Rot => &self.rot,
            Chan::Sx => &self.sx,
            Chan::Sy => &self.sy,
            Chan::Alpha => &self.alpha,
        }
    }
    pub fn chan_mut(&mut self, c: Chan) -> &mut Vec<Key> {
        match c {
            Chan::X => &mut self.x,
            Chan::Y => &mut self.y,
            Chan::Rot => &mut self.rot,
            Chan::Sx => &mut self.sx,
            Chan::Sy => &mut self.sy,
            Chan::Alpha => &mut self.alpha,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
            && self.y.is_empty()
            && self.rot.is_empty()
            && self.sx.is_empty()
            && self.sy.is_empty()
            && self.alpha.is_empty()
            && self.ffd.is_empty()
            && self.vis.is_empty()
            && self.sw.is_empty()
    }
    pub fn animates_trs(&self) -> bool {
        !(self.x.is_empty() && self.y.is_empty() && self.rot.is_empty() && self.sx.is_empty() && self.sy.is_empty())
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Chan {
    X,
    Y,
    Rot,
    Sx,
    Sy,
    Alpha,
}
impl Chan {
    pub const ALL: [Chan; 6] = [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy, Chan::Alpha];
    pub fn label(self) -> &'static str {
        match self {
            Chan::X => "X",
            Chan::Y => "Y",
            Chan::Rot => "Rot",
            Chan::Sx => "ScaleX",
            Chan::Sy => "ScaleY",
            Chan::Alpha => "Alpha",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Anim {
    pub id: u32,
    pub name: String,
    pub length: f32,
    pub fps: f32,
    pub looping: bool,
    pub nodes: HashMap<usize, Track>,
    pub bones: HashMap<u32, Track>,
    #[serde(default)]
    pub params: HashMap<String, Vec<Key>>,
    #[serde(default)]
    pub sfx: Vec<crate::sfx::SfxEvent>,
}
impl Anim {
    pub fn new(id: u32, name: &str) -> Self {
        Anim {
            id,
            name: name.into(),
            length: 2.0,
            fps: 30.0,
            looping: true,
            nodes: HashMap::new(),
            bones: HashMap::new(),
            params: HashMap::new(),
            sfx: vec![],
        }
    }
    pub fn frames(&self) -> usize {
        self.frames_at(self.fps)
    }
    fn frames_at(&self, fps: f32) -> usize {
        ((self.length * fps).round() as usize + 1).max(1)
    }
    /// The frames an export as pictures holds at `fps`. A loop's last frame is its first one again, so it is left out:
    /// showing both would hold that pose for two frames on every round.
    pub fn picture_frames(&self, fps: f32) -> usize {
        let all = self.frames_at(fps);
        if self.looping && all > 1 { all - 1 } else { all }
    }
}

pub fn ease_fn(e: Ease, t: f32) -> f32 {
    match e {
        Ease::Linear => t,
        Ease::Smooth | Ease::Bezier => t * t * (3.0 - 2.0 * t),
        Ease::In => t * t,
        Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
        Ease::Step => 0.0,
    }
}
pub fn sample_keys(keys: &[Key], t: f32, def: f32) -> f32 {
    if keys.is_empty() {
        return def;
    }
    if t <= keys[0].t {
        return keys[0].v;
    }
    let last = &keys[keys.len() - 1];
    if t >= last.t {
        return last.v;
    }
    let i = keys.iter().position(|k| k.t >= t).unwrap_or(keys.len() - 1).max(1);
    let (a, b) = (&keys[i - 1], &keys[i]);
    if a.e == Ease::Step {
        return a.v;
    }
    if a.e == Ease::Bezier {
        return curve::bezier_seg(keys, i - 1, t);
    }
    a.v + (b.v - a.v) * ease_fn(a.e, (t - a.t) / (b.t - a.t))
}
pub fn sample_vec(keys: &[VKey], t: f32, n: usize) -> Option<Vec<f32>> {
    if keys.is_empty() {
        return None;
    }
    let ok = |k: &VKey| k.v.len() == n;
    let i = keys.iter().position(|k| k.t >= t).unwrap_or(keys.len());
    if i == 0 {
        return ok(&keys[0]).then(|| keys[0].v.clone());
    }
    if i == keys.len() {
        return ok(&keys[i - 1]).then(|| keys[i - 1].v.clone());
    }
    let (a, b) = (&keys[i - 1], &keys[i]);
    if !ok(a) || !ok(b) {
        return None;
    }
    if a.e == Ease::Step {
        return Some(a.v.clone());
    }
    let u = ease_fn(a.e, (t - a.t) / (b.t - a.t));
    Some(a.v.iter().zip(&b.v).map(|(p, q)| p + (q - p) * u).collect())
}
pub fn set_key(keys: &mut Vec<Key>, t: f32, v: f32) {
    if let Some(k) = keys.iter_mut().find(|k| (k.t - t).abs() < 1e-4) {
        k.v = v;
    } else {
        keys.push(Key::new(t, v, Ease::Linear));
        keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    }
}
pub fn set_vkey(keys: &mut Vec<VKey>, t: f32, v: Vec<f32>) {
    if let Some(k) = keys.iter_mut().find(|k| (k.t - t).abs() < 1e-4) {
        k.v = v;
    } else {
        keys.push(VKey { t, v, e: Ease::Linear });
        keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    }
}

pub fn hash(n: f32) -> f32 {
    let v = (n * 127.1 + 311.7).sin() * 43758.5453;
    v - v.floor()
}
pub fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    hash(i) * (1.0 - u) + hash(i + 1.0) * u
}
fn str_hash(id: u32) -> f32 {
    (id % 9973) as f32
}

pub struct PDef {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub def: f32,
    pub choice: &'static [&'static str],
}
const fn n(key: &'static str, label: &'static str, min: f32, max: f32, step: f32, def: f32) -> PDef {
    PDef { key, label, min, max, step, def, choice: &[] }
}
const ANCH: &[&str] = &["top", "bottom", "left", "right", "center"];
const fn anch(def: f32) -> PDef {
    PDef { key: "anchor", label: "Pinned at", min: 0.0, max: 4.0, step: 1.0, def, choice: ANCH }
}
pub struct FxDef {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub desc: &'static str,
    pub params: &'static [PDef],
}
pub const FX_GROUPS: [&str; 6] = ["Physics", "Nature", "Liquid", "Cartoon", "Motion", "Look"];
pub static FX: &[FxDef] = &[
    FxDef {
        id: "jiggle",
        label: "Jiggle",
        group: "Physics",
        desc: "Springy follow-through: lags behind motion, then settles. Needs motion in the animation.",
        params: &[
            n("stiffness", "Stiffness", 5.0, 400.0, 1.0, 70.0),
            n("damping", "Damping", 0.2, 40.0, 0.1, 5.0),
            n("gain", "Gain", 0.0, 4.0, 0.05, 1.0),
            n("falloff", "Falloff", 0.3, 4.0, 0.1, 1.2),
            anch(0.0),
        ],
    },
    FxDef {
        id: "bounce",
        label: "Bounce",
        group: "Physics",
        desc: "Hops and squashes on landing.",
        params: &[
            n("amp", "Height", 0.0, 300.0, 1.0, 40.0),
            n("speed", "Hops / sec", 0.1, 6.0, 0.05, 1.0),
            n("squash", "Squash", 0.0, 0.6, 0.01, 0.25),
        ],
    },
    FxDef {
        id: "wobble",
        label: "Wobble (jelly)",
        group: "Physics",
        desc: "Jelly shear that sways side to side.",
        params: &[n("amp", "Amount", 0.0, 1.0, 0.01, 0.15), n("speed", "Speed", 0.1, 8.0, 0.05, 2.0), anch(1.0)],
    },
    FxDef {
        id: "wind",
        label: "Wind",
        group: "Nature",
        desc: "Gusting sway that grows away from the pinned edge.",
        params: &[
            n("amp", "Strength", 0.0, 120.0, 0.5, 14.0),
            n("speed", "Speed", 0.05, 6.0, 0.05, 1.2),
            n("wavelength", "Wavelength", 20.0, 600.0, 5.0, 160.0),
            n("gust", "Gustiness", 0.0, 1.0, 0.01, 0.5),
            n("dir", "Direction", -180.0, 180.0, 1.0, 0.0),
            n("power", "Stiffness", 0.5, 4.0, 0.1, 1.6),
            anch(1.0),
        ],
    },
    FxDef {
        id: "flutter",
        label: "Flutter (flag/cloth)",
        group: "Nature",
        desc: "A wave travelling away from the pinned edge.",
        params: &[
            n("amp", "Amplitude", 0.0, 120.0, 0.5, 14.0),
            n("speed", "Speed", 0.1, 8.0, 0.05, 2.0),
            n("wavelength", "Wavelength", 20.0, 600.0, 5.0, 90.0),
            anch(2.0),
        ],
    },
    FxDef {
        id: "sway",
        label: "Sway (pendulum)",
        group: "Nature",
        desc: "Rocks the whole sprite about a pin point.",
        params: &[n("deg", "Angle", 0.0, 90.0, 0.5, 6.0), n("speed", "Speed", 0.05, 6.0, 0.05, 0.8), anch(0.0)],
    },
    FxDef {
        id: "liquid",
        label: "Liquid",
        group: "Liquid",
        desc: "Rippling water-like distortion across the image.",
        params: &[
            n("amp", "Amplitude", 0.0, 60.0, 0.25, 6.0),
            n("wavelength", "Wavelength", 10.0, 400.0, 2.0, 70.0),
            n("speed", "Speed", 0.05, 6.0, 0.05, 1.0),
            n("ratio", "Vertical share", 0.0, 1.5, 0.05, 0.6),
        ],
    },
    FxDef {
        id: "melt",
        label: "Melt / drip",
        group: "Liquid",
        desc: "The lower part sags and drips.",
        params: &[
            n("amp", "Sag", 0.0, 200.0, 1.0, 24.0),
            n("speed", "Speed", 0.05, 4.0, 0.05, 0.5),
            n("wavelength", "Drip spacing", 10.0, 300.0, 2.0, 60.0),
            anch(0.0),
        ],
    },
    FxDef {
        id: "boil",
        label: "Boil",
        group: "Cartoon",
        desc: "Hand-drawn line boil: every vertex jitters at a low frame rate.",
        params: &[
            n("amp", "Amount", 0.0, 30.0, 0.1, 3.0),
            n("rate", "Frame rate", 1.0, 30.0, 1.0, 8.0),
            n("smooth", "Smooth", 0.0, 1.0, 0.05, 0.0),
        ],
    },
    FxDef {
        id: "shiver",
        label: "Shiver",
        group: "Cartoon",
        desc: "Fast smooth trembling, each vertex out of phase.",
        params: &[n("amp", "Amount", 0.0, 20.0, 0.1, 1.5), n("speed", "Speed", 1.0, 40.0, 0.5, 14.0)],
    },
    FxDef {
        id: "breathe",
        label: "Breathe",
        group: "Cartoon",
        desc: "Slow chest-like scaling.",
        params: &[n("amp", "Amount", 0.0, 0.3, 0.005, 0.04), n("speed", "Breaths / sec", 0.05, 3.0, 0.05, 0.6), anch(1.0)],
    },
    FxDef {
        id: "squash",
        label: "Squash & stretch",
        group: "Cartoon",
        desc: "Rhythmic squash and stretch, optionally volume-preserving.",
        params: &[
            n("amp", "Amount", 0.0, 0.6, 0.01, 0.15),
            n("speed", "Speed", 0.05, 6.0, 0.05, 1.5),
            n("volume", "Keep volume", 0.0, 1.0, 0.05, 1.0),
            anch(1.0),
        ],
    },
    FxDef {
        id: "pulse",
        label: "Pulse",
        group: "Cartoon",
        desc: "Uniform grow / shrink about the centre.",
        params: &[n("amp", "Amount", 0.0, 0.5, 0.005, 0.08), n("speed", "Speed", 0.05, 8.0, 0.05, 2.0)],
    },
    FxDef {
        id: "heartbeat",
        label: "Heartbeat",
        group: "Cartoon",
        desc: "Double-thump pulse.",
        params: &[n("amp", "Amount", 0.0, 0.5, 0.005, 0.12), n("bpm", "BPM", 20.0, 220.0, 1.0, 72.0)],
    },
    FxDef {
        id: "inflate",
        label: "Inflate",
        group: "Motion",
        desc: "Swells outward from the centre, edges moving most.",
        params: &[n("amp", "Amount", 0.0, 0.6, 0.01, 0.12), n("speed", "Speed", 0.05, 6.0, 0.05, 0.7)],
    },
    FxDef {
        id: "bob",
        label: "Bob / float",
        group: "Motion",
        desc: "Gentle floating up and down.",
        params: &[
            n("ampy", "Up/down", 0.0, 100.0, 0.5, 6.0),
            n("ampx", "Side", 0.0, 100.0, 0.5, 2.0),
            n("speed", "Speed", 0.05, 6.0, 0.05, 0.8),
        ],
    },
    FxDef {
        id: "shake",
        label: "Shake",
        group: "Motion",
        desc: "Random hit-shake of the whole sprite.",
        params: &[n("amp", "Amount", 0.0, 60.0, 0.25, 4.0), n("speed", "Speed", 1.0, 60.0, 0.5, 24.0)],
    },
    FxDef {
        id: "spin",
        label: "Spin",
        group: "Motion",
        desc: "Continuous rotation.",
        params: &[
            n("speed", "Degrees / sec", -720.0, 720.0, 1.0, 90.0),
            PDef { key: "about", label: "About", min: 0.0, max: 1.0, step: 1.0, def: 0.0, choice: &["pivot", "center"] },
        ],
    },
    FxDef {
        id: "swirl",
        label: "Swirl",
        group: "Motion",
        desc: "Twists the middle more than the edges.",
        params: &[n("deg", "Twist", 0.0, 360.0, 1.0, 30.0), n("speed", "Speed", 0.05, 6.0, 0.05, 0.6)],
    },
    FxDef {
        id: "flicker",
        label: "Flicker (alpha)",
        group: "Look",
        desc: "Noisy opacity. Preview / sprite sheets only (glTF cannot animate opacity).",
        params: &[n("amp", "Depth", 0.0, 1.0, 0.01, 0.4), n("speed", "Speed", 0.5, 40.0, 0.5, 12.0)],
    },
    FxDef {
        id: "tint",
        label: "Tint pulse",
        group: "Look",
        desc: "Pulses a colour over the sprite. Preview / sprite sheets only.",
        params: &[n("amount", "Amount", 0.0, 1.0, 0.01, 0.6), n("speed", "Speed", 0.05, 10.0, 0.05, 2.0)],
    },
];
pub fn fx_def(id: &str) -> Option<&'static FxDef> {
    FX.iter().find(|d| d.id == id)
}
impl Fx {
    pub fn new(id: u32, ty: &str) -> Fx {
        Fx { id, ty: ty.into(), on: true, amount: 1.0, start: 0.0, end: 0.0, fade: 0.25, p: HashMap::new(), color: [1.0, 0.25, 0.25] }
    }
    pub fn param(&self, key: &str) -> f32 {
        self.p
            .get(key)
            .copied()
            .unwrap_or_else(|| fx_def(&self.ty).and_then(|d| d.params.iter().find(|p| p.key == key)).map(|p| p.def).unwrap_or(0.0))
    }
    pub fn strength(&self, t: f32) -> f32 {
        let (a, b, f) = (self.start, if self.end > 0.0 { self.end } else { f32::INFINITY }, self.fade);
        let up = if a <= 0.0 {
            1.0
        } else if f > 0.0 {
            ((t - a) / f).clamp(0.0, 1.0)
        } else if t >= a {
            1.0
        } else {
            0.0
        };
        let down = if f > 0.0 && b.is_finite() {
            ((b - t) / f).clamp(0.0, 1.0)
        } else if t <= b {
            1.0
        } else {
            0.0
        };
        self.amount * up * down
    }
}

pub type V2 = [f32; 2];
#[derive(Clone, Copy)]
pub struct Bounds {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}
fn anchor_pt(b: &Bounds, a: usize) -> V2 {
    let (cx, cy) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
    match a {
        0 => [cx, b.y1],
        1 => [cx, b.y0],
        2 => [b.x0, cy],
        3 => [b.x1, cy],
        _ => [cx, cy],
    }
}
fn anchor_raw(b: &Bounds, a: usize, p: V2) -> (f32, f32) {
    let (w, h) = ((b.x1 - b.x0).max(1e-6), (b.y1 - b.y0).max(1e-6));
    let (cx, cy) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
    match a {
        0 => ((b.y1 - p[1]) / h, h),
        1 => ((p[1] - b.y0) / h, h),
        2 => ((p[0] - b.x0) / w, w),
        3 => ((b.x1 - p[0]) / w, w),
        _ => ((p[0] - cx).hypot(p[1] - cy) / (w.hypot(h) / 2.0).max(1e-6), h),
    }
}
fn anchor_w(b: &Bounds, a: usize, pow: f32, p: V2) -> f32 {
    anchor_raw(b, a, p).0.clamp(0.0, 1.0).powf(pow)
}
fn scale_about(v: &mut [V2], a: V2, sx: f32, sy: f32) {
    for p in v {
        p[0] = a[0] + (p[0] - a[0]) * sx;
        p[1] = a[1] + (p[1] - a[1]) * sy;
    }
}
fn rot_about(v: &mut [V2], a: V2, ang: f32) {
    let (s, c) = ang.sin_cos();
    for p in v {
        let (x, y) = (p[0] - a[0], p[1] - a[1]);
        p[0] = a[0] + x * c - y * s;
        p[1] = a[1] + x * s + y * c;
    }
}
fn bump(x: f32, c: f32, w: f32) -> f32 {
    (-((x - c) / w).powi(2)).exp()
}

pub struct BonePose {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub prot: f32,
    pub sx: f32,
    pub sy: f32,
    pub world: Aff,
}
pub struct NodePose {
    pub xf: Xf,
    pub parent_world: Aff,
    pub world: Aff,
    pub eff_alpha: f32,
    pub hidden: bool,
}
pub struct Pose {
    pub bones: HashMap<u32, BonePose>,
    pub nodes: Vec<NodePose>,
}
pub struct Deformed {
    pub world: Vec<V2>,
    pub alpha: f32,
    pub tint: Option<([f32; 3], f32)>,
    pub local: Vec<V2>,
}

use crate::gfx::rig2d::doc::{Doc, Id, Kind};

thread_local! { static SIM: RefCell<HashMap<(Id, u32, u32), Sim>> = RefCell::new(HashMap::new()); static REST: RefCell<Option<(usize, std::rc::Rc<Pose>)>> = const { RefCell::new(None) }; }
pub struct RestScope<'a> {
    owner: bool,
    _d: std::marker::PhantomData<&'a Doc>,
}
impl Drop for RestScope<'_> {
    fn drop(&mut self) {
        if self.owner {
            REST.with(|r| *r.borrow_mut() = None);
        }
    }
}
pub fn bump_rev() {
    SIM.with(|s| s.borrow_mut().clear());
    phys::clear();
    scene::clear_follow();
}
struct Sim {
    d: Vec<V2>,
    tip: V2,
    vel: V2,
    i: usize,
    key: [f32; 3],
}

impl Doc {
    pub fn eval_bones(&self, anim: Option<&Anim>, t: f32, dev: Option<&HashMap<u32, f32>>) -> HashMap<u32, BonePose> {
        let mut bones: HashMap<u32, BonePose> = HashMap::new();
        let byid: HashMap<u32, &Bone> = self.bones.iter().map(|b| (b.id, b)).collect();
        let test = if anim.is_none() && t < 0.0 { phys::pose_test() } else { None };
        fn get<'a>(
            id: u32,
            depth: usize,
            byid: &HashMap<u32, &'a Bone>,
            anim: Option<&Anim>,
            t: f32,
            dev: Option<&HashMap<u32, f32>>,
            test: Option<(u32, f32)>,
            drv: &drive::DriveEval,
            out: &mut HashMap<u32, BonePose>,
        ) {
            if out.contains_key(&id) {
                return;
            }
            let b = byid[&id];
            let tr = anim.and_then(|a| a.bones.get(&id));
            let s = |f: fn(&Track) -> &Vec<Key>, d: f32| tr.map_or(d, |tr| sample_keys(f(tr), t, d));
            let (x, y, prot, sx, sy) = (
                s(|t| &t.x, b.x) + drv.bone(id, Chan::X),
                s(|t| &t.y, b.y) + drv.bone(id, Chan::Y),
                s(|t| &t.rot, b.rot) + drv.bone(id, Chan::Rot),
                s(|t| &t.sx, b.sx) + drv.bone(id, Chan::Sx),
                s(|t| &t.sy, b.sy) + drv.bone(id, Chan::Sy),
            );
            let prot = prot + test.filter(|(tb, _)| *tb == id).map_or(0.0, |(_, d)| d);
            let rot = prot + dev.and_then(|d| d.get(&id)).copied().unwrap_or(0.0);
            let local = trs(x, y, rot, sx, sy);
            let par = if depth < 64 { b.parent.filter(|p| byid.contains_key(p)) } else { None };
            if let Some(p) = par {
                get(p, depth + 1, byid, anim, t, dev, test, drv, out);
            }
            let world = par.map_or(local, |p| mul(&out[&p].world, &local));
            out.insert(id, BonePose { x, y, rot, prot, sx, sy, world });
        }
        let drv = self.drive_eval(anim, t);
        for b in &self.bones {
            get(b.id, 0, &byid, anim, t, dev, test, &drv, &mut bones);
        }
        bones
    }
    pub fn eval_pose(&self, anim: Option<&Anim>, t: f32) -> Pose {
        let dev = anim.and_then(|a| self.phys_dev(a, t));
        let bones = self.eval_bones(anim, t, dev.as_ref());
        let mut nodes: Vec<Option<NodePose>> = (0..self.nodes.len()).map(|_| None).collect();
        fn node(
            d: &Doc,
            id: Id,
            anim: Option<&Anim>,
            t: f32,
            drv: &drive::DriveEval,
            bones: &HashMap<u32, BonePose>,
            out: &mut Vec<Option<NodePose>>,
        ) {
            if out[id].is_some() {
                return;
            }
            let n = &d.nodes[id];
            let tr = anim.and_then(|a| a.nodes.get(&id));
            let s = |f: fn(&Track) -> &Vec<Key>, def: f32| tr.map_or(def, |tr| sample_keys(f(tr), t, def));
            let xf = Xf {
                x: s(|t| &t.x, n.xf.x) + drv.node(id, Chan::X),
                y: s(|t| &t.y, n.xf.y) + drv.node(id, Chan::Y),
                rot: s(|t| &t.rot, n.xf.rot) + drv.node(id, Chan::Rot),
                sx: s(|t| &t.sx, n.xf.sx) + drv.node(id, Chan::Sx),
                sy: s(|t| &t.sy, n.xf.sy) + drv.node(id, Chan::Sy),
                alpha: (s(|t| &t.alpha, n.xf.alpha) + drv.node(id, Chan::Alpha)).max(0.0),
            };
            let hid = d.own_hidden(id, anim, t, drv) || d.switch_hides(id, anim, t, drv);
            let (mut pw, pa, ph) = match n.parent {
                Some(p) => {
                    node(d, p, anim, t, drv, bones, out);
                    let pp = out[p].as_ref().unwrap();
                    (pp.world, pp.eff_alpha, pp.hidden)
                }
                None => (IDENT, 1.0, false),
            };
            if let Some(at) = d.attach_of(id) {
                if let Some(b) = bones.get(&at.bone) {
                    pw = scene::attach_frame(&b.world, at);
                }
            }
            let world = mul(&pw, &trs(xf.x, xf.y, xf.rot, xf.sx, xf.sy));
            out[id] = Some(NodePose { xf, parent_world: pw, world, eff_alpha: xf.alpha * pa, hidden: hid || ph });
        }
        let drv = self.drive_eval(anim, t);
        for id in 0..self.nodes.len() {
            node(self, id, anim, t, &drv, &bones, &mut nodes);
        }
        let mut nodes: Vec<NodePose> = nodes.into_iter().map(|n| n.unwrap()).collect();
        self.apply_camera_follow(anim, t, &mut nodes);
        Pose { bones, nodes }
    }

    pub fn layer_bounds(&self, id: Id) -> Bounds {
        if let Kind::Layer(l) = &self.nodes[id].kind {
            let (px, py) = (l.pivot[0], l.pivot[1]);
            Bounds { x0: -px * l.w as f32, x1: (1.0 - px) * l.w as f32, y0: -py * l.h as f32, y1: (1.0 - py) * l.h as f32 }
        } else {
            Bounds { x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0 }
        }
    }
    pub fn rest_local(&self, id: Id) -> Vec<V2> {
        let Kind::Layer(l) = &self.nodes[id].kind else { return vec![] };
        if l.mesh.is_contour() {
            return l
                .mesh
                .rest
                .chunks(2)
                .enumerate()
                .map(|(k, p)| {
                    [p[0] + l.mesh.off.get(k * 2).copied().unwrap_or(0.0), p[1] + l.mesh.off.get(k * 2 + 1).copied().unwrap_or(0.0)]
                })
                .collect();
        }
        let (cols, rows) = (l.mesh.cols.max(1) as usize, l.mesh.rows.max(1) as usize);
        let b = self.layer_bounds(id);
        let mut v = Vec::with_capacity((cols + 1) * (rows + 1));
        for j in 0..=rows {
            for i in 0..=cols {
                let k = j * (cols + 1) + i;
                let o = |c: usize| l.mesh.off.get(k * 2 + c).copied().unwrap_or(0.0);
                v.push([b.x0 + i as f32 / cols as f32 * l.w as f32 + o(0), b.y1 - j as f32 / rows as f32 * l.h as f32 + o(1)]);
            }
        }
        v
    }
    pub fn is_bound(&self, id: Id) -> bool {
        matches!(&self.nodes[id].kind, Kind::Layer(l) if l.bind.as_ref().is_some_and(|b| b.bones.iter().all(|x| self.bones.iter().any(|y| y.id == *x)) && !b.bones.is_empty()))
    }

    pub fn deform_local(&self, id: Id, anim: Option<&Anim>, t: f32, with_fx: bool) -> (Vec<V2>, f32, Option<([f32; 3], f32)>) {
        let mut v = self.rest_local(id);
        if let Some(tr) = anim.and_then(|a| a.nodes.get(&id)) {
            if let Some(off) = sample_vec(&tr.ffd, t, v.len() * 2) {
                for (i, p) in v.iter_mut().enumerate() {
                    p[0] += off[i * 2];
                    p[1] += off[i * 2 + 1];
                }
            }
        }
        let drv = self.drive_eval_node(id, anim, t);
        drv.add_ffd(id, &mut v);
        let (mut alpha, mut tint) = (1.0f32, None);
        let Kind::Layer(l) = &self.nodes[id].kind else { return (v, alpha, tint) };
        if with_fx {
            let b = self.layer_bounds(id);
            for fx0 in &l.fx {
                let fx_owned;
                let fx = if let Some(m) = drv.fx_mod(id, fx0) {
                    fx_owned = m;
                    &fx_owned
                } else {
                    fx0
                };
                if !fx.on {
                    continue;
                }
                let k = fx.strength(t);
                if k <= 0.0 {
                    continue;
                }
                let before = if (k - 1.0).abs() > 1e-4 { Some(v.clone()) } else { None };
                let (a, tn) = self.run_fx(id, fx, &mut v, &b, anim, t);
                if let Some(v0) = before {
                    for (p, q) in v.iter_mut().zip(&v0) {
                        p[0] = q[0] + (p[0] - q[0]) * k;
                        p[1] = q[1] + (p[1] - q[1]) * k;
                    }
                }
                alpha *= 1.0 + (a - 1.0) * k.min(1.0);
                if let Some((c, amt)) = tn {
                    tint = Some((c, amt * k.min(1.0)));
                }
            }
        }
        (v, alpha, tint)
    }
    pub fn deform(&self, id: Id, anim: Option<&Anim>, t: f32, pose: &Pose, with_fx: bool) -> Deformed {
        let (local, alpha, tint) = self.deform_local(id, anim, t, with_fx);
        let mut world = self.to_world(id, pose, &local);
        self.ext.apply_bends(self, id, anim, t, pose, &mut world);
        Deformed { world, alpha: alpha * pose.nodes[id].eff_alpha, tint, local }
    }
    pub fn rest_pose(&self) -> std::rc::Rc<Pose> {
        let key = self as *const Doc as usize;
        if let Some(p) = REST.with(|r| r.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, p)| p.clone())) {
            return p;
        }
        std::rc::Rc::new(self.eval_pose(None, 0.0))
    }
    pub fn rest_scope(&self) -> RestScope<'_> {
        let key = self as *const Doc as usize;
        if REST.with(|r| r.borrow().as_ref().is_some_and(|(k, _)| *k == key)) {
            return RestScope { owner: false, _d: std::marker::PhantomData };
        }
        let p = std::rc::Rc::new(self.eval_pose(None, 0.0));
        REST.with(|r| *r.borrow_mut() = Some((key, p)));
        RestScope { owner: true, _d: std::marker::PhantomData }
    }
    pub fn vertex_mats(&self, id: Id, pose: &Pose, rest: &Pose) -> Vec<Aff> {
        let Kind::Layer(l) = &self.nodes[id].kind else { return vec![] };
        let n = l.mesh.n_verts();
        if !self.is_bound(id) {
            return vec![pose.nodes[id].world; n];
        }
        let bind = l.bind.as_ref().unwrap();
        let m0 = rest.nodes[id].world;
        let sk: Vec<Aff> = bind.bones.iter().map(|b| mul(&pose.bones[b].world, &inv(&rest.bones[b].world))).collect();
        (0..n)
            .map(|i| {
                let mut m = [0f32; 6];
                let mut tw = 0.0;
                for k in 0..4 {
                    let w = bind.wt.get(i * 4 + k).copied().unwrap_or(0.0);
                    if w <= 0.0 {
                        continue;
                    }
                    let Some(s) = sk.get(bind.idx[i * 4 + k] as usize) else { continue };
                    for j in 0..6 {
                        m[j] += w * s[j];
                    }
                    tw += w;
                }
                if tw < 1e-6 {
                    m0
                } else {
                    let r = (1.0 - tw).max(0.0);
                    for j in 0..6 {
                        m[j] += r * IDENT[j];
                    }
                    mul(&m, &m0)
                }
            })
            .collect()
    }
    pub fn skin_point(&self, ids: &[Id], pose: &Pose, rest: &Pose, q: V2) -> Option<V2> {
        let mut near: Vec<(f32, Aff)> = vec![];
        for &id in ids {
            if !self.is_bound(id) {
                continue;
            }
            let m0 = rest.nodes[id].world;
            let mats = self.vertex_mats(id, pose, rest);
            let im0 = inv(&m0);
            for (p, m) in self.rest_local(id).iter().zip(&mats) {
                let r = apply(&m0, p[0], p[1]);
                let d = (r[0] - q[0]).hypot(r[1] - q[1]);
                if near.len() < 4 || d < near[3].0 {
                    near.push((d, mul(m, &im0)));
                    near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                    near.truncate(4);
                }
            }
        }
        if near.is_empty() {
            return None;
        }
        let (mut x, mut y, mut tw) = (0.0, 0.0, 0.0);
        for (d, m) in &near {
            let w = 1.0 / (d + 1.0).powi(2);
            let p = apply(m, q[0], q[1]);
            x += w * p[0];
            y += w * p[1];
            tw += w;
        }
        Some([x / tw, y / tw])
    }
    pub fn to_world(&self, id: Id, pose: &Pose, v: &[V2]) -> Vec<V2> {
        let Kind::Layer(l) = &self.nodes[id].kind else { return vec![] };
        if self.is_bound(id) {
            let bind = l.bind.as_ref().unwrap();
            let rest = self.rest_pose();
            let m0 = rest.nodes[id].world;
            let sk: Vec<Aff> = bind.bones.iter().map(|b| mul(&pose.bones[b].world, &inv(&rest.bones[b].world))).collect();
            v.iter()
                .enumerate()
                .map(|(i, p)| {
                    let q = apply(&m0, p[0], p[1]);
                    let (mut x, mut y, mut tw) = (0.0, 0.0, 0.0);
                    for k in 0..4 {
                        let w = bind.wt[i * 4 + k];
                        if w <= 0.0 {
                            continue;
                        }
                        let m = &sk[bind.idx[i * 4 + k] as usize];
                        x += w * (m[0] * q[0] + m[2] * q[1] + m[4]);
                        y += w * (m[1] * q[0] + m[3] * q[1] + m[5]);
                        tw += w;
                    }
                    if tw < 1e-6 { q } else { [x + (1.0 - tw).max(0.0) * q[0], y + (1.0 - tw).max(0.0) * q[1]] }
                })
                .collect()
        } else {
            let m = pose.nodes[id].world;
            v.iter().map(|p| apply(&m, p[0], p[1])).collect()
        }
    }
    pub fn auto_bind(&mut self, id: Id, bone_ids: &[u32], sharp: f32) {
        let ids: Vec<u32> = bone_ids.iter().copied().filter(|b| self.bones.iter().any(|x| x.id == *b)).collect();
        if ids.is_empty() {
            if let Kind::Layer(l) = &mut self.nodes[id].kind {
                l.bind = None;
            }
            return;
        }
        let rest = self.rest_pose();
        let v = self.rest_local(id);
        let m0 = rest.nodes[id].world;
        let seg: Vec<(V2, V2)> = ids
            .iter()
            .map(|b| {
                let len = self.bones.iter().find(|x| x.id == *b).unwrap().len;
                let w = &rest.bones[b].world;
                (apply(w, 0.0, 0.0), apply(w, len, 0.0))
            })
            .collect();
        let (mut idx, mut wt) = (vec![0u8; v.len() * 4], vec![0f32; v.len() * 4]);
        let mut near: Vec<Vec<(usize, f32)>> = Vec::with_capacity(v.len());
        for p in &v {
            let q = apply(&m0, p[0], p[1]);
            let mut c: Vec<(usize, f32)> = seg
                .iter()
                .enumerate()
                .map(|(k, (h, t))| {
                    let (dx, dy) = (t[0] - h[0], t[1] - h[1]);
                    let l2 = (dx * dx + dy * dy).max(1e-9);
                    let u = (((q[0] - h[0]) * dx + (q[1] - h[1]) * dy) / l2).clamp(0.0, 1.0);
                    let d = ((h[0] + dx * u - q[0]).powi(2) + (h[1] + dy * u - q[1]).powi(2)).sqrt();
                    (k, 1.0 / (d + 4.0).powf(sharp))
                })
                .collect();
            c.sort_by(|a, b| b.1.total_cmp(&a.1));
            c.truncate(4);
            near.push(c);
        }
        let ids = fewer_bones(ids, &mut near);
        for (i, c) in near.iter().enumerate() {
            let sum: f32 = c.iter().map(|x| x.1).sum::<f32>().max(1e-9);
            for (j, (k, w)) in c.iter().enumerate() {
                idx[i * 4 + j] = *k as u8;
                wt[i * 4 + j] = w / sum;
            }
        }
        if let Kind::Layer(l) = &mut self.nodes[id].kind {
            l.bind = Some(Bind { bones: ids, idx, wt });
        }
    }

    fn driver_pos(&self, id: Id, anim: Option<&Anim>, t: f32, anchor: usize) -> V2 {
        let pose = self.eval_pose(anim, t);
        let b = self.layer_bounds(id);
        if !self.is_bound(id) {
            let a = anchor_pt(&b, anchor);
            return apply(&pose.nodes[id].world, a[0], a[1]);
        }
        let w = self.to_world(id, &pose, &self.rest_local(id));
        let n = w.len().max(1) as f32;
        [w.iter().map(|p| p[0]).sum::<f32>() / n, w.iter().map(|p| p[1]).sum::<f32>() / n]
    }
    fn jiggle_offset(&self, id: Id, fx: &Fx, anim: Option<&Anim>, t: f32) -> V2 {
        let (stiff, damp, anchor) = (fx.param("stiffness"), fx.param("damping"), fx.param("anchor") as usize);
        let l = anim.map_or(0.0, |a| a.length);
        let looping = anim.is_some_and(|a| a.looping) && l > 0.0;
        const DT: f32 = 1.0 / 120.0;
        let tau = if looping { t + l } else { t };
        let idx = (tau / DT).floor() as usize;
        let key = (id, fx.id, anim.map_or(0, |a| a.id));
        let sig = [stiff, damp, anchor as f32];
        let mut sim = SIM.with(|s| s.borrow_mut().remove(&key)).filter(|s| s.key == sig).unwrap_or_else(|| {
            let d0 = self.driver_pos(id, anim, 0.0, anchor);
            Sim { d: vec![], tip: d0, vel: [0.0; 2], i: 0, key: sig }
        });
        while sim.i <= idx && sim.i < 120 * 90 {
            let tt = sim.i as f32 * DT;
            let dp = self.driver_pos(id, anim, if looping { tt % l } else { tt }, anchor);
            for k in 0..2 {
                let acc = stiff * (dp[k] - sim.tip[k]) - damp * sim.vel[k];
                sim.vel[k] += acc * DT;
                sim.tip[k] += sim.vel[k] * DT;
            }
            let d = [sim.tip[0] - dp[0], sim.tip[1] - dp[1]];
            sim.d.push(d);
            sim.i += 1;
        }
        let out = sim.d.get(idx.min(sim.d.len().saturating_sub(1))).copied().unwrap_or([0.0; 2]);
        SIM.with(|s| s.borrow_mut().insert(key, sim));
        out
    }

    fn run_fx(&self, id: Id, fx: &Fx, v: &mut Vec<V2>, b: &Bounds, anim: Option<&Anim>, t: f32) -> (f32, Option<([f32; 3], f32)>) {
        let p = |k: &str| fx.param(k);
        let seed = str_hash(fx.id);
        let anchor = p("anchor") as usize;
        let sp = |s: f32| t * s * TAU;
        match fx.ty.as_str() {
            "jiggle" => {
                let d = self.jiggle_offset(id, fx, anim, t);
                for q in v.iter_mut() {
                    let k = anchor_w(b, anchor, p("falloff"), *q) * p("gain");
                    q[0] += d[0] * k;
                    q[1] += d[1] * k;
                }
            }
            "bounce" => {
                let ph = (t * p("speed")) % 1.0;
                let h = (std::f32::consts::PI * ph).sin().abs();
                let q = (1.0 - h).powi(4) * p("squash");
                let a = anchor_pt(b, 1);
                scale_about(v, a, 1.0 + q * 0.6, 1.0 - q);
                for z in v.iter_mut() {
                    z[1] += p("amp") * h;
                }
            }
            "wobble" => {
                let a = anchor_pt(b, anchor);
                let s = sp(p("speed")).sin() * p("amp");
                for q in v.iter_mut() {
                    q[0] += (q[1] - a[1]) * s;
                }
            }
            "wind" => {
                let g = 1.0 + p("gust") * (noise1(t * 0.7 + seed) * 2.0 - 1.0);
                let ang = p("dir").to_radians();
                let (dy, dx) = ang.sin_cos();
                for q in v.iter_mut() {
                    let ph = sp(p("speed")) + (q[0] + q[1]) * TAU / p("wavelength");
                    let o = p("amp") * g * anchor_w(b, anchor, p("power"), *q) * (0.7 * ph.sin() + 0.3 * (ph * 2.3 + 1.7).sin());
                    q[0] += dx * o;
                    q[1] += dy * o;
                }
            }
            "flutter" => {
                let horiz = anchor == 2 || anchor == 3;
                for q in v.iter_mut() {
                    let (raw, len) = anchor_raw(b, anchor, *q);
                    let o = p("amp") * raw.clamp(0.0, 1.0).powf(1.3) * (sp(p("speed")) - raw * len * TAU / p("wavelength")).sin();
                    if horiz { q[1] += o } else { q[0] += o }
                }
            }
            "sway" => {
                let a = anchor_pt(b, anchor);
                rot_about(v, a, p("deg").to_radians() * sp(p("speed")).sin());
            }
            "liquid" => {
                let k = TAU / p("wavelength");
                let w = sp(p("speed"));
                for q in v.iter_mut() {
                    let (x, y) = (q[0], q[1]);
                    q[0] += p("amp") * (y * k + w).sin();
                    q[1] += p("amp") * p("ratio") * (x * k * 1.3 + w * 1.2).sin();
                }
            }
            "melt" => {
                for q in v.iter_mut() {
                    let drip = 0.5 + 0.5 * (sp(p("speed")) + q[0] * TAU / p("wavelength")).sin();
                    q[1] -= p("amp") * anchor_w(b, anchor, 1.5, *q) * (0.35 + 0.65 * drip);
                }
            }
            "boil" => {
                let r = p("rate");
                let f = (t * r).floor();
                let u = t * r - f;
                let mix = p("smooth") * (u * u * (3.0 - 2.0 * u));
                for (i, q) in v.iter_mut().enumerate() {
                    let i = i as f32;
                    let ax = hash(i * 1.37 + f * 7.1 + seed) - 0.5;
                    let ay = hash(i * 2.11 + f * 3.7 + seed + 9.1) - 0.5;
                    let bx = hash(i * 1.37 + (f + 1.0) * 7.1 + seed) - 0.5;
                    let by = hash(i * 2.11 + (f + 1.0) * 3.7 + seed + 9.1) - 0.5;
                    q[0] += 2.0 * p("amp") * (ax + (bx - ax) * mix);
                    q[1] += 2.0 * p("amp") * (ay + (by - ay) * mix);
                }
            }
            "shiver" => {
                for (i, q) in v.iter_mut().enumerate() {
                    let i = i as f32;
                    q[0] += p("amp") * (sp(p("speed")) + i * 1.7 + seed).sin();
                    q[1] += p("amp") * (sp(p("speed")) * 1.1 + i * 2.3 + seed).sin();
                }
            }
            "breathe" => {
                let a = anchor_pt(b, anchor);
                let s = sp(p("speed")).sin() * p("amp");
                scale_about(v, a, 1.0 - s * 0.4, 1.0 + s);
            }
            "squash" => {
                let a = anchor_pt(b, anchor);
                let sy = 1.0 + sp(p("speed")).sin() * p("amp");
                let sx = 1.0 + (1.0 / sy - 1.0) * p("volume");
                scale_about(v, a, sx, sy);
            }
            "pulse" => {
                let a = anchor_pt(b, 4);
                let s = 1.0 + sp(p("speed")).sin() * p("amp");
                scale_about(v, a, s, s);
            }
            "heartbeat" => {
                let ph = (t * p("bpm") / 60.0) % 1.0;
                let s = 1.0 + p("amp") * (bump(ph, 0.08, 0.05) + 0.6 * bump(ph, 0.3, 0.06));
                let a = anchor_pt(b, 4);
                scale_about(v, a, s, s);
            }
            "inflate" => {
                let a = anchor_pt(b, 4);
                let s = sp(p("speed")).sin() * p("amp");
                for q in v.iter_mut() {
                    let k = 1.0 + s * (0.4 + 0.6 * anchor_w(b, 4, 1.0, *q));
                    q[0] = a[0] + (q[0] - a[0]) * k;
                    q[1] = a[1] + (q[1] - a[1]) * k;
                }
            }
            "bob" => {
                let w = sp(p("speed"));
                let (dx, dy) = (p("ampx") * (w + 1.0).sin(), p("ampy") * w.sin());
                for q in v.iter_mut() {
                    q[0] += dx;
                    q[1] += dy;
                }
            }
            "shake" => {
                let dx = (noise1(t * p("speed") + seed) - 0.5) * 2.0 * p("amp");
                let dy = (noise1(t * p("speed") + seed + 37.0) - 0.5) * 2.0 * p("amp");
                for q in v.iter_mut() {
                    q[0] += dx;
                    q[1] += dy;
                }
            }
            "spin" => {
                let a = if p("about") as usize == 1 { anchor_pt(b, 4) } else { [0.0, 0.0] };
                rot_about(v, a, (p("speed") * t).to_radians());
            }
            "swirl" => {
                let a = anchor_pt(b, 4);
                let s = sp(p("speed")).sin() * p("deg").to_radians();
                for q in v.iter_mut() {
                    let k = (1.0 - anchor_w(b, 4, 1.0, *q)) * s;
                    let (sn, co) = k.sin_cos();
                    let (x, y) = (q[0] - a[0], q[1] - a[1]);
                    q[0] = a[0] + x * co - y * sn;
                    q[1] = a[1] + x * sn + y * co;
                }
            }
            "flicker" => return (1.0 - p("amp") * noise1(t * p("speed") + seed), None),
            "tint" => return (1.0, Some((fx.color, p("amount") * (0.5 + 0.5 * sp(p("speed")).sin())))),
            _ => {}
        }
        (1.0, None)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/rig2d/rig/name_tests.rs"]
mod name_tests;
