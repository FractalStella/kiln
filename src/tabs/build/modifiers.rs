//! Non-destructive modifier stack per mesh object (Blender's Modifiers tab): Mirror, Subdivision Surface, Solidify, Bevel, Array,
//! Decimate, Triangulate, Weld, Smooth and Smooth by Angle. The object keeps its base mesh; the viewport, picker and exporters show
//! the *evaluated* mesh, computed once per (mesh revision, stack, shape-key weights) and cached here, never per frame.
//! Order: shape keys -> modifiers -> skinning (weights are transferred to the evaluated vertices by position).
use super::{emesh::*, meshtools, model::*};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::{BinaryHeap, HashMap, HashSet}, cmp::Reverse, hash::{Hash, Hasher}, sync::{Arc, Mutex}};

fn yes() -> bool { true }
fn d_merge() -> f32 { 0.001 }
fn d_angle() -> f32 { 5.0 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Modifier {
    pub kind: ModKind,
    /// Shown in the viewport / used by exports (Blender's "render") / shown while editing the mesh.
    #[serde(default = "yes")] pub viewport: bool, #[serde(default = "yes")] pub render: bool, #[serde(default = "yes")] pub edit: bool,
    #[serde(default)] pub collapsed: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ModKind {
    Mirror { #[serde(default)] axis: [bool; 3], #[serde(default)] clip: bool, #[serde(default = "yes")] merge: bool, #[serde(default = "d_merge")] merge_dist: f32 },
    Subsurf { levels: u8, render_levels: u8, #[serde(default)] simple: bool },
    Solidify { thickness: f32, offset: f32, #[serde(default)] even: bool, #[serde(default = "yes")] rim: bool },
    Bevel { width: f32, angle: f32 },
    Array { count: u32, rel: [f32; 3], #[serde(default)] constant: [f32; 3], #[serde(default = "yes")] merge: bool },
    Decimate { ratio: f32, #[serde(default)] planar: bool, #[serde(default = "d_angle")] angle: f32 },
    Triangulate {},
    Weld { dist: f32 },
    Smooth { factor: f32, repeat: u32 },
    SmoothByAngle { angle: f32 },
}
/// (key, label, group, tooltip) for the Add Modifier menu.
pub const KINDS: [(&str, &str, &str, &str); 10] = [
    ("mirror", "Mirror", "Generate", "Model one half: the other half is drawn and exported mirrored. Clipping keeps the middle vertices on the mirror plane"),
    ("subsurf", "Subdivision Surface", "Generate", "Rounds the mesh by splitting every face (Catmull-Clark). Separate levels for the view and the export"),
    ("solidify", "Solidify", "Generate", "Gives a surface thickness: capes, clothes, hair cards, walls"),
    ("bevel", "Bevel", "Generate", "Rounds off every edge sharper than the angle"),
    ("array", "Array", "Generate", "Repeats the mesh in a row: fences, stairs, chains"),
    ("decimate", "Decimate", "Generate", "Fewer faces: collapse to a ratio, or merge flat areas (planar)"),
    ("triangulate", "Triangulate", "Generate", "Every face becomes triangles, as the game engine will see it"),
    ("weld", "Weld", "Generate", "Merges vertices closer than a distance"),
    ("smooth", "Smooth", "Deform", "Relaxes the shape towards its neighbours"),
    ("smoothangle", "Smooth by Angle", "Normals", "Smooth shading, with edges sharper than the angle kept hard (Blender 4.1+ auto smooth)"),
];
impl ModKind {
    pub fn new(key: &str) -> Option<ModKind> { Some(match key {
        "mirror" => ModKind::Mirror { axis: [true, false, false], clip: true, merge: true, merge_dist: 0.001 },
        "subsurf" => ModKind::Subsurf { levels: 1, render_levels: 2, simple: false },
        "solidify" => ModKind::Solidify { thickness: 0.05, offset: -1.0, even: false, rim: true },
        "bevel" => ModKind::Bevel { width: 0.05, angle: 30.0 },
        "array" => ModKind::Array { count: 2, rel: [1.0, 0.0, 0.0], constant: [0.0; 3], merge: true },
        "decimate" => ModKind::Decimate { ratio: 0.5, planar: false, angle: 5.0 },
        "triangulate" => ModKind::Triangulate {},
        "weld" => ModKind::Weld { dist: 0.001 },
        "smooth" => ModKind::Smooth { factor: 0.5, repeat: 1 },
        "smoothangle" => ModKind::SmoothByAngle { angle: 30.0 },
        _ => return None }) }
    pub fn key(&self) -> &'static str { match self { ModKind::Mirror { .. } => "mirror", ModKind::Subsurf { .. } => "subsurf", ModKind::Solidify { .. } => "solidify", ModKind::Bevel { .. } => "bevel", ModKind::Array { .. } => "array", ModKind::Decimate { .. } => "decimate", ModKind::Triangulate {} => "triangulate", ModKind::Weld { .. } => "weld", ModKind::Smooth { .. } => "smooth", ModKind::SmoothByAngle { .. } => "smoothangle" } }
    pub fn label(&self) -> &'static str { let k = self.key(); KINDS.iter().find(|x| x.0 == k).map_or("Modifier", |x| x.1) }
}
impl Modifier { pub fn new(kind: ModKind) -> Modifier { Modifier { kind, viewport: true, render: true, edit: true, collapsed: false } } }

/// The modifiers that apply: for the export (`render`), or the viewport (while editing the mesh only those shown in edit mode).
pub fn active(o: &Object, render: bool, edit: bool) -> Vec<&Modifier> { o.mods.iter().filter(|m| if render { m.render } else { m.viewport && (!edit || m.edit) }).collect() }
/// Cache key part for the stack: 0 when nothing applies.
pub fn sig(o: &Object, render: bool, edit: bool) -> u64 {
    if o.mods.is_empty() || !o.is_mesh() { return 0; } let act = active(o, render, edit); if act.is_empty() { return 0; }
    let mut h = std::collections::hash_map::DefaultHasher::new(); format!("{act:?}").hash(&mut h); render.hash(&mut h); h.finish() | 1
}
/// Mirror axes with clipping on (vertex moves keep the middle vertices on those planes).
pub fn clip_axes(o: &Object) -> [bool; 3] {
    let mut c = [false; 3]; for m in o.mods.iter().filter(|m| m.viewport) { if let ModKind::Mirror { axis, clip: true, .. } = m.kind { for k in 0..3 { c[k] |= axis[k]; } } } c
}

// ---------------------------------------------------------------- the algorithms
/// Run one modifier on `m`. `smooth`: set by Smooth by Angle (degrees).
pub fn apply_kind(m: &mut EMesh, k: &ModKind, render: bool, smooth: &mut Option<f32>) {
    if m.faces.is_empty() { return; }
    match *k {
        ModKind::Mirror { axis, merge, merge_dist, .. } => for ax in 0..3 { if !axis[ax] { continue; }
            // faces lying in the mirror plane would be doubled inside the model: the copy leaves them out
            let src = EMesh { verts: m.verts.clone(), faces: m.faces.iter().filter(|f| !f.v.iter().all(|&i| m.verts[i as usize][ax].abs() < 1e-5)).cloned().collect() };
            append_mesh(m, &src, &|p| { let mut q = p; q[ax] = -q[ax]; q }, true);
            if merge { let d = merge_dist.max(1e-6); let only: HashSet<u32> = (0..m.verts.len() as u32).filter(|&i| m.verts[i as usize][ax].abs() <= d).collect(); if !only.is_empty() { merge_verts(m, d, Some(&only)); } } },
        ModKind::Subsurf { levels, render_levels, simple } => { let n = if render { render_levels } else { levels }.min(5);
            for _ in 0..n { if m.faces.len() > 1_500_000 { break; } if simple { let all: HashSet<usize> = (0..m.faces.len()).collect(); subdivide_faces(m, &all); } else { *m = meshtools::catmull_clark(m); } } }
        ModKind::Solidify { thickness, offset, even, rim } => solidify(m, thickness, offset.clamp(-1.0, 1.0), even, rim),
        ModKind::Bevel { width, angle } => { if width <= 0.0 { return; } let et = EdgeTable::build(m); let c = angle.clamp(0.0, 180.0).to_radians().cos();
            let fnr: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f).normalize_or_zero()).collect();
            let edges: HashSet<Edge> = et.edges.iter().zip(&et.faces).filter(|(_, f)| f[1] != u32::MAX && fnr[f[0] as usize].dot(fnr[f[1] as usize]) < c).map(|(e, _)| *e).collect();
            if edges.is_empty() { return; } let mut t = m.clone(); if super::bevel::bevel_edges(&mut t, &edges, width).is_ok() { *m = t; } }
        ModKind::Array { count, rel, constant, merge } => { let n = count.clamp(1, 512); let b = m.bounds(); let step = Vec3::from(rel) * (b.max - b.min) + Vec3::from(constant);
            let src = m.clone(); for k in 1..n { if m.verts.len() > 4_000_000 { break; } let o = step * k as f32; append_mesh(m, &src, &|p| (v3(p) + o).to_array(), false); }
            if merge && n > 1 { merge_verts(m, 0.001, None); } }
        ModKind::Decimate { ratio, planar, angle } => if planar { planar_dissolve(m, angle) } else { decimate(m, ratio) },
        ModKind::Triangulate {} => { meshtools::triangulate(m, &HashSet::new()); }
        ModKind::Weld { dist } => merge_verts(m, dist.max(1e-6), None),
        ModKind::Smooth { factor, repeat } => for _ in 0..repeat.min(64) { meshtools::smooth(m, None, factor.clamp(-2.0, 2.0)); },
        ModKind::SmoothByAngle { angle } => *smooth = Some(angle),
    }
}
fn solidify(m: &mut EMesh, t: f32, off: f32, even: bool, rim: bool) {
    if t.abs() < 1e-7 { return; }
    let n = m.verts.len(); let fns: Vec<Vec3> = m.faces.iter().map(|f| newell_raw(&m.verts, f)).collect();
    let mut vn = vec![Vec3::ZERO; n]; for (f, fr) in m.faces.iter().zip(&fns) { for &v in &f.v { vn[v as usize] += *fr; } }
    let vn: Vec<Vec3> = vn.iter().map(|x| x.normalize_or_zero()).collect();
    let mut sc = vec![1.0f32; n];
    if even { let mut acc = vec![(0.0f32, 0u32); n]; for (f, fr) in m.faces.iter().zip(&fns) { let u = fr.normalize_or_zero(); for &v in &f.v { let a = &mut acc[v as usize]; a.0 += vn[v as usize].dot(u); a.1 += 1; } }
        for (i, a) in acc.iter().enumerate() { if a.1 > 0 { sc[i] = 1.0 / (a.0 / a.1 as f32).max(0.3); } } }
    let (ko, ki) = (t * (off + 1.0) * 0.5, t * (off - 1.0) * 0.5); let orig = m.verts.clone();
    for i in 0..n { m.verts[i] = (v3(orig[i]) + vn[i] * ko * sc[i]).to_array(); }
    for i in 0..n { m.verts.push((v3(orig[i]) + vn[i] * ki * sc[i]).to_array()); }
    let nf = m.faces.len(); let mut cnt: HashMap<Edge, u32> = HashMap::new();
    for f in &m.faces { let l = f.v.len(); for i in 0..l { *cnt.entry(edge_key(f.v[i], f.v[(i + 1) % l])).or_default() += 1; } }
    let mut border = vec![]; for (fi, f) in m.faces.iter().enumerate() { let l = f.v.len(); for i in 0..l { let (a, b) = (f.v[i], f.v[(i + 1) % l]); if cnt[&edge_key(a, b)] == 1 { border.push((a, b, fi)); } } }
    let nn = n as u32;
    for fi in 0..nf { let mut f = m.faces[fi].clone(); for v in f.v.iter_mut() { *v += nn; } f.v.reverse(); f.uv.reverse(); if let Some(c) = &mut f.c { c.reverse(); } m.faces.push(f); }
    if rim { for (a, b, fi) in border { let s = &m.faces[fi]; let mut q = Face::new(vec![b, a, a + nn, b + nn], s.m); q.tag = s.tag; m.faces.push(q); } }
}
/// Decimate "planar": dissolves edges between faces less than `angle` degrees apart.
fn planar_dissolve(m: &mut EMesh, angle: f32) {
    let et = EdgeTable::build(m); let c = angle.clamp(0.0, 90.0).to_radians().cos(); let fnr: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f).normalize_or_zero()).collect();
    let edges: Vec<Edge> = et.edges.iter().zip(&et.faces).filter(|(_, f)| f[1] != u32::MAX && fnr[f[0] as usize].dot(fnr[f[1] as usize]) >= c && m.faces[f[0] as usize].m == m.faces[f[1] as usize].m).map(|(e, _)| *e).collect();
    meshtools::dissolve(m, &edges, &[]);
}
/// Decimate "collapse": quadric-error edge collapse down to `ratio` of the triangles. Open borders are kept in place.
pub fn decimate(m: &mut EMesh, ratio: f32) {
    let ratio = ratio.clamp(0.01, 1.0); if ratio >= 0.999 || m.faces.len() < 4 { return; }
    meshtools::triangulate(m, &HashSet::new());
    let nv = m.verts.len(); let nf = m.faces.len(); let target = ((nf as f32) * ratio).ceil().max(2.0) as usize;
    type Q = [f64; 10];
    fn plane_q(n: Vec3, p: Vec3, w: f64) -> Q { let (a, b, c) = (n.x as f64, n.y as f64, n.z as f64); let d = -(n.dot(p)) as f64; [a * a * w, a * b * w, a * c * w, a * d * w, b * b * w, b * c * w, b * d * w, c * c * w, c * d * w, d * d * w] }
    fn err(q: &Q, p: Vec3) -> f64 { let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64); (q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y + q[7] * z * z + 2.0 * q[8] * z + q[9]).max(0.0) }
    let add = |a: &mut Q, b: &Q| for k in 0..10 { a[k] += b[k]; };
    let mut q = vec![[0f64; 10]; nv]; let mut vf: Vec<Vec<usize>> = vec![vec![]; nv];
    for (fi, f) in m.faces.iter().enumerate() { let (a, b, c) = (v3(m.verts[f.v[0] as usize]), v3(m.verts[f.v[1] as usize]), v3(m.verts[f.v[2] as usize])); let cr = (b - a).cross(c - a); let area = cr.length() as f64 * 0.5; let n = cr.normalize_or_zero();
        let pq = plane_q(n, a, area.max(1e-9)); for &v in &f.v { add(&mut q[v as usize], &pq); vf[v as usize].push(fi); } }
    // open borders: a steep plane through each border edge keeps the outline
    let et = EdgeTable::build(m);
    for (e, f) in et.edges.iter().zip(&et.faces) { if f[1] != u32::MAX { continue; } let fa = &m.faces[f[0] as usize]; let (a, b) = (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize])); let fnr = m.face_normal(fa).normalize_or_zero(); let n = (b - a).cross(fnr).normalize_or_zero();
        let pq = plane_q(n, a, ((b - a).length_squared() as f64) * 100.0); add(&mut q[e.0 as usize], &pq); add(&mut q[e.1 as usize], &pq); }
    let mut ver = vec![0u32; nv]; let mut dead_v = vec![false; nv]; let mut alive = vec![true; nf]; let mut live = nf;
    let mut heap: BinaryHeap<Reverse<(u64, u32, u32, u32, u32, [u32; 3])>> = BinaryHeap::new();
    let best = |q: &[Q], verts: &[P3], a: u32, b: u32| -> (f64, Vec3) { let mut qq = q[a as usize]; add(&mut qq, &q[b as usize]); let (pa, pb) = (v3(verts[a as usize]), v3(verts[b as usize]));
        [pa, pb, (pa + pb) * 0.5].into_iter().map(|p| (err(&qq, p), p)).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap() };
    let push = |heap: &mut BinaryHeap<_>, q: &[Q], verts: &[P3], ver: &[u32], a: u32, b: u32| { let (e, p) = best(q, verts, a, b); heap.push(Reverse((e.to_bits(), a, b, ver[a as usize], ver[b as usize], p.to_array().map(f32::to_bits)))); };
    for e in &et.edges { push(&mut heap, &q, &m.verts, &ver, e.0, e.1); }
    while live > target { let Some(Reverse((_, a, b, va, vb, p))) = heap.pop() else { break };
        if dead_v[a as usize] || dead_v[b as usize] || ver[a as usize] != va || ver[b as usize] != vb { continue; }
        let p = Vec3::from(p.map(f32::from_bits));
        // refuse collapses that flip a neighbouring triangle
        let flips = [a, b].iter().any(|&v| vf[v as usize].iter().filter(|&&fi| alive[fi] && !(m.faces[fi].v.contains(&a) && m.faces[fi].v.contains(&b))).any(|&fi| { let f = &m.faces[fi];
            let pt = |i: u32| if i == a || i == b { p } else { v3(m.verts[i as usize]) }; let (x, y, z) = (v3(m.verts[f.v[0] as usize]), v3(m.verts[f.v[1] as usize]), v3(m.verts[f.v[2] as usize]));
            let n0 = (y - x).cross(z - x); let n1 = (pt(f.v[1]) - pt(f.v[0])).cross(pt(f.v[2]) - pt(f.v[0])); n0.dot(n1) <= n0.length() * n1.length() * 0.2 }));
        if flips { ver[a as usize] += 1; continue; }
        m.verts[a as usize] = p.to_array(); let qb = q[b as usize]; add(&mut q[a as usize], &qb); dead_v[b as usize] = true; ver[a as usize] += 1;
        let fb = std::mem::take(&mut vf[b as usize]);
        for fi in fb { if !alive[fi] { continue; } let f = &mut m.faces[fi]; if f.v.contains(&a) { alive[fi] = false; live -= 1; continue; } for v in f.v.iter_mut() { if *v == b { *v = a; } } vf[a as usize].push(fi); }
        vf[a as usize].retain(|&fi| alive[fi]);
        let nb: HashSet<u32> = vf[a as usize].iter().flat_map(|&fi| m.faces[fi].v.clone()).filter(|&v| v != a).collect();
        for v in nb { push(&mut heap, &q, &m.verts, &ver, a, v); }
    }
    let mut i = 0; m.faces.retain(|_| { let k = alive[i]; i += 1; k }); remove_degenerate(m); compact(m);
}

/// Evaluate a stack on a copy of `base`. Returns the mesh and the Smooth by Angle angle, if any.
pub fn evaluate(base: &EMesh, mods: &[&Modifier], render: bool) -> (EMesh, Option<f32>) {
    let mut m = base.clone(); let mut sm = None; for md in mods { apply_kind(&mut m, &md.kind, render, &mut sm); } (m, sm)
}

// ---------------------------------------------------------------- cache
pub struct Eval { pub mesh: Arc<EMesh>, pub smooth: Option<f32>, pub skin: Option<Skin> }
static CACHE: Mutex<Option<(u64, HashMap<u64, (u64, Arc<Eval>)>)>> = Mutex::new(None);
fn key_of(o: &Object, render: bool, edit: bool) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new(); (o.rev, o.mesh.verts.len(), o.mesh.faces.len(), sig(o, render, edit), edit, o.skin.is_some()).hash(&mut h);
    for (i, k) in o.active_morphs().enumerate() { (i, k.weight.to_bits()).hash(&mut h); } h.finish()
}
/// The evaluated mesh of `o` (cached), or None when no modifier applies.
pub fn eval(o: &Object, render: bool, edit: bool) -> Option<Arc<Eval>> {
    if sig(o, render, edit) == 0 { return None; }
    let key = key_of(o, render, edit);
    { let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner()); let c = g.get_or_insert_with(|| (0, HashMap::new())); c.0 += 1; let t = c.0; if let Some(e) = c.1.get_mut(&key) { e.0 = t; return Some(e.1.clone()); } }
    let mut base = (*o.mesh).clone(); if let Some(v) = deformed_verts(o, None) { base.verts = v; }
    let (m, smooth) = evaluate(&base, &active(o, render, edit), render);
    let skin = if edit { None } else { o.valid_skin().map(|s| { let (j, w) = transfer_weights_ex(&o.mesh.verts, &s.j, &s.w, &m.verts, false); Skin { joints: s.joints.clone(), ibm: s.ibm.clone(), j, w } }) };
    let e = Arc::new(Eval { mesh: Arc::new(m), smooth, skin });
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner()); let c = g.get_or_insert_with(|| (0, HashMap::new())); c.0 += 1; let t = c.0; c.1.insert(key, (t, e.clone()));
    if c.1.len() > 48 { let mut ages: Vec<u64> = c.1.values().map(|v| v.0).collect(); ages.sort_unstable(); let cut = ages[ages.len() - 24]; c.1.retain(|_, v| v.0 >= cut); }
    Some(e)
}
/// `o` as it is shown / exported: the evaluated mesh with shape keys baked in, skin weights transferred, no modifiers left.
pub fn shown(o: &Object, render: bool, edit: bool) -> Cow<'_, Object> {
    let Some(e) = eval(o, render, edit) else { return Cow::Borrowed(o) };
    let mut d = o.clone_light(); d.mesh = e.mesh.clone(); d.skin = e.skin.clone(); d.mods.clear();
    if let Some(a) = e.smooth { d.smooth = true; d.smooth_cos = Some(a.clamp(0.0, 180.0).to_radians().cos()); }
    Cow::Owned(d)
}
impl BuildScene {
    /// A copy with every modifier applied (for exports), or None when no object has one that applies.
    pub fn with_modifiers(&self, render: bool) -> Option<BuildScene> {
        if !self.objects.iter().any(|o| sig(o, render, false) != 0) { return None; }
        let mut s = self.clone(); for o in s.objects.iter_mut() { if sig(o, render, false) != 0 { let d = with_morphs(o, render).0; *o = d; } } Some(s)
    }
    /// Names of objects whose shape keys cannot go through their modifier stack (they export baked at their current weights).
    pub fn morphs_lost(&self, render: bool) -> Vec<String> { self.objects.iter().filter(|o| sig(o, render, false) != 0 && o.morphs.iter().any(|k| k.verts.len() == o.mesh.verts.len())).filter(|o| !with_morphs(o, render).1).map(|o| o.name.clone()).collect() }
}
/// `o` with its modifiers applied for export, keeping shape keys: each key's shape goes through the same stack. When a key's result
/// has a different topology (position-dependent modifiers such as Weld or Decimate), all keys are baked at their weights instead; `.1` = keys kept.
pub fn with_morphs(o: &Object, render: bool) -> (Object, bool) {
    let keys: Vec<&Morph> = o.morphs.iter().filter(|k| k.verts.len() == o.mesh.verts.len()).collect();
    if keys.is_empty() { return (shown(o, render, false).into_owned(), true); }
    let mods = active(o, render, false); let (m, smooth) = evaluate(&o.mesh, &mods, render);
    let mut out = vec![];
    for k in &keys { let mut b = (*o.mesh).clone(); b.verts = k.verts.clone(); let (km, _) = evaluate(&b, &mods, render);
        if km.verts.len() != m.verts.len() || km.faces.len() != m.faces.len() || km.faces.iter().zip(&m.faces).any(|(a, b)| a.v != b.v) { return (shown(o, render, false).into_owned(), false); }
        out.push(Morph { name: k.name.clone(), weight: k.weight, verts: km.verts }); }
    let skin = o.valid_skin().map(|s| { let (j, w) = transfer_weights_ex(&o.mesh.verts, &s.j, &s.w, &m.verts, false); Skin { joints: s.joints.clone(), ibm: s.ibm.clone(), j, w } });
    let mut d = o.clone_light(); d.mesh = Arc::new(m); d.skin = skin; d.morphs = out; d.mods.clear();
    if let Some(a) = smooth { d.smooth = true; d.smooth_cos = Some(a.clamp(0.0, 180.0).to_radians().cos()); }
    (d, true)
}
/// Bake one modifier (`idx`) into the base mesh and remove it (Blender's Apply). `None` = the whole viewport stack.
pub fn apply(o: &mut Object, idx: Option<usize>) -> Result<(), String> {
    let mods: Vec<Modifier> = match idx { Some(i) => vec![o.mods.get(i).cloned().ok_or("No such modifier")?], None => o.mods.iter().filter(|m| m.viewport).cloned().collect() };
    let mut base = (*o.mesh).clone(); if let Some(v) = deformed_verts(o, None) { base.verts = v; }
    let refs: Vec<&Modifier> = mods.iter().collect(); let (m, sm) = evaluate(&base, &refs, false);
    *o.mesh_mut() = m; if let Some(a) = sm { o.smooth = true; o.smooth_cos = Some(a.to_radians().cos()); }
    match idx { Some(i) => { o.mods.remove(i); } None => o.mods.clear() } o.morphs.clear(); Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn half_box() -> EMesh { let mut m = make_box(2.0, 2.0, 2.0); for p in m.verts.iter_mut() { if p[0] < 0.0 { p[0] = 0.0; } } let side: HashSet<usize> = (0..m.faces.len()).filter(|&i| m.face_center(&m.faces[i]).x.abs() < 1e-4).collect(); delete_faces(&mut m, &side); m }
    fn run(m: &EMesh, k: ModKind) -> EMesh { let md = Modifier::new(k); evaluate(m, &[&md], false).0 }
    #[test] fn mirror_welds_the_seam() { let h = half_box(); let r = run(&h, ModKind::new("mirror").unwrap()); assert_eq!(r.faces.len(), 2 * h.faces.len()); assert_eq!(r.verts.len(), 12, "seam welded: {}", r.verts.len()); let b = r.bounds(); assert!((b.min.x + 1.0).abs() < 1e-4); }
    #[test] fn subsurf_and_solidify_and_array() {
        let b = make_box(2.0, 2.0, 2.0); assert_eq!(run(&b, ModKind::Subsurf { levels: 2, render_levels: 2, simple: false }).faces.len(), 96);
        let p = make_plane(1.0, 1.0, 1, 1); let s = run(&p, ModKind::Solidify { thickness: 0.1, offset: -1.0, even: false, rim: true }); assert_eq!(s.faces.len(), 2 + 4); assert_eq!(s.verts.len(), 8);
        let a = run(&b, ModKind::Array { count: 3, rel: [1.0, 0.0, 0.0], constant: [0.0; 3], merge: true }); assert_eq!(a.faces.len(), 18); assert!((a.bounds().max.x - 5.0).abs() < 1e-4);
    }
    #[test] fn decimate_halves() { let s = make_sphere(1.0, 24, 16); let t0 = s.tri_count(); let r = run(&s, ModKind::Decimate { ratio: 0.5, planar: false, angle: 5.0 }); let t = r.tri_count(); assert!(t <= t0 / 2 + 4 && t > t0 / 4, "{t0} -> {t}"); }
    #[test] fn bevel_triangulate_weld_and_roundtrip() {
        let b = make_box(2.0, 2.0, 2.0); assert!(run(&b, ModKind::Bevel { width: 0.1, angle: 30.0 }).faces.len() > 6); assert_eq!(run(&b, ModKind::Triangulate {}).faces.len(), 12);
        let mut s = BuildScene::default(); let id = s.add_mesh_object("a", half_box()); s.obj_mut(id).unwrap().mods.push(Modifier::new(ModKind::new("mirror").unwrap()));
        let j = serde_json::to_string(&s.objects[0]).unwrap(); let o: Object = serde_json::from_str(&j).unwrap(); assert_eq!(o.mods, s.objects[0].mods);
        let old: Object = serde_json::from_str(&j.replace(",\"mods\":", ",\"x_mods\":")).unwrap(); assert!(old.mods.is_empty(), "older files load");
        let e = s.with_modifiers(true).unwrap(); assert_eq!(e.objects[0].mesh.verts.len(), 12); assert!(e.objects[0].mods.is_empty());
        { let mut t = s.clone(); let v: Vec<P3> = t.objects[0].mesh.verts.iter().map(|p| [p[0], p[1] * 2.0, p[2]]).collect(); t.objects[0].morphs.push(Morph { name: "Tall".into(), weight: 0.0, verts: v });
          let e = t.with_modifiers(true).unwrap(); let o = &e.objects[0]; assert_eq!(o.morphs.len(), 1, "shape key kept through Mirror"); assert_eq!(o.morphs[0].verts.len(), o.mesh.verts.len()); assert!(t.morphs_lost(true).is_empty()); }
        let o = s.obj_mut(id).unwrap(); apply(o, Some(0)).unwrap(); assert!(o.mods.is_empty()); assert_eq!(o.mesh.verts.len(), 12);
    }
}
