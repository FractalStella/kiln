use glam::{Mat4, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type P3 = [f32; 3];
pub type Edge = (u32, u32);
pub fn edge_key(a: u32, b: u32) -> Edge {
    if a < b { (a, b) } else { (b, a) }
}
pub fn v3(p: P3) -> Vec3 {
    Vec3::from_array(p)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tx {
    pub ox: f32,
    pub oy: f32,
    pub sx: f32,
    pub sy: f32,
    pub rot: f32,
    pub auto: bool,
    #[serde(default)]
    pub world: bool,
}
impl Default for Tx {
    fn default() -> Self {
        Tx { ox: 0.0, oy: 0.0, sx: 1.0, sy: 1.0, rot: 0.0, auto: true, world: false }
    }
}

pub mod tag {
    pub const NONE: u8 = 0;
    pub const GRASS: u8 = 1;
    pub const FERN: u8 = 2;
    pub const FLOWERS: u8 = 3;
    pub const VINE: u8 = 4;
    pub const LEAVES: u8 = 5;
    pub const BARK: u8 = 6;
    pub fn name(t: u8) -> &'static str {
        match t {
            GRASS => "grass",
            FERN => "fern",
            FLOWERS => "flowers",
            VINE => "vine",
            LEAVES => "leaves",
            BARK => "bark",
            _ => "",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Face {
    pub v: Vec<u32>,
    pub m: Option<u32>,
    pub uv: Vec<[f32; 2]>,
    pub c: Option<Vec<[f32; 3]>>,
    pub tx: Tx,
    pub tag: u8,
    #[serde(skip)]
    pub hidden: bool,
    #[serde(default)]
    pub pins: u16,
}
impl Face {
    pub fn new(v: Vec<u32>, m: Option<u32>) -> Self {
        let n = v.len();
        Face { v, m, uv: vec![[0.0; 2]; n], c: None, tx: Tx::default(), tag: 0, hidden: false, pins: 0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub a: u32,
    pub b: u32,
    pub crease: f32,
    pub weight: f32,
    pub sharp: bool,
}
impl Mark {
    pub fn edge(&self) -> Edge {
        edge_key(self.a, self.b)
    }
    pub fn plain(&self) -> bool {
        self.crease <= 0.0 && self.weight <= 0.0 && !self.sharp
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VGroup {
    pub name: String,
    pub w: Vec<(u32, f32)>,
}
impl VGroup {
    pub fn weight(&self, v: u32) -> f32 {
        self.w.binary_search_by_key(&v, |x| x.0).map_or(0.0, |i| self.w[i].1)
    }
    pub fn set(&mut self, v: u32, value: f32) {
        match self.w.binary_search_by_key(&v, |x| x.0) {
            Ok(i) => {
                if value > 0.0 {
                    self.w[i].1 = value.min(1.0)
                } else {
                    self.w.remove(i);
                }
            }
            Err(i) => {
                if value > 0.0 {
                    self.w.insert(i, (v, value.min(1.0)))
                }
            }
        }
    }
    pub fn dense(&self, n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n];
        for &(v, w) in &self.w {
            if let Some(x) = out.get_mut(v as usize) {
                *x = w;
            }
        }
        out
    }
    fn remap(&mut self, map: &[u32]) {
        self.w = std::mem::take(&mut self.w)
            .into_iter()
            .filter_map(|(v, w)| map.get(v as usize).copied().filter(|n| *n != u32::MAX).map(|n| (n, w)))
            .collect();
        self.w.sort_by_key(|x| x.0);
        self.w.dedup_by_key(|x| x.0);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EMesh {
    pub verts: Vec<P3>,
    pub faces: Vec<Face>,
    #[serde(default)]
    pub seams: Vec<[u32; 2]>,
    #[serde(default)]
    pub wires: Vec<[u32; 2]>,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub groups: Vec<VGroup>,
    #[serde(skip)]
    pub normal_mode: u8,
}

pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl EMesh {
    pub fn face_normal(&self, f: &Face) -> Vec3 {
        let mut n = Vec3::ZERO;
        let l = f.v.len();
        for i in 0..l {
            let a = v3(self.verts[f.v[i] as usize]);
            let b = v3(self.verts[f.v[(i + 1) % l] as usize]);
            n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
        }
        n.try_normalize().unwrap_or(Vec3::Y)
    }
    pub fn face_center(&self, f: &Face) -> Vec3 {
        let mut c = Vec3::ZERO;
        for &i in &f.v {
            c += v3(self.verts[i as usize]);
        }
        c / f.v.len().max(1) as f32
    }
    pub fn centroid<'a>(&self, vs: impl IntoIterator<Item = &'a u32>) -> Vec3 {
        let mut c = Vec3::ZERO;
        let mut n = 0;
        for &i in vs {
            c += v3(self.verts[i as usize]);
            n += 1;
        }
        if n > 0 { c / n as f32 } else { c }
    }
    pub fn bounds(&self) -> Bounds {
        let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for p in &self.verts {
            let p = v3(*p);
            mn = mn.min(p);
            mx = mx.max(p);
        }
        if self.verts.is_empty() {
            mn = Vec3::ZERO;
            mx = Vec3::ZERO;
        }
        Bounds { min: mn, max: mx }
    }
    pub fn has_geometry(&self) -> bool {
        !self.faces.is_empty() || !self.wires.is_empty()
    }
    pub fn wire_edges(&self) -> impl Iterator<Item = Edge> + '_ {
        self.wires.iter().filter(|w| w[0] != w[1]).map(|w| edge_key(w[0], w[1]))
    }
    pub fn all_edges(&self) -> Vec<Edge> {
        let mut e = EdgeTable::build(self).edges;
        if !self.wires.is_empty() {
            e.extend(self.wire_edges());
            e.sort_unstable();
            e.dedup();
        }
        e
    }
    pub fn mark_map(&self) -> HashMap<Edge, Mark> {
        self.marks.iter().map(|m| (m.edge(), *m)).collect()
    }
    pub fn set_marks(&mut self, edges: &HashSet<Edge>, change: impl Fn(&mut Mark)) {
        let mut map = self.mark_map();
        for &e in edges {
            let m = map.entry(e).or_insert(Mark { a: e.0, b: e.1, ..Default::default() });
            change(m);
        }
        self.marks = map.into_values().filter(|m| !m.plain()).collect();
        self.marks.sort_by_key(|m| (m.a, m.b));
    }
    pub fn group(&self, name: &str) -> Option<&VGroup> {
        self.groups.iter().find(|g| g.name == name)
    }
    pub fn copy_vert_data(&mut self, pairs: &[(u32, u32)]) {
        for g in &mut self.groups {
            let found: Vec<(u32, f32)> = pairs.iter().map(|&(from, to)| (to, g.weight(from))).collect();
            for (to, w) in found {
                g.set(to, w);
            }
        }
    }
    pub fn blend_vert_data(&mut self, to: u32, from: &[u32]) {
        if from.is_empty() {
            return;
        }
        for g in &mut self.groups {
            let w = from.iter().map(|&v| g.weight(v)).sum::<f32>() / from.len() as f32;
            g.set(to, w);
        }
    }
    pub fn split_marked(&mut self, a: u32, b: u32, between: &[u32]) {
        for g in &mut self.groups {
            let (wa, wb) = (g.weight(a), g.weight(b));
            for (k, &v) in between.iter().enumerate() {
                let t = (k + 1) as f32 / (between.len() + 1) as f32;
                g.set(v, wa + (wb - wa) * t);
            }
        }
        if self.seams.is_empty() && self.marks.is_empty() {
            return;
        }
        let key = edge_key(a, b);
        let chain: Vec<u32> = std::iter::once(a).chain(between.iter().copied()).chain(std::iter::once(b)).collect();
        if let Some(k) = self.seams.iter().position(|s| edge_key(s[0], s[1]) == key) {
            self.seams.remove(k);
            self.seams.extend(chain.windows(2).map(|w| [w[0].min(w[1]), w[0].max(w[1])]));
            self.seams.sort_unstable();
        }
        if let Some(k) = self.marks.iter().position(|m| m.edge() == key) {
            let old = self.marks.remove(k);
            self.marks.extend(chain.windows(2).map(|w| Mark { a: w[0].min(w[1]), b: w[0].max(w[1]), ..old }));
            self.marks.sort_by_key(|m| (m.a, m.b));
        }
    }
    pub fn add_vert(&mut self, p: P3) -> u32 {
        self.verts.push(p);
        let i = self.verts.len() as u32 - 1;
        self.wires.push([i, i]);
        i
    }
    pub fn add_wire(&mut self, a: u32, b: u32) {
        if a != b {
            self.wires.push([a.min(b), a.max(b)]);
        }
    }
    pub fn tri_count(&self) -> usize {
        self.faces.iter().map(|f| f.v.len().saturating_sub(2)).sum()
    }
    pub fn visible_triangles(&self) -> Vec<(u32, u32, u32, u32)> {
        let mut all = self.triangles();
        if self.faces.iter().any(|f| f.hidden) {
            all.retain(|t| !self.faces[t.0 as usize].hidden);
        }
        all
    }
    pub fn triangles(&self) -> Vec<(u32, u32, u32, u32)> {
        let mut out = Vec::with_capacity(self.tri_count());
        for (fi, f) in self.faces.iter().enumerate() {
            for i in 1..f.v.len().saturating_sub(1) {
                out.push((fi as u32, f.v[0], f.v[i], f.v[i + 1]));
            }
        }
        out
    }
}

pub struct EdgeTable {
    pub edges: Vec<Edge>,
    pub faces: Vec<[u32; 2]>,
}
impl EdgeTable {
    pub fn build(m: &EMesh) -> Self {
        let mut all: Vec<(u32, u32, u32)> = m
            .faces
            .par_iter()
            .enumerate()
            .flat_map_iter(|(fi, f)| {
                let n = f.v.len();
                (0..n).map(move |i| {
                    let (a, b) = edge_key(f.v[i], f.v[(i + 1) % n]);
                    (a, b, fi as u32)
                })
            })
            .collect();
        all.par_sort_unstable();
        let mut edges: Vec<Edge> = vec![];
        let mut faces: Vec<[u32; 2]> = vec![];
        for (a, b, fi) in all {
            if edges.last() == Some(&(a, b)) {
                let l = faces.last_mut().unwrap();
                if l[1] == u32::MAX && l[0] != fi {
                    l[1] = fi;
                }
            } else {
                edges.push((a, b));
                faces.push([fi, u32::MAX]);
            }
        }
        EdgeTable { edges, faces }
    }
    pub fn index(&self) -> HashMap<Edge, u32> {
        self.edges.iter().enumerate().map(|(i, e)| (*e, i as u32)).collect()
    }
}

pub fn newell_raw(verts: &[P3], f: &Face) -> Vec3 {
    let mut n = Vec3::ZERO;
    let l = f.v.len();
    for i in 0..l {
        let (a, b) = (v3(verts[f.v[i] as usize]), v3(verts[f.v[(i + 1) % l] as usize]));
        n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
    }
    n
}
pub struct SmoothNormals {
    fnr: Vec<Vec3>,
    adj: Vec<Vec<u32>>,
    cos: f32,
    hard: HashMap<u32, HashSet<u32>>,
    around: HashMap<(u32, u32), [u32; 2]>,
    mode: u8,
    angles: HashMap<(u32, u32), f32>,
}
impl SmoothNormals {
    pub fn new(verts: &[P3], m: &EMesh) -> Self {
        Self::with_cos(verts, m, None)
    }
    pub fn with_cos(verts: &[P3], m: &EMesh, cos: Option<f32>) -> Self {
        let fnr: Vec<Vec3> = m.faces.par_iter().map(|f| newell_raw(verts, f)).collect();
        let mut adj: Vec<Vec<u32>> = vec![vec![]; verts.len()];
        for (fi, f) in m.faces.iter().enumerate() {
            for &v in &f.v {
                if let Some(a) = adj.get_mut(v as usize) {
                    a.push(fi as u32);
                }
            }
        }
        let mut hard: HashMap<u32, HashSet<u32>> = HashMap::new();
        for k in m.marks.iter().filter(|k| k.sharp) {
            hard.entry(k.a).or_default().insert(k.b);
            hard.entry(k.b).or_default().insert(k.a);
        }
        let mut around = HashMap::new();
        if !hard.is_empty() {
            for (fi, f) in m.faces.iter().enumerate() {
                let l = f.v.len();
                for i in 0..l {
                    if hard.contains_key(&f.v[i]) {
                        around.insert((fi as u32, f.v[i]), [f.v[(i + l - 1) % l], f.v[(i + 1) % l]]);
                    }
                }
            }
        }
        let mut angles = HashMap::new();
        if m.normal_mode >= 2 {
            for (fi, f) in m.faces.iter().enumerate() {
                let l = f.v.len();
                for i in 0..l {
                    let at = v3(verts[f.v[i] as usize]);
                    let (a, b) = (v3(verts[f.v[(i + l - 1) % l] as usize]) - at, v3(verts[f.v[(i + 1) % l] as usize]) - at);
                    angles.insert((fi as u32, f.v[i]), a.angle_between(b));
                }
            }
        }
        SmoothNormals { fnr, adj, cos: cos.unwrap_or(0.5), hard, around, mode: m.normal_mode, angles }
    }
    pub fn corner(&self, fi: usize, v: u32, flat: [f32; 3]) -> [f32; 3] {
        let fu = self.fnr[fi].normalize_or_zero();
        if fu == Vec3::ZERO {
            return flat;
        }
        let near = self.adj.get(v as usize).map(|a| a.as_slice()).unwrap_or(&[]);
        let reached: Option<Vec<u32>> = self.hard.get(&v).map(|walls| {
            let mut seen = vec![fi as u32];
            let mut k = 0;
            while k < seen.len() {
                if let Some(sides) = self.around.get(&(seen[k], v)) {
                    for side in sides.iter().filter(|s| !walls.contains(s)) {
                        for &g in near {
                            if !seen.contains(&g) && self.around.get(&(g, v)).is_some_and(|o| o.contains(side)) {
                                seen.push(g);
                            }
                        }
                    }
                }
                k += 1;
            }
            seen
        });
        let mut acc = Vec3::ZERO;
        for &g in reached.as_deref().unwrap_or(near) {
            let gv = self.fnr[g as usize];
            if gv.normalize_or_zero().dot(fu) > self.cos {
                let corner = || self.angles.get(&(g, v)).copied().filter(|a| a.is_finite()).unwrap_or(1.0);
                acc += match self.mode {
                    2 => gv.normalize_or_zero() * corner(),
                    3 => gv * corner(),
                    _ => gv,
                };
            }
        }
        acc.try_normalize().unwrap_or(fu).to_array()
    }
}

pub fn project_face(m: &EMesh, f: &Face, scl: P3, tw: u32, th: u32, texel: f32) -> Vec<[f32; 2]> {
    project_face_w(m, f, scl, None, tw, th, texel)
}
pub fn project_face_w(m: &EMesh, f: &Face, scl: P3, world: Option<&glam::Mat4>, tw: u32, th: u32, texel: f32) -> Vec<[f32; 2]> {
    let n = m.face_normal(f);
    let (ns, xf): (Vec3, Box<dyn Fn(P3) -> Vec3>) = match world.filter(|_| f.tx.world) {
        Some(w) => {
            let w = *w;
            (
                w.inverse().transpose().transform_vector3(n).try_normalize().unwrap_or(Vec3::Y),
                Box::new(move |p: P3| w.transform_point3(Vec3::from(p))),
            )
        }
        None => {
            let s = |i: usize| if scl[i] == 0.0 { 1.0 } else { scl[i] };
            (
                Vec3::new(n.x / s(0), n.y / s(1), n.z / s(2)).try_normalize().unwrap_or(Vec3::Y),
                Box::new(move |p: P3| Vec3::new(p[0] * scl[0], p[1] * scl[1], p[2] * scl[2])),
            )
        }
    };
    f.v.iter()
        .map(|&i| {
            let (u, v) = plane_uv(ns, &f.tx, xf(m.verts[i as usize]), texel);
            [(u + f.tx.ox) / tw as f32, (v + f.tx.oy) / th as f32]
        })
        .collect()
}
pub fn plane_uv(ns: Vec3, tx: &Tx, p: Vec3, texel: f32) -> (f32, f32) {
    let an = ns.abs();
    let (cs, sn) = (tx.rot.to_radians().cos(), tx.rot.to_radians().sin());
    let (sx, sy) = (if tx.sx == 0.0 { 1.0 } else { tx.sx }, if tx.sy == 0.0 { 1.0 } else { tx.sy });
    let (x, y, z) = (p.x, p.y, p.z);
    let (mut u, mut v) = if an.y >= an.x && an.y >= an.z {
        (x, if ns.y > 0.0 { -z } else { z })
    } else if an.x >= an.z {
        (if ns.x > 0.0 { -z } else { z }, y)
    } else {
        (if ns.z > 0.0 { x } else { -x }, y)
    };
    u = u * texel / sx;
    v = v * texel / sy;
    (u * cs - v * sn, u * sn + v * cs)
}
pub fn tx_shift(ns: Vec3, tx: &Tx, d: Vec3, texel: f32) -> (f32, f32) {
    let (a, b) = plane_uv(ns, tx, d, texel);
    let (c, e) = plane_uv(ns, tx, Vec3::ZERO, texel);
    (a - c, b - e)
}
#[cfg(test)]
pub fn project_all(m: &mut EMesh, scl: P3, tex_size: &(dyn Fn(Option<u32>) -> (u32, u32) + Sync), texel: f32) {
    let uvs: Vec<Option<Vec<[f32; 2]>>> = m
        .faces
        .par_iter()
        .map(|f| {
            if f.tx.auto {
                let (w, h) = tex_size(f.m);
                Some(project_face(m, f, scl, w, h, texel))
            } else {
                None
            }
        })
        .collect();
    for (f, u) in m.faces.iter_mut().zip(uvs) {
        if let Some(u) = u {
            f.uv = u;
        }
    }
}

fn quad_mesh(verts: Vec<P3>, quads: Vec<Vec<u32>>) -> EMesh {
    EMesh { verts, faces: quads.into_iter().map(|q| Face::new(q, None)).collect(), ..Default::default() }
}
fn all_faces(m: &EMesh) -> Vec<usize> {
    (0..m.faces.len()).collect()
}

pub fn make_box(w: f32, h: f32, d: f32) -> EMesh {
    let (x, y, z) = (w / 2.0, h / 2.0, d / 2.0);
    let verts = vec![[-x, -y, -z], [x, -y, -z], [x, y, -z], [-x, y, -z], [-x, -y, z], [x, -y, z], [x, y, z], [-x, y, z]];
    quad_mesh(verts, vec![vec![4, 5, 6, 7], vec![1, 0, 3, 2], vec![5, 1, 2, 6], vec![0, 4, 7, 3], vec![3, 7, 6, 2], vec![0, 1, 5, 4]])
}
pub fn make_room(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box(w, h, d);
    let a = all_faces(&m);
    flip_faces(&mut m, &a);
    m
}
pub fn make_shell(w: f32, h: f32, d: f32, t: f32, roof: bool) -> EMesh {
    let t = t.min(w.min(h).min(d) * 0.3).max(0.01);
    let mut m = make_box(w, h, d);
    if roof {
        let inner = make_box(w - 2.0 * t, h - 2.0 * t, d - 2.0 * t);
        append_mesh(&mut m, &inner, &|p| p, true);
        return m;
    }
    let ih = h - t + 0.5;
    let inner = make_box(w - 2.0 * t, ih, d - 2.0 * t);
    let dy = -h * 0.5 + t + ih * 0.5;
    let o = m.clone();
    let cut = Mat4::from_translation(Vec3::new(0.0, dy, 0.0));
    let mut c = EMesh::default();
    append_mesh(&mut c, &inner, &|p| p, false);
    super::csg::boolean(&o, &c, cut, super::csg::BoolOp::Subtract).unwrap_or_else(|_| make_box(w, h, d))
}
pub fn make_plane(w: f32, d: f32, sx: u32, sz: u32) -> EMesh {
    let mut verts = vec![];
    let mut faces = vec![];
    for j in 0..=sz {
        for i in 0..=sx {
            verts.push([(i as f32 / sx as f32 - 0.5) * w, 0.0, (j as f32 / sz as f32 - 0.5) * d]);
        }
    }
    for j in 0..sz {
        for i in 0..sx {
            let a = j * (sx + 1) + i;
            let (b, c, e) = (a + 1, a + sx + 2, a + sx + 1);
            faces.push(vec![a, e, c, b]);
        }
    }
    quad_mesh(verts, faces)
}
pub fn make_cylinder(r: f32, h: f32, seg: u32, cap_top: bool, cap_bot: bool, r_top: Option<f32>) -> EMesh {
    let rt = r_top.unwrap_or(r);
    let mut verts = vec![];
    let mut faces = vec![];
    for i in 0..seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        verts.push([a.cos() * r, -h / 2.0, a.sin() * r]);
    }
    for i in 0..seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        verts.push([a.cos() * rt, h / 2.0, a.sin() * rt]);
    }
    for i in 0..seg {
        let j = (i + 1) % seg;
        faces.push(vec![i, seg + i, seg + j, j]);
    }
    if cap_top {
        faces.push((0..seg).map(|i| seg + i).rev().collect());
    }
    if cap_bot {
        faces.push((0..seg).collect());
    }
    let mut m = quad_mesh(verts, faces);
    let (c, n) = {
        let f0 = &m.faces[0];
        (m.face_center(f0), m.face_normal(f0))
    };
    if c.x * n.x + c.z * n.z < 0.0 {
        let a = all_faces(&m);
        flip_faces(&mut m, &a);
    }
    m
}
pub fn make_cone(r: f32, h: f32, seg: u32) -> EMesh {
    let mut m = make_cylinder(r, h, seg, false, true, Some(0.0001));
    merge_verts(&mut m, 0.001, None);
    m
}
pub fn make_sphere(r: f32, seg: u32, rings: u32) -> EMesh {
    let mut verts = vec![[0.0, r, 0.0]];
    let mut faces: Vec<Vec<u32>> = vec![];
    for j in 1..rings {
        let p = j as f32 / rings as f32 * std::f32::consts::PI;
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            verts.push([a.cos() * p.sin() * r, p.cos() * r, a.sin() * p.sin() * r]);
        }
    }
    verts.push([0.0, -r, 0.0]);
    let ring = |j: u32| 1 + (j - 1) * seg;
    for i in 0..seg {
        faces.push(vec![0, ring(1) + (i + 1) % seg, ring(1) + i]);
    }
    for j in 1..rings.saturating_sub(1) {
        for i in 0..seg {
            let i2 = (i + 1) % seg;
            faces.push(vec![ring(j) + i, ring(j) + i2, ring(j + 1) + i2, ring(j + 1) + i]);
        }
    }
    let last = verts.len() as u32 - 1;
    for i in 0..seg {
        faces.push(vec![last, ring(rings - 1) + i, ring(rings - 1) + (i + 1) % seg]);
    }
    let mut m = quad_mesh(verts, faces);
    let (c, n) = {
        let f = &m.faces[m.faces.len() / 2];
        (m.face_center(f), m.face_normal(f))
    };
    if c.dot(n) < 0.0 {
        let a = all_faces(&m);
        flip_faces(&mut m, &a);
    }
    m
}
pub fn make_wedge(w: f32, h: f32, d: f32) -> EMesh {
    let (x, z) = (w / 2.0, d / 2.0);
    let verts = vec![[-x, 0.0, -z], [x, 0.0, -z], [x, h, -z], [-x, h, -z], [-x, 0.0, z], [x, 0.0, z]];
    quad_mesh(verts, vec![vec![1, 0, 3, 2], vec![0, 1, 5, 4], vec![4, 5, 2, 3], vec![5, 1, 2], vec![0, 4, 3]])
}
pub fn make_stairs(w: f32, h: f32, d: f32, steps: u32) -> EMesh {
    let mut verts: Vec<P3> = vec![];
    let mut faces: Vec<Vec<u32>> = vec![];
    let (sh, sd, x) = (h / steps as f32, d / steps as f32, w / 2.0);
    let mut p = |a: f32, b: f32, c: f32| -> u32 {
        verts.push([a, b, c]);
        verts.len() as u32 - 1
    };
    for i in 0..steps {
        let z0 = -d / 2.0 + i as f32 * sd;
        let z1 = z0 + sd;
        let y1 = (i + 1) as f32 * sh;
        let (a, b, c, e) = (p(-x, y1, z0), p(x, y1, z0), p(x, y1, z1), p(-x, y1, z1));
        faces.push(vec![a, e, c, b]);
        let (r0, r1, r2, r3) = (p(-x, i as f32 * sh, z0), p(x, i as f32 * sh, z0), p(x, y1, z0), p(-x, y1, z0));
        faces.push(vec![r1, r0, r3, r2]);
        let (l0, l1, l2, l3) = (p(-x, 0.0, z0), p(-x, 0.0, z1), p(-x, y1, z1), p(-x, y1, z0));
        faces.push(vec![l0, l1, l2, l3]);
        let (s0, s1, s2, s3) = (p(x, 0.0, z0), p(x, 0.0, z1), p(x, y1, z1), p(x, y1, z0));
        faces.push(vec![s1, s0, s3, s2]);
    }
    let bl = vec![p(-x, 0.0, -d / 2.0), p(x, 0.0, -d / 2.0), p(x, 0.0, d / 2.0), p(-x, 0.0, d / 2.0)];
    faces.push(bl);
    let bk = vec![p(-x, 0.0, d / 2.0), p(x, 0.0, d / 2.0), p(x, h, d / 2.0), p(-x, h, d / 2.0)];
    faces.push(bk);
    let mut m = quad_mesh(verts, faces);
    merge_verts(&mut m, 0.0001, None);
    let probe = Vec3::new(0.0, h * 0.25, 0.0);
    for fi in 0..m.faces.len() {
        let (n, c) = {
            let f = &m.faces[fi];
            (m.face_normal(f), m.face_center(f))
        };
        let step_idx: i32 = if fi < (steps * 4) as usize { (fi / 4) as i32 } else { -1 };
        let rf = if step_idx >= 0 { Vec3::new(0.0, step_idx as f32 * sh / 2.0, -d / 2.0 + step_idx as f32 * sd + sd / 2.0) } else { probe };
        let outward = (c - rf).dot(n);
        if fi % 4 == 0 && step_idx >= 0 {
            if n.y < 0.0 {
                flip_faces(&mut m, &[fi]);
            }
        } else if outward < 0.0 {
            flip_faces(&mut m, &[fi]);
        }
    }
    m
}
pub fn make_arch(w: f32, h: f32, d: f32, seg: u32) -> EMesh {
    let x = w / 2.0;
    let rr = (w * 0.3).min(h * 0.4);
    let cy = h * 0.55 - rr;
    let z = d / 2.0;
    let mut verts: Vec<P3> = vec![];
    let mut faces: Vec<Vec<u32>> = vec![];
    let arc: Vec<(f32, f32)> = (0..=seg)
        .map(|i| {
            let a = std::f32::consts::PI - i as f32 / seg as f32 * std::f32::consts::PI;
            (a.cos() * rr, cy + a.sin() * rr)
        })
        .collect();
    fn p(a: f32, b: f32, c: f32, verts: &mut Vec<P3>) -> u32 {
        verts.push([a, b, c]);
        verts.len() as u32 - 1
    }
    let mut ais: Vec<Vec<u32>> = vec![];
    for side in [1.0f32, -1.0] {
        let zz = side * z;
        let base = [p(-x, 0.0, zz, &mut verts), p(-rr, 0.0, zz, &mut verts), p(rr, 0.0, zz, &mut verts), p(x, 0.0, zz, &mut verts)];
        let _top = [p(-x, h, zz, &mut verts), p(x, h, zz, &mut verts)];
        let ai: Vec<u32> = arc.iter().map(|q| p(q.0, q.1, zz, &mut verts)).collect();
        let quad = |a: u32, b: u32, c: u32, e: u32, faces: &mut Vec<Vec<u32>>| {
            faces.push(if side > 0.0 { vec![a, b, c, e] } else { vec![e, c, b, a] })
        };
        let e0 = p(-x, cy, zz, &mut verts);
        quad(base[0], base[1], ai[0], e0, &mut faces);
        let e1 = p(x, cy, zz, &mut verts);
        quad(base[2], base[3], e1, ai[seg as usize], &mut faces);
        for i in 0..seg as usize {
            let (a0, a1) = (ai[i], ai[i + 1]);
            let t0 = p(arc[i].0, h, zz, &mut verts);
            let t1 = p(arc[i + 1].0, h, zz, &mut verts);
            quad(a0, a1, t1, t0, &mut faces);
        }
        let (c0, t0, t1) = (p(-x, cy, zz, &mut verts), p(-rr, h, zz, &mut verts), p(-x, h, zz, &mut verts));
        quad(c0, ai[0], t0, t1, &mut faces);
        let (c1, t2, t3) = (p(x, cy, zz, &mut verts), p(x, h, zz, &mut verts), p(rr, h, zz, &mut verts));
        quad(ai[seg as usize], c1, t2, t3, &mut faces);
        ais.push(ai);
    }
    let mut m = quad_mesh(verts, faces);
    for fi in 0..m.faces.len() {
        let (n, c) = {
            let f = &m.faces[fi];
            (m.face_normal(f), m.face_center(f))
        };
        if n.z * c.z < 0.0 {
            flip_faces(&mut m, &[fi]);
        }
    }
    let (fr, bk) = (ais[0].clone(), ais[1].clone());
    for i in 0..seg as usize {
        m.faces.push(Face::new(vec![fr[i], bk[i], bk[i + 1], fr[i + 1]], None));
        let fi = m.faces.len() - 1;
        let (n, c) = {
            let f = &m.faces[fi];
            (m.face_normal(f), m.face_center(f))
        };
        if n.dot(Vec3::new(0.0, cy, 0.0) - c) < 0.0 {
            flip_faces(&mut m, &[fi]);
        }
    }
    m
}
fn orient(m: &mut EMesh, fis: &[usize], test: &dyn Fn(Vec3, Vec3) -> bool) {
    for &fi in fis {
        let (n, c) = {
            let f = &m.faces[fi];
            (m.face_normal(f), m.face_center(f))
        };
        if !test(n, c) {
            flip_faces(m, &[fi]);
        }
    }
}
pub fn make_pyramid(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_cylinder(0.5, h, 4, false, true, Some(0.0001));
    merge_verts(&mut m, 0.001, None);
    let a = std::f32::consts::FRAC_PI_4;
    for p in m.verts.iter_mut() {
        let x = p[0] * a.cos() - p[2] * a.sin();
        let z = p[0] * a.sin() + p[2] * a.cos();
        *p = [x * std::f32::consts::SQRT_2 * w, p[1], z * std::f32::consts::SQRT_2 * d];
    }
    m
}
pub fn make_dome(r: f32, seg: u32, rings: u32) -> EMesh {
    let mut m = make_sphere(r, seg, rings);
    let del: HashSet<u32> = m.verts.iter().enumerate().filter(|(_, p)| p[1] < -1e-6).map(|(i, _)| i as u32).collect();
    delete_verts(&mut m, &del);
    let mut ring: Vec<(usize, f32)> =
        m.verts.iter().enumerate().filter(|(_, p)| p[1].abs() < 1e-6).map(|(i, p)| (i, p[2].atan2(p[0]))).collect();
    ring.sort_by(|a, b| a.1.total_cmp(&b.1));
    if ring.len() >= 3 {
        let fi = make_face(&mut m, ring.iter().map(|r| r.0 as u32).collect(), None);
        if fi >= 0 {
            orient(&mut m, &[fi as usize], &|n, _| n.y < 0.0);
        }
    }
    m
}
pub fn make_tube(ro: f32, ri: f32, h: f32, seg: u32) -> EMesh {
    let mut verts: Vec<P3> = vec![];
    for (r, y) in [(ro, -h / 2.0), (ro, h / 2.0), (ri, -h / 2.0), (ri, h / 2.0)] {
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            verts.push([a.cos() * r, y, a.sin() * r]);
        }
    }
    let (ob, ot, ib, it) = (0, seg, 2 * seg, 3 * seg);
    let mut faces = vec![];
    for i in 0..seg {
        let j = (i + 1) % seg;
        faces.push(vec![ob + i, ot + i, ot + j, ob + j]);
        faces.push(vec![ib + j, it + j, it + i, ib + i]);
        faces.push(vec![ot + i, ot + j, it + j, it + i]);
        faces.push(vec![ob + i, ib + i, ib + j, ob + j]);
    }
    let mut m = quad_mesh(verts, faces);
    for fi in 0..m.faces.len() {
        let (n, c) = {
            let f = &m.faces[fi];
            (m.face_normal(f), m.face_center(f))
        };
        let k = fi % 4;
        let ok = match k {
            0 => n.x * c.x + n.z * c.z > 0.0,
            1 => n.x * c.x + n.z * c.z < 0.0,
            2 => n.y > 0.0,
            _ => n.y < 0.0,
        };
        if !ok {
            flip_faces(&mut m, &[fi]);
        }
    }
    m
}
pub fn make_tunnel(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_room(w, h, d);
    let s: HashSet<usize> = [0, 1].into();
    delete_faces(&mut m, &s);
    m
}
pub fn make_torus(rr: f32, r: f32, seg: u32, sides: u32) -> EMesh {
    let mut verts = vec![];
    let mut faces = vec![];
    for i in 0..seg {
        for j in 0..sides {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let b = j as f32 / sides as f32 * std::f32::consts::TAU;
            verts.push([(rr + r * b.cos()) * a.cos(), r * b.sin(), (rr + r * b.cos()) * a.sin()]);
        }
    }
    for i in 0..seg {
        for j in 0..sides {
            let (i2, j2) = ((i + 1) % seg, (j + 1) % sides);
            faces.push(vec![i * sides + j, i * sides + j2, i2 * sides + j2, i2 * sides + j]);
        }
    }
    let mut m = quad_mesh(verts, faces);
    let a = all_faces(&m);
    orient(&mut m, &a, &|n, c| {
        let l = (c.x.hypot(c.z)).max(1e-6);
        let cc = Vec3::new(c.x / l * rr, 0.0, c.z / l * rr);
        n.dot(c - cc) > 0.0
    });
    m
}
pub fn make_window_wall(w: f32, h: f32, t: f32, ww: f32, wh: f32, sill: f32) -> EMesh {
    let mut m = EMesh::default();
    let (y0, y1) = (sill, sill + wh);
    let mut put =
        |sx: f32, sy: f32, sz: f32, px: f32, py: f32| append_mesh(&mut m, &make_box(sx, sy, sz), &|p| [p[0] + px, p[1] + py, p[2]], false);
    put((w - ww) / 2.0, h, t, -(ww / 2.0 + (w - ww) / 4.0), h / 2.0);
    put((w - ww) / 2.0, h, t, ww / 2.0 + (w - ww) / 4.0, h / 2.0);
    put(ww, y0, t, 0.0, y0 / 2.0);
    put(ww, h - y1, t, 0.0, y1 + (h - y1) / 2.0);
    for p in m.verts.iter_mut() {
        p[1] -= h / 2.0;
    }
    merge_verts(&mut m, 0.0001, None);
    m
}
pub fn make_rock(r: f32, seed: u64) -> EMesh {
    let mut m = make_sphere(r, 7, 5);
    let mut s = seed;
    let mut rnd = || {
        s = (s * 16807) % 2147483647;
        s as f32 / 2147483647.0
    };
    for p in m.verts.iter_mut() {
        let k = 0.75 + rnd() * 0.5;
        *p = [p[0] * k, (p[1] * k).max(-r * 0.45), p[2] * k];
    }
    m
}
pub fn make_tree() -> EMesh {
    let mut m = make_cylinder(0.18, 1.6, 6, true, true, None);
    for p in m.verts.iter_mut() {
        p[1] += 0.8;
    }
    append_mesh(&mut m, &make_cone(0.9, 1.6, 7), &|p| [p[0], p[1] + 2.2, p[2]], false);
    append_mesh(&mut m, &make_cone(0.65, 1.3, 7), &|p| [p[0], p[1] + 3.0, p[2]], false);
    m
}
fn card(m: &mut EMesh, w: f32, h: f32, yaw: f32, tilt: f32, tg: u8) {
    let (c, s, b) = (yaw.cos(), yaw.sin(), m.verts.len() as u32);
    for (x, y) in [(-w / 2.0, 0.0), (w / 2.0, 0.0), (w / 2.0, h), (-w / 2.0, h)] {
        let z = tilt.sin() * y;
        let yy = tilt.cos() * y;
        m.verts.push([x * c + z * s, yy, -x * s + z * c]);
    }
    let mut f = Face::new(vec![b, b + 1, b + 2, b + 3], None);
    f.uv = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    f.tx.auto = false;
    f.tag = tg;
    m.faces.push(f);
}
pub fn make_grass_tuft(w: f32, h: f32) -> EMesh {
    let mut m = EMesh::default();
    for i in 0..3 {
        card(&mut m, w, h, i as f32 * std::f32::consts::PI / 3.0, 0.0, tag::GRASS);
    }
    m
}
pub fn make_grass_patch() -> EMesh {
    let mut m = EMesh::default();
    let o = [(-0.8, -0.5), (0.7, -0.7), (0.0, 0.1), (-0.6, 0.8), (0.8, 0.6)];
    for (i, (x, z)) in o.iter().enumerate() {
        append_mesh(
            &mut m,
            &make_grass_tuft(1.1 + (i % 2) as f32 * 0.3, 0.8 + (i % 3) as f32 * 0.2),
            &|p| [p[0] + x, p[1], p[2] + z],
            false,
        );
    }
    m
}
pub fn make_fern() -> EMesh {
    let mut m = EMesh::default();
    for i in 0..5 {
        card(&mut m, 1.2, 1.0, i as f32 * std::f32::consts::TAU / 5.0, 0.65, tag::FERN);
    }
    m
}
pub fn make_flowers() -> EMesh {
    let mut m = EMesh::default();
    card(&mut m, 1.0, 1.0, 0.0, 0.0, tag::FLOWERS);
    card(&mut m, 1.0, 1.0, std::f32::consts::FRAC_PI_2, 0.0, tag::FLOWERS);
    m
}
pub fn make_vine_card() -> EMesh {
    let mut m = EMesh::default();
    card(&mut m, 1.4, 2.6, 0.0, 0.0, tag::VINE);
    m
}
pub fn make_bush() -> EMesh {
    let mut m = make_sphere(0.8, 7, 5);
    for p in m.verts.iter_mut() {
        p[1] = p[1] * 0.85 + 0.65;
    }
    for f in &mut m.faces {
        f.tag = tag::LEAVES;
    }
    m
}
pub fn make_leafy_tree() -> EMesh {
    let mut m = make_cylinder(0.2, 2.2, 6, true, true, None);
    for p in m.verts.iter_mut() {
        p[1] += 1.1;
    }
    for f in &mut m.faces {
        f.tag = tag::BARK;
    }
    for (r, y, x, z) in [(1.3, 3.0, 0.0, 0.0), (0.9, 3.7, 0.5, 0.2), (0.8, 2.9, -0.7, -0.3)] {
        let mut b = make_sphere(r, 7, 5);
        for f in &mut b.faces {
            f.tag = tag::LEAVES;
        }
        append_mesh(&mut m, &b, &|p| [p[0] + x, p[1] + y, p[2] + z], false);
    }
    m
}
pub fn make_box_segs(w: f32, h: f32, d: f32, sx: u32, sy: u32, sz: u32) -> EMesh {
    let mut m = EMesh::default();
    let (x, y, z) = (w / 2.0, h / 2.0, d / 2.0);
    let mut grid = |o: P3, u: P3, v: P3, nu: u32, nv: u32| {
        let b = m.verts.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let (fi, fj) = (i as f32 / nu as f32, j as f32 / nv as f32);
                m.verts.push([o[0] + u[0] * fi + v[0] * fj, o[1] + u[1] * fi + v[1] * fj, o[2] + u[2] * fi + v[2] * fj]);
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let a = b + j * (nu + 1) + i;
                m.faces.push(Face::new(vec![a, a + 1, a + nu + 2, a + nu + 1], None));
            }
        }
    };
    grid([-x, -y, z], [w, 0.0, 0.0], [0.0, h, 0.0], sx, sy);
    grid([x, -y, -z], [-w, 0.0, 0.0], [0.0, h, 0.0], sx, sy);
    grid([x, -y, z], [0.0, 0.0, -d], [0.0, h, 0.0], sz, sy);
    grid([-x, -y, -z], [0.0, 0.0, d], [0.0, h, 0.0], sz, sy);
    grid([-x, y, z], [w, 0.0, 0.0], [0.0, 0.0, -d], sx, sz);
    grid([-x, -y, -z], [w, 0.0, 0.0], [0.0, 0.0, d], sx, sz);
    merge_verts(&mut m, 1e-5, None);
    m
}
fn spherify(m: &mut EMesh, w: f32, h: f32, d: f32, k: f32) {
    for p in m.verts.iter_mut() {
        let q = Vec3::new(p[0] / (w / 2.0), p[1] / (h / 2.0), p[2] / (d / 2.0));
        let l = q.length().max(1e-6);
        let mx = q.abs().max_element();
        let s = 1.0 + (mx / l - 1.0) * k;
        *p = [q.x * s * w / 2.0, q.y * s * h / 2.0, q.z * s * d / 2.0];
    }
}
fn shift_mesh(mut m: EMesh, o: P3) -> EMesh {
    for p in m.verts.iter_mut() {
        *p = [p[0] + o[0], p[1] + o[1], p[2] + o[2]];
    }
    m
}
pub fn make_head(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 4, 5, 4);
    spherify(&mut m, w, h, d, 0.55);
    for p in m.verts.iter_mut() {
        let [x, y, z] = *p;
        let t = ((-y - h * 0.05) / (h * 0.45)).max(0.0);
        let k = 1.0 - 0.3 * t * t;
        let (mut nz, nx) = (z * k, x * k);
        if z > d * 0.28 && x.abs() < w * 0.13 && y > -h * 0.12 && y < h * 0.12 {
            nz += d * 0.14 * (1.0 - x.abs() / (w * 0.13));
        }
        if z > d * 0.3 && y < -h * 0.3 && x.abs() < w * 0.12 {
            nz += d * 0.04;
        }
        *p = [nx, y, nz];
    }
    m
}
pub fn make_torso(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 3, 4, 2);
    spherify(&mut m, w, h, d, 0.2);
    for p in m.verts.iter_mut() {
        let t = (p[1] + h / 2.0) / h;
        let k = 0.78 + 0.22 * t;
        *p = [p[0] * k, p[1], p[2] * (0.85 + 0.15 * t)];
    }
    m
}
pub fn make_hips(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 3, 1, 2);
    spherify(&mut m, w, h, d, 0.25);
    m
}
pub fn make_limb(w: f32, len: f32, taper: f32) -> EMesh {
    let mut m = make_box_segs(w, len, w, 1, 2, 1);
    spherify(&mut m, w, len, w, 0.3);
    for p in m.verts.iter_mut() {
        let t = (len / 2.0 - p[1]) / len;
        let k = 1.0 - (1.0 - taper) * t;
        *p = [p[0] * k, p[1], p[2] * k];
    }
    m
}
pub fn make_hand(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 1, 2, 1);
    spherify(&mut m, w, h, d, 0.15);
    for p in m.verts.iter_mut() {
        let t = (-p[1] / (h / 2.0)).max(0.0);
        *p = [p[0] * (1.0 - 0.15 * t), p[1], p[2] * (1.0 - 0.25 * t)];
    }
    let th = shift_mesh(make_box_segs(w * 0.28, h * 0.5, d * 0.7, 1, 1, 1), [w * 0.62, h * 0.05, d * 0.1]);
    append_mesh(&mut m, &th, &|p| p, false);
    m
}
pub fn make_foot(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 1, 1, 2);
    for p in m.verts.iter_mut() {
        let t = (p[2] / (d / 2.0)).max(0.0);
        *p = [p[0] * (1.0 - 0.25 * t), if p[1] > 0.0 { p[1] - h * 0.25 * t } else { p[1] }, p[2]];
    }
    m
}
pub fn make_eye(r: f32) -> EMesh {
    make_sphere(r, 6, 4)
}
pub fn make_ear(w: f32, h: f32, d: f32) -> EMesh {
    let mut m = make_box_segs(w, h, d, 1, 2, 1);
    for p in m.verts.iter_mut() {
        p[2] *= if p[1] > 0.0 { 1.0 } else { 0.7 };
    }
    m
}
pub fn make_hair_cap(r: f32) -> EMesh {
    let mut m = make_dome(r, 8, 4);
    for p in m.verts.iter_mut() {
        *p = [p[0], p[1] * 0.9, p[2] * 1.05];
    }
    m
}

pub struct HumanoidPart {
    pub name: String,
    pub parent: Option<String>,
    pub pos: P3,
    pub mesh: EMesh,
}
pub fn humanoid_spec(scale: f32) -> Vec<HumanoidPart> {
    let mut parts: Vec<HumanoidPart> = vec![];
    let up = |m: EMesh, y: f32| shift_mesh(m, [0.0, y, 0.0]);
    let mut add = |name: &str, parent: Option<&str>, pos: P3, mesh: EMesh| {
        parts.push(HumanoidPart { name: name.into(), parent: parent.map(|s| s.into()), pos, mesh })
    };
    add("Pelvis", None, [0.0, 0.92, 0.0], make_hips(0.36, 0.2, 0.22));
    add("Torso", Some("Pelvis"), [0.0, 0.1, 0.0], up(make_torso(0.46, 0.56, 0.26), 0.28));
    add("Head", Some("Torso"), [0.0, 0.58, 0.0], up(make_head(0.25, 0.28, 0.27), 0.15));
    add("Eye_L", Some("Head"), [-0.055, 0.17, 0.12], make_eye(0.022));
    add("Eye_R", Some("Head"), [0.055, 0.17, 0.12], make_eye(0.022));
    for (s, sx) in [("L", -1.0f32), ("R", 1.0)] {
        let n = |b: &str| format!("{b}_{s}");
        add(&n("UpperArm"), Some("Torso"), [sx * 0.29, 0.5, 0.0], up(make_limb(0.1, 0.28, 0.82), -0.14));
        add(&n("LowerArm"), Some(&n("UpperArm")), [0.0, -0.28, 0.0], up(make_limb(0.085, 0.26, 0.85), -0.13));
        add(&n("Hand"), Some(&n("LowerArm")), [0.0, -0.26, 0.0], up(make_hand(0.085, 0.11, 0.045), -0.055));
        add(&n("UpperLeg"), Some("Pelvis"), [sx * 0.1, -0.08, 0.0], up(make_limb(0.14, 0.44, 0.82), -0.22));
        add(&n("LowerLeg"), Some(&n("UpperLeg")), [0.0, -0.44, 0.0], up(make_limb(0.11, 0.4, 0.8), -0.2));
        add(&n("Foot"), Some(&n("LowerLeg")), [0.0, -0.4, 0.0], shift_mesh(make_foot(0.1, 0.07, 0.24), [0.0, -0.035, 0.06]));
    }
    if scale != 1.0 {
        for p in &mut parts {
            p.pos = [p.pos[0] * scale, p.pos[1] * scale, p.pos[2] * scale];
            for v in p.mesh.verts.iter_mut() {
                *v = [v[0] * scale, v[1] * scale, v[2] * scale];
            }
        }
    }
    parts
}
pub fn make_humanoid_joined() -> EMesh {
    let spec = humanoid_spec(1.0);
    let by: HashMap<&str, &HumanoidPart> = spec.iter().map(|p| (p.name.as_str(), p)).collect();
    let mut m = EMesh::default();
    for p in &spec {
        let (mut o, mut c) = ([0.0f32; 3], Some(p));
        while let Some(q) = c {
            o = [o[0] + q.pos[0], o[1] + q.pos[1], o[2] + q.pos[2]];
            c = q.parent.as_deref().and_then(|n| by.get(n).copied());
        }
        append_mesh(&mut m, &p.mesh, &|v| [v[0] + o[0], v[1] + o[1], v[2] + o[2]], false);
    }
    m
}

pub struct Prim {
    pub key: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub group: &'static str,
    pub compound: bool,
}
const fn pr(key: &'static str, label: &'static str, short: &'static str, group: &'static str) -> Prim {
    Prim { key, label, short, group, compound: false }
}
pub const PRIMS: &[Prim] = &[
    pr("box", "Box", "Box", ""),
    pr("room", "Room (hollow)", "Room", ""),
    pr("plane", "Floor plane", "Floor", ""),
    pr("cylinder", "Cylinder", "Cylinder", ""),
    pr("prism", "Prism (tri)", "Prism", ""),
    pr("cone", "Cone", "Cone", ""),
    pr("sphere", "Sphere", "Sphere", ""),
    pr("wedge", "Ramp / wedge", "Ramp", ""),
    pr("stairs", "Stairs", "Stairs", ""),
    pr("arch", "Doorway wall", "Doorway", ""),
    pr("window", "Window wall", "Window", ""),
    pr("wall", "Wall", "Wall", ""),
    pr("platform", "Platform", "Platform", ""),
    pr("pillar", "Pillar", "Pillar", ""),
    pr("tube", "Pipe / tube", "Pipe", ""),
    pr("tunnel", "Tunnel (open ends)", "Tunnel", ""),
    pr("pyramid", "Pyramid", "Pyramid", ""),
    pr("dome", "Dome", "Dome", ""),
    pr("torus", "Ring / torus", "Torus", ""),
    pr("rock", "Rock", "Rock", ""),
    pr("tree", "Tree (low-poly)", "Pine", ""),
    pr("grass", "Grass tuft", "Grass", "foliage"),
    pr("grasspatch", "Grass patch", "Patch", "foliage"),
    pr("fern", "Fern", "Fern", "foliage"),
    pr("flowers", "Flowers", "Flowers", "foliage"),
    pr("bush", "Bush", "Bush", "foliage"),
    pr("leafytree", "Leafy tree", "Leafy", "foliage"),
    pr("vine", "Hanging vines", "Vines", "foliage"),
    pr("head", "Head", "Head", "character"),
    pr("torso", "Torso", "Torso", "character"),
    pr("hips", "Hips", "Hips", "character"),
    pr("limb", "Arm / leg segment", "Limb", "character"),
    pr("hand", "Hand", "Hand", "character"),
    pr("foot", "Foot", "Foot", "character"),
    pr("ear", "Ear", "Ear", "character"),
    pr("eye", "Eye", "Eye", "character"),
    pr("hair", "Hair cap", "Hair", "character"),
    Prim { key: "humanoid", label: "Humanoid (posable)", short: "Humanoid", group: "character", compound: true },
];
pub fn make_prim(key: &str) -> Option<EMesh> {
    Some(match key {
        "box" => make_box(2.0, 2.0, 2.0),
        "room" => make_room(6.0, 3.0, 6.0),
        "plane" => make_plane(4.0, 4.0, 4, 4),
        "cylinder" => make_cylinder(1.0, 2.0, 8, true, true, None),
        "prism" => make_cylinder(1.0, 2.0, 3, true, true, None),
        "cone" => make_cone(1.0, 2.0, 8),
        "sphere" => make_sphere(1.0, 8, 6),
        "wedge" => make_wedge(2.0, 1.0, 3.0),
        "stairs" => make_stairs(2.0, 1.5, 3.0, 6),
        "arch" => make_arch(4.0, 3.2, 0.5, 6),
        "window" => make_window_wall(4.0, 3.0, 0.4, 1.4, 1.2, 1.0),
        "wall" => make_box(4.0, 3.0, 0.25),
        "platform" => make_box(4.0, 0.4, 4.0),
        "pillar" => make_cylinder(0.35, 4.0, 8, true, true, None),
        "tube" => make_tube(1.0, 0.65, 2.0, 8),
        "tunnel" => make_tunnel(4.0, 3.0, 8.0),
        "pyramid" => make_pyramid(2.0, 2.0, 2.0),
        "dome" => make_dome(1.5, 10, 6),
        "torus" => make_torus(1.0, 0.3, 10, 6),
        "rock" => make_rock(0.8, 7),
        "tree" => make_tree(),
        "grass" => make_grass_tuft(1.2, 0.9),
        "grasspatch" => make_grass_patch(),
        "fern" => make_fern(),
        "flowers" => make_flowers(),
        "bush" => make_bush(),
        "leafytree" => make_leafy_tree(),
        "vine" => make_vine_card(),
        "head" => make_head(0.28, 0.32, 0.3),
        "torso" => make_torso(0.5, 0.6, 0.28),
        "hips" => make_hips(0.38, 0.2, 0.24),
        "limb" => make_limb(0.14, 0.5, 0.82),
        "hand" => make_hand(0.12, 0.14, 0.06),
        "foot" => make_foot(0.12, 0.08, 0.28),
        "ear" => make_ear(0.03, 0.09, 0.06),
        "eye" => make_eye(0.04),
        "hair" => make_hair_cap(0.17),
        "humanoid" => make_humanoid_joined(),
        _ => return None,
    })
}

pub fn flip_faces(m: &mut EMesh, fis: &[usize]) {
    for &fi in fis {
        let f = &mut m.faces[fi];
        f.v.reverse();
        f.uv.reverse();
        if let Some(c) = &mut f.c {
            c.reverse();
        }
    }
}
pub fn compact(m: &mut EMesh) -> Vec<u32> {
    let mut used = vec![false; m.verts.len()];
    for f in &m.faces {
        for &i in &f.v {
            used[i as usize] = true;
        }
    }
    for w in &m.wires {
        for &i in w {
            if let Some(u) = used.get_mut(i as usize) {
                *u = true;
            }
        }
    }
    let mut map = vec![u32::MAX; m.verts.len()];
    let mut nv = Vec::with_capacity(m.verts.len());
    for (i, p) in m.verts.iter().enumerate() {
        if used[i] {
            map[i] = nv.len() as u32;
            nv.push(*p);
        }
    }
    m.faces.par_iter_mut().for_each(|f| {
        for i in f.v.iter_mut() {
            *i = map[*i as usize];
        }
    });
    m.verts = nv;
    remap_seams(&mut m.seams, &map);
    remap_wires(&mut m.wires, &map);
    remap_marks(&mut m.marks, &map);
    for g in &mut m.groups {
        g.remap(&map);
    }
    map
}
fn remap_marks(marks: &mut Vec<Mark>, map: &[u32]) {
    let mut kept: Vec<Mark> = marks
        .iter()
        .filter_map(|m| {
            let (a, b) = (*map.get(m.a as usize)?, *map.get(m.b as usize)?);
            (a != u32::MAX && b != u32::MAX && a != b).then(|| Mark { a: a.min(b), b: a.max(b), ..*m })
        })
        .collect();
    kept.sort_by_key(|m| (m.a, m.b));
    kept.dedup_by_key(|m| (m.a, m.b));
    *marks = kept;
}
fn remap_wires(wires: &mut Vec<[u32; 2]>, map: &[u32]) {
    *wires = wires
        .iter()
        .filter_map(|w| {
            let (a, b) = (*map.get(w[0] as usize)?, *map.get(w[1] as usize)?);
            (a != u32::MAX && b != u32::MAX).then(|| [a.min(b), a.max(b)])
        })
        .collect();
    wires.sort_unstable();
    wires.dedup();
}
pub fn tidy_wires(m: &mut EMesh) {
    if m.wires.is_empty() {
        return;
    }
    let n = m.verts.len() as u32;
    let faced: HashSet<Edge> = m
        .faces
        .iter()
        .flat_map(|f| {
            let l = f.v.len();
            (0..l).map(move |k| edge_key(f.v[k], f.v[(k + 1) % l]))
        })
        .collect();
    let mut joined: HashSet<u32> = m.faces.iter().flat_map(|f| f.v.iter().copied()).collect();
    for w in &m.wires {
        if w[0] != w[1] {
            joined.extend(w.iter().copied());
        }
    }
    for w in &mut m.wires {
        if w[0] > w[1] {
            w.swap(0, 1);
        }
    }
    m.wires.retain(|w| w[1] < n && if w[0] == w[1] { !joined.contains(&w[0]) } else { !faced.contains(&(w[0], w[1])) });
    m.wires.sort_unstable();
    m.wires.dedup();
}
fn remap_seams(seams: &mut Vec<[u32; 2]>, map: &[u32]) {
    *seams = seams
        .iter()
        .filter_map(|s| {
            let (a, b) = (*map.get(s[0] as usize)?, *map.get(s[1] as usize)?);
            (a != u32::MAX && b != u32::MAX && a != b).then(|| [a.min(b), a.max(b)])
        })
        .collect();
    seams.sort_unstable();
    seams.dedup();
}
pub fn delete_faces(m: &mut EMesh, set: &HashSet<usize>) {
    let mut i = 0;
    m.faces.retain(|_| {
        let k = !set.contains(&i);
        i += 1;
        k
    });
    compact(m);
    tidy_wires(m);
}
pub fn delete_verts(m: &mut EMesh, set: &HashSet<u32>) {
    m.faces.retain(|f| !f.v.iter().any(|i| set.contains(i)));
    let mut kept = Vec::with_capacity(m.wires.len());
    for w in &m.wires {
        match (set.contains(&w[0]), set.contains(&w[1])) {
            (false, false) => kept.push(*w),
            (false, true) => kept.push([w[0], w[0]]),
            (true, false) => kept.push([w[1], w[1]]),
            _ => {}
        }
    }
    m.wires = kept;
    tidy_wires(m);
    compact(m);
}
pub fn delete_edges(m: &mut EMesh, set: &HashSet<Edge>) {
    let mut freed: Vec<Edge> = vec![];
    m.faces.retain(|f| {
        let n = f.v.len();
        let ring: Vec<Edge> = (0..n).map(|k| edge_key(f.v[k], f.v[(k + 1) % n])).collect();
        if !ring.iter().any(|e| set.contains(e)) {
            return true;
        }
        freed.extend(ring.into_iter().filter(|e| !set.contains(e)));
        false
    });
    let still: HashSet<Edge> = m
        .faces
        .iter()
        .flat_map(|f| {
            let l = f.v.len();
            (0..l).map(move |k| edge_key(f.v[k], f.v[(k + 1) % l]))
        })
        .collect();
    m.wires.retain(|w| w[0] == w[1] || !set.contains(&edge_key(w[0], w[1])));
    m.wires.extend(freed.into_iter().filter(|e| !still.contains(e)).map(|e| [e.0, e.1]));
    tidy_wires(m);
    compact(m);
}
pub fn delete_only_faces(m: &mut EMesh, set: &HashSet<usize>) {
    let edges = edges_of_faces(m, set);
    let mut i = 0;
    m.faces.retain(|_| {
        let k = !set.contains(&i);
        i += 1;
        k
    });
    m.wires.extend(edges.into_iter().map(|e| [e.0, e.1]));
    tidy_wires(m);
    compact(m);
}
pub fn remove_degenerate(m: &mut EMesh) {
    for f in &mut m.faces {
        let n = f.v.len();
        let keep: Vec<usize> = (0..n).filter(|&i| f.v[i] != f.v[(i + 1) % n] || n == 1).collect();
        if keep.len() != n {
            f.uv = keep.iter().map(|&i| f.uv[i]).collect();
            if let Some(c) = &f.c {
                f.c = Some(keep.iter().map(|&i| c[i]).collect());
            }
            f.v = keep.iter().map(|&i| f.v[i]).collect();
        }
    }
    m.faces.retain(|f| {
        if f.v.len() < 3 {
            return false;
        }
        let mut s: Vec<u32> = f.v.clone();
        s.sort_unstable();
        s.dedup();
        s.len() >= 3
    });
}
pub fn merge_verts(m: &mut EMesh, eps: f32, only: Option<&HashSet<u32>>) {
    let q = |p: P3| ((p[0] / eps).round() as i32, (p[1] / eps).round() as i32, (p[2] / eps).round() as i32);
    let mut cell: HashMap<(i32, i32, i32), u32> = HashMap::new();
    let mut map: Vec<u32> = Vec::with_capacity(m.verts.len());
    for (i, p) in m.verts.iter().enumerate() {
        if only.is_some_and(|o| !o.contains(&(i as u32))) {
            map.push(i as u32);
            continue;
        }
        let k = q(*p);
        let mut t = cell.get(&k).copied();
        if t.is_none() {
            'o: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(&c) = cell.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                            if (v3(m.verts[c as usize]) - v3(*p)).length() <= eps {
                                t = Some(c);
                                break 'o;
                            }
                        }
                    }
                }
            }
        }
        let t = match t {
            Some(t) => t,
            None => {
                cell.insert(k, i as u32);
                i as u32
            }
        };
        map.push(t);
    }
    for f in &mut m.faces {
        for i in f.v.iter_mut() {
            *i = map[*i as usize];
        }
    }
    for w in &mut m.wires {
        for i in w.iter_mut() {
            if let Some(&t) = map.get(*i as usize) {
                *i = t;
            }
        }
    }
    remap_seams(&mut m.seams, &map);
    remap_marks(&mut m.marks, &map);
    for g in &mut m.groups {
        let mut sum: HashMap<u32, (f32, u32)> = HashMap::new();
        for &(v, w) in &g.w {
            if let Some(&t) = map.get(v as usize) {
                let e = sum.entry(t).or_default();
                e.0 += w;
                e.1 += 1;
            }
        }
        g.w = sum.into_iter().map(|(v, (w, n))| (v, w / n as f32)).collect();
        g.w.sort_by_key(|x| x.0);
    }
    remove_degenerate(m);
    tidy_wires(m);
    compact(m);
}
pub fn extrude_faces(m: &mut EMesh, set: &HashSet<usize>, dist: f32) {
    let mut sel: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect();
    sel.sort_unstable();
    if sel.is_empty() {
        return;
    }
    let mut dir = Vec3::ZERO;
    for &i in &sel {
        dir += m.face_normal(&m.faces[i]);
    }
    let dir = dir.try_normalize().unwrap_or(Vec3::Y);
    let mut count: HashMap<Edge, u32> = HashMap::new();
    for &fi in &sel {
        let f = &m.faces[fi];
        let n = f.v.len();
        for i in 0..n {
            *count.entry(edge_key(f.v[i], f.v[(i + 1) % n])).or_default() += 1;
        }
    }
    let mut walls = vec![];
    for &fi in &sel {
        let f = &m.faces[fi];
        let n = f.v.len();
        for i in 0..n {
            let (a, b) = (f.v[i], f.v[(i + 1) % n]);
            if count[&edge_key(a, b)] == 1 {
                walls.push((a, b, f.m));
            }
        }
    }
    let mut map: HashMap<u32, u32> = HashMap::new();
    for &fi in &sel {
        let vs = m.faces[fi].v.clone();
        let nvs: Vec<u32> = vs
            .iter()
            .map(|&i| {
                *map.entry(i).or_insert_with(|| {
                    let p = v3(m.verts[i as usize]) + dir * dist;
                    m.verts.push(p.to_array());
                    m.verts.len() as u32 - 1
                })
            })
            .collect();
        m.faces[fi].v = nvs;
    }
    for (a, b, mt) in walls {
        m.faces.push(Face::new(vec![a, b, map[&b], map[&a]], mt));
    }
    if !m.groups.is_empty() {
        let mut pairs: Vec<(u32, u32)> = map.into_iter().collect();
        pairs.sort_unstable();
        m.copy_vert_data(&pairs);
    }
}
pub fn inset_faces(m: &mut EMesh, set: &HashSet<usize>, t: f32) -> Vec<usize> {
    let mut created = vec![];
    let mut fs: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect();
    fs.sort_unstable();
    for fi in fs {
        let c = m.face_center(&m.faces[fi]);
        let outer = m.faces[fi].v.clone();
        let fc = m.faces[fi].c.clone();
        let mt = m.faces[fi].m;
        let inner: Vec<u32> = outer
            .iter()
            .map(|&i| {
                let p = c + (v3(m.verts[i as usize]) - c) * (1.0 - t);
                m.verts.push(p.to_array());
                m.verts.len() as u32 - 1
            })
            .collect();
        let n = outer.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let mut q = Face::new(vec![outer[i], outer[j], inner[j], inner[i]], mt);
            if let Some(fc) = &fc {
                q.c = Some(vec![fc[i], fc[j], fc[j], fc[i]]);
            }
            m.faces.push(q);
            created.push(m.faces.len() - 1);
        }
        m.faces[fi].v = inner;
    }
    created
}
pub fn subdivide_faces(m: &mut EMesh, set: &HashSet<usize>) {
    let mut mids: HashMap<Edge, u32> = HashMap::new();
    let mut fs: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect();
    fs.sort_unstable_by(|a, b| b.cmp(a));
    for fi in fs {
        let f = m.faces[fi].clone();
        let n = f.v.len();
        let c = m.face_center(&f);
        m.verts.push(c.to_array());
        let ci = m.verts.len() as u32 - 1;
        let ms: Vec<u32> = (0..n)
            .map(|i| {
                let (a, b) = (f.v[i], f.v[(i + 1) % n]);
                *mids.entry(edge_key(a, b)).or_insert_with(|| {
                    let p = (v3(m.verts[a as usize]) + v3(m.verts[b as usize])) * 0.5;
                    m.verts.push(p.to_array());
                    m.verts.len() as u32 - 1
                })
            })
            .collect();
        let avg = |ids: &[usize]| -> [f32; 3] {
            let c = f.c.as_ref().unwrap();
            let mut s = [0.0; 3];
            for &j in ids {
                for k in 0..3 {
                    s[k] += c[j][k] / ids.len() as f32;
                }
            }
            s
        };
        let mut nf = vec![];
        for i in 0..n {
            let (pm, tm) = (ms[(i + n - 1) % n], ms[i]);
            let mut q = Face::new(vec![f.v[i], tm, ci, pm], f.m);
            q.tx = f.tx;
            q.tag = f.tag;
            let mid = |a: usize, b: usize| [(f.uv[a][0] + f.uv[b][0]) * 0.5, (f.uv[a][1] + f.uv[b][1]) * 0.5];
            let k = 1.0 / n as f32;
            let uc = f.uv.iter().fold([0.0f32; 2], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k]);
            q.uv = vec![f.uv[i], mid(i, (i + 1) % n), uc, mid((i + n - 1) % n, i)];
            if let Some(c) = &f.c {
                let all: Vec<usize> = (0..n).collect();
                q.c = Some(vec![c[i], avg(&[i, (i + 1) % n]), avg(&all), avg(&[(i + n - 1) % n, i])]);
            }
            nf.push(q);
        }
        let mut it = nf.into_iter();
        m.faces[fi] = it.next().unwrap();
        for q in it {
            m.faces.push(q);
        }
    }
    if !m.seams.is_empty() || !m.marks.is_empty() {
        let mut all: Vec<(Edge, u32)> = mids.into_iter().collect();
        all.sort_unstable();
        for (e, mid) in all {
            m.split_marked(e.0, e.1, &[mid]);
        }
    }
}
pub fn make_face(m: &mut EMesh, vorder: Vec<u32>, mt: Option<u32>) -> i64 {
    if vorder.len() < 3 {
        return -1;
    }
    m.faces.push(Face::new(vorder, mt));
    m.faces.len() as i64 - 1
}
pub fn extract_faces(m: &mut EMesh, set: &HashSet<usize>) -> EMesh {
    let mut nm = EMesh::default();
    let mut map: HashMap<u32, u32> = HashMap::new();
    let mut fs: Vec<usize> = set.iter().copied().filter(|&i| i < m.faces.len()).collect();
    fs.sort_unstable();
    for fi in fs {
        let f = m.faces[fi].clone();
        let v =
            f.v.iter()
                .map(|&i| {
                    *map.entry(i).or_insert_with(|| {
                        nm.verts.push(m.verts[i as usize]);
                        nm.verts.len() as u32 - 1
                    })
                })
                .collect();
        nm.faces.push(Face { v, ..f });
    }
    nm.seams = m.seams.iter().filter_map(|s| Some([*map.get(&s[0])?, *map.get(&s[1])?])).collect();
    nm.groups = m
        .groups
        .iter()
        .map(|g| {
            let mut w: Vec<(u32, f32)> = g.w.iter().filter_map(|&(v, w)| Some((*map.get(&v)?, w))).collect();
            w.sort_by_key(|x| x.0);
            VGroup { name: g.name.clone(), w }
        })
        .collect();
    nm.marks = m
        .marks
        .iter()
        .filter_map(|k| {
            let (a, b) = (*map.get(&k.a)?, *map.get(&k.b)?);
            Some(Mark { a: a.min(b), b: a.max(b), ..*k })
        })
        .collect();
    delete_faces(m, set);
    nm
}
pub fn append_mesh(dst: &mut EMesh, src: &EMesh, xf: &dyn Fn(P3) -> P3, flip: bool) {
    let base = dst.verts.len() as u32;
    dst.verts.extend(src.verts.iter().map(|p| xf(*p)));
    dst.seams.extend(src.seams.iter().map(|s| [s[0] + base, s[1] + base]));
    dst.wires.extend(src.wires.iter().map(|s| [s[0] + base, s[1] + base]));
    dst.marks.extend(src.marks.iter().map(|k| Mark { a: k.a + base, b: k.b + base, ..*k }));
    for g in &src.groups {
        let at = match dst.groups.iter().position(|d| d.name == g.name) {
            Some(i) => i,
            None => {
                dst.groups.push(VGroup { name: g.name.clone(), w: vec![] });
                dst.groups.len() - 1
            }
        };
        dst.groups[at].w.extend(g.w.iter().map(|&(v, w)| (v + base, w)));
        dst.groups[at].w.sort_by_key(|x| x.0);
        dst.groups[at].w.dedup_by_key(|x| x.0);
    }
    let first = dst.faces.len();
    for f in &src.faces {
        let mut nf = f.clone();
        for i in nf.v.iter_mut() {
            *i += base;
        }
        dst.faces.push(nf);
    }
    if flip {
        let idx: Vec<usize> = (first..dst.faces.len()).collect();
        flip_faces(dst, &idx);
    }
}
pub fn mirror_mesh(m: &mut EMesh, axis: usize) {
    for p in m.verts.iter_mut() {
        p[axis] = -p[axis];
    }
    let a = all_faces(m);
    flip_faces(m, &a);
}
pub fn set_face_colors(m: &mut EMesh, set: &HashSet<usize>, rgb: [f32; 3]) {
    for &fi in set {
        if let Some(f) = m.faces.get_mut(fi) {
            f.c = Some(vec![rgb; f.v.len()]);
        }
    }
}
pub fn set_vert_colors(m: &mut EMesh, set: &HashSet<u32>, rgb: [f32; 3]) {
    m.faces.par_iter_mut().for_each(|f| {
        for k in 0..f.v.len() {
            if set.contains(&f.v[k]) {
                let n = f.v.len();
                f.c.get_or_insert_with(|| vec![[1.0; 3]; n])[k] = rgb;
            }
        }
    });
}

pub fn faces_of_verts(m: &EMesh, vs: &HashSet<u32>, strict: bool) -> HashSet<usize> {
    m.faces
        .par_iter()
        .enumerate()
        .filter(|(_, f)| if strict { f.v.iter().all(|v| vs.contains(v)) } else { f.v.iter().any(|v| vs.contains(v)) })
        .map(|(i, _)| i)
        .collect()
}
pub fn verts_of_faces(m: &EMesh, fs: &HashSet<usize>) -> HashSet<u32> {
    let mut r = HashSet::new();
    for &i in fs {
        if let Some(f) = m.faces.get(i) {
            r.extend(f.v.iter().copied());
        }
    }
    r
}
pub fn edges_of_faces(m: &EMesh, fs: &HashSet<usize>) -> HashSet<Edge> {
    let mut r = HashSet::new();
    for &i in fs {
        if let Some(f) = m.faces.get(i) {
            let n = f.v.len();
            for k in 0..n {
                r.insert(edge_key(f.v[k], f.v[(k + 1) % n]));
            }
        }
    }
    r
}
pub fn verts_of_edges(es: &HashSet<Edge>) -> HashSet<u32> {
    let mut r = HashSet::new();
    for e in es {
        r.insert(e.0);
        r.insert(e.1);
    }
    r
}
pub fn edges_of_verts(m: &EMesh, vs: &HashSet<u32>) -> HashSet<Edge> {
    let mut r: HashSet<Edge> = m
        .faces
        .par_iter()
        .flat_map_iter(|f| {
            let n = f.v.len();
            (0..n).filter_map(move |k| {
                let (a, b) = (f.v[k], f.v[(k + 1) % n]);
                if vs.contains(&a) && vs.contains(&b) { Some(edge_key(a, b)) } else { None }
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    r.extend(m.wire_edges().filter(|e| vs.contains(&e.0) && vs.contains(&e.1)));
    r
}
#[cfg(test)]
pub fn faces_of_edges(m: &EMesh, es: &HashSet<Edge>) -> HashSet<usize> {
    m.faces
        .par_iter()
        .enumerate()
        .filter(|(_, f)| {
            let n = f.v.len();
            (0..n).any(|k| es.contains(&edge_key(f.v[k], f.v[(k + 1) % n])))
        })
        .map(|(i, _)| i)
        .collect()
}
pub fn vert_links(m: &EMesh) -> Vec<Vec<u32>> {
    let mut links: Vec<Vec<u32>> = vec![vec![]; m.verts.len()];
    for e in m.all_edges() {
        links[e.0 as usize].push(e.1);
        links[e.1 as usize].push(e.0);
    }
    links
}
pub fn linked_verts(m: &EMesh, seeds: &HashSet<u32>) -> HashSet<u32> {
    let links = vert_links(m);
    let mut seen: HashSet<u32> = seeds.iter().copied().filter(|&v| (v as usize) < links.len()).collect();
    let mut q: Vec<u32> = seen.iter().copied().collect();
    while let Some(v) = q.pop() {
        for &n in &links[v as usize] {
            if seen.insert(n) {
                q.push(n);
            }
        }
    }
    seen
}
pub fn subdivide_wires(m: &mut EMesh, set: &HashSet<Edge>) -> Vec<u32> {
    let hit: Vec<Edge> = m.wire_edges().filter(|e| set.contains(e)).collect();
    let mut made = vec![];
    for e in hit {
        let p = (v3(m.verts[e.0 as usize]) + v3(m.verts[e.1 as usize])) * 0.5;
        m.verts.push(p.to_array());
        let mid = m.verts.len() as u32 - 1;
        m.wires.retain(|w| edge_key(w[0], w[1]) != e);
        m.add_wire(e.0, mid);
        m.add_wire(mid, e.1);
        m.split_marked(e.0, e.1, &[mid]);
        made.push(mid);
    }
    made
}
pub fn connected_faces(m: &EMesh, start: usize) -> HashSet<usize> {
    let mut vf: HashMap<u32, Vec<u32>> = HashMap::new();
    for (i, f) in m.faces.iter().enumerate() {
        for &v in &f.v {
            vf.entry(v).or_default().push(i as u32);
        }
    }
    let mut seen: HashSet<usize> = [start].into();
    let mut q = vec![start];
    while let Some(fi) = q.pop() {
        for &v in &m.faces[fi].v {
            for &n in &vf[&v] {
                if seen.insert(n as usize) {
                    q.push(n as usize);
                }
            }
        }
    }
    seen
}

pub fn loop_cut(m: &mut EMesh, key: Edge, cuts: u32) -> HashSet<u32> {
    loop_cut_at(m, key, cuts, 0.0)
}
pub fn loop_cut_at(m: &mut EMesh, key: Edge, cuts: u32, off: f32) -> HashSet<u32> {
    loop_cut_even(m, key, cuts, off, false, false)
}
pub fn loop_cut_even(m: &mut EMesh, key: Edge, cuts: u32, off: f32, even: bool, flip: bool) -> HashSet<u32> {
    let et = EdgeTable::build(m);
    let idx = et.index();
    let Some(&e0) = idx.get(&key) else { return HashSet::new() };
    let mut ring: HashSet<Edge> = [key].into();
    let mut faces: Vec<usize> = vec![];
    let mut fset: HashSet<usize> = HashSet::new();
    let opposite = |f: &Face, ek: Edge| -> Option<Edge> {
        let n = f.v.len();
        for i in 0..n {
            if edge_key(f.v[i], f.v[(i + 1) % n]) == ek {
                return Some(edge_key(f.v[(i + 2) % n], f.v[(i + 3) % n]));
            }
        }
        None
    };
    for start in et.faces[e0 as usize] {
        if start == u32::MAX {
            continue;
        }
        let (mut ek, mut fi) = (key, start as usize);
        for _ in 0..100000 {
            let f = &m.faces[fi];
            if f.v.len() != 4 || fset.contains(&fi) {
                break;
            }
            fset.insert(fi);
            faces.push(fi);
            let Some(ok) = opposite(f, ek) else { break };
            ring.insert(ok);
            let Some(&oi) = idx.get(&ok) else { break };
            let next = et.faces[oi as usize].iter().copied().find(|&x| x != u32::MAX && x as usize != fi);
            let Some(next) = next else { break };
            ek = ok;
            fi = next as usize;
        }
    }
    let mut from: HashMap<Edge, u32> = HashMap::new();
    from.insert(key, key.0);
    for _ in 0..faces.len() + 1 {
        let mut changed = false;
        for &fi in &faces {
            let f = &m.faces[fi];
            let Some(r) = (0..4).find(|&r| {
                ring.contains(&edge_key(f.v[r], f.v[(r + 1) % 4])) && ring.contains(&edge_key(f.v[(r + 2) % 4], f.v[(r + 3) % 4]))
            }) else {
                continue;
            };
            let (v0, v1, v2, v3_) = (f.v[r], f.v[(r + 1) % 4], f.v[(r + 2) % 4], f.v[(r + 3) % 4]);
            let (ea, eb) = (edge_key(v0, v1), edge_key(v2, v3_));
            if let (Some(&s), false) = (from.get(&ea), from.contains_key(&eb)) {
                from.insert(eb, if s == v0 { v3_ } else { v2 });
                changed = true;
            }
            if let (Some(&s), false) = (from.get(&eb), from.contains_key(&ea)) {
                from.insert(ea, if s == v3_ { v0 } else { v1 });
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let lim = 0.95 / (cuts + 1) as f32;
    let off = off.clamp(-lim, lim);
    let from2 = from.clone();
    let lengths: HashMap<Edge, f32> = ring.iter().map(|e| (*e, v3(m.verts[e.0 as usize]).distance(v3(m.verts[e.1 as usize])))).collect();
    let reference = lengths.get(&key).copied().unwrap_or(1.0);
    let place = move |ek: Edge, start: u32, t: f32| -> f32 {
        let s = from2.get(&ek).copied().unwrap_or(ek.0);
        let t = if s == start { t + off } else { t - off };
        if !even {
            return t;
        }
        let from_side = (s == start) != flip;
        let u = if from_side { t } else { 1.0 - t };
        let u = (u * reference / lengths.get(&ek).copied().unwrap_or(reference).max(1e-6)).clamp(0.02, 0.98);
        if from_side { u } else { 1.0 - u }
    };
    let mut mid: HashMap<(Edge, u32), u32> = HashMap::new();
    let mut created = HashSet::new();
    let mut pt = |m: &mut EMesh, ek: Edge, k: u32, place: &dyn Fn(Edge, u32, f32) -> f32| -> u32 {
        *mid.entry((ek, k)).or_insert_with(|| {
            let t = place(ek, ek.0, k as f32 / (cuts + 1) as f32);
            let (a, b) = (v3(m.verts[ek.0 as usize]), v3(m.verts[ek.1 as usize]));
            m.verts.push(a.lerp(b, t).to_array());
            let i = m.verts.len() as u32 - 1;
            created.insert(i);
            i
        })
    };
    let lerp2 = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let mut out: Vec<(usize, u32, Face)> = vec![];
    for fi in faces {
        let f = m.faces[fi].clone();
        let Some(r) = (0..4)
            .find(|&r| ring.contains(&edge_key(f.v[r], f.v[(r + 1) % 4])) && ring.contains(&edge_key(f.v[(r + 2) % 4], f.v[(r + 3) % 4])))
        else {
            continue;
        };
        let ix: Vec<usize> = (0..4).map(|i| (i + r) % 4).collect();
        let vv: Vec<u32> = ix.iter().map(|&i| f.v[i]).collect();
        let uv: Vec<[f32; 2]> = ix.iter().map(|&i| f.uv[i]).collect();
        let cc: Option<Vec<[f32; 3]>> = f.c.as_ref().map(|c| ix.iter().map(|&i| c[i]).collect());
        let (ea, eb) = (edge_key(vv[0], vv[1]), edge_key(vv[2], vv[3]));
        let (mut p, mut q, mut puv, mut quv) = (vec![vv[0]], vec![vv[3]], vec![uv[0]], vec![uv[3]]);
        let (mut pc, mut qc) = (cc.as_ref().map(|c| vec![c[0]]), cc.as_ref().map(|c| vec![c[3]]));
        for k in 1..=cuts {
            let t0 = k as f32 / (cuts + 1) as f32;
            let (ta, tb) = (place(ea, vv[0], t0), place(eb, vv[3], t0));
            p.push(pt(m, ea, if vv[0] == ea.0 { k } else { cuts + 1 - k }, &place));
            puv.push(lerp2(uv[0], uv[1], ta));
            if let (Some(pc), Some(c)) = (&mut pc, &cc) {
                pc.push(lerp3(c[0], c[1], ta));
            }
            q.push(pt(m, eb, if vv[3] == eb.0 { k } else { cuts + 1 - k }, &place));
            quv.push(lerp2(uv[3], uv[2], tb));
            if let (Some(qc), Some(c)) = (&mut qc, &cc) {
                qc.push(lerp3(c[3], c[2], tb));
            }
        }
        p.push(vv[1]);
        puv.push(uv[1]);
        q.push(vv[2]);
        quv.push(uv[2]);
        if let (Some(pc), Some(qc), Some(c)) = (&mut pc, &mut qc, &cc) {
            pc.push(c[1]);
            qc.push(c[2]);
        }
        for k in 0..=cuts as usize {
            let mut nf = f.clone();
            nf.v = vec![p[k], p[k + 1], q[k + 1], q[k]];
            nf.uv = vec![puv[k], puv[k + 1], quv[k + 1], quv[k]];
            nf.c = match (&pc, &qc) {
                (Some(pc), Some(qc)) => Some(vec![pc[k], pc[k + 1], qc[k + 1], qc[k]]),
                _ => None,
            };
            out.push((fi, k as u32, nf));
        }
    }
    for (fi, k, nf) in out {
        if k == 0 {
            m.faces[fi] = nf;
        } else {
            m.faces.push(nf);
        }
    }
    if !m.seams.is_empty() || !m.marks.is_empty() {
        let mut split: Vec<(Edge, Vec<(u32, u32)>)> = vec![];
        let mut keys: Vec<(Edge, u32)> = mid.keys().copied().collect();
        keys.sort_unstable();
        for (e, k) in keys {
            match split.last_mut() {
                Some(last) if last.0 == e => last.1.push((k, mid[&(e, k)])),
                _ => split.push((e, vec![(k, mid[&(e, k)])])),
            }
        }
        for (e, parts) in split {
            let between: Vec<u32> = parts.into_iter().map(|p| p.1).collect();
            m.split_marked(e.0, e.1, &between);
        }
    }
    created
}
pub fn symmetrize(m: &mut EMesh, dir: f32, axis: usize) {
    let eps = 1e-5;
    let keep: Vec<bool> = m.faces.iter().map(|f| m.face_center(f)[axis] * dir > -eps).collect();
    let mut i = 0;
    m.faces.retain(|_| {
        let k = keep[i];
        i += 1;
        k
    });
    let verts = m.verts.clone();
    m.wires.retain(|w| (verts[w[0] as usize][axis] + verts[w[1] as usize][axis]) * dir > -eps);
    compact(m);
    let src = EMesh {
        verts: m.verts.clone(),
        faces: m.faces.iter().filter(|f| !f.v.iter().all(|&i| m.verts[i as usize][axis].abs() < eps)).cloned().collect(),
        seams: m.seams.clone(),
        wires: m.wires.clone(),
        marks: m.marks.clone(),
        groups: m.groups.clone(),
        normal_mode: m.normal_mode,
    };
    append_mesh(
        m,
        &src,
        &|p| {
            let mut q = p;
            q[axis] = -q[axis];
            q
        },
        true,
    );
    merge_verts(m, 1e-4, None);
}
pub fn mirror_partners(m: &EMesh, vs: &[u32], axis: usize) -> HashMap<u32, u32> {
    let eps = 1e-4f32;
    let key = |p: P3, neg: bool| {
        let c = |k: usize| ((if neg && axis == k { -p[k] } else { p[k] }) / eps).round() as i32;
        (c(0), c(1), c(2))
    };
    let grid: HashMap<(i32, i32, i32), u32> = m.verts.iter().enumerate().map(|(i, p)| (key(*p, false), i as u32)).collect();
    let mut out = HashMap::new();
    for &i in vs {
        if let Some(&j) = grid.get(&key(m.verts[i as usize], true)) {
            if j != i {
                out.insert(i, j);
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/emesh/tests.rs"]
mod tests;
