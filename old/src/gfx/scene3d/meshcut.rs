use super::{emesh::*, meshplus};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

fn face_edges(f: &Face) -> impl Iterator<Item = Edge> + '_ {
    let n = f.v.len();
    (0..n).map(move |k| edge_key(f.v[k], f.v[(k + 1) % n]))
}

/// The texture place and the vertex colour at `pos`, carried on from corner `k` of `f`.
pub(super) fn corner_data(m: &EMesh, f: &Face, k: usize, pos: Vec3) -> ([f32; 2], Option<[f32; 3]>) {
    let n = f.v.len();
    let p = |i: usize| v3(m.verts[f.v[i] as usize]);
    let (a, b, c) = (p(k), p((k + n - 1) % n), p((k + 1) % n));
    let (e1, e2, d) = (b - a, c - a, pos - a);
    let (d11, d12, d22, d1, d2) = (e1.dot(e1), e1.dot(e2), e2.dot(e2), d.dot(e1), d.dot(e2));
    let det = d11 * d22 - d12 * d12;
    let (s, t) = if det.abs() < 1e-12 { (0.0, 0.0) } else { ((d1 * d22 - d2 * d12) / det, (d2 * d11 - d1 * d12) / det) };
    let uv = |i: usize| f.uv.get(i).copied().unwrap_or([0.0; 2]);
    let (u0, u1, u2) = (uv(k), uv((k + n - 1) % n), uv((k + 1) % n));
    let colour = f.c.as_ref().map(|cc| {
        let (c0, c1, c2) = (cc[k], cc[(k + n - 1) % n], cc[(k + 1) % n]);
        [0, 1, 2].map(|i| c0[i] + s * (c1[i] - c0[i]) + t * (c2[i] - c0[i]))
    });
    ([u0[0] + s * (u1[0] - u0[0]) + t * (u2[0] - u0[0]), u0[1] + s * (u1[1] - u0[1]) + t * (u2[1] - u0[1])], colour)
}

pub fn inradius(m: &EMesh, faces: &HashSet<usize>) -> f32 {
    let mut total = 0.0;
    let mut n = 0;
    for &fi in faces {
        let Some(f) = m.faces.get(fi) else { continue };
        let c = m.face_center(f);
        let near = face_edges(f)
            .map(|e| {
                let (a, b) = (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize]));
                let d = b - a;
                let t = ((c - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (a + d * t).distance(c)
            })
            .fold(f32::MAX, f32::min);
        if near < f32::MAX {
            total += near;
            n += 1;
        }
    }
    if n == 0 { 0.0 } else { total / n as f32 }
}

pub fn inset(m: &mut EMesh, faces: &HashSet<usize>, thickness: f32, depth: f32, outset: bool, individual: bool) -> Vec<usize> {
    let mut list: Vec<usize> = faces.iter().copied().filter(|&i| i < m.faces.len()).collect();
    list.sort_unstable();
    if individual {
        let mut made = vec![];
        for fi in list {
            made.extend(inset_region(m, &[fi], thickness, depth, outset));
        }
        made
    } else {
        inset_region(m, &list, thickness, depth, outset)
    }
}

fn inset_region(m: &mut EMesh, list: &[usize], thickness: f32, depth: f32, outset: bool) -> Vec<usize> {
    if list.is_empty() {
        return vec![];
    }
    let normals: HashMap<usize, Vec3> = list.iter().map(|&i| (i, m.face_normal(&m.faces[i]))).collect();
    let mut uses: HashMap<Edge, u32> = HashMap::new();
    for &fi in list {
        for e in face_edges(&m.faces[fi]) {
            *uses.entry(e).or_default() += 1;
        }
    }
    let mut border: Vec<(u32, u32, usize)> = vec![];
    for &fi in list {
        let f = &m.faces[fi];
        let n = f.v.len();
        for k in 0..n {
            let (a, b) = (f.v[k], f.v[(k + 1) % n]);
            if uses[&edge_key(a, b)] == 1 {
                border.push((a, b, fi));
            }
        }
    }
    let mut inward: HashMap<u32, Vec<Vec3>> = HashMap::new();
    for &(a, b, fi) in &border {
        let d = normals[&fi].cross(v3(m.verts[b as usize]) - v3(m.verts[a as usize])).normalize_or_zero();
        inward.entry(a).or_default().push(d);
        inward.entry(b).or_default().push(d);
    }
    let sign = if outset { -1.0 } else { 1.0 };
    let mut moved: HashMap<u32, Vec3> = HashMap::new();
    for (&v, dirs) in &inward {
        let a = dirs[0];
        let b = dirs.get(1).copied().unwrap_or(a);
        let miter = (a + b) / (1.0 + a.dot(b)).max(0.12);
        moved.insert(v, v3(m.verts[v as usize]) + miter * thickness * sign);
    }
    let mut up: HashMap<u32, Vec3> = HashMap::new();
    for &fi in list {
        for &v in &m.faces[fi].v {
            *up.entry(v).or_default() += normals[&fi];
        }
    }
    let source: HashMap<usize, Face> = list.iter().map(|&i| (i, m.faces[i].clone())).collect();
    let shifted: HashMap<(usize, u32), ([f32; 2], Option<[f32; 3]>)> = list
        .iter()
        .flat_map(|&fi| {
            let f = &source[&fi];
            (0..f.v.len()).filter_map(|k| moved.get(&f.v[k]).map(|p| ((fi, f.v[k]), corner_data(m, f, k, *p)))).collect::<Vec<_>>()
        })
        .collect();
    let mut order: Vec<u32> = moved.keys().copied().collect();
    order.sort_unstable();
    let mut twin: HashMap<u32, u32> = HashMap::new();
    for v in order {
        m.verts.push(moved[&v].to_array());
        twin.insert(v, m.verts.len() as u32 - 1);
    }
    for &fi in list {
        let mut f = source[&fi].clone();
        for k in 0..f.v.len() {
            if let Some((uv, colour)) = shifted.get(&(fi, f.v[k])) {
                f.uv[k] = *uv;
                if let (Some(c), Some(new)) = (&mut f.c, colour) {
                    c[k] = *new;
                }
                f.v[k] = twin[&f.v[k]];
            }
        }
        m.faces[fi] = f;
    }
    if depth != 0.0 {
        let mut done: HashSet<u32> = HashSet::new();
        for &fi in list {
            let originals = source[&fi].v.clone();
            let now = m.faces[fi].v.clone();
            for (old, new) in originals.into_iter().zip(now) {
                if done.insert(new) {
                    let dir = up[&old].normalize_or_zero();
                    m.verts[new as usize] = (v3(m.verts[new as usize]) + dir * depth).to_array();
                }
            }
        }
    }
    let mut made = vec![];
    for (a, b, fi) in border {
        let f = &source[&fi];
        let at = |v: u32| f.v.iter().position(|x| *x == v).unwrap_or(0);
        let (ka, kb) = (at(a), at(b));
        let moved_uv = |v: u32, k: usize| shifted.get(&(fi, v)).map_or((f.uv[k], f.c.as_ref().map(|c| c[k])), |s| *s);
        let ((ua2, ca2), (ub2, cb2)) = (moved_uv(a, ka), moved_uv(b, kb));
        let mut quad = f.clone();
        quad.v = vec![a, b, twin[&b], twin[&a]];
        quad.uv = vec![f.uv[ka], f.uv[kb], ub2, ua2];
        quad.c = f.c.as_ref().map(|c| vec![c[ka], c[kb], cb2.unwrap_or(c[kb]), ca2.unwrap_or(c[ka])]);
        m.faces.push(quad);
        made.push(m.faces.len() - 1);
    }
    made
}

fn hermite(a: Vec3, na: Vec3, b: Vec3, nb: Vec3, t: f32) -> Vec3 {
    let d = b - a;
    let c1 = a + (d - na * na.dot(d)) / 3.0;
    let c2 = b - (d - nb * nb.dot(d)) / 3.0;
    let u = 1.0 - t;
    a * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + b * (t * t * t) - a.lerp(b, t)
}

pub fn subdivide_cuts(m: &mut EMesh, chosen: &HashSet<usize>, cuts: u32, smoothness: f32, fractal: f32, seed: u32) -> HashSet<usize> {
    let n = cuts.clamp(1, 64) as usize;
    let normals = meshplus::vertex_normals(m);
    let mut list: Vec<usize> = chosen.iter().copied().filter(|&i| i < m.faces.len()).collect();
    list.sort_unstable();
    let split: HashSet<Edge> = list.iter().flat_map(|&i| face_edges(&m.faces[i]).collect::<Vec<_>>()).collect();
    let mut ordered: Vec<Edge> = split.iter().copied().collect();
    ordered.sort_unstable();
    let rows = n + 1;
    let first_new = m.verts.len();
    let mut bulge: Vec<Vec3> = vec![];
    let mut span: Vec<f32> = vec![];
    let mut lean: Vec<Vec3> = vec![];
    let mut on_edge: HashMap<Edge, Vec<u32>> = HashMap::new();
    for e in ordered {
        let (a, b) = (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize]));
        let (na, nb) = (normals[e.0 as usize], normals[e.1 as usize]);
        let ids = (1..rows)
            .map(|k| {
                let t = k as f32 / rows as f32;
                m.verts.push(a.lerp(b, t).to_array());
                bulge.push(hermite(a, na, b, nb, t));
                span.push(a.distance(b) / rows as f32);
                lean.push(na.lerp(nb, t).normalize_or_zero());
                m.verts.len() as u32 - 1
            })
            .collect();
        on_edge.insert(e, ids);
    }
    let along = |on_edge: &HashMap<Edge, Vec<u32>>, a: u32, b: u32, k: usize| -> u32 {
        if k == 0 {
            a
        } else if k == rows {
            b
        } else if a < b {
            on_edge[&(a, b)][k - 1]
        } else {
            on_edge[&(b, a)][rows - k - 1]
        }
    };
    let offset_of = |bulge: &[Vec3], v: u32| if (v as usize) >= first_new { bulge[v as usize - first_new] } else { Vec3::ZERO };
    if !m.seams.is_empty() || !m.marks.is_empty() {
        let mut all: Vec<Edge> = on_edge.keys().copied().collect();
        all.sort_unstable();
        for e in all {
            m.split_marked(e.0, e.1, &on_edge[&e]);
        }
    }
    let mut made = HashSet::new();
    for &fi in &list {
        let f = m.faces[fi].clone();
        let l = f.v.len();
        let mut parts: Vec<Face> = vec![];
        let mix2 = |w: &[(usize, f32)]| w.iter().fold([0.0f32; 2], |a, (i, k)| [a[0] + f.uv[*i][0] * k, a[1] + f.uv[*i][1] * k]);
        let mix3 = |w: &[(usize, f32)]| {
            f.c.as_ref().map(|c| w.iter().fold([0.0f32; 3], |a, (i, k)| [a[0] + c[*i][0] * k, a[1] + c[*i][1] * k, a[2] + c[*i][2] * k]))
        };
        let quad = |corners: &[(u32, Vec<(usize, f32)>)]| {
            let mut q = f.clone();
            q.v = corners.iter().map(|c| c.0).collect();
            q.uv = corners.iter().map(|c| mix2(&c.1)).collect();
            q.c = f.c.as_ref().map(|_| corners.iter().map(|c| mix3(&c.1).unwrap_or([1.0; 3])).collect());
            q
        };
        if l == 4 {
            let mut grid: Vec<(u32, Vec<(usize, f32)>)> = Vec::with_capacity((rows + 1) * (rows + 1));
            let (va, vb, vc, vd) = (f.v[0], f.v[1], f.v[2], f.v[3]);
            for y in 0..=rows {
                for x in 0..=rows {
                    let (u, v) = (x as f32 / rows as f32, y as f32 / rows as f32);
                    let weights = vec![(0, (1.0 - u) * (1.0 - v)), (1, u * (1.0 - v)), (2, u * v), (3, (1.0 - u) * v)];
                    let id = if y == 0 {
                        along(&on_edge, va, vb, x)
                    } else if y == rows {
                        along(&on_edge, vd, vc, x)
                    } else if x == 0 {
                        along(&on_edge, va, vd, y)
                    } else if x == rows {
                        along(&on_edge, vb, vc, y)
                    } else {
                        let p = |i: u32| v3(m.verts[i as usize]);
                        let flat = p(va) * ((1.0 - u) * (1.0 - v)) + p(vb) * (u * (1.0 - v)) + p(vc) * (u * v) + p(vd) * ((1.0 - u) * v);
                        let sides = [
                            (along(&on_edge, va, vb, x), 1.0 - v),
                            (along(&on_edge, vd, vc, x), v),
                            (along(&on_edge, va, vd, y), 1.0 - u),
                            (along(&on_edge, vb, vc, y), u),
                        ];
                        let swell = sides.iter().map(|(i, w)| offset_of(&bulge, *i) * *w).sum::<Vec3>();
                        let size = (p(va).distance(p(vb)) + p(vb).distance(p(vc))) * 0.5 / rows as f32;
                        let facing = (normals[va as usize] * ((1.0 - u) * (1.0 - v))
                            + normals[vb as usize] * (u * (1.0 - v))
                            + normals[vc as usize] * (u * v)
                            + normals[vd as usize] * ((1.0 - u) * v))
                            .normalize_or_zero();
                        m.verts.push(flat.to_array());
                        bulge.push(swell);
                        span.push(size);
                        lean.push(facing);
                        m.verts.len() as u32 - 1
                    };
                    grid.push((id, weights));
                }
            }
            let at = |x: usize, y: usize| grid[y * (rows + 1) + x].clone();
            for y in 0..rows {
                for x in 0..rows {
                    parts.push(quad(&[at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)]));
                }
            }
        } else if l == 3 {
            let (va, vb, vc) = (f.v[0], f.v[1], f.v[2]);
            let mut grid: HashMap<(usize, usize), (u32, Vec<(usize, f32)>)> = HashMap::new();
            for j in 0..=rows {
                for i in 0..=rows - j {
                    let (u, v) = (i as f32 / rows as f32, j as f32 / rows as f32);
                    let weights = vec![(0, 1.0 - u - v), (1, u), (2, v)];
                    let id = if j == 0 {
                        along(&on_edge, va, vb, i)
                    } else if i == 0 {
                        along(&on_edge, va, vc, j)
                    } else if i + j == rows {
                        along(&on_edge, vb, vc, j)
                    } else {
                        let p = |k: u32| v3(m.verts[k as usize]);
                        let flat = p(va) * (1.0 - u - v) + p(vb) * u + p(vc) * v;
                        let sides = [along(&on_edge, va, vb, i + j / 2), along(&on_edge, va, vc, j + i / 2), along(&on_edge, vb, vc, j)];
                        let swell = sides.iter().map(|k| offset_of(&bulge, *k)).sum::<Vec3>() / 3.0;
                        let size = p(va).distance(p(vb)) / rows as f32;
                        let facing = (normals[va as usize] * (1.0 - u - v) + normals[vb as usize] * u + normals[vc as usize] * v)
                            .normalize_or_zero();
                        m.verts.push(flat.to_array());
                        bulge.push(swell);
                        span.push(size);
                        lean.push(facing);
                        m.verts.len() as u32 - 1
                    };
                    grid.insert((i, j), (id, weights));
                }
            }
            for j in 0..rows {
                for i in 0..rows - j {
                    parts.push(quad(&[grid[&(i, j)].clone(), grid[&(i + 1, j)].clone(), grid[&(i, j + 1)].clone()]));
                    if i + j + 2 <= rows {
                        parts.push(quad(&[grid[&(i + 1, j)].clone(), grid[&(i + 1, j + 1)].clone(), grid[&(i, j + 1)].clone()]));
                    }
                }
            }
        } else {
            let mut ring: Vec<(u32, Vec<(usize, f32)>)> = vec![];
            for k in 0..l {
                let next = (k + 1) % l;
                for s in 0..rows {
                    let t = s as f32 / rows as f32;
                    ring.push((along(&on_edge, f.v[k], f.v[next], s), vec![(k, 1.0 - t), (next, t)]));
                }
            }
            let centre = m.face_center(&f);
            m.verts.push(centre.to_array());
            let hub = m.verts.len() as u32 - 1;
            let facing = m.face_normal(&f);
            bulge.push(
                f.v.iter()
                    .enumerate()
                    .map(|(k, _)| offset_of(&bulge, along(&on_edge, f.v[k], f.v[(k + 1) % l], rows / 2 + rows % 2)))
                    .sum::<Vec3>()
                    / l as f32,
            );
            span.push(v3(m.verts[f.v[0] as usize]).distance(centre) / rows as f32);
            lean.push(facing);
            let hub_weights: Vec<(usize, f32)> = (0..l).map(|k| (k, 1.0 / l as f32)).collect();
            for k in 0..ring.len() {
                parts.push(quad(&[ring[k].clone(), ring[(k + 1) % ring.len()].clone(), (hub, hub_weights.clone())]));
            }
        }
        let mut parts = parts.into_iter();
        if let Some(first) = parts.next() {
            m.faces[fi] = first;
            made.insert(fi);
        }
        for part in parts {
            m.faces.push(part);
            made.insert(m.faces.len() - 1);
        }
    }
    for (fi, f) in m.faces.iter_mut().enumerate() {
        if made.contains(&fi) || !face_edges(f).any(|e| on_edge.contains_key(&e)) {
            continue;
        }
        let (mut v, mut uv, mut colour): (Vec<u32>, Vec<[f32; 2]>, Vec<[f32; 3]>) = (vec![], vec![], vec![]);
        let l = f.v.len();
        for k in 0..l {
            let next = (k + 1) % l;
            v.push(f.v[k]);
            uv.push(f.uv[k]);
            if let Some(c) = &f.c {
                colour.push(c[k]);
            }
            if !on_edge.contains_key(&edge_key(f.v[k], f.v[next])) {
                continue;
            }
            for s in 1..rows {
                let t = s as f32 / rows as f32;
                v.push(along(&on_edge, f.v[k], f.v[next], s));
                uv.push([f.uv[k][0] + (f.uv[next][0] - f.uv[k][0]) * t, f.uv[k][1] + (f.uv[next][1] - f.uv[k][1]) * t]);
                if let Some(c) = &f.c {
                    colour.push([0, 1, 2].map(|i| c[k][i] + (c[next][i] - c[k][i]) * t));
                }
            }
        }
        f.v = v;
        f.uv = uv;
        if f.c.is_some() {
            f.c = Some(colour);
        }
    }
    if smoothness != 0.0 || fractal != 0.0 {
        for i in first_new..m.verts.len() {
            let k = i - first_new;
            let rough = (meshplus::noise(seed, i as u32, 11) - 0.5) * 2.0 * fractal * span[k];
            m.verts[i] = (v3(m.verts[i]) + bulge[k] * smoothness + lean[k] * rough).to_array();
        }
    }
    made
}

pub fn flatten_faces(m: &mut EMesh, faces: &HashSet<usize>, factor: f32, repeat: u32) {
    let mut list: Vec<usize> = faces.iter().copied().filter(|&i| i < m.faces.len() && m.faces[i].v.len() > 3).collect();
    list.sort_unstable();
    for _ in 0..repeat.clamp(1, 200) {
        let mut pull: HashMap<u32, (Vec3, u32)> = HashMap::new();
        for &fi in &list {
            let f = &m.faces[fi];
            let c = m.face_center(f);
            let n = m.face_normal(f);
            for &v in &f.v {
                let p = v3(m.verts[v as usize]);
                let e = pull.entry(v).or_default();
                e.0 += n * (c - p).dot(n);
                e.1 += 1;
            }
        }
        for (v, (sum, count)) in pull {
            m.verts[v as usize] = (v3(m.verts[v as usize]) + sum / count as f32 * factor).to_array();
        }
    }
}

#[cfg(test)]
pub fn warp_of(m: &EMesh, f: &Face) -> f32 {
    let c = m.face_center(f);
    let n = m.face_normal(f);
    f.v.iter().map(|&v| (v3(m.verts[v as usize]) - c).dot(n).abs()).fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/meshcut/tests.rs"]
mod tests;
