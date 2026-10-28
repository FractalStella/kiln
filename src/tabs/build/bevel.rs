//! Edge bevel (one segment) for closed manifold meshes. Not present in the web original (emesh.js has no bevel); written for this port.
//!
//! Per touched vertex the incident edges are walked in fan order. Every face corner at the vertex is replaced by 1-2 new vertices:
//! corners between two beveled edges get an inset vertex, corners next to one beveled edge slide along their other edge, and
//! untouched corners get the slid points of their neighbours inserted (so the mesh stays watertight). A strip quad is added along every
//! beveled edge and a cap polygon closes each touched vertex.
use super::emesh::*;
use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// `faces[i]` = (face, corner) lying between edge `i` (towards `nb[i]`) and edge `i + 1` around the vertex.
struct Fan { v: u32, faces: Vec<(usize, usize)>, nb: Vec<u32>, bev: Vec<bool> }

fn fan_of(m: &EMesh, v: u32, corners: &[(usize, usize)], edges: &HashSet<Edge>) -> Option<Fan> {
    let n = corners.len(); if n < 3 { return None; }
    let prev_of = |c: (usize, usize)| { let f = &m.faces[c.0]; f.v[(c.1 + f.v.len() - 1) % f.v.len()] };
    let next_of = |c: (usize, usize)| { let f = &m.faces[c.0]; f.v[(c.1 + 1) % f.v.len()] };
    let mut by_prev: HashMap<u32, (usize, usize)> = HashMap::new(); for &c in corners { if by_prev.insert(prev_of(c), c).is_some() { return None; } }
    let mut order = vec![corners[0]]; let mut cur = corners[0];
    loop { let nx = next_of(cur); let Some(&c) = by_prev.get(&nx) else { return None }; if c == corners[0] { break; } if order.len() > n { return None; } order.push(c); cur = c; }
    if order.len() != n { return None; }
    let nb: Vec<u32> = order.iter().map(|&c| prev_of(c)).collect(); let bev = nb.iter().map(|&x| edges.contains(&edge_key(v, x))).collect();
    Some(Fan { v, faces: order, nb, bev })
}

/// Bevel `edges` by `w` (model units). Returns the number of beveled edges, or an error message.
pub fn bevel_edges(m: &mut EMesh, edges: &HashSet<Edge>, w: f32) -> Result<usize, String> {
    if edges.is_empty() { return Err("Select edges (or faces / verts) to bevel".into()); }
    let touched: HashSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
    let mut corners: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();
    for (fi, f) in m.faces.iter().enumerate() { for (k, &v) in f.v.iter().enumerate() { if touched.contains(&v) { corners.entry(v).or_default().push((fi, k)); } } }
    let mut bad: HashSet<u32> = HashSet::new();
    for &v in &touched { if corners.get(&v).and_then(|c| fan_of(m, v, c, edges)).is_none() { bad.insert(v); } }
    let edges: HashSet<Edge> = edges.iter().copied().filter(|e| !bad.contains(&e.0) && !bad.contains(&e.1)).collect();
    if edges.is_empty() { return Err("Bevel needs closed manifold edges (open borders are not supported)".into()); }
    let touched: HashSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
    let mut fans: HashMap<u32, Fan> = HashMap::new();
    for &v in &touched { if let Some(f) = corners.get(&v).and_then(|c| fan_of(m, v, c, &edges)) { fans.insert(v, f); } }
    let p = |m: &EMesh, i: u32| v3(m.verts[i as usize]);
    let mut repl: HashMap<(usize, usize), Vec<u32>> = HashMap::new(); let mut fan_ids: Vec<u32> = fans.keys().copied().collect(); fan_ids.sort_unstable();
    let mut caps: Vec<(u32, Vec<u32>)> = vec![];
    for &v in &fan_ids {
        let fan = &fans[&v]; let k = fan.nb.len(); let pv = p(m, v);
        let unit = |m: &EMesh, i: usize| -> (Vec3, f32) { let d = p(m, fan.nb[i]) - pv; let l = d.length().max(1e-9); (d / l, l) };
        let mut q: Vec<Option<u32>> = vec![None; k];
        for i in 0..k { if !fan.bev[i] && (fan.bev[(i + k - 1) % k] || fan.bev[(i + 1) % k]) { let (u, l) = unit(m, i); m.verts.push((pv + u * w.min(l * 0.45)).to_array()); q[i] = Some(m.verts.len() as u32 - 1); } }
        let mut cap: Vec<u32> = vec![];
        for i in 0..k {
            let (bp, bn) = (fan.bev[i], fan.bev[(i + 1) % k]); let key = fan.faces[i];
            let seq: Vec<u32> = match (bp, bn) {
                (true, true) => { let (u1, l1) = unit(m, i); let (u2, l2) = unit(m, (i + 1) % k); let ww = w.min(l1 * 0.45).min(l2 * 0.45); m.verts.push((pv + (u1 + u2) * ww).to_array()); vec![m.verts.len() as u32 - 1] }
                (true, false) => vec![q[(i + 1) % k].unwrap()],
                (false, true) => vec![q[i].unwrap()],
                (false, false) => { let (a, b) = (q[i], q[(i + 1) % k]); let mut s = vec![]; if let Some(a) = a { s.push(a); } if a.is_none() || b.is_none() { s.push(v); } if let Some(b) = b { s.push(b); } s }
            };
            cap.extend(seq.iter().copied()); repl.insert(key, seq);
        }
        let mut c2: Vec<u32> = vec![]; for x in cap { if c2.last() != Some(&x) { c2.push(x); } } while c2.len() > 1 && c2.first() == c2.last() { c2.pop(); }
        caps.push((v, c2));
    }
    // strips (one per beveled edge)
    let mut strips: Vec<(Vec<u32>, [usize; 2])> = vec![];
    let mut ed: Vec<Edge> = edges.iter().copied().collect(); ed.sort_unstable();
    for (a, b) in ed {
        let (fa, fb) = (&fans[&a], &fans[&b]); let (Some(j), Some(jb)) = (fa.nb.iter().position(|&x| x == b), fb.nb.iter().position(|&x| x == a)) else { continue };
        let (ka, kb) = (fa.nb.len(), fb.nb.len());
        let (fr_a, fl_a) = (fa.faces[j], fa.faces[(j + ka - 1) % ka]); let (fl_b, fr_b) = (fb.faces[jb], fb.faces[(jb + kb - 1) % kb]);
        let (Some(ra), Some(la), Some(lb), Some(rb)) = (repl.get(&fr_a).and_then(|s| s.first().copied()), repl.get(&fl_a).and_then(|s| s.last().copied()), repl.get(&fl_b).and_then(|s| s.first().copied()), repl.get(&fr_b).and_then(|s| s.last().copied())) else { continue };
        strips.push((vec![ra, la, lb, rb], [fr_a.0, fl_a.0]));
    }
    // normals of the old faces (new vertices were only appended, so old indices stay valid)
    let old = std::mem::take(&mut m.faces);
    let face_n: Vec<Vec3> = { let tmp = EMesh { verts: m.verts.clone(), faces: old.clone() }; old.iter().map(|f| tmp.face_normal(f)).collect() };
    let interp = |m: &EMesh, f: &Face, k: usize, pos: Vec3| -> ([f32; 2], Option<[f32; 3]>) {
        let n = f.v.len(); let (a, b, c) = (v3(m.verts[f.v[k] as usize]), v3(m.verts[f.v[(k + n - 1) % n] as usize]), v3(m.verts[f.v[(k + 1) % n] as usize]));
        let (e1, e2, d) = (b - a, c - a, pos - a); let (d11, d12, d22, d1, d2) = (e1.dot(e1), e1.dot(e2), e2.dot(e2), d.dot(e1), d.dot(e2)); let det = d11 * d22 - d12 * d12;
        let (s, t) = if det.abs() < 1e-12 { (0.0, 0.0) } else { ((d1 * d22 - d2 * d12) / det, (d2 * d11 - d1 * d12) / det) };
        let uv = |i: usize| f.uv.get(i).copied().unwrap_or([0.0; 2]); let (u0, u1, u2) = (uv(k), uv((k + n - 1) % n), uv((k + 1) % n));
        let col = f.c.as_ref().map(|cc| { let (c0, c1, c2) = (cc[k], cc[(k + n - 1) % n], cc[(k + 1) % n]); [0, 1, 2].map(|i| c0[i] + s * (c1[i] - c0[i]) + t * (c2[i] - c0[i])) });
        ([u0[0] + s * (u1[0] - u0[0]) + t * (u2[0] - u0[0]), u0[1] + s * (u1[1] - u0[1]) + t * (u2[1] - u0[1])], col)
    };
    let mut nf: Vec<Face> = Vec::with_capacity(old.len() + strips.len() + caps.len());
    for (fi, f) in old.iter().enumerate() {
        let (mut v, mut uv, mut col): (Vec<u32>, Vec<[f32; 2]>, Vec<[f32; 3]>) = (vec![], vec![], vec![]);
        for k in 0..f.v.len() {
            match repl.get(&(fi, k)) {
                None => { v.push(f.v[k]); uv.push(f.uv.get(k).copied().unwrap_or([0.0; 2])); if let Some(c) = &f.c { col.push(c[k]); } }
                Some(seq) => for &nv in seq { v.push(nv); let (u, c) = interp(m, f, k, p(m, nv)); uv.push(u); if let Some(c) = c { col.push(c); } },
            }
        }
        let mut g = f.clone(); g.v = v; g.uv = uv; g.c = if f.c.is_some() { Some(col) } else { None }; nf.push(g);
    }
    let nrm_of = |m: &EMesh, vs: &[u32]| -> Vec3 { let mut n = Vec3::ZERO; for i in 0..vs.len() { let (a, b) = (p(m, vs[i]), p(m, vs[(i + 1) % vs.len()])); n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)); } n };
    for (mut vs, adj) in strips { let want = face_n[adj[0]] + face_n[adj[1]]; if nrm_of(m, &vs).dot(want) < 0.0 { vs.reverse(); } let mut f = Face::new(vs, old[adj[0]].m); f.tx.auto = true; nf.push(f); }
    for (v, cap) in caps {
        if cap.len() < 3 { continue; } let fan = &fans[&v]; let want: Vec3 = fan.faces.iter().map(|c| face_n[c.0]).sum(); let mut vs = cap; if nrm_of(m, &vs).dot(want) < 0.0 { vs.reverse(); }
        let mt = fan.faces.iter().find_map(|c| old[c.0].m); let mut f = Face::new(vs, mt); f.tx.auto = true; nf.push(f);
    }
    m.faces = nf; remove_degenerate(m); compact(m);
    Ok(edges.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edge_use(m: &EMesh) -> HashMap<Edge, i32> { let mut h = HashMap::new(); for f in &m.faces { for i in 0..f.v.len() { *h.entry(edge_key(f.v[i], f.v[(i + 1) % f.v.len()])).or_insert(0) += 1; } } h }
    fn volume(m: &EMesh) -> f32 { let mut v = 0.0; for f in &m.faces { for i in 1..f.v.len() - 1 { let (a, b, c) = (v3(m.verts[f.v[0] as usize]), v3(m.verts[f.v[i] as usize]), v3(m.verts[f.v[i + 1] as usize])); v += a.dot(b.cross(c)) / 6.0; } } v }
    fn check(m: &EMesh) { for (e, n) in edge_use(m) { assert_eq!(n, 2, "edge {e:?} used {n} times (not watertight)"); } assert!(volume(m) > 0.0, "outward orientation, volume {}", volume(m)); }
    #[test] fn bevel_one_edge_of_a_box() {
        let mut m = make_box(2.0, 2.0, 2.0); let et = EdgeTable::build(&m); let e = et.edges[0]; let v0 = volume(&m); check(&m);
        let n = bevel_edges(&mut m, &[e].into(), 0.2).unwrap(); assert_eq!(n, 1); check(&m); assert!(volume(&m) < v0 && volume(&m) > v0 * 0.9, "{} vs {v0}", volume(&m));
    }
    #[test] fn bevel_all_edges_of_a_box() {
        let mut m = make_box(2.0, 2.0, 2.0); let et = EdgeTable::build(&m); let all: HashSet<Edge> = et.edges.iter().copied().collect();
        bevel_edges(&mut m, &all, 0.2).unwrap(); check(&m); assert_eq!(m.faces.len(), 6 + 12 + 8); assert_eq!(m.verts.len(), 24);
    }
    #[test] fn bevel_corner_edges_and_cylinder_ring() {
        let mut m = make_box(1.0, 1.0, 1.0); let et = EdgeTable::build(&m); let c = et.edges[0].0; let some: HashSet<Edge> = et.edges.iter().copied().filter(|e| e.0 == c || e.1 == c).collect(); assert_eq!(some.len(), 3);
        bevel_edges(&mut m, &some, 0.1).unwrap(); check(&m);
        let mut cy = make_cylinder(1.0, 2.0, 8, true, true, None); let et = EdgeTable::build(&cy); let top: HashSet<Edge> = et.edges.iter().copied().filter(|e| cy.verts[e.0 as usize][1] > 0.9 && cy.verts[e.1 as usize][1] > 0.9).collect(); assert_eq!(top.len(), 8);
        bevel_edges(&mut cy, &top, 0.1).unwrap(); check(&cy);
    }
}
