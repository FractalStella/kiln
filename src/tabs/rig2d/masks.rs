//! Runtime vector masks. A mask is an editable shape (polygon / ellipse / brush strokes) stored in world coordinates relative to what it follows
//! (nothing = fixed in the scene, a node or a bone = it rides with it, so animating that group / bone animates the mask). Masks attach to a layer or a group
//! (a group's masks apply to every layer inside it). At draw time the shapes are transformed to target pixels and rasterised on the GPU into one R8 coverage texture per layer.
use crate::gpu::procs::{MaskShape, MAX_MASKS, MAX_PTS};
use crate::rig::{apply, inv, mul, Aff, Pose, IDENT, V2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub enum Shape { Polygon(Vec<V2>), Ellipse { c: V2, rx: f32, ry: f32, rot: f32 }, Brush { strokes: Vec<Vec<V2>>, radius: f32 } }
/// How a mask combines with the ones before it in the same stack: show inside, hide inside, or keep only the overlap.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum MaskMode { Add, Subtract, Intersect }
impl MaskMode { pub const ALL: [MaskMode; 3] = [MaskMode::Add, MaskMode::Subtract, MaskMode::Intersect];
    pub fn label(self) -> &'static str { match self { MaskMode::Add => "Show inside", MaskMode::Subtract => "Hide inside", MaskMode::Intersect => "Intersect" } }
    pub fn code(self) -> u8 { match self { MaskMode::Add => 0, MaskMode::Subtract => 1, MaskMode::Intersect => 2 } } }
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub enum Follow { None, Node(usize), Bone(u32) }
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct MaskDef {
    pub id: u32, pub target: usize, pub name: String, pub shape: Shape, pub feather: f32, pub invert: bool, pub mode: MaskMode, pub enabled: bool,
    pub follow: Follow,
    /// World matrix of the followed node / bone at the moment the shape was drawn (the shape is in that frame).
    pub follow_ref: Aff,
}
impl MaskDef {
    pub fn new(id: u32, target: usize, name: &str, shape: Shape) -> Self { MaskDef { id, target, name: name.into(), shape, feather: 0.0, invert: false, mode: MaskMode::Add, enabled: true, follow: Follow::None, follow_ref: IDENT } }
    /// Matrix taking stored points to the current world position.
    pub fn matrix(&self, pose: &Pose) -> Aff {
        let now = match self.follow { Follow::None => return IDENT, Follow::Node(n) => pose.nodes.get(n).map(|p| p.world), Follow::Bone(b) => pose.bones.get(&b).map(|p| p.world) };
        now.map_or(IDENT, |w| mul(&w, &inv(&self.follow_ref)))
    }
    /// Outline / vertices in stored coordinates.
    pub fn points(&self) -> Vec<V2> {
        match &self.shape { Shape::Polygon(p) => p.clone(), Shape::Ellipse { c, rx, ry, rot } => ellipse_poly(*c, *rx, *ry, *rot, 48), Shape::Brush { strokes, .. } => strokes.iter().flatten().copied().collect() }
    }
}
pub fn ellipse_poly(c: V2, rx: f32, ry: f32, rot: f32, n: usize) -> Vec<V2> {
    let (s, co) = rot.to_radians().sin_cos();
    (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let (x, y) = (rx * a.cos(), ry * a.sin()); [c[0] + x * co - y * s, c[1] + x * s + y * co] }).collect()
}
/// Shader-identical combination of a stack: items are (mode, invert, starts_new_stack, coverage 0..1 of the raw shape).
pub fn combine(items: &[(MaskMode, bool, bool, f32)]) -> f32 {
    let (mut total, mut cur) = (1.0f32, 0.0f32);
    for (i, (mode, inv, new, cov)) in items.iter().enumerate() {
        if *new { if i > 0 { total *= cur; } cur = if *mode == MaskMode::Add { 0.0 } else { 1.0 }; }
        let s = if *inv { 1.0 - cov } else { *cov };
        cur = match mode { MaskMode::Add => cur.max(s), MaskMode::Subtract => cur * (1.0 - s), MaskMode::Intersect => cur * s };
    }
    total * cur
}
/// Value of a stack far away from every shape (outside the raster rectangle).
pub fn outside_value(defs: &[&MaskDef], new_flags: &[bool]) -> f32 { let items: Vec<_> = defs.iter().zip(new_flags).map(|(d, n)| (d.mode, d.invert, *n, 0.0)).collect(); combine(&items) }

/// Transform the shapes of `defs` (a layer's whole mask chain, outermost first) to target pixels relative to `origin`.
/// Returns the GPU shapes and the value outside the rectangle.
pub fn pack(defs: &[&MaskDef], pose: &Pose, to_px: &dyn Fn(V2) -> V2, origin: V2) -> (Vec<MaskShape>, f32) {
    let mut out: Vec<MaskShape> = vec![]; let mut flags = vec![]; let mut used = 0usize; let mut last_target = usize::MAX;
    for d in defs.iter().take(MAX_MASKS) {
        let m = d.matrix(pose); let pxp = |p: V2| { let w = apply(&m, p[0], p[1]); let q = to_px(w); [q[0] - origin[0], q[1] - origin[1]] };
        let (o, ex) = (to_px(apply(&m, 0.0, 0.0)), to_px(apply(&m, 1.0, 0.0))); let scale = (ex[0] - o[0]).hypot(ex[1] - o[1]).max(1e-6);
        let (mut pts, kind, radius): (Vec<([f32; 2], bool)>, u8, f32) = match &d.shape {
            Shape::Brush { strokes, radius } => (strokes.iter().flat_map(|s| s.iter().enumerate().map(|(i, p)| (pxp(*p), i == 0))).collect(), 1, radius * scale),
            _ => (d.points().into_iter().map(|p| (pxp(p), false)).collect(), 0, 0.0),
        };
        if used + pts.len() > MAX_PTS { pts.truncate(MAX_PTS.saturating_sub(used)); }
        if pts.is_empty() { continue; }
        used += pts.len(); let new = d.target != last_target; last_target = d.target; flags.push(new);
        out.push(MaskShape { pts, kind, radius, feather: d.feather * scale, mode: d.mode.code(), invert: d.invert, new_stack: new });
    }
    let kept: Vec<&MaskDef> = defs.iter().take(out.len()).copied().collect();
    let init = outside_value(&kept, &flags); (out, init)
}
/// Bounding box of everything the shapes can cover in target pixels (x0, y0, x1, y1), including feather and brush radius.
#[cfg(test)] pub fn px_bounds(shapes: &[MaskShape]) -> Option<[f32; 4]> {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for s in shapes { let pad = s.radius + s.feather + 2.0; for (p, _) in &s.pts { b = [b[0].min(p[0] - pad), b[1].min(p[1] - pad), b[2].max(p[0] + pad), b[3].max(p[1] + pad)]; } }
    if b[0] > b[2] { None } else { Some(b) }
}
/// Ramer-Douglas-Peucker simplification for freehand input.
pub fn simplify(pts: &[V2], eps: f32) -> Vec<V2> {
    if pts.len() < 3 { return pts.to_vec(); }
    let (a, b) = (pts[0], pts[pts.len() - 1]); let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l = dx.hypot(dy).max(1e-9);
    let (mut best, mut bi) = (0.0f32, 0);
    for (i, p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) { let d = if l < 1e-6 { (p[0] - a[0]).hypot(p[1] - a[1]) } else { ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / l }; if d > best { best = d; bi = i; } }
    if best <= eps { return vec![a, b]; }
    let mut l1 = simplify(&pts[..=bi], eps); let r = simplify(&pts[bi..], eps); l1.pop(); l1.extend(r); l1
}
pub fn point_in_poly(pts: &[V2], p: V2) -> bool {
    let mut inside = false; let n = pts.len();
    for i in 0..n { let (a, b) = (pts[i], pts[(i + 1) % n]); if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] { inside = !inside; } }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(mode: MaskMode, inv: bool) -> MaskDef { let mut m = MaskDef::new(1, 0, "m", Shape::Polygon(vec![])); m.mode = mode; m.invert = inv; m }
    #[test] fn combine_modes() {
        use MaskMode::*;
        assert_eq!(combine(&[(Add, false, true, 1.0)]), 1.0); assert_eq!(combine(&[(Add, false, true, 0.0)]), 0.0);          // show inside
        assert_eq!(combine(&[(Subtract, false, true, 1.0)]), 0.0); assert_eq!(combine(&[(Subtract, false, true, 0.0)]), 1.0);  // hide inside
        assert_eq!(combine(&[(Add, false, true, 1.0), (Subtract, false, false, 1.0)]), 0.0);
        assert_eq!(combine(&[(Add, false, true, 0.5), (Add, false, false, 0.75)]), 0.75);
        assert_eq!(combine(&[(Add, false, true, 1.0), (Intersect, false, false, 0.25)]), 0.25);
        assert_eq!(combine(&[(Add, true, true, 0.0)]), 1.0);                                                                  // inverted
        assert_eq!(combine(&[(Add, false, true, 1.0), (Add, false, true, 0.5)]), 0.5);                                         // two stacks multiply
    }
    #[test] fn outside_values() {
        assert_eq!(outside_value(&[&d(MaskMode::Add, false)], &[true]), 0.0);
        assert_eq!(outside_value(&[&d(MaskMode::Subtract, false)], &[true]), 1.0);
        assert_eq!(outside_value(&[&d(MaskMode::Add, true)], &[true]), 1.0);
        assert_eq!(outside_value(&[&d(MaskMode::Intersect, false)], &[true]), 0.0);
    }
    #[test] fn follow_matrix_tracks_the_node() {
        use crate::rig::{trs, NodePose, Xf};
        let node = |world: Aff| NodePose { xf: Xf::default(), parent_world: IDENT, world, eff_alpha: 1.0, hidden: false };
        let ref_w = trs(100.0, 0.0, 0.0, 1.0, 1.0); let mut m = MaskDef::new(1, 0, "m", Shape::Polygon(vec![[100.0, 0.0]])); m.follow = Follow::Node(0); m.follow_ref = ref_w;
        let moved = Pose { bones: Default::default(), nodes: vec![node(trs(130.0, 20.0, 0.0, 1.0, 1.0))] };
        let p = apply(&m.matrix(&moved), 100.0, 0.0); assert!((p[0] - 130.0).abs() < 1e-3 && (p[1] - 20.0).abs() < 1e-3);
        let rest = Pose { bones: Default::default(), nodes: vec![node(ref_w)] }; let q = apply(&m.matrix(&rest), 100.0, 0.0); assert!((q[0] - 100.0).abs() < 1e-3);
        let rot = Pose { bones: Default::default(), nodes: vec![node(trs(100.0, 0.0, 90.0, 1.0, 1.0))] }; let r = apply(&m.matrix(&rot), 110.0, 0.0); assert!((r[0] - 100.0).abs() < 1e-3 && (r[1] - 10.0).abs() < 1e-3, "{r:?}");
    }
    #[test] fn pack_transforms_to_px() {
        let pose = Pose { bones: Default::default(), nodes: vec![] };
        let mut m = MaskDef::new(1, 0, "m", Shape::Polygon(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]])); m.feather = 2.0;
        let (s, init) = pack(&[&m], &pose, &|p| [p[0] * 2.0 + 100.0, 50.0 - p[1] * 2.0], [90.0, 0.0]);
        assert_eq!(s.len(), 1); assert_eq!(s[0].pts[1].0, [30.0, 50.0]); assert!((s[0].feather - 4.0).abs() < 1e-4); assert_eq!(init, 0.0); assert!(s[0].new_stack);
        let b = px_bounds(&s).unwrap(); assert!(b[0] < 10.0 && b[2] > 30.0);
    }
    #[test] fn stacks_by_target() {
        let pose = Pose { bones: Default::default(), nodes: vec![] };
        let (a, mut b) = (MaskDef::new(1, 5, "a", Shape::Polygon(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]])), MaskDef::new(2, 7, "b", Shape::Polygon(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]))); b.mode = MaskMode::Subtract;
        let (s, _) = pack(&[&a, &b, &b], &pose, &|p| p, [0.0; 2]); assert_eq!(s.iter().map(|x| x.new_stack).collect::<Vec<_>>(), vec![true, true, false]);
    }
    #[test] fn brush_strokes_break() {
        let pose = Pose { bones: Default::default(), nodes: vec![] };
        let m = MaskDef::new(1, 0, "b", Shape::Brush { strokes: vec![vec![[0.0, 0.0], [5.0, 0.0]], vec![[20.0, 0.0], [25.0, 0.0]]], radius: 4.0 });
        let (s, _) = pack(&[&m], &pose, &|p| p, [0.0; 2]); assert_eq!(s[0].kind, 1); assert_eq!(s[0].pts.iter().map(|p| p.1).collect::<Vec<_>>(), vec![true, false, true, false]); assert_eq!(s[0].radius, 4.0);
    }
    #[test] fn geometry_helpers() {
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]; assert!(point_in_poly(&sq, [5.0, 5.0]) && !point_in_poly(&sq, [15.0, 5.0]));
        let e = ellipse_poly([0.0, 0.0], 10.0, 5.0, 0.0, 48); assert_eq!(e.len(), 48); assert!(point_in_poly(&e, [9.0, 0.0]) && !point_in_poly(&e, [0.0, 6.0]));
        let line: Vec<V2> = (0..50).map(|i| [i as f32, (i as f32 * 0.001)]).collect(); assert_eq!(simplify(&line, 0.5).len(), 2);
        let corner: Vec<V2> = (0..10).map(|i| [i as f32, 0.0]).chain((1..10).map(|i| [9.0, i as f32])).collect(); assert_eq!(simplify(&corner, 0.5).len(), 3);
    }
    #[test] fn json_roundtrip() { let mut m = MaskDef::new(3, 4, "x", Shape::Ellipse { c: [1.0, 2.0], rx: 3.0, ry: 4.0, rot: 5.0 }); m.follow = Follow::Bone(9); let s = serde_json::to_string(&m).unwrap(); assert_eq!(serde_json::from_str::<MaskDef>(&s).unwrap(), m); }
}
