//! Editable polygon mesh (verts / n-gon faces) and every topology operation the Build tab needs.
//!
//! Pure data + algorithms (no GPU, no egui) so other tabs can use it freely. Faces are wound
//! counter-clockwise when seen from the outside; normals are *flat* (derived per face).
use glam::Vec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type P3 = [f32; 3];
/// Sorted vertex pair identifying an edge.
pub type Edge = (u32, u32);
pub fn edge_key(a: u32, b: u32) -> Edge { if a < b { (a, b) } else { (b, a) } }
pub fn v3(p: P3) -> Vec3 { Vec3::from_array(p) }

/// Texture projection parameters of a face (Trenchbroom style, in texels). `auto` = re-project from geometry every rebuild.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tx { pub ox: f32, pub oy: f32, pub sx: f32, pub sy: f32, pub rot: f32, pub auto: bool,
    /// World-aligned: projected from world positions, so touching brushes line up without seams (TrenchBroom's default).
    /// Off = object-aligned: the texture rides along with the object.
    #[serde(default)] pub world: bool }
impl Default for Tx { fn default() -> Self { Tx { ox: 0.0, oy: 0.0, sx: 1.0, sy: 1.0, rot: 0.0, auto: true, world: false } } }

/// Foliage / surface tags (carried by faces so the shell can give them the right generated texture).
pub mod tag {
    pub const NONE: u8 = 0; pub const GRASS: u8 = 1; pub const FERN: u8 = 2; pub const FLOWERS: u8 = 3; pub const VINE: u8 = 4; pub const LEAVES: u8 = 5; pub const BARK: u8 = 6;
    pub fn name(t: u8) -> &'static str { match t { GRASS => "grass", FERN => "fern", FLOWERS => "flowers", VINE => "vine", LEAVES => "leaves", BARK => "bark", _ => "" } }
}

/// One polygon. `uv[i]` / `c[i]` belong to corner `v[i]`. `c` (linear RGB vertex colour) is optional, absent = white.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Face { pub v: Vec<u32>, pub m: Option<u32>, pub uv: Vec<[f32; 2]>, pub c: Option<Vec<[f32; 3]>>, pub tx: Tx, pub tag: u8 }
impl Face {
    pub fn new(v: Vec<u32>, m: Option<u32>) -> Self { let n = v.len(); Face { v, m, uv: vec![[0.0; 2]; n], c: None, tx: Tx::default(), tag: 0 } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EMesh { pub verts: Vec<P3>, pub faces: Vec<Face> }

pub struct Bounds { pub min: Vec3, pub max: Vec3 }

impl EMesh {
    pub fn face_normal(&self, f: &Face) -> Vec3 {
        let mut n = Vec3::ZERO; let l = f.v.len();
        for i in 0..l {
            let a = v3(self.verts[f.v[i] as usize]); let b = v3(self.verts[f.v[(i + 1) % l] as usize]);
            n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
        }
        n.try_normalize().unwrap_or(Vec3::Y)
    }
    pub fn face_center(&self, f: &Face) -> Vec3 { let mut c = Vec3::ZERO; for &i in &f.v { c += v3(self.verts[i as usize]); } c / f.v.len().max(1) as f32 }
    pub fn centroid<'a>(&self, vs: impl IntoIterator<Item = &'a u32>) -> Vec3 { let mut c = Vec3::ZERO; let mut n = 0; for &i in vs { c += v3(self.verts[i as usize]); n += 1; } if n > 0 { c / n as f32 } else { c } }
    pub fn bounds(&self) -> Bounds {
        let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for p in &self.verts { let p = v3(*p); mn = mn.min(p); mx = mx.max(p); }
        if self.verts.is_empty() { mn = Vec3::ZERO; mx = Vec3::ZERO; }
        Bounds { min: mn, max: mx }
    }
    /// Triangle count after fan triangulation.
    pub fn tri_count(&self) -> usize { self.faces.iter().map(|f| f.v.len().saturating_sub(2)).sum() }
    /// Fan triangulation: (face index, a, b, c).
    pub fn triangles(&self) -> Vec<(u32, u32, u32, u32)> {
        let mut out = Vec::with_capacity(self.tri_count());
        for (fi, f) in self.faces.iter().enumerate() { for i in 1..f.v.len().saturating_sub(1) { out.push((fi as u32, f.v[0], f.v[i], f.v[i + 1])); } }
        out
    }
}

/// Unique edges of a mesh and the faces on each side (u32::MAX = none). Built with a parallel sort, O(E log E).
pub struct EdgeTable { pub edges: Vec<Edge>, pub faces: Vec<[u32; 2]> }
impl EdgeTable {
    pub fn build(m: &EMesh) -> Self {
        let mut all: Vec<(u32, u32, u32)> = m.faces.par_iter().enumerate().flat_map_iter(|(fi, f)| {
            let n = f.v.len(); (0..n).map(move |i| { let (a, b) = edge_key(f.v[i], f.v[(i + 1) % n]); (a, b, fi as u32) })
        }).collect();
        all.par_sort_unstable();
        let mut edges: Vec<Edge> = vec![]; let mut faces: Vec<[u32; 2]> = vec![];
        for (a, b, fi) in all {
            if edges.last() == Some(&(a, b)) { let l = faces.last_mut().unwrap(); if l[1] == u32::MAX && l[0] != fi { l[1] = fi; } }
            else { edges.push((a, b)); faces.push([fi, u32::MAX]); }
        }
        EdgeTable { edges, faces }
    }
    pub fn index(&self) -> HashMap<Edge, u32> { self.edges.iter().enumerate().map(|(i, e)| (*e, i as u32)).collect() }
}

// ---------------------------------------------------------------- smooth normals
/// Area-weighted (unnormalised) Newell normal of `f` over the positions `verts` (may differ from `m.verts`, e.g. shape-key blended).
pub fn newell_raw(verts: &[P3], f: &Face) -> Vec3 {
    let mut n = Vec3::ZERO; let l = f.v.len();
    for i in 0..l { let (a, b) = (v3(verts[f.v[i] as usize]), v3(verts[f.v[(i + 1) % l] as usize])); n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)); }
    n
}
/// "Shade smooth" corner normals (shared by the viewport and the GLB exporter): a corner averages the area-weighted normals of the faces
/// around its vertex that are within 60 degrees of its own face (hard edges stay hard).
pub struct SmoothNormals { fnr: Vec<Vec3>, adj: Vec<Vec<u32>>, cos: f32 }
impl SmoothNormals {
    pub fn new(verts: &[P3], m: &EMesh) -> Self { Self::with_cos(verts, m, None) }
    /// `cos`: faces closer than this angle (as a cosine) blend; None = 60 degrees.
    pub fn with_cos(verts: &[P3], m: &EMesh, cos: Option<f32>) -> Self {
        let fnr: Vec<Vec3> = m.faces.par_iter().map(|f| newell_raw(verts, f)).collect();
        let mut adj: Vec<Vec<u32>> = vec![vec![]; verts.len()];
        for (fi, f) in m.faces.iter().enumerate() { for &v in &f.v { if let Some(a) = adj.get_mut(v as usize) { a.push(fi as u32); } } }
        SmoothNormals { fnr, adj, cos: cos.unwrap_or(0.5) }
    }
    /// Normal of the corner of face `fi` at vertex `v`; `flat` when the face is degenerate.
    pub fn corner(&self, fi: usize, v: u32, flat: [f32; 3]) -> [f32; 3] {
        let fu = self.fnr[fi].normalize_or_zero(); if fu == Vec3::ZERO { return flat; }
        let mut acc = Vec3::ZERO; for &g in self.adj.get(v as usize).map(|a| a.as_slice()).unwrap_or(&[]) { let gv = self.fnr[g as usize]; if gv.normalize_or_zero().dot(fu) > self.cos { acc += gv; } }
        acc.try_normalize().unwrap_or(fu).to_array()
    }
}

// ---------------------------------------------------------------- UV projection
pub fn project_face(m: &EMesh, f: &Face, scl: P3, tw: u32, th: u32, texel: f32) -> Vec<[f32; 2]> { project_face_w(m, f, scl, None, tw, th, texel) }
/// Box projection of one face. `world` = the object's world matrix: world-aligned faces (`tx.world`) project from world positions
/// with it; without it (or for object-aligned faces) the projection uses mesh-local positions times `scl`.
pub fn project_face_w(m: &EMesh, f: &Face, scl: P3, world: Option<&glam::Mat4>, tw: u32, th: u32, texel: f32) -> Vec<[f32; 2]> {
    let n = m.face_normal(f);
    let (ns, xf): (Vec3, Box<dyn Fn(P3) -> Vec3>) = match world.filter(|_| f.tx.world) {
        Some(w) => { let w = *w; (w.inverse().transpose().transform_vector3(n).try_normalize().unwrap_or(Vec3::Y), Box::new(move |p: P3| w.transform_point3(Vec3::from(p)))) }
        None => { let s = |i: usize| if scl[i] == 0.0 { 1.0 } else { scl[i] }; (Vec3::new(n.x / s(0), n.y / s(1), n.z / s(2)).try_normalize().unwrap_or(Vec3::Y), Box::new(move |p: P3| Vec3::new(p[0] * scl[0], p[1] * scl[1], p[2] * scl[2]))) }
    };
    f.v.iter().map(|&i| { let (u, v) = plane_uv(ns, &f.tx, xf(m.verts[i as usize]), texel); [(u + f.tx.ox) / tw as f32, (v + f.tx.oy) / th as f32] }).collect()
}
/// Texel coordinates of point `p` on a face with (projection-space) normal `ns` before the offset: picks the box side, scales, rotates.
pub fn plane_uv(ns: Vec3, tx: &Tx, p: Vec3, texel: f32) -> (f32, f32) {
    let an = ns.abs(); let (cs, sn) = (tx.rot.to_radians().cos(), tx.rot.to_radians().sin());
    let (sx, sy) = (if tx.sx == 0.0 { 1.0 } else { tx.sx }, if tx.sy == 0.0 { 1.0 } else { tx.sy });
    let (x, y, z) = (p.x, p.y, p.z);
    let (mut u, mut v) = if an.y >= an.x && an.y >= an.z { (x, if ns.y > 0.0 { -z } else { z }) }
        else if an.x >= an.z { (if ns.x > 0.0 { -z } else { z }, y) } else { (if ns.z > 0.0 { x } else { -x }, y) };
    u = u * texel / sx; v = v * texel / sy;
    (u * cs - v * sn, u * sn + v * cs)
}
/// How far (in texels) a face's texture moves when its projection-space points move by `d`: subtract it from the offset to keep the
/// texture where it was (texture lock).
pub fn tx_shift(ns: Vec3, tx: &Tx, d: Vec3, texel: f32) -> (f32, f32) { let (a, b) = plane_uv(ns, tx, d, texel); let (c, e) = plane_uv(ns, tx, Vec3::ZERO, texel); (a - c, b - e) }
/// Re-project every `auto` face (parallel). `tex_size` maps a material id to its texture size.
#[cfg(test)] pub fn project_all(m: &mut EMesh, scl: P3, tex_size: &(dyn Fn(Option<u32>) -> (u32, u32) + Sync), texel: f32) {
    let uvs: Vec<Option<Vec<[f32; 2]>>> = m.faces.par_iter().map(|f| if f.tx.auto { let (w, h) = tex_size(f.m); Some(project_face(m, f, scl, w, h, texel)) } else { None }).collect();
    for (f, u) in m.faces.iter_mut().zip(uvs) { if let Some(u) = u { f.uv = u; } }
}

// ---------------------------------------------------------------- primitives
fn quad_mesh(verts: Vec<P3>, quads: Vec<Vec<u32>>) -> EMesh { EMesh { verts, faces: quads.into_iter().map(|q| Face::new(q, None)).collect() } }
fn all_faces(m: &EMesh) -> Vec<usize> { (0..m.faces.len()).collect() }

pub fn make_box(w: f32, h: f32, d: f32) -> EMesh {
    let (x, y, z) = (w / 2.0, h / 2.0, d / 2.0);
    let verts = vec![[-x, -y, -z], [x, -y, -z], [x, y, -z], [-x, y, -z], [-x, -y, z], [x, -y, z], [x, y, z], [-x, y, z]];
    quad_mesh(verts, vec![vec![4, 5, 6, 7], vec![1, 0, 3, 2], vec![5, 1, 2, 6], vec![0, 4, 7, 3], vec![3, 7, 6, 2], vec![0, 1, 5, 4]])
}
pub fn make_room(w: f32, h: f32, d: f32) -> EMesh { let mut m = make_box(w, h, d); let a = all_faces(&m); flip_faces(&mut m, &a); m }
pub fn make_plane(w: f32, d: f32, sx: u32, sz: u32) -> EMesh {
    let mut verts = vec![]; let mut faces = vec![];
    for j in 0..=sz { for i in 0..=sx { verts.push([(i as f32 / sx as f32 - 0.5) * w, 0.0, (j as f32 / sz as f32 - 0.5) * d]); } }
    for j in 0..sz { for i in 0..sx { let a = j * (sx + 1) + i; let (b, c, e) = (a + 1, a + sx + 2, a + sx + 1); faces.push(vec![a, e, c, b]); } }
    quad_mesh(verts, faces)
}
pub fn make_cylinder(r: f32, h: f32, seg: u32, cap_top: bool, cap_bot: bool, r_top: Option<f32>) -> EMesh {
    let rt = r_top.unwrap_or(r); let mut verts = vec![]; let mut faces = vec![];
    for i in 0..seg { let a = i as f32 / seg as f32 * std::f32::consts::TAU; verts.push([a.cos() * r, -h / 2.0, a.sin() * r]); }
    for i in 0..seg { let a = i as f32 / seg as f32 * std::f32::consts::TAU; verts.push([a.cos() * rt, h / 2.0, a.sin() * rt]); }
    for i in 0..seg { let j = (i + 1) % seg; faces.push(vec![i, seg + i, seg + j, j]); }
    if cap_top { faces.push((0..seg).map(|i| seg + i).rev().collect()); }
    if cap_bot { faces.push((0..seg).collect()); }
    let mut m = quad_mesh(verts, faces);
    let (c, n) = { let f0 = &m.faces[0]; (m.face_center(f0), m.face_normal(f0)) };
    if c.x * n.x + c.z * n.z < 0.0 { let a = all_faces(&m); flip_faces(&mut m, &a); }
    m
}
pub fn make_cone(r: f32, h: f32, seg: u32) -> EMesh { let mut m = make_cylinder(r, h, seg, false, true, Some(0.0001)); merge_verts(&mut m, 0.001, None); m }
pub fn make_sphere(r: f32, seg: u32, rings: u32) -> EMesh {
    let mut verts = vec![[0.0, r, 0.0]]; let mut faces: Vec<Vec<u32>> = vec![];
    for j in 1..rings { let p = j as f32 / rings as f32 * std::f32::consts::PI; for i in 0..seg { let a = i as f32 / seg as f32 * std::f32::consts::TAU; verts.push([a.cos() * p.sin() * r, p.cos() * r, a.sin() * p.sin() * r]); } }
    verts.push([0.0, -r, 0.0]);
    let ring = |j: u32| 1 + (j - 1) * seg;
    for i in 0..seg { faces.push(vec![0, ring(1) + (i + 1) % seg, ring(1) + i]); }
    for j in 1..rings.saturating_sub(1) { for i in 0..seg { let i2 = (i + 1) % seg; faces.push(vec![ring(j) + i, ring(j) + i2, ring(j + 1) + i2, ring(j + 1) + i]); } }
    let last = verts.len() as u32 - 1;
    for i in 0..seg { faces.push(vec![last, ring(rings - 1) + i, ring(rings - 1) + (i + 1) % seg]); }
    let mut m = quad_mesh(verts, faces);
    let (c, n) = { let f = &m.faces[m.faces.len() / 2]; (m.face_center(f), m.face_normal(f)) };
    if c.dot(n) < 0.0 { let a = all_faces(&m); flip_faces(&mut m, &a); }
    m
}
pub fn make_wedge(w: f32, h: f32, d: f32) -> EMesh {
    let (x, z) = (w / 2.0, d / 2.0);
    let verts = vec![[-x, 0.0, -z], [x, 0.0, -z], [x, h, -z], [-x, h, -z], [-x, 0.0, z], [x, 0.0, z]];
    quad_mesh(verts, vec![vec![1, 0, 3, 2], vec![0, 1, 5, 4], vec![4, 5, 2, 3], vec![5, 1, 2], vec![0, 4, 3]])
}
pub fn make_stairs(w: f32, h: f32, d: f32, steps: u32) -> EMesh {
    let mut verts: Vec<P3> = vec![]; let mut faces: Vec<Vec<u32>> = vec![];
    let (sh, sd, x) = (h / steps as f32, d / steps as f32, w / 2.0);
    let mut p = |a: f32, b: f32, c: f32| -> u32 { verts.push([a, b, c]); verts.len() as u32 - 1 };
    for i in 0..steps {
        let z0 = -d / 2.0 + i as f32 * sd; let z1 = z0 + sd; let y1 = (i + 1) as f32 * sh;
        let (a, b, c, e) = (p(-x, y1, z0), p(x, y1, z0), p(x, y1, z1), p(-x, y1, z1)); faces.push(vec![a, e, c, b]);
        let (r0, r1, r2, r3) = (p(-x, i as f32 * sh, z0), p(x, i as f32 * sh, z0), p(x, y1, z0), p(-x, y1, z0)); faces.push(vec![r1, r0, r3, r2]);
        let (l0, l1, l2, l3) = (p(-x, 0.0, z0), p(-x, 0.0, z1), p(-x, y1, z1), p(-x, y1, z0)); faces.push(vec![l0, l1, l2, l3]);
        let (s0, s1, s2, s3) = (p(x, 0.0, z0), p(x, 0.0, z1), p(x, y1, z1), p(x, y1, z0)); faces.push(vec![s1, s0, s3, s2]);
    }
    let bl = vec![p(-x, 0.0, -d / 2.0), p(x, 0.0, -d / 2.0), p(x, 0.0, d / 2.0), p(-x, 0.0, d / 2.0)]; faces.push(bl);
    let bk = vec![p(-x, 0.0, d / 2.0), p(x, 0.0, d / 2.0), p(x, h, d / 2.0), p(-x, h, d / 2.0)]; faces.push(bk);
    let mut m = quad_mesh(verts, faces); merge_verts(&mut m, 0.0001, None);
    let probe = Vec3::new(0.0, h * 0.25, 0.0);
    for fi in 0..m.faces.len() {
        let (n, c) = { let f = &m.faces[fi]; (m.face_normal(f), m.face_center(f)) };
        let step_idx: i32 = if fi < (steps * 4) as usize { (fi / 4) as i32 } else { -1 };
        let rf = if step_idx >= 0 { Vec3::new(0.0, step_idx as f32 * sh / 2.0, -d / 2.0 + step_idx as f32 * sd + sd / 2.0) } else { probe };
        let outward = (c - rf).dot(n);
        if fi % 4 == 0 && step_idx >= 0 { if n.y < 0.0 { flip_faces(&mut m, &[fi]); } } else if outward < 0.0 { flip_faces(&mut m, &[fi]); }
    }
    m
}
pub fn make_arch(w: f32, h: f32, d: f32, seg: u32) -> EMesh {
    let x = w / 2.0; let rr = (w * 0.3).min(h * 0.4); let cy = h * 0.55 - rr; let z = d / 2.0;
    let mut verts: Vec<P3> = vec![]; let mut faces: Vec<Vec<u32>> = vec![];
    let arc: Vec<(f32, f32)> = (0..=seg).map(|i| { let a = std::f32::consts::PI - i as f32 / seg as f32 * std::f32::consts::PI; (a.cos() * rr, cy + a.sin() * rr) }).collect();
    fn p(a: f32, b: f32, c: f32, verts: &mut Vec<P3>) -> u32 { verts.push([a, b, c]); verts.len() as u32 - 1 }
    let mut ais: Vec<Vec<u32>> = vec![];
    for side in [1.0f32, -1.0] {
        let zz = side * z;
        let base = [p(-x, 0.0, zz, &mut verts), p(-rr, 0.0, zz, &mut verts), p(rr, 0.0, zz, &mut verts), p(x, 0.0, zz, &mut verts)];
        let _top = [p(-x, h, zz, &mut verts), p(x, h, zz, &mut verts)];
        let ai: Vec<u32> = arc.iter().map(|q| p(q.0, q.1, zz, &mut verts)).collect();
        let quad = |a: u32, b: u32, c: u32, e: u32, faces: &mut Vec<Vec<u32>>| faces.push(if side > 0.0 { vec![a, b, c, e] } else { vec![e, c, b, a] });
        let e0 = p(-x, cy, zz, &mut verts); quad(base[0], base[1], ai[0], e0, &mut faces);
        let e1 = p(x, cy, zz, &mut verts); quad(base[2], base[3], e1, ai[seg as usize], &mut faces);
        for i in 0..seg as usize {
            let (a0, a1) = (ai[i], ai[i + 1]);
            let t0 = p(arc[i].0, h, zz, &mut verts); let t1 = p(arc[i + 1].0, h, zz, &mut verts); quad(a0, a1, t1, t0, &mut faces);
        }
        let (c0, t0, t1) = (p(-x, cy, zz, &mut verts), p(-rr, h, zz, &mut verts), p(-x, h, zz, &mut verts)); quad(c0, ai[0], t0, t1, &mut faces);
        let (c1, t2, t3) = (p(x, cy, zz, &mut verts), p(x, h, zz, &mut verts), p(rr, h, zz, &mut verts)); quad(ai[seg as usize], c1, t2, t3, &mut faces);
        ais.push(ai);
    }
    let mut m = quad_mesh(verts, faces);
    for fi in 0..m.faces.len() { let (n, c) = { let f = &m.faces[fi]; (m.face_normal(f), m.face_center(f)) }; if n.z * c.z < 0.0 { flip_faces(&mut m, &[fi]); } }
    let (fr, bk) = (ais[0].clone(), ais[1].clone());
    for i in 0..seg as usize {
        m.faces.push(Face::new(vec![fr[i], bk[i], bk[i + 1], fr[i + 1]], None));
        let fi = m.faces.len() - 1; let (n, c) = { let f = &m.faces[fi]; (m.face_normal(f), m.face_center(f)) };
        if n.dot(Vec3::new(0.0, cy, 0.0) - c) < 0.0 { flip_faces(&mut m, &[fi]); }
    }
    m
}
fn orient(m: &mut EMesh, fis: &[usize], test: &dyn Fn(Vec3, Vec3) -> bool) {
    for &fi in fis { let (n, c) = { let f = &m.faces[fi]; (m.face_normal(f), m.face_center(f)) }; if !test(n, c) { flip_faces(m, &[fi]); } }
}
pub fn make_pyramid(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_cylinder(0.5, h, 4, false, true, Some(0.0001)); merge_verts(&mut m, 0.001, None);
    let a = std::f32::consts::FRAC_PI_4;
    for p in m.verts.iter_mut() { let x = p[0] * a.cos() - p[2] * a.sin(); let z = p[0] * a.sin() + p[2] * a.cos(); *p = [x * std::f32::consts::SQRT_2 * w, p[1], z * std::f32::consts::SQRT_2 * d]; }
    m
}
pub fn make_dome(r: f32, seg: u32, rings: u32) -> EMesh {
    let mut m = make_sphere(r, seg, rings);
    let del: HashSet<u32> = m.verts.iter().enumerate().filter(|(_, p)| p[1] < -1e-6).map(|(i, _)| i as u32).collect(); delete_verts(&mut m, &del);
    let mut ring: Vec<(usize, f32)> = m.verts.iter().enumerate().filter(|(_, p)| p[1].abs() < 1e-6).map(|(i, p)| (i, p[2].atan2(p[0]))).collect();
    ring.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    if ring.len() >= 3 { let fi = make_face(&mut m, ring.iter().map(|r| r.0 as u32).collect(), None); if fi >= 0 { orient(&mut m, &[fi as usize], &|n, _| n.y < 0.0); } }
    m
}
pub fn make_tube(ro: f32, ri: f32, h: f32, seg: u32) -> EMesh {
    let mut verts: Vec<P3> = vec![];
    for (r, y) in [(ro, -h / 2.0), (ro, h / 2.0), (ri, -h / 2.0), (ri, h / 2.0)] { for i in 0..seg { let a = i as f32 / seg as f32 * std::f32::consts::TAU; verts.push([a.cos() * r, y, a.sin() * r]); } }
    let (ob, ot, ib, it) = (0, seg, 2 * seg, 3 * seg); let mut faces = vec![];
    for i in 0..seg {
        let j = (i + 1) % seg;
        faces.push(vec![ob + i, ot + i, ot + j, ob + j]); faces.push(vec![ib + j, it + j, it + i, ib + i]); faces.push(vec![ot + i, ot + j, it + j, it + i]); faces.push(vec![ob + i, ib + i, ib + j, ob + j]);
    }
    let mut m = quad_mesh(verts, faces);
    for fi in 0..m.faces.len() {
        let (n, c) = { let f = &m.faces[fi]; (m.face_normal(f), m.face_center(f)) }; let k = fi % 4;
        let ok = match k { 0 => n.x * c.x + n.z * c.z > 0.0, 1 => n.x * c.x + n.z * c.z < 0.0, 2 => n.y > 0.0, _ => n.y < 0.0 };
        if !ok { flip_faces(&mut m, &[fi]); }
    }
    m
}
pub fn make_tunnel(w: f32, h: f32, d: f32) -> EMesh { let mut m = make_room(w, h, d); let s: HashSet<usize> = [0, 1].into(); delete_faces(&mut m, &s); m }
pub fn make_torus(rr: f32, r: f32, seg: u32, sides: u32) -> EMesh {
    let mut verts = vec![]; let mut faces = vec![];
    for i in 0..seg { for j in 0..sides { let a = i as f32 / seg as f32 * std::f32::consts::TAU; let b = j as f32 / sides as f32 * std::f32::consts::TAU; verts.push([(rr + r * b.cos()) * a.cos(), r * b.sin(), (rr + r * b.cos()) * a.sin()]); } }
    for i in 0..seg { for j in 0..sides { let (i2, j2) = ((i + 1) % seg, (j + 1) % sides); faces.push(vec![i * sides + j, i * sides + j2, i2 * sides + j2, i2 * sides + j]); } }
    let mut m = quad_mesh(verts, faces); let a = all_faces(&m);
    orient(&mut m, &a, &|n, c| { let l = (c.x.hypot(c.z)).max(1e-6); let cc = Vec3::new(c.x / l * rr, 0.0, c.z / l * rr); n.dot(c - cc) > 0.0 });
    m
}
pub fn make_window_wall(w: f32, h: f32, t: f32, ww: f32, wh: f32, sill: f32) -> EMesh {
    let mut m = EMesh::default(); let (y0, y1) = (sill, sill + wh);
    let mut put = |sx: f32, sy: f32, sz: f32, px: f32, py: f32| append_mesh(&mut m, &make_box(sx, sy, sz), &|p| [p[0] + px, p[1] + py, p[2]], false);
    put((w - ww) / 2.0, h, t, -(ww / 2.0 + (w - ww) / 4.0), h / 2.0); put((w - ww) / 2.0, h, t, ww / 2.0 + (w - ww) / 4.0, h / 2.0);
    put(ww, y0, t, 0.0, y0 / 2.0); put(ww, h - y1, t, 0.0, y1 + (h - y1) / 2.0);
    for p in m.verts.iter_mut() { p[1] -= h / 2.0; }
    merge_verts(&mut m, 0.0001, None); m
}
pub fn make_rock(r: f32, seed: u64) -> EMesh {
    let mut m = make_sphere(r, 7, 5); let mut s = seed;
    let mut rnd = || { s = (s * 16807) % 2147483647; s as f32 / 2147483647.0 };
    for p in m.verts.iter_mut() { let k = 0.75 + rnd() * 0.5; *p = [p[0] * k, (p[1] * k).max(-r * 0.45), p[2] * k]; }
    m
}
pub fn make_tree() -> EMesh {
    let mut m = make_cylinder(0.18, 1.6, 6, true, true, None); for p in m.verts.iter_mut() { p[1] += 0.8; }
    append_mesh(&mut m, &make_cone(0.9, 1.6, 7), &|p| [p[0], p[1] + 2.2, p[2]], false);
    append_mesh(&mut m, &make_cone(0.65, 1.3, 7), &|p| [p[0], p[1] + 3.0, p[2]], false); m
}
fn card(m: &mut EMesh, w: f32, h: f32, yaw: f32, tilt: f32, tg: u8) {
    let (c, s, b) = (yaw.cos(), yaw.sin(), m.verts.len() as u32);
    for (x, y) in [(-w / 2.0, 0.0), (w / 2.0, 0.0), (w / 2.0, h), (-w / 2.0, h)] { let z = tilt.sin() * y; let yy = tilt.cos() * y; m.verts.push([x * c + z * s, yy, -x * s + z * c]); }
    let mut f = Face::new(vec![b, b + 1, b + 2, b + 3], None); f.uv = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]; f.tx.auto = false; f.tag = tg; m.faces.push(f);
}
pub fn make_grass_tuft(w: f32, h: f32) -> EMesh { let mut m = EMesh::default(); for i in 0..3 { card(&mut m, w, h, i as f32 * std::f32::consts::PI / 3.0, 0.0, tag::GRASS); } m }
pub fn make_grass_patch() -> EMesh {
    let mut m = EMesh::default(); let o = [(-0.8, -0.5), (0.7, -0.7), (0.0, 0.1), (-0.6, 0.8), (0.8, 0.6)];
    for (i, (x, z)) in o.iter().enumerate() { append_mesh(&mut m, &make_grass_tuft(1.1 + (i % 2) as f32 * 0.3, 0.8 + (i % 3) as f32 * 0.2), &|p| [p[0] + x, p[1], p[2] + z], false); }
    m
}
pub fn make_fern() -> EMesh { let mut m = EMesh::default(); for i in 0..5 { card(&mut m, 1.2, 1.0, i as f32 * std::f32::consts::TAU / 5.0, 0.65, tag::FERN); } m }
pub fn make_flowers() -> EMesh { let mut m = EMesh::default(); card(&mut m, 1.0, 1.0, 0.0, 0.0, tag::FLOWERS); card(&mut m, 1.0, 1.0, std::f32::consts::FRAC_PI_2, 0.0, tag::FLOWERS); m }
pub fn make_vine_card() -> EMesh { let mut m = EMesh::default(); card(&mut m, 1.4, 2.6, 0.0, 0.0, tag::VINE); m }
pub fn make_bush() -> EMesh { let mut m = make_sphere(0.8, 7, 5); for p in m.verts.iter_mut() { p[1] = p[1] * 0.85 + 0.65; } for f in &mut m.faces { f.tag = tag::LEAVES; } m }
pub fn make_leafy_tree() -> EMesh {
    let mut m = make_cylinder(0.2, 2.2, 6, true, true, None); for p in m.verts.iter_mut() { p[1] += 1.1; } for f in &mut m.faces { f.tag = tag::BARK; }
    for (r, y, x, z) in [(1.3, 3.0, 0.0, 0.0), (0.9, 3.7, 0.5, 0.2), (0.8, 2.9, -0.7, -0.3)] {
        let mut b = make_sphere(r, 7, 5); for f in &mut b.faces { f.tag = tag::LEAVES; } append_mesh(&mut m, &b, &|p| [p[0] + x, p[1] + y, p[2] + z], false);
    }
    m
}
// ---- characters
pub fn make_box_segs(w: f32, h: f32, d: f32, sx: u32, sy: u32, sz: u32) -> EMesh {
    let mut m = EMesh::default(); let (x, y, z) = (w / 2.0, h / 2.0, d / 2.0);
    let mut grid = |o: P3, u: P3, v: P3, nu: u32, nv: u32| {
        let b = m.verts.len() as u32;
        for j in 0..=nv { for i in 0..=nu { let (fi, fj) = (i as f32 / nu as f32, j as f32 / nv as f32); m.verts.push([o[0] + u[0] * fi + v[0] * fj, o[1] + u[1] * fi + v[1] * fj, o[2] + u[2] * fi + v[2] * fj]); } }
        for j in 0..nv { for i in 0..nu { let a = b + j * (nu + 1) + i; m.faces.push(Face::new(vec![a, a + 1, a + nu + 2, a + nu + 1], None)); } }
    };
    grid([-x, -y, z], [w, 0.0, 0.0], [0.0, h, 0.0], sx, sy); grid([x, -y, -z], [-w, 0.0, 0.0], [0.0, h, 0.0], sx, sy);
    grid([x, -y, z], [0.0, 0.0, -d], [0.0, h, 0.0], sz, sy); grid([-x, -y, -z], [0.0, 0.0, d], [0.0, h, 0.0], sz, sy);
    grid([-x, y, z], [w, 0.0, 0.0], [0.0, 0.0, -d], sx, sz); grid([-x, -y, -z], [w, 0.0, 0.0], [0.0, 0.0, d], sx, sz);
    merge_verts(&mut m, 1e-5, None); m
}
fn spherify(m: &mut EMesh, w: f32, h: f32, d: f32, k: f32) {
    for p in m.verts.iter_mut() {
        let q = Vec3::new(p[0] / (w / 2.0), p[1] / (h / 2.0), p[2] / (d / 2.0)); let l = q.length().max(1e-6); let mx = q.abs().max_element(); let s = 1.0 + (mx / l - 1.0) * k;
        *p = [q.x * s * w / 2.0, q.y * s * h / 2.0, q.z * s * d / 2.0];
    }
}
fn shift_mesh(mut m: EMesh, o: P3) -> EMesh { for p in m.verts.iter_mut() { *p = [p[0] + o[0], p[1] + o[1], p[2] + o[2]]; } m }
pub fn make_head(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 4, 5, 4); spherify(&mut m, w, h, d, 0.55);
    for p in m.verts.iter_mut() {
        let [x, y, z] = *p; let t = ((-y - h * 0.05) / (h * 0.45)).max(0.0); let k = 1.0 - 0.3 * t * t; let (mut nz, nx) = (z * k, x * k);
        if z > d * 0.28 && x.abs() < w * 0.13 && y > -h * 0.12 && y < h * 0.12 { nz += d * 0.14 * (1.0 - x.abs() / (w * 0.13)); }
        if z > d * 0.3 && y < -h * 0.3 && x.abs() < w * 0.12 { nz += d * 0.04; }
        *p = [nx, y, nz];
    }
    m
}
pub fn make_torso(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 3, 4, 2); spherify(&mut m, w, h, d, 0.2);
    for p in m.verts.iter_mut() { let t = (p[1] + h / 2.0) / h; let k = 0.78 + 0.22 * t; *p = [p[0] * k, p[1], p[2] * (0.85 + 0.15 * t)]; }
    m
}
pub fn make_hips(w: f32, h: f32, d: f32) -> EMesh { let mut m = make_box_segs(w, h, d, 3, 1, 2); spherify(&mut m, w, h, d, 0.25); m }
pub fn make_limb(w: f32, len: f32, taper: f32) -> EMesh {
    let mut m = make_box_segs(w, len, w, 1, 2, 1); spherify(&mut m, w, len, w, 0.3);
    for p in m.verts.iter_mut() { let t = (len / 2.0 - p[1]) / len; let k = 1.0 - (1.0 - taper) * t; *p = [p[0] * k, p[1], p[2] * k]; }
    m
}
pub fn make_hand(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 1, 2, 1); spherify(&mut m, w, h, d, 0.15);
    for p in m.verts.iter_mut() { let t = (-p[1] / (h / 2.0)).max(0.0); *p = [p[0] * (1.0 - 0.15 * t), p[1], p[2] * (1.0 - 0.25 * t)]; }
    let th = shift_mesh(make_box_segs(w * 0.28, h * 0.5, d * 0.7, 1, 1, 1), [w * 0.62, h * 0.05, d * 0.1]); append_mesh(&mut m, &th, &|p| p, false); m
}
pub fn make_foot(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 1, 1, 2);
    for p in m.verts.iter_mut() { let t = (p[2] / (d / 2.0)).max(0.0); *p = [p[0] * (1.0 - 0.25 * t), if p[1] > 0.0 { p[1] - h * 0.25 * t } else { p[1] }, p[2]]; }
    m
}
pub fn make_eye(r: f32) -> EMesh { make_sphere(r, 6, 4) }
pub fn make_ear(w: f32, h: f32, d: f32) -> EMesh { let mut m = make_box_segs(w, h, d, 1, 2, 1); for p in m.verts.iter_mut() { p[2] *= if p[1] > 0.0 { 1.0 } else { 0.7 }; } m }
pub fn make_hair_cap(r: f32) -> EMesh { let mut m = make_dome(r, 8, 4); for p in m.verts.iter_mut() { *p = [p[0], p[1] * 0.9, p[2] * 1.05]; } m }

/// One part of the posable humanoid: `pos` is local to `parent` (a part name), the mesh is centred on the joint pivot.
pub struct HumanoidPart { pub name: String, pub parent: Option<String>, pub pos: P3, pub mesh: EMesh }
pub fn humanoid_spec(scale: f32) -> Vec<HumanoidPart> {
    let mut parts: Vec<HumanoidPart> = vec![];
    let up = |m: EMesh, y: f32| shift_mesh(m, [0.0, y, 0.0]);
    let mut add = |name: &str, parent: Option<&str>, pos: P3, mesh: EMesh| parts.push(HumanoidPart { name: name.into(), parent: parent.map(|s| s.into()), pos, mesh });
    add("Pelvis", None, [0.0, 0.92, 0.0], make_hips(0.36, 0.2, 0.22));
    add("Torso", Some("Pelvis"), [0.0, 0.1, 0.0], up(make_torso(0.46, 0.56, 0.26), 0.28));
    add("Head", Some("Torso"), [0.0, 0.58, 0.0], up(make_head(0.25, 0.28, 0.27), 0.15));
    add("Eye_L", Some("Head"), [-0.055, 0.17, 0.12], make_eye(0.022)); add("Eye_R", Some("Head"), [0.055, 0.17, 0.12], make_eye(0.022));
    for (s, sx) in [("L", -1.0f32), ("R", 1.0)] {
        let n = |b: &str| format!("{b}_{s}");
        add(&n("UpperArm"), Some("Torso"), [sx * 0.29, 0.5, 0.0], up(make_limb(0.1, 0.28, 0.82), -0.14));
        add(&n("LowerArm"), Some(&n("UpperArm")), [0.0, -0.28, 0.0], up(make_limb(0.085, 0.26, 0.85), -0.13));
        add(&n("Hand"), Some(&n("LowerArm")), [0.0, -0.26, 0.0], up(make_hand(0.085, 0.11, 0.045), -0.055));
        add(&n("UpperLeg"), Some("Pelvis"), [sx * 0.1, -0.08, 0.0], up(make_limb(0.14, 0.44, 0.82), -0.22));
        add(&n("LowerLeg"), Some(&n("UpperLeg")), [0.0, -0.44, 0.0], up(make_limb(0.11, 0.4, 0.8), -0.2));
        add(&n("Foot"), Some(&n("LowerLeg")), [0.0, -0.4, 0.0], shift_mesh(make_foot(0.1, 0.07, 0.24), [0.0, -0.035, 0.06]));
    }
    if scale != 1.0 { for p in &mut parts { p.pos = [p.pos[0] * scale, p.pos[1] * scale, p.pos[2] * scale]; for v in p.mesh.verts.iter_mut() { *v = [v[0] * scale, v[1] * scale, v[2] * scale]; } } }
    parts
}
pub fn make_humanoid_joined() -> EMesh {
    let spec = humanoid_spec(1.0); let by: HashMap<&str, &HumanoidPart> = spec.iter().map(|p| (p.name.as_str(), p)).collect(); let mut m = EMesh::default();
    for p in &spec {
        let (mut o, mut c) = ([0.0f32; 3], Some(p));
        while let Some(q) = c { o = [o[0] + q.pos[0], o[1] + q.pos[1], o[2] + q.pos[2]]; c = q.parent.as_deref().and_then(|n| by.get(n).copied()); }
        append_mesh(&mut m, &p.mesh, &|v| [v[0] + o[0], v[1] + o[1], v[2] + o[2]], false);
    }
    m
}

/// A shelf entry: key, label, short label, group ("" = shapes, "foliage", "character"), compound (= spawns several objects).
pub struct Prim { pub key: &'static str, pub label: &'static str, pub short: &'static str, pub group: &'static str, pub compound: bool }
const fn pr(key: &'static str, label: &'static str, short: &'static str, group: &'static str) -> Prim { Prim { key, label, short, group, compound: false } }
pub const PRIMS: &[Prim] = &[
    pr("box", "Box", "Box", ""), pr("room", "Room (hollow)", "Room", ""), pr("plane", "Floor plane", "Floor", ""), pr("cylinder", "Cylinder", "Cylinder", ""),
    pr("prism", "Prism (tri)", "Prism", ""), pr("cone", "Cone", "Cone", ""), pr("sphere", "Sphere", "Sphere", ""), pr("wedge", "Ramp / wedge", "Ramp", ""),
    pr("stairs", "Stairs", "Stairs", ""), pr("arch", "Doorway wall", "Doorway", ""), pr("window", "Window wall", "Window", ""), pr("wall", "Wall", "Wall", ""),
    pr("platform", "Platform", "Platform", ""), pr("pillar", "Pillar", "Pillar", ""), pr("tube", "Pipe / tube", "Pipe", ""), pr("tunnel", "Tunnel (open ends)", "Tunnel", ""),
    pr("pyramid", "Pyramid", "Pyramid", ""), pr("dome", "Dome", "Dome", ""), pr("torus", "Ring / torus", "Torus", ""), pr("rock", "Rock", "Rock", ""), pr("tree", "Tree (low-poly)", "Pine", ""),
    pr("grass", "Grass tuft", "Grass", "foliage"), pr("grasspatch", "Grass patch", "Patch", "foliage"), pr("fern", "Fern", "Fern", "foliage"), pr("flowers", "Flowers", "Flowers", "foliage"),
    pr("bush", "Bush", "Bush", "foliage"), pr("leafytree", "Leafy tree", "Leafy", "foliage"), pr("vine", "Hanging vines", "Vines", "foliage"),
    pr("head", "Head", "Head", "character"), pr("torso", "Torso", "Torso", "character"), pr("hips", "Hips", "Hips", "character"), pr("limb", "Arm / leg segment", "Limb", "character"),
    pr("hand", "Hand", "Hand", "character"), pr("foot", "Foot", "Foot", "character"), pr("ear", "Ear", "Ear", "character"), pr("eye", "Eye", "Eye", "character"), pr("hair", "Hair cap", "Hair", "character"),
    Prim { key: "humanoid", label: "Humanoid (posable)", short: "Humanoid", group: "character", compound: true },
];
pub fn make_prim(key: &str) -> Option<EMesh> {
    Some(match key {
        "box" => make_box(2.0, 2.0, 2.0), "room" => make_room(6.0, 3.0, 6.0), "plane" => make_plane(4.0, 4.0, 4, 4), "cylinder" => make_cylinder(1.0, 2.0, 8, true, true, None),
        "prism" => make_cylinder(1.0, 2.0, 3, true, true, None), "cone" => make_cone(1.0, 2.0, 8), "sphere" => make_sphere(1.0, 8, 6), "wedge" => make_wedge(2.0, 1.0, 3.0),
        "stairs" => make_stairs(2.0, 1.5, 3.0, 6), "arch" => make_arch(4.0, 3.2, 0.5, 6), "window" => make_window_wall(4.0, 3.0, 0.4, 1.4, 1.2, 1.0), "wall" => make_box(4.0, 3.0, 0.25),
        "platform" => make_box(4.0, 0.4, 4.0), "pillar" => make_cylinder(0.35, 4.0, 8, true, true, None), "tube" => make_tube(1.0, 0.65, 2.0, 8), "tunnel" => make_tunnel(4.0, 3.0, 8.0),
        "pyramid" => make_pyramid(2.0, 2.0, 2.0), "dome" => make_dome(1.5, 10, 6), "torus" => make_torus(1.0, 0.3, 10, 6), "rock" => make_rock(0.8, 7), "tree" => make_tree(),
        "grass" => make_grass_tuft(1.2, 0.9), "grasspatch" => make_grass_patch(), "fern" => make_fern(), "flowers" => make_flowers(), "bush" => make_bush(), "leafytree" => make_leafy_tree(), "vine" => make_vine_card(),
        "head" => make_head(0.28, 0.32, 0.3), "torso" => make_torso(0.5, 0.6, 0.28), "hips" => make_hips(0.38, 0.2, 0.24), "limb" => make_limb(0.14, 0.5, 0.82), "hand" => make_hand(0.12, 0.14, 0.06),
        "foot" => make_foot(0.12, 0.08, 0.28), "ear" => make_ear(0.03, 0.09, 0.06), "eye" => make_eye(0.04), "hair" => make_hair_cap(0.17), "humanoid" => make_humanoid_joined(),
        _ => return None,
    })
}

// ---------------------------------------------------------------- topology ops
pub fn flip_faces(m: &mut EMesh, fis: &[usize]) { for &fi in fis { let f = &mut m.faces[fi]; f.v.reverse(); f.uv.reverse(); if let Some(c) = &mut f.c { c.reverse(); } } }
pub fn compact(m: &mut EMesh) -> Vec<u32> {
    let mut used = vec![false; m.verts.len()]; for f in &m.faces { for &i in &f.v { used[i as usize] = true; } }
    let mut map = vec![u32::MAX; m.verts.len()]; let mut nv = Vec::with_capacity(m.verts.len());
    for (i, p) in m.verts.iter().enumerate() { if used[i] { map[i] = nv.len() as u32; nv.push(*p); } }
    m.faces.par_iter_mut().for_each(|f| for i in f.v.iter_mut() { *i = map[*i as usize]; });
    m.verts = nv; map
}
pub fn delete_faces(m: &mut EMesh, set: &HashSet<usize>) { let mut i = 0; m.faces.retain(|_| { let k = !set.contains(&i); i += 1; k }); compact(m); }
pub fn delete_verts(m: &mut EMesh, set: &HashSet<u32>) { m.faces.retain(|f| !f.v.iter().any(|i| set.contains(i))); compact(m); }
pub fn remove_degenerate(m: &mut EMesh) {
    for f in &mut m.faces {
        let n = f.v.len(); let keep: Vec<usize> = (0..n).filter(|&i| f.v[i] != f.v[(i + 1) % n] || n == 1).collect();
        if keep.len() != n {
            f.uv = keep.iter().map(|&i| f.uv[i]).collect();
            if let Some(c) = &f.c { f.c = Some(keep.iter().map(|&i| c[i]).collect()); }
            f.v = keep.iter().map(|&i| f.v[i]).collect();
        }
    }
    m.faces.retain(|f| { if f.v.len() < 3 { return false; } let mut s: Vec<u32> = f.v.clone(); s.sort_unstable(); s.dedup(); s.len() >= 3 });
}
/// Weld vertices closer than `eps` (optionally only those in `only`). Grid hash, O(n).
pub fn merge_verts(m: &mut EMesh, eps: f32, only: Option<&HashSet<u32>>) {
    let q = |p: P3| ((p[0] / eps).round() as i32, (p[1] / eps).round() as i32, (p[2] / eps).round() as i32);
    let mut cell: HashMap<(i32, i32, i32), u32> = HashMap::new(); let mut map: Vec<u32> = Vec::with_capacity(m.verts.len());
    for (i, p) in m.verts.iter().enumerate() {
        if only.is_some_and(|o| !o.contains(&(i as u32))) { map.push(i as u32); continue; }
        let k = q(*p); let mut t = cell.get(&k).copied();
        if t.is_none() {
            'o: for dx in -1..=1 { for dy in -1..=1 { for dz in -1..=1 {
                if let Some(&c) = cell.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) { if (v3(m.verts[c as usize]) - v3(*p)).length() <= eps { t = Some(c); break 'o; } }
            } } }
        }
        let t = match t { Some(t) => t, None => { cell.insert(k, i as u32); i as u32 } };
        map.push(t);
    }
    for f in &mut m.faces { for i in f.v.iter_mut() { *i = map[*i as usize]; } }
    remove_degenerate(m); compact(m);
}
pub fn extrude_faces(m: &mut EMesh, set: &HashSet<usize>, dist: f32) {
    let mut sel: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect(); sel.sort_unstable(); if sel.is_empty() { return; }
    let mut dir = Vec3::ZERO; for &i in &sel { dir += m.face_normal(&m.faces[i]); } let dir = dir.try_normalize().unwrap_or(Vec3::Y);
    let mut count: HashMap<Edge, u32> = HashMap::new();
    for &fi in &sel { let f = &m.faces[fi]; let n = f.v.len(); for i in 0..n { *count.entry(edge_key(f.v[i], f.v[(i + 1) % n])).or_default() += 1; } }
    let mut walls = vec![];
    for &fi in &sel { let f = &m.faces[fi]; let n = f.v.len(); for i in 0..n { let (a, b) = (f.v[i], f.v[(i + 1) % n]); if count[&edge_key(a, b)] == 1 { walls.push((a, b, f.m)); } } }
    let mut map: HashMap<u32, u32> = HashMap::new();
    for &fi in &sel {
        let vs = m.faces[fi].v.clone();
        let nvs: Vec<u32> = vs.iter().map(|&i| *map.entry(i).or_insert_with(|| { let p = v3(m.verts[i as usize]) + dir * dist; m.verts.push(p.to_array()); m.verts.len() as u32 - 1 })).collect();
        m.faces[fi].v = nvs;
    }
    for (a, b, mt) in walls { m.faces.push(Face::new(vec![a, b, map[&b], map[&a]], mt)); }
}
pub fn inset_faces(m: &mut EMesh, set: &HashSet<usize>, t: f32) -> Vec<usize> {
    let mut created = vec![];
    let mut fs: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect(); fs.sort_unstable();
    for fi in fs {
        let c = m.face_center(&m.faces[fi]); let outer = m.faces[fi].v.clone(); let fc = m.faces[fi].c.clone(); let mt = m.faces[fi].m;
        let inner: Vec<u32> = outer.iter().map(|&i| { let p = c + (v3(m.verts[i as usize]) - c) * (1.0 - t); m.verts.push(p.to_array()); m.verts.len() as u32 - 1 }).collect();
        let n = outer.len();
        for i in 0..n {
            let j = (i + 1) % n; let mut q = Face::new(vec![outer[i], outer[j], inner[j], inner[i]], mt);
            if let Some(fc) = &fc { q.c = Some(vec![fc[i], fc[j], fc[j], fc[i]]); }
            m.faces.push(q); created.push(m.faces.len() - 1);
        }
        m.faces[fi].v = inner;
    }
    created
}
pub fn subdivide_faces(m: &mut EMesh, set: &HashSet<usize>) {
    let mut mids: HashMap<Edge, u32> = HashMap::new();
    let mut fs: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect(); fs.sort_unstable_by(|a, b| b.cmp(a));
    for fi in fs {
        let f = m.faces[fi].clone(); let n = f.v.len(); let c = m.face_center(&f); m.verts.push(c.to_array()); let ci = m.verts.len() as u32 - 1;
        let ms: Vec<u32> = (0..n).map(|i| { let (a, b) = (f.v[i], f.v[(i + 1) % n]); *mids.entry(edge_key(a, b)).or_insert_with(|| { let p = (v3(m.verts[a as usize]) + v3(m.verts[b as usize])) * 0.5; m.verts.push(p.to_array()); m.verts.len() as u32 - 1 }) }).collect();
        let avg = |ids: &[usize]| -> [f32; 3] { let c = f.c.as_ref().unwrap(); let mut s = [0.0; 3]; for &j in ids { for k in 0..3 { s[k] += c[j][k] / ids.len() as f32; } } s };
        let mut nf = vec![];
        for i in 0..n {
            let (pm, tm) = (ms[(i + n - 1) % n], ms[i]); let mut q = Face::new(vec![f.v[i], tm, ci, pm], f.m); q.tx = f.tx; q.tag = f.tag;
            let mid = |a: usize, b: usize| [(f.uv[a][0] + f.uv[b][0]) * 0.5, (f.uv[a][1] + f.uv[b][1]) * 0.5]; let k = 1.0 / n as f32; let uc = f.uv.iter().fold([0.0f32; 2], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k]);
            q.uv = vec![f.uv[i], mid(i, (i + 1) % n), uc, mid((i + n - 1) % n, i)];
            if let Some(c) = &f.c { let all: Vec<usize> = (0..n).collect(); q.c = Some(vec![c[i], avg(&[i, (i + 1) % n]), avg(&all), avg(&[(i + n - 1) % n, i])]); }
            nf.push(q);
        }
        let mut it = nf.into_iter(); m.faces[fi] = it.next().unwrap(); for q in it { m.faces.push(q); }
    }
}
pub fn make_face(m: &mut EMesh, vorder: Vec<u32>, mt: Option<u32>) -> i64 { if vorder.len() < 3 { return -1; } m.faces.push(Face::new(vorder, mt)); m.faces.len() as i64 - 1 }
pub fn extract_faces(m: &mut EMesh, set: &HashSet<usize>) -> EMesh {
    let mut nm = EMesh::default(); let mut map: HashMap<u32, u32> = HashMap::new(); let mut fs: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect(); fs.sort_unstable();
    for fi in fs {
        let f = m.faces[fi].clone();
        let v = f.v.iter().map(|&i| *map.entry(i).or_insert_with(|| { nm.verts.push(m.verts[i as usize]); nm.verts.len() as u32 - 1 })).collect();
        nm.faces.push(Face { v, ..f });
    }
    delete_faces(m, set); nm
}
pub fn append_mesh(dst: &mut EMesh, src: &EMesh, xf: &dyn Fn(P3) -> P3, flip: bool) {
    let base = dst.verts.len() as u32; dst.verts.extend(src.verts.iter().map(|p| xf(*p)));
    let first = dst.faces.len();
    for f in &src.faces { let mut nf = f.clone(); for i in nf.v.iter_mut() { *i += base; } dst.faces.push(nf); }
    if flip { let idx: Vec<usize> = (first..dst.faces.len()).collect(); flip_faces(dst, &idx); }
}
pub fn mirror_mesh(m: &mut EMesh, axis: usize) { for p in m.verts.iter_mut() { p[axis] = -p[axis]; } let a = all_faces(m); flip_faces(m, &a); }
pub fn set_face_colors(m: &mut EMesh, set: &HashSet<usize>, rgb: [f32; 3]) { for &fi in set { if let Some(f) = m.faces.get_mut(fi) { f.c = Some(vec![rgb; f.v.len()]); } } }
pub fn set_vert_colors(m: &mut EMesh, set: &HashSet<u32>, rgb: [f32; 3]) {
    m.faces.par_iter_mut().for_each(|f| { for k in 0..f.v.len() { if set.contains(&f.v[k]) { let n = f.v.len(); f.c.get_or_insert_with(|| vec![[1.0; 3]; n])[k] = rgb; } } });
}

// ---------------------------------------------------------------- selection conversion
pub fn faces_of_verts(m: &EMesh, vs: &HashSet<u32>, strict: bool) -> HashSet<usize> {
    m.faces.par_iter().enumerate().filter(|(_, f)| if strict { f.v.iter().all(|v| vs.contains(v)) } else { f.v.iter().any(|v| vs.contains(v)) }).map(|(i, _)| i).collect()
}
pub fn verts_of_faces(m: &EMesh, fs: &HashSet<usize>) -> HashSet<u32> { let mut r = HashSet::new(); for &i in fs { if let Some(f) = m.faces.get(i) { r.extend(f.v.iter().copied()); } } r }
pub fn edges_of_faces(m: &EMesh, fs: &HashSet<usize>) -> HashSet<Edge> {
    let mut r = HashSet::new(); for &i in fs { if let Some(f) = m.faces.get(i) { let n = f.v.len(); for k in 0..n { r.insert(edge_key(f.v[k], f.v[(k + 1) % n])); } } } r
}
pub fn verts_of_edges(es: &HashSet<Edge>) -> HashSet<u32> { let mut r = HashSet::new(); for e in es { r.insert(e.0); r.insert(e.1); } r }
pub fn edges_of_verts(m: &EMesh, vs: &HashSet<u32>) -> HashSet<Edge> {
    m.faces.par_iter().flat_map_iter(|f| { let n = f.v.len(); (0..n).filter_map(move |k| { let (a, b) = (f.v[k], f.v[(k + 1) % n]); if vs.contains(&a) && vs.contains(&b) { Some(edge_key(a, b)) } else { None } }) }).collect::<Vec<_>>().into_iter().collect()
}
#[cfg(test)] pub fn faces_of_edges(m: &EMesh, es: &HashSet<Edge>) -> HashSet<usize> {
    m.faces.par_iter().enumerate().filter(|(_, f)| { let n = f.v.len(); (0..n).any(|k| es.contains(&edge_key(f.v[k], f.v[(k + 1) % n]))) }).map(|(i, _)| i).collect()
}
pub fn connected_faces(m: &EMesh, start: usize) -> HashSet<usize> {
    let mut vf: HashMap<u32, Vec<u32>> = HashMap::new(); for (i, f) in m.faces.iter().enumerate() { for &v in &f.v { vf.entry(v).or_default().push(i as u32); } }
    let mut seen: HashSet<usize> = [start].into(); let mut q = vec![start];
    while let Some(fi) = q.pop() { for &v in &m.faces[fi].v { for &n in &vf[&v] { if seen.insert(n as usize) { q.push(n as usize); } } } }
    seen
}

// ---------------------------------------------------------------- loop cut / symmetry
/// Insert `cuts` edge loops across the quad ring containing `key`. Returns the new vertex indices.
pub fn loop_cut(m: &mut EMesh, key: Edge, cuts: u32) -> HashSet<u32> { loop_cut_at(m, key, cuts, 0.0) }
/// `off`: how far the whole ring slides from its even spacing, as a fraction of an edge, in the direction key.0 to key.1.
pub fn loop_cut_at(m: &mut EMesh, key: Edge, cuts: u32, off: f32) -> HashSet<u32> {
    let et = EdgeTable::build(m); let idx = et.index(); let Some(&e0) = idx.get(&key) else { return HashSet::new() };
    let mut ring: HashSet<Edge> = [key].into(); let mut faces: Vec<usize> = vec![]; let mut fset: HashSet<usize> = HashSet::new();
    let opposite = |f: &Face, ek: Edge| -> Option<Edge> { let n = f.v.len(); for i in 0..n { if edge_key(f.v[i], f.v[(i + 1) % n]) == ek { return Some(edge_key(f.v[(i + 2) % n], f.v[(i + 3) % n])); } } None };
    for start in et.faces[e0 as usize] {
        if start == u32::MAX { continue; }
        let (mut ek, mut fi) = (key, start as usize);
        for _ in 0..100000 {
            let f = &m.faces[fi]; if f.v.len() != 4 || fset.contains(&fi) { break; } fset.insert(fi); faces.push(fi);
            let Some(ok) = opposite(f, ek) else { break }; ring.insert(ok);
            let Some(&oi) = idx.get(&ok) else { break };
            let next = et.faces[oi as usize].iter().copied().find(|&x| x != u32::MAX && x as usize != fi); let Some(next) = next else { break };
            ek = ok; fi = next as usize;
        }
    }
    // which end of each ring edge the slide runs from: carried across the quads, since neighbouring edges may be stored the other way round
    let mut from: HashMap<Edge, u32> = HashMap::new(); from.insert(key, key.0);
    for _ in 0..faces.len() + 1 { let mut changed = false; for &fi in &faces { let f = &m.faces[fi]; let Some(r) = (0..4).find(|&r| ring.contains(&edge_key(f.v[r], f.v[(r + 1) % 4])) && ring.contains(&edge_key(f.v[(r + 2) % 4], f.v[(r + 3) % 4]))) else { continue };
        let (v0, v1, v2, v3_) = (f.v[r], f.v[(r + 1) % 4], f.v[(r + 2) % 4], f.v[(r + 3) % 4]); let (ea, eb) = (edge_key(v0, v1), edge_key(v2, v3_));
        if let (Some(&s), false) = (from.get(&ea), from.contains_key(&eb)) { from.insert(eb, if s == v0 { v3_ } else { v2 }); changed = true; }
        if let (Some(&s), false) = (from.get(&eb), from.contains_key(&ea)) { from.insert(ea, if s == v3_ { v0 } else { v1 }); changed = true; } } if !changed { break; } }
    let lim = 0.95 / (cuts + 1) as f32; let off = off.clamp(-lim, lim); let from2 = from.clone();
    let shift = move |ek: Edge, start: u32| -> f32 { let s = from2.get(&ek).copied().unwrap_or(ek.0); if s == start { off } else { -off } };
    let mut mid: HashMap<(Edge, u32), u32> = HashMap::new(); let mut created = HashSet::new();
    let mut pt = |m: &mut EMesh, ek: Edge, k: u32| -> u32 {
        *mid.entry((ek, k)).or_insert_with(|| {
            let t = k as f32 / (cuts + 1) as f32 + shift(ek, ek.0); let (a, b) = (v3(m.verts[ek.0 as usize]), v3(m.verts[ek.1 as usize]));
            m.verts.push(a.lerp(b, t).to_array()); let i = m.verts.len() as u32 - 1; created.insert(i); i
        })
    };
    let lerp2 = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let mut out: Vec<(usize, u32, Face)> = vec![];
    for fi in faces {
        let f = m.faces[fi].clone();
        let Some(r) = (0..4).find(|&r| ring.contains(&edge_key(f.v[r], f.v[(r + 1) % 4])) && ring.contains(&edge_key(f.v[(r + 2) % 4], f.v[(r + 3) % 4]))) else { continue };
        let ix: Vec<usize> = (0..4).map(|i| (i + r) % 4).collect(); let vv: Vec<u32> = ix.iter().map(|&i| f.v[i]).collect(); let uv: Vec<[f32; 2]> = ix.iter().map(|&i| f.uv[i]).collect();
        let cc: Option<Vec<[f32; 3]>> = f.c.as_ref().map(|c| ix.iter().map(|&i| c[i]).collect());
        let (ea, eb) = (edge_key(vv[0], vv[1]), edge_key(vv[2], vv[3]));
        let (mut p, mut q, mut puv, mut quv) = (vec![vv[0]], vec![vv[3]], vec![uv[0]], vec![uv[3]]);
        let (mut pc, mut qc) = (cc.as_ref().map(|c| vec![c[0]]), cc.as_ref().map(|c| vec![c[3]]));
        for k in 1..=cuts {
            let t0 = k as f32 / (cuts + 1) as f32; let (ta, tb) = (t0 + shift(ea, vv[0]), t0 + shift(eb, vv[3]));
            p.push(pt(m, ea, if vv[0] == ea.0 { k } else { cuts + 1 - k })); puv.push(lerp2(uv[0], uv[1], ta)); if let (Some(pc), Some(c)) = (&mut pc, &cc) { pc.push(lerp3(c[0], c[1], ta)); }
            q.push(pt(m, eb, if vv[3] == eb.0 { k } else { cuts + 1 - k })); quv.push(lerp2(uv[3], uv[2], tb)); if let (Some(qc), Some(c)) = (&mut qc, &cc) { qc.push(lerp3(c[3], c[2], tb)); }
        }
        p.push(vv[1]); puv.push(uv[1]); q.push(vv[2]); quv.push(uv[2]);
        if let (Some(pc), Some(qc), Some(c)) = (&mut pc, &mut qc, &cc) { pc.push(c[1]); qc.push(c[2]); }
        for k in 0..=cuts as usize {
            let mut nf = f.clone(); nf.v = vec![p[k], p[k + 1], q[k + 1], q[k]]; nf.uv = vec![puv[k], puv[k + 1], quv[k + 1], quv[k]];
            nf.c = match (&pc, &qc) { (Some(pc), Some(qc)) => Some(vec![pc[k], pc[k + 1], qc[k + 1], qc[k]]), _ => None };
            out.push((fi, k as u32, nf));
        }
    }
    for (fi, k, nf) in out { if k == 0 { m.faces[fi] = nf; } else { m.faces.push(nf); } }
    created
}
/// Keep the `dir` side of `axis` (+1 / -1) and mirror it across the plane.
pub fn symmetrize(m: &mut EMesh, dir: f32, axis: usize) {
    let eps = 1e-5;
    let keep: Vec<bool> = m.faces.iter().map(|f| m.face_center(f)[axis] * dir > -eps).collect(); let mut i = 0; m.faces.retain(|_| { let k = keep[i]; i += 1; k }); compact(m);
    let src = EMesh { verts: m.verts.clone(), faces: m.faces.iter().filter(|f| !f.v.iter().all(|&i| m.verts[i as usize][axis].abs() < eps)).cloned().collect() };
    append_mesh(m, &src, &|p| { let mut q = p; q[axis] = -q[axis]; q }, true); merge_verts(m, 1e-4, None);
}
pub fn mirror_partners(m: &EMesh, vs: &[u32], axis: usize) -> HashMap<u32, u32> {
    let eps = 1e-4f32;
    let key = |p: P3, neg: bool| {
        let c = |k: usize| ((if neg && axis == k { -p[k] } else { p[k] }) / eps).round() as i32; (c(0), c(1), c(2))
    };
    let grid: HashMap<(i32, i32, i32), u32> = m.verts.iter().enumerate().map(|(i, p)| (key(*p, false), i as u32)).collect();
    let mut out = HashMap::new(); for &i in vs { if let Some(&j) = grid.get(&key(m.verts[i as usize], true)) { if j != i { out.insert(i, j); } } } out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn closed(m: &EMesh) -> bool { EdgeTable::build(m).faces.iter().all(|f| f[1] != u32::MAX) }
    fn outward(m: &EMesh) -> bool { let c = m.centroid(&(0..m.verts.len() as u32).collect::<Vec<_>>()); m.faces.iter().all(|f| m.face_normal(f).dot(m.face_center(f) - c) > -1e-4) }
    #[test] fn box_is_closed_and_outward() { let m = make_box(2.0, 2.0, 2.0); assert!(closed(&m) && outward(&m) && m.verts.len() == 8 && m.faces.len() == 6); }
    #[test] fn prims_build() { for p in PRIMS { let m = make_prim(p.key).unwrap(); assert!(!m.faces.is_empty(), "{}", p.key); for f in &m.faces { assert!(f.v.iter().all(|&i| (i as usize) < m.verts.len()), "{}", p.key); } } }
    #[test] fn convex_prims_outward() { for k in ["box", "cylinder", "sphere", "cone", "pyramid", "prism"] { let m = make_prim(k).unwrap(); assert!(outward(&m), "{k}"); assert!(closed(&m), "{k} closed"); } }
    #[test] fn extrude_adds_walls() { let mut m = make_box(1.0, 1.0, 1.0); let top: HashSet<usize> = [4].into(); extrude_faces(&mut m, &top, 1.0); assert_eq!(m.faces.len(), 10); assert_eq!(m.verts.len(), 12); assert!(closed(&m)); }
    #[test] fn inset_and_subdivide() { let mut m = make_box(1.0, 1.0, 1.0); inset_faces(&mut m, &[0].into(), 0.25); assert_eq!(m.faces.len(), 10); subdivide_faces(&mut m, &[0].into()); assert_eq!(m.faces.len(), 13); }
    #[test] fn loop_cut_box() { let mut m = make_box(2.0, 2.0, 2.0); let c = loop_cut(&mut m, (0, 1), 1); assert_eq!(c.len(), 4); assert_eq!(m.faces.len(), 10); assert!(closed(&m)); }
    #[test] fn merge_welds() {
        let mut m = make_box(1.0, 1.0, 1.0); let mut b = make_box(1.0, 1.0, 1.0); for f in &mut b.faces { for i in &mut f.v { *i += 8; } }
        m.verts.extend(b.verts.clone()); m.faces.extend(b.faces); merge_verts(&mut m, 0.001, None); assert_eq!(m.verts.len(), 8);
    }
    #[test] fn symmetrize_mirrors() { let mut m = make_box(2.0, 2.0, 2.0); for p in m.verts.iter_mut() { p[0] += 1.0; } symmetrize(&mut m, 1.0, 0); let b = m.bounds(); assert!((b.min.x + 2.0).abs() < 1e-3 && (b.max.x - 2.0).abs() < 1e-3); }
    #[test] fn humanoid_parts() { let s = humanoid_spec(1.0); assert_eq!(s.len(), 17); assert!(!make_humanoid_joined().faces.is_empty()); }
    #[test] fn uv_projection_top() { let m = make_box(2.0, 2.0, 2.0); let f = &m.faces[4]; let uv = project_face(&m, f, [1.0; 3], 64, 64, 32.0); assert!(uv.iter().all(|u| u[0].abs() <= 1.0 + 1e-4)); }
}
