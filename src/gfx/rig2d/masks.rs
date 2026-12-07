use crate::gfx::rig2d::rig::{Aff, IDENT, Pose, V2, apply, inv, mul};
use crate::gpu::procs::{MAX_MASKS, MAX_PTS, MaskShape};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub enum Shape {
    Polygon(Vec<V2>),
    Ellipse { c: V2, rx: f32, ry: f32, rot: f32 },
    Brush { strokes: Vec<Vec<V2>>, radius: f32 },
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum MaskMode {
    Add,
    Subtract,
    Intersect,
}
impl MaskMode {
    pub const ALL: [MaskMode; 3] = [MaskMode::Add, MaskMode::Subtract, MaskMode::Intersect];
    pub fn label(self) -> &'static str {
        match self {
            MaskMode::Add => "Show inside",
            MaskMode::Subtract => "Hide inside",
            MaskMode::Intersect => "Intersect",
        }
    }
    pub fn code(self) -> u8 {
        match self {
            MaskMode::Add => 0,
            MaskMode::Subtract => 1,
            MaskMode::Intersect => 2,
        }
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub enum Follow {
    None,
    Node(usize),
    Bone(u32),
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct MaskDef {
    pub id: u32,
    pub target: usize,
    pub name: String,
    pub shape: Shape,
    pub feather: f32,
    pub invert: bool,
    pub mode: MaskMode,
    pub enabled: bool,
    pub follow: Follow,
    pub follow_ref: Aff,
}
impl MaskDef {
    pub fn new(id: u32, target: usize, name: &str, shape: Shape) -> Self {
        MaskDef {
            id,
            target,
            name: name.into(),
            shape,
            feather: 0.0,
            invert: false,
            mode: MaskMode::Add,
            enabled: true,
            follow: Follow::None,
            follow_ref: IDENT,
        }
    }
    pub fn matrix(&self, pose: &Pose) -> Aff {
        let now = match self.follow {
            Follow::None => return IDENT,
            Follow::Node(n) => pose.nodes.get(n).map(|p| p.world),
            Follow::Bone(b) => pose.bones.get(&b).map(|p| p.world),
        };
        now.map_or(IDENT, |w| mul(&w, &inv(&self.follow_ref)))
    }
    pub fn points(&self) -> Vec<V2> {
        match &self.shape {
            Shape::Polygon(p) => p.clone(),
            Shape::Ellipse { c, rx, ry, rot } => ellipse_poly(*c, *rx, *ry, *rot, 48),
            Shape::Brush { strokes, .. } => strokes.iter().flatten().copied().collect(),
        }
    }
}
pub fn ellipse_poly(c: V2, rx: f32, ry: f32, rot: f32, n: usize) -> Vec<V2> {
    let (s, co) = rot.to_radians().sin_cos();
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let (x, y) = (rx * a.cos(), ry * a.sin());
            [c[0] + x * co - y * s, c[1] + x * s + y * co]
        })
        .collect()
}
pub fn combine(items: &[(MaskMode, bool, bool, f32)]) -> f32 {
    let (mut total, mut cur) = (1.0f32, 0.0f32);
    for (i, (mode, inv, new, cov)) in items.iter().enumerate() {
        if *new {
            if i > 0 {
                total *= cur;
            }
            cur = if *mode == MaskMode::Add { 0.0 } else { 1.0 };
        }
        let s = if *inv { 1.0 - cov } else { *cov };
        cur = match mode {
            MaskMode::Add => cur.max(s),
            MaskMode::Subtract => cur * (1.0 - s),
            MaskMode::Intersect => cur * s,
        };
    }
    total * cur
}
pub fn outside_value(defs: &[&MaskDef], new_flags: &[bool]) -> f32 {
    let items: Vec<_> = defs.iter().zip(new_flags).map(|(d, n)| (d.mode, d.invert, *n, 0.0)).collect();
    combine(&items)
}

pub fn pack(defs: &[&MaskDef], pose: &Pose, to_px: &dyn Fn(V2) -> V2, origin: V2) -> (Vec<MaskShape>, f32) {
    let mut out: Vec<MaskShape> = vec![];
    let mut flags = vec![];
    let mut used = 0usize;
    let mut last_target = usize::MAX;
    for d in defs.iter().take(MAX_MASKS) {
        let m = d.matrix(pose);
        let pxp = |p: V2| {
            let w = apply(&m, p[0], p[1]);
            let q = to_px(w);
            [q[0] - origin[0], q[1] - origin[1]]
        };
        let (o, ex) = (to_px(apply(&m, 0.0, 0.0)), to_px(apply(&m, 1.0, 0.0)));
        let scale = (ex[0] - o[0]).hypot(ex[1] - o[1]).max(1e-6);
        let (mut pts, kind, radius): (Vec<([f32; 2], bool)>, u8, f32) = match &d.shape {
            Shape::Brush { strokes, radius } => {
                (strokes.iter().flat_map(|s| s.iter().enumerate().map(|(i, p)| (pxp(*p), i == 0))).collect(), 1, radius * scale)
            }
            _ => (d.points().into_iter().map(|p| (pxp(p), false)).collect(), 0, 0.0),
        };
        if used + pts.len() > MAX_PTS {
            pts.truncate(MAX_PTS.saturating_sub(used));
        }
        if pts.is_empty() {
            continue;
        }
        used += pts.len();
        let new = d.target != last_target;
        last_target = d.target;
        flags.push(new);
        out.push(MaskShape { pts, kind, radius, feather: d.feather * scale, mode: d.mode.code(), invert: d.invert, new_stack: new });
    }
    let kept: Vec<&MaskDef> = defs.iter().take(out.len()).copied().collect();
    let init = outside_value(&kept, &flags);
    (out, init)
}
#[cfg(test)]
pub fn px_bounds(shapes: &[MaskShape]) -> Option<[f32; 4]> {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for s in shapes {
        let pad = s.radius + s.feather + 2.0;
        for (p, _) in &s.pts {
            b = [b[0].min(p[0] - pad), b[1].min(p[1] - pad), b[2].max(p[0] + pad), b[3].max(p[1] + pad)];
        }
    }
    if b[0] > b[2] { None } else { Some(b) }
}
pub fn simplify(pts: &[V2], eps: f32) -> Vec<V2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy).max(1e-9);
    let (mut best, mut bi) = (0.0f32, 0);
    for (i, p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = if l < 1e-6 { (p[0] - a[0]).hypot(p[1] - a[1]) } else { ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / l };
        if d > best {
            best = d;
            bi = i;
        }
    }
    if best <= eps {
        return vec![a, b];
    }
    let mut l1 = simplify(&pts[..=bi], eps);
    let r = simplify(&pts[bi..], eps);
    l1.pop();
    l1.extend(r);
    l1
}
pub fn point_in_poly(pts: &[V2], p: V2) -> bool {
    crate::geom::inside_polygon(p, pts.iter().copied())
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/rig2d/masks/tests.rs"]
mod tests;
