//! Knife cuts and Catmull-Clark subdivision.
use super::emesh::*;
use glam::Vec3;
use std::collections::HashMap;

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] }
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t) }

/// New vertex on edge a-b (`t` from a), added to every face using that edge so no T-junction is left.
fn insert_on_edge(m: &mut EMesh, a: u32, b: u32, t: f32) -> u32 {
    let p = v3(m.verts[a as usize]).lerp(v3(m.verts[b as usize]), t); m.verts.push(p.to_array()); let id = m.verts.len() as u32 - 1;
    for f in &mut m.faces { let n = f.v.len(); for i in 0..n { let j = (i + 1) % n; let (x, y) = (f.v[i], f.v[j]); if edge_key(x, y) != edge_key(a, b) { continue; }
        let u = if x == a { t } else { 1.0 - t }; let uv = lerp2(f.uv[i], f.uv[j], u); f.uv.insert(i + 1, uv); if let Some(c) = &mut f.c { let k = lerp3(c[i], c[j], u); c.insert(i + 1, k); } f.v.insert(i + 1, id); break; } }
    id
}
/// Split a face along the chord a-b. False if they are neighbours (the edge is already there).
fn split_face(m: &mut EMesh, fi: usize, a: u32, b: u32) -> bool {
    let f = m.faces[fi].clone(); let n = f.v.len(); let (Some(i), Some(j)) = (f.v.iter().position(|v| *v == a), f.v.iter().position(|v| *v == b)) else { return false };
    let (lo, hi) = (i.min(j), i.max(j)); if hi - lo <= 1 || hi - lo == n - 1 { return false; }
    let part = |ids: Vec<usize>| { let mut q = f.clone(); q.v = ids.iter().map(|k| f.v[*k]).collect(); q.uv = ids.iter().map(|k| f.uv[*k]).collect(); q.c = f.c.as_ref().map(|c| ids.iter().map(|k| c[*k]).collect()); q };
    m.faces[fi] = part((lo..=hi).collect()); let other = part((hi..n).chain(0..=lo).collect()); m.faces.push(other); true
}
/// The vertex at `p`, creating it if `p` lies on an edge.
fn resolve(m: &mut EMesh, p: Vec3, eps: f32) -> Option<u32> {
    if let Some(i) = m.faces.iter().flat_map(|f| f.v.iter().copied()).find(|i| v3(m.verts[*i as usize]).distance(p) <= eps) { return Some(i); }
    let mut best: Option<(f32, u32, u32, f32)> = None;
    for f in &m.faces { let n = f.v.len(); for i in 0..n { let (a, b) = (f.v[i], f.v[(i + 1) % n]); let (pa, pb) = (v3(m.verts[a as usize]), v3(m.verts[b as usize])); let e = pb - pa; let l = e.length_squared(); if l < 1e-12 { continue; }
        let t = ((p - pa).dot(e) / l).clamp(0.0, 1.0); let d = (pa + e * t).distance(p); if d <= eps && best.is_none_or(|x| d < x.0) { best = Some((d, a, b, t)); } } }
    best.map(|(_, a, b, t)| insert_on_edge(m, a, b, t))
}
fn is_front(m: &EMesh, f: &Face, eye: Vec3) -> bool { (m.face_center(f) - eye).dot(m.face_normal(f)) < 0.0 }

/// Cut from v1 to v2 across the surface facing the eye, along the plane through the eye and both points (a straight line on screen).
fn connect(m: &mut EMesh, v1: u32, v2: u32, eye: Vec3, eps: f32) -> Result<usize, String> {
    let (p1, p2) = (v3(m.verts[v1 as usize]), v3(m.verts[v2 as usize])); let len = p1.distance(p2); if len <= eps { return Ok(0); } let dn = (p2 - p1) / len;
    let n = (p1 - eye).cross(p2 - eye).normalize_or_zero(); if n == Vec3::ZERO { return Err("Look at the cut from another angle: it lines up with the view".into()); }
    let (mut cur, mut prog, mut cuts) = (v1, 0.0f32, 0);
    for _ in 0..100_000 {
        if cur == v2 { return Ok(cuts); }
        let shared: Vec<usize> = (0..m.faces.len()).filter(|i| m.faces[*i].v.contains(&cur) && m.faces[*i].v.contains(&v2)).collect();
        if let Some(fi) = shared.iter().copied().find(|i| is_front(m, &m.faces[*i], eye)).or(shared.first().copied()) { if split_face(m, fi, cur, v2) { cuts += 1; } return Ok(cuts); }
        let mut best: Option<(f32, usize, u32, u32, f32, f32)> = None; let cp = v3(m.verts[cur as usize]);
        for front_only in [true, false] {
            for (fi, f) in m.faces.iter().enumerate() { if !f.v.contains(&cur) || (front_only && !is_front(m, f, eye)) { continue; } let l = f.v.len();
                for i in 0..l { let (a, b) = (f.v[i], f.v[(i + 1) % l]); if a == cur || b == cur { continue; } let (pa, pb) = (v3(m.verts[a as usize]), v3(m.verts[b as usize])); let (sa, sb) = ((pa - p1).dot(n), (pb - p1).dot(n));
                    if (sa > eps && sb > eps) || (sa < -eps && sb < -eps) || (sa - sb).abs() < 1e-9 { continue; } let t = (sa / (sa - sb)).clamp(0.0, 1.0); let x = pa.lerp(pb, t); let pr = (x - p1).dot(dn);
                    if pr <= prog + eps || pr > len + eps { continue; } let al = (x - cp).normalize_or_zero().dot(dn); if best.is_none_or(|q| al > q.0) { best = Some((al, fi, a, b, t, pr)); } } }
            if best.is_some() { break; }
        }
        let Some((_, fi, a, b, t, pr)) = best else { return Err("The cut leaves the surface: click points closer together".into()) };
        let x = if t < 1e-3 { a } else if t > 1.0 - 1e-3 { b } else { insert_on_edge(m, a, b, t) };
        if split_face(m, fi, cur, x) { cuts += 1; } cur = x; prog = pr;
    }
    Err("The cut did not finish".into())
}
/// Knife: `pts` lie on vertices or edges, in the mesh's local space; `eye` is the camera in that space.
pub fn cut_path(src: &EMesh, pts: &[Vec3], eye: Vec3) -> Result<EMesh, String> {
    let mut m = src.clone(); let b = m.bounds(); let eps = (b.max.distance(b.min) * 1e-4).max(1e-5); let mut cuts = 0;
    let mut prev = resolve(&mut m, pts[0], eps).ok_or("A knife point is no longer on the mesh")?;
    for p in &pts[1..] { let v = resolve(&mut m, *p, eps).ok_or("A knife point is no longer on the mesh")?; cuts += connect(&mut m, prev, v, eye, eps)?; prev = v; }
    if cuts == 0 { return Err("Nothing to cut: pick points across a face, not along an edge".into()); }
    Ok(m)
}

/// Catmull-Clark: one level of smooth subdivision. Open borders stay borders.
pub fn catmull_clark(m: &EMesh) -> EMesh {
    let n = m.verts.len(); let fp: Vec<Vec3> = m.faces.iter().map(|f| m.face_center(f)).collect();
    let mut edges: HashMap<Edge, (Vec3, u32)> = HashMap::new();
    let (mut fsum, mut fcnt, mut rsum, mut rcnt, mut bsum, mut bcnt) = (vec![Vec3::ZERO; n], vec![0u32; n], vec![Vec3::ZERO; n], vec![0u32; n], vec![Vec3::ZERO; n], vec![0u32; n]);
    for (fi, f) in m.faces.iter().enumerate() { for (i, v) in f.v.iter().enumerate() { let e = edges.entry(edge_key(*v, f.v[(i + 1) % f.v.len()])).or_insert((Vec3::ZERO, 0)); e.0 += fp[fi]; e.1 += 1; fsum[*v as usize] += fp[fi]; fcnt[*v as usize] += 1; } }
    for (e, (_, c)) in &edges { let (a, b) = (e.0 as usize, e.1 as usize); let (pa, pb) = (v3(m.verts[a]), v3(m.verts[b])); let mid = (pa + pb) * 0.5; rsum[a] += mid; rcnt[a] += 1; rsum[b] += mid; rcnt[b] += 1; if *c != 2 { bsum[a] += pb; bcnt[a] += 1; bsum[b] += pa; bcnt[b] += 1; } }
    let mut out = EMesh::default();
    out.verts = (0..n).map(|i| { let p = v3(m.verts[i]); let k = fcnt[i] as f32; (if bcnt[i] == 2 { p * 0.75 + bsum[i] * 0.125 } else if bcnt[i] > 0 || fcnt[i] < 3 { p } else { (fsum[i] / k + rsum[i] / rcnt[i] as f32 * 2.0 + p * (k - 3.0)) / k }).to_array() }).collect();
    let fbase = out.verts.len() as u32; out.verts.extend(fp.iter().map(|p| p.to_array()));
    let mut emap: HashMap<Edge, u32> = HashMap::new();
    for (e, (s, c)) in &edges { let mid = (v3(m.verts[e.0 as usize]) + v3(m.verts[e.1 as usize])) * 0.5; let p = if *c == 2 { (mid * 2.0 + *s) * 0.25 } else { mid }; out.verts.push(p.to_array()); emap.insert(*e, out.verts.len() as u32 - 1); }
    for (fi, f) in m.faces.iter().enumerate() { let l = f.v.len(); let k = 1.0 / l as f32;
        let uvc = f.uv.iter().fold([0.0f32; 2], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k]); let cc = f.c.as_ref().map(|c| c.iter().fold([0.0f32; 3], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k, a[2] + u[2] * k]));
        for i in 0..l { let (nx, pv) = ((i + 1) % l, (i + l - 1) % l);
            let mut q = Face::new(vec![f.v[i], emap[&edge_key(f.v[i], f.v[nx])], fbase + fi as u32, emap[&edge_key(f.v[pv], f.v[i])]], f.m); q.tx = f.tx; q.tag = f.tag;
            q.uv = vec![f.uv[i], lerp2(f.uv[i], f.uv[nx], 0.5), uvc, lerp2(f.uv[pv], f.uv[i], 0.5)];
            if let (Some(c), Some(cc)) = (&f.c, cc) { q.c = Some(vec![c[i], lerp3(c[i], c[nx], 0.5), cc, lerp3(c[pv], c[i], 0.5)]); }
            out.faces.push(q); } }
    out
}
