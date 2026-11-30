use super::{
    csg,
    emesh::*,
    meshplus, meshtools,
    model::*,
    modifiers::{self, ModKind, Modifier},
    voxel,
};
use glam::{Mat4, Quat, Vec3};
use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::Arc,
};

#[derive(Default)]
pub struct Linked {
    pub mesh: EMesh,
    pub rel: Mat4,
    pub lattice: Option<[u8; 3]>,
    pub key: u64,
}

#[derive(Clone, Default)]
pub struct Link(pub Option<Arc<Linked>>);
impl PartialEq for Link {
    fn eq(&self, _: &Link) -> bool {
        true
    }
}
impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.as_ref().map_or(0, |l| l.key))
    }
}

pub fn wants_target(k: &ModKind) -> Option<&'static str> {
    match k {
        ModKind::Boolean { .. } => Some("Cutter"),
        ModKind::Shrinkwrap { .. } => Some("Wrap onto"),
        ModKind::Lattice { .. } => Some("Lattice"),
        ModKind::Curve { .. } => Some("Path"),
        ModKind::Warp { .. } => Some("From"),
        ModKind::UvProject { .. } => Some("Projector"),
        _ => None,
    }
}
pub fn wants_second(k: &ModKind) -> Option<&'static str> {
    if matches!(k, ModKind::Warp { .. }) { Some("To") } else { None }
}
pub fn takes_group(k: &ModKind) -> bool {
    matches!(
        k,
        ModKind::SimpleDeform { .. }
            | ModKind::Cast { .. }
            | ModKind::Displace { .. }
            | ModKind::Smooth { .. }
            | ModKind::Shrinkwrap { .. }
            | ModKind::Lattice { .. }
            | ModKind::Curve { .. }
            | ModKind::Wave { .. }
            | ModKind::Warp { .. }
            | ModKind::LaplacianSmooth { .. }
            | ModKind::CorrectiveSmooth { .. }
            | ModKind::Mask { .. }
            | ModKind::Skin { .. }
    )
}

impl BuildScene {
    pub fn link_modifiers(&mut self) -> bool {
        let used = |m: &Modifier| m.target.is_some() || m.target2.is_some() || m.link.0.is_some() || m.link2.0.is_some();
        if !self.objects.iter().any(|o| o.mods.iter().any(used)) {
            return false;
        }
        let world = self.world_matrices();
        let mut changes: Vec<(usize, usize, bool, Link)> = vec![];
        for (oi, o) in self.objects.iter().enumerate() {
            for (mi, md) in o.mods.iter().enumerate().filter(|(_, m)| used(m)) {
                for (second, id, held) in [(false, md.target, &md.link), (true, md.target2, &md.link2)] {
                    let found = id.filter(|t| *t != o.id).and_then(|t| self.idx(t));
                    let Some(ti) = found else {
                        if held.0.is_some() {
                            changes.push((oi, mi, second, Link::default()));
                        }
                        continue;
                    };
                    let t = &self.objects[ti];
                    let rel = world[oi].inverse() * world[ti];
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    (t.rev, Arc::as_ptr(&t.mesh) as usize, t.lattice, modifiers::sig(t, false, false), t.mesh.verts.len()).hash(&mut h);
                    for x in rel.to_cols_array() {
                        x.to_bits().hash(&mut h);
                    }
                    let key = h.finish() | 1;
                    if held.0.as_ref().is_some_and(|l| l.key == key) {
                        continue;
                    }
                    let mesh = modifiers::shown(t, false, false).mesh.as_ref().clone();
                    changes.push((oi, mi, second, Link(Some(Arc::new(Linked { mesh, rel, lattice: t.lattice, key })))));
                }
            }
        }
        let any = !changes.is_empty();
        for (oi, mi, second, link) in changes {
            let md = &mut self.objects[oi].mods[mi];
            if second {
                md.link2 = link;
            } else {
                md.link = link;
            }
        }
        any
    }
}

fn placed(l: &Linked) -> EMesh {
    let mut m = l.mesh.clone();
    for p in m.verts.iter_mut() {
        *p = l.rel.transform_point3(v3(*p)).to_array();
    }
    if l.rel.determinant() < 0.0 {
        let all: Vec<usize> = (0..m.faces.len()).collect();
        flip_faces(&mut m, &all);
    }
    m
}

fn group_weights(m: &EMesh, md: &Modifier) -> Option<Vec<f32>> {
    if md.group.is_empty() {
        return None;
    }
    let mut w = m.group(&md.group)?.dense(m.verts.len());
    if md.invert_group {
        for x in &mut w {
            *x = 1.0 - *x;
        }
    }
    Some(w)
}

fn blend(m: &mut EMesh, before: &[P3], weights: Option<&[f32]>) {
    let Some(w) = weights else { return };
    if before.len() != m.verts.len() {
        return;
    }
    for (i, p) in m.verts.iter_mut().enumerate() {
        *p = v3(before[i]).lerp(v3(*p), w[i]).to_array();
    }
}

pub fn apply(m: &mut EMesh, md: &Modifier, base: &EMesh, render: bool, smooth: &mut Option<f32>) {
    if matches!(md.kind, ModKind::Nodes {}) {
        if let Some(g) = &md.graph {
            *m = super::geonodes::evaluate(g, m).0;
        }
        return;
    }
    if !m.has_geometry() {
        return;
    }
    let weights = group_weights(m, md);
    let deforms = takes_group(&md.kind) && !matches!(md.kind, ModKind::Mask { .. } | ModKind::Skin { .. });
    let before = (deforms && weights.is_some()).then(|| m.verts.clone());
    let link = md.link.0.as_deref();
    match md.kind {
        ModKind::Boolean { op } => {
            if let Some(l) = link {
                let op = match op {
                    1 => csg::BoolOp::Union,
                    2 => csg::BoolOp::Intersect,
                    _ => csg::BoolOp::Subtract,
                };
                if !m.faces.is_empty() && !l.mesh.faces.is_empty() {
                    if let Ok(made) = csg::boolean(m, &l.mesh, l.rel, op) {
                        *m = made;
                    }
                }
            }
        }
        ModKind::Screw { angle, screw, steps, iterations, axis } => screw_up(m, angle, screw, steps, iterations, axis),
        ModKind::Shrinkwrap { project, offset, axis } => {
            if let Some(l) = link {
                shrinkwrap(m, &placed(l), project, offset, (axis as usize).min(2));
            }
        }
        ModKind::Lattice { strength } => {
            if let Some(l) = link {
                if let Some(size) = l.lattice {
                    lattice(m, l, size, strength);
                }
            }
        }
        ModKind::Curve { axis } => {
            if let Some(l) = link {
                along_curve(m, &placed(l), (axis as usize).min(2));
            }
        }
        ModKind::Remesh { voxel: step, smooth: passes } => remesh(m, step, passes),
        ModKind::Skin { radius, smooth: passes } => skin(m, radius, passes, weights.as_deref()),
        ModKind::Mask { threshold } => {
            if let Some(w) = &weights {
                let gone: HashSet<u32> = (0..m.verts.len() as u32).filter(|&v| w[v as usize] < threshold.max(1e-4)).collect();
                if gone.len() < m.verts.len() {
                    delete_verts(m, &gone);
                } else {
                    *m = EMesh::default();
                }
            }
        }
        ModKind::Build { factor, random, seed } => build_up(m, factor, random, seed),
        ModKind::Wave { height, width, time, speed, axis, radial } => {
            let k = (axis as usize).min(2);
            let (a, b) = ((k + 2) % 3, (k + 1) % 3);
            for p in m.verts.iter_mut() {
                let d = if radial { p[a].hypot(p[b]) } else { p[a] };
                p[k] += height * ((d / width.max(1e-4) - time * speed) * std::f32::consts::TAU).sin();
            }
        }
        ModKind::Warp { strength, radius } => {
            if let (Some(from), Some(to)) = (link, md.link2.0.as_deref()) {
                let centre = from.rel.transform_point3(Vec3::ZERO);
                let carry = to.rel * from.rel.inverse();
                for p in m.verts.iter_mut() {
                    let here = v3(*p);
                    let near = (1.0 - here.distance(centre) / radius.max(1e-4)).clamp(0.0, 1.0);
                    if near > 0.0 {
                        let ease = near * near * (3.0 - 2.0 * near);
                        *p = here.lerp(carry.transform_point3(here), ease * strength).to_array();
                    }
                }
            }
        }
        ModKind::EdgeSplit { angle, use_sharp } => edge_split(m, angle, use_sharp),
        ModKind::WeightedNormal { weighting, keep_sharp, angle } => {
            m.normal_mode = weighting.min(2) + 1;
            if !keep_sharp {
                for k in &mut m.marks {
                    k.sharp = false;
                }
            }
            *smooth = Some(angle);
        }
        ModKind::LaplacianSmooth { factor, repeat, keep_volume } => {
            for _ in 0..repeat.min(200) {
                let f = factor.clamp(0.0, 1.0) * 0.63;
                meshtools::smooth(m, None, f);
                if keep_volume {
                    meshtools::smooth(m, None, -f * 1.06);
                }
            }
        }
        ModKind::CorrectiveSmooth { factor, repeat } => corrective(m, base, factor.clamp(0.0, 1.0), repeat.min(200)),
        ModKind::UvProject { scale } => {
            if let Some(l) = link {
                let origin = l.rel.transform_point3(Vec3::ZERO);
                let right = l.rel.transform_vector3(Vec3::X).normalize_or_zero();
                let up = l.rel.transform_vector3(Vec3::Y).normalize_or_zero();
                let size = scale.max(1e-4);
                for fi in 0..m.faces.len() {
                    let uv = m.faces[fi]
                        .v
                        .iter()
                        .map(|&v| {
                            let d = v3(m.verts[v as usize]) - origin;
                            [d.dot(right) / size + 0.5, d.dot(up) / size + 0.5]
                        })
                        .collect();
                    m.faces[fi].uv = uv;
                    m.faces[fi].tx.auto = false;
                }
            }
        }
        ModKind::UvWarp { offset, scale, rotation } => {
            let (s, c) = rotation.to_radians().sin_cos();
            for f in &mut m.faces {
                for u in &mut f.uv {
                    let (x, y) = ((u[0] - 0.5) * scale[0], (u[1] - 0.5) * scale[1]);
                    *u = [x * c - y * s + 0.5 + offset[0], x * s + y * c + 0.5 + offset[1]];
                }
                f.tx.auto = false;
            }
        }
        _ => modifiers::apply_kind(m, &md.kind, render, smooth),
    }
    if let Some(before) = before {
        blend(m, &before, weights.as_deref());
    }
}

fn screw_up(m: &mut EMesh, angle: f32, screw: f32, steps: u32, iterations: u32, axis: u8) {
    let mut profile: HashSet<Edge> = m.wire_edges().collect();
    profile.extend(meshtools::open_edges(m));
    let pick = if !profile.is_empty() {
        meshplus::Pick::of_edges(profile)
    } else if !m.wires.is_empty() {
        meshplus::Pick::of_verts(m.wires.iter().map(|w| w[0]).collect())
    } else {
        return;
    };
    let (steps, iterations) = (steps.clamp(3, 512) as usize, iterations.clamp(1, 64) as usize);
    let total = steps * iterations;
    if pick.sel_verts(m).len().saturating_mul(total) > 500_000 {
        return;
    }
    let mut around = Vec3::ZERO;
    around[(axis as usize).min(2)] = 1.0;
    let full = screw.abs() < 1e-6 && iterations == 1 && (angle.abs() - 360.0).abs() < 0.01;
    let _ = meshplus::spin(m, &pick, Vec3::ZERO, around, angle.to_radians() / steps as f32, total, screw / steps as f32, false, full);
}

fn ray_hits(m: &EMesh, from: Vec3, toward: Vec3) -> Option<(f32, Vec3)> {
    let mut best: Option<(f32, Vec3)> = None;
    for t in m.triangles() {
        let (a, b, c) = (v3(m.verts[t.1 as usize]), v3(m.verts[t.2 as usize]), v3(m.verts[t.3 as usize]));
        let (e1, e2) = (b - a, c - a);
        let h = toward.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-10 {
            continue;
        }
        let s = from - a;
        let u = s.dot(h) / det;
        let q = s.cross(e1);
        let v = toward.dot(q) / det;
        let d = e2.dot(q) / det;
        if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 && best.is_none_or(|x| d.abs() < x.0.abs()) {
            best = Some((d, e1.cross(e2).normalize_or_zero()));
        }
    }
    best
}

fn shrinkwrap(m: &mut EMesh, target: &EMesh, project: bool, offset: f32, axis: usize) {
    if project {
        if m.verts.len().saturating_mul(target.tri_count()) > 40_000_000 {
            return;
        }
        let mut toward = Vec3::ZERO;
        toward[axis] = 1.0;
        for p in m.verts.iter_mut() {
            let here = v3(*p);
            if let Some((d, normal)) = ray_hits(target, here, toward) {
                *p = (here + toward * d + normal * offset).to_array();
            }
        }
    } else if let Some(near) = voxel::Nearest::new(target) {
        for p in m.verts.iter_mut() {
            let (q, normal) = near.find(v3(*p));
            *p = (q + normal * offset).to_array();
        }
    }
}

pub fn lattice_rest(size: [u8; 3]) -> EMesh {
    let n = size.map(|k| k.clamp(2, 16) as usize);
    let mut m = EMesh::default();
    let at = |x: usize, y: usize, z: usize| ((z * n[1] + y) * n[0] + x) as u32;
    let coord = |i: usize, k: usize| i as f32 / (n[k] - 1) as f32 - 0.5;
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                m.verts.push([coord(x, 0), coord(y, 1), coord(z, 2)]);
            }
        }
    }
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                if x + 1 < n[0] {
                    m.add_wire(at(x, y, z), at(x + 1, y, z));
                }
                if y + 1 < n[1] {
                    m.add_wire(at(x, y, z), at(x, y + 1, z));
                }
                if z + 1 < n[2] {
                    m.add_wire(at(x, y, z), at(x, y, z + 1));
                }
            }
        }
    }
    m
}

fn spline_weights(s: f32, n: usize) -> Vec<(usize, f32)> {
    let span = (n - 1) as f32;
    let x = s.clamp(0.0, 1.0) * span;
    let i = (x.floor() as usize).min(n - 2);
    let t = x - i as f32;
    if n == 2 {
        return vec![(0, 1.0 - t), (1, t)];
    }
    let (t2, t3) = (t * t, t * t * t);
    let raw = [
        (i as i32 - 1, 0.5 * (-t3 + 2.0 * t2 - t)),
        (i as i32, 0.5 * (3.0 * t3 - 5.0 * t2 + 2.0)),
        (i as i32 + 1, 0.5 * (-3.0 * t3 + 4.0 * t2 + t)),
        (i as i32 + 2, 0.5 * (t3 - t2)),
    ];
    let mut out: Vec<(usize, f32)> = vec![];
    for (k, w) in raw {
        if k < 0 {
            out.push((0, 2.0 * w));
            out.push((1, -w));
        } else if k as usize >= n {
            out.push((n - 1, 2.0 * w));
            out.push((n - 2, -w));
        } else {
            out.push((k as usize, w));
        }
    }
    out
}

fn lattice(m: &mut EMesh, l: &Linked, size: [u8; 3], strength: f32) {
    let n = size.map(|k| k.clamp(2, 16) as usize);
    if l.mesh.verts.len() != n[0] * n[1] * n[2] || l.rel.determinant().abs() < 1e-10 {
        return;
    }
    let into = l.rel.inverse();
    for p in m.verts.iter_mut() {
        let q = into.transform_point3(v3(*p));
        let s = q + Vec3::splat(0.5);
        let held = s.clamp(Vec3::ZERO, Vec3::ONE);
        let weights = [spline_weights(held.x, n[0]), spline_weights(held.y, n[1]), spline_weights(held.z, n[2])];
        let mut at = Vec3::ZERO;
        for &(x, wx) in &weights[0] {
            for &(y, wy) in &weights[1] {
                for &(z, wz) in &weights[2] {
                    at += v3(l.mesh.verts[(z * n[1] + y) * n[0] + x]) * (wx * wy * wz);
                }
            }
        }
        let moved = l.rel.transform_point3(at + (s - held));
        *p = v3(*p).lerp(moved, strength).to_array();
    }
}

pub fn path_of(m: &EMesh) -> Vec<Vec3> {
    let edges: HashSet<Edge> = m.wire_edges().collect();
    let mut chains = meshtools::chains(&edges);
    chains.sort_by_key(|c| (std::cmp::Reverse(c.0.len()), c.0.iter().copied().min()));
    let Some((ring, closed)) = chains.into_iter().next() else { return vec![] };
    let mut ring = ring;
    if !closed && ring.first() > ring.last() {
        ring.reverse();
    }
    let mut out: Vec<Vec3> = ring.iter().map(|&v| v3(m.verts[v as usize])).collect();
    if closed {
        if let Some(&first) = out.first() {
            out.push(first);
        }
    }
    out
}

fn along_curve(m: &mut EMesh, target: &EMesh, axis: usize) {
    let path = path_of(target);
    if path.len() < 2 {
        return;
    }
    let tangents: Vec<Vec3> = (0..path.len())
        .map(|i| {
            let a = path[i.saturating_sub(1)];
            let b = path[(i + 1).min(path.len() - 1)];
            (b - a).normalize_or_zero()
        })
        .collect();
    let mut lengths = vec![0.0f32];
    for w in path.windows(2) {
        lengths.push(lengths.last().copied().unwrap_or(0.0) + w[0].distance(w[1]));
    }
    let mut ahead = Vec3::ZERO;
    ahead[axis] = 1.0;
    let mut turns = vec![Quat::from_rotation_arc(ahead, if tangents[0] == Vec3::ZERO { ahead } else { tangents[0] })];
    for i in 1..path.len() {
        let (a, b) = (tangents[i - 1], tangents[i]);
        let step = if a == Vec3::ZERO || b == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(a, b) };
        turns.push(step * turns[i - 1]);
    }
    let start = m.bounds().min[axis];
    let total = lengths.last().copied().unwrap_or(0.0);
    for p in m.verts.iter_mut() {
        let t = p[axis] - start;
        let i = lengths.partition_point(|l| *l <= t.clamp(0.0, total)).clamp(1, path.len() - 1) - 1;
        let span = (lengths[i + 1] - lengths[i]).max(1e-8);
        let u = ((t.clamp(0.0, total) - lengths[i]) / span).clamp(0.0, 1.0);
        let turn = turns[i].slerp(turns[i + 1], u);
        let over = if t < 0.0 {
            tangents[0] * t
        } else if t > total {
            tangents[path.len() - 1] * (t - total)
        } else {
            Vec3::ZERO
        };
        let mut across = v3(*p);
        across[axis] = 0.0;
        *p = (path[i].lerp(path[i + 1], u) + over + turn * across).to_array();
    }
}

fn remesh(m: &mut EMesh, step: f32, passes: u32) {
    let material = m.faces.first().and_then(|f| f.m);
    let Ok(field) = voxel::Field::of_mesh(m, step) else { return };
    let mut made = field.surface();
    if made.faces.is_empty() {
        return;
    }
    for _ in 0..passes.min(32) {
        meshtools::smooth(&mut made, None, 0.5);
    }
    for f in &mut made.faces {
        f.m = material;
    }
    *m = made;
}

fn skin(m: &mut EMesh, radius: f32, passes: u32, weights: Option<&[f32]>) {
    let radius = radius.max(0.002);
    let thick = |v: u32| radius * weights.map_or(1.0, |w| w[v as usize].max(0.05));
    let mut segments: Vec<(Vec3, Vec3, f32, f32)> =
        m.all_edges().iter().map(|e| (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize]), thick(e.0), thick(e.1))).collect();
    segments.extend(m.wires.iter().filter(|w| w[0] == w[1]).map(|w| {
        let p = v3(m.verts[w[0] as usize]);
        (p, p, thick(w[0]), thick(w[0]))
    }));
    let thinnest = segments.iter().map(|s| s.2.min(s.3)).fold(radius, f32::min);
    let mut step = (thinnest / 2.5).max(radius / 12.0);
    for _ in 0..8 {
        match voxel::Field::of_segments(&segments, step) {
            Ok(field) => {
                let mut made = field.surface();
                if made.faces.is_empty() {
                    return;
                }
                for _ in 0..passes.min(32) {
                    meshtools::smooth(&mut made, None, 0.5);
                }
                let material = m.faces.first().and_then(|f| f.m);
                for f in &mut made.faces {
                    f.m = material;
                }
                *m = made;
                return;
            }
            Err(_) => step *= 1.4,
        }
    }
}

fn build_up(m: &mut EMesh, factor: f32, random: bool, seed: u32) {
    let total = m.faces.len();
    if total == 0 {
        return;
    }
    let keep = (factor.clamp(0.0, 1.0) * total as f32).round() as usize;
    let mut order: Vec<usize> = (0..total).collect();
    if random {
        order.sort_by(|a, b| meshplus::noise(seed, *a as u32, 5).total_cmp(&meshplus::noise(seed, *b as u32, 5)).then(a.cmp(b)));
    }
    let gone: HashSet<usize> = order.into_iter().skip(keep).collect();
    if gone.len() == total {
        *m = EMesh::default();
        return;
    }
    delete_faces(m, &gone);
}

pub fn edge_split(m: &mut EMesh, angle: f32, use_sharp: bool) {
    let limit = angle.clamp(0.0, 180.0).to_radians().cos();
    let table = EdgeTable::build(m);
    let normals: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f)).collect();
    let marks = m.mark_map();
    let cut: HashSet<Edge> = table
        .edges
        .iter()
        .zip(&table.faces)
        .filter(|(e, f)| {
            f[1] != u32::MAX
                && (normals[f[0] as usize].dot(normals[f[1] as usize]) < limit - 1e-5
                    || (use_sharp && marks.get(e).is_some_and(|k| k.sharp)))
        })
        .map(|(e, _)| *e)
        .collect();
    if cut.is_empty() {
        return;
    }
    let mut touched: Vec<u32> = cut.iter().flat_map(|e| [e.0, e.1]).collect();
    touched.sort_unstable();
    touched.dedup();
    let mut around: HashMap<u32, Vec<usize>> = HashMap::new();
    for (fi, f) in m.faces.iter().enumerate() {
        for &v in &f.v {
            around.entry(v).or_default().push(fi);
        }
    }
    let original: Vec<Vec<u32>> = m.faces.iter().map(|f| f.v.clone()).collect();
    let neighbours = |fi: usize, v: u32| -> [u32; 2] {
        let f = &original[fi];
        let n = f.len();
        let k = f.iter().position(|x| *x == v).unwrap_or(0);
        [f[(k + n - 1) % n], f[(k + 1) % n]]
    };
    let mut pairs = vec![];
    for v in touched {
        let Some(faces) = around.get(&v) else { continue };
        let mut left: Vec<usize> = faces.clone();
        let mut first = true;
        while let Some(start) = left.first().copied() {
            left.remove(0);
            let mut group = vec![start];
            let mut k = 0;
            while k < group.len() {
                let mine = neighbours(group[k], v);
                let joined: Vec<usize> = left
                    .iter()
                    .copied()
                    .filter(|&g| neighbours(g, v).iter().any(|x| mine.contains(x) && !cut.contains(&edge_key(v, *x))))
                    .collect();
                left.retain(|g| !joined.contains(g));
                group.extend(joined);
                k += 1;
            }
            if first {
                first = false;
                continue;
            }
            m.verts.push(m.verts[v as usize]);
            let copy = m.verts.len() as u32 - 1;
            pairs.push((v, copy));
            for fi in group {
                for x in m.faces[fi].v.iter_mut() {
                    if *x == v {
                        *x = copy;
                    }
                }
            }
        }
    }
    m.copy_vert_data(&pairs);
}

fn corrective(m: &mut EMesh, base: &EMesh, factor: f32, repeat: u32) {
    if base.verts.len() != m.verts.len() || base.faces.len() != m.faces.len() {
        return;
    }
    let relax = |from: &EMesh| {
        let mut s = from.clone();
        for _ in 0..repeat {
            meshtools::smooth(&mut s, None, 0.5);
        }
        s
    };
    let (rest, now) = (relax(base), relax(m));
    let frames = |s: &EMesh| -> Vec<Option<(Vec3, Vec3, Vec3)>> {
        let normals = meshplus::vertex_normals(s);
        let links = vert_links(s);
        (0..s.verts.len())
            .map(|i| {
                let n = normals[i];
                let toward = links[i].iter().copied().min()?;
                let d = v3(s.verts[toward as usize]) - v3(s.verts[i]);
                let t = (d - n * n.dot(d)).try_normalize()?;
                (n != Vec3::ZERO).then(|| (t, n, n.cross(t)))
            })
            .collect()
    };
    let (old, new) = (frames(&rest), frames(&now));
    for i in 0..m.verts.len() {
        let detail = v3(base.verts[i]) - v3(rest.verts[i]);
        let carried = match (old[i], new[i]) {
            (Some(a), Some(b)) => b.0 * detail.dot(a.0) + b.1 * detail.dot(a.1) + b.2 * detail.dot(a.2),
            _ => detail,
        };
        m.verts[i] = v3(m.verts[i]).lerp(v3(now.verts[i]) + carried, factor).to_array();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/modmore/tests.rs"]
mod tests;
