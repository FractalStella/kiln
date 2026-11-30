use super::{emesh::{self, v3, EMesh}, unwrap};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

pub type Corner = (usize, usize);

fn at(m: &EMesh, c: Corner) -> Vec2 { Vec2::from(m.faces[c.0].uv[c.1]) }
fn put(m: &mut EMesh, c: Corner, p: Vec2) { m.faces[c.0].uv[c.1] = p.to_array(); m.faces[c.0].tx.auto = false; }
fn valid(m: &EMesh, c: &Corner) -> bool { c.0 < m.faces.len() && c.1 < m.faces[c.0].uv.len() }
fn sorted(corners: &HashSet<Corner>) -> Vec<Corner> { let mut v: Vec<Corner> = corners.iter().copied().collect(); v.sort_unstable(); v }

pub fn cube_project(m: &mut EMesh, faces: &[usize]) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &f in faces { for &v in &m.faces[f].v { let p = v3(m.verts[v as usize]); lo = lo.min(p); hi = hi.max(p); } }
    let size = (hi - lo).max_element().max(1e-6);
    for &f in faces {
        let normal = m.face_normal(&m.faces[f]); let a = normal.abs();
        let uv: Vec<[f32; 2]> = m.faces[f].v.iter().map(|&v| {
            let p = (v3(m.verts[v as usize]) - lo) / size;
            let (u, w) = if a.y >= a.x && a.y >= a.z { (p.x, if normal.y > 0.0 { 1.0 - p.z } else { p.z }) } else if a.x >= a.z { (if normal.x > 0.0 { 1.0 - p.z } else { p.z }, p.y) } else { (if normal.z > 0.0 { p.x } else { 1.0 - p.x }, p.y) };
            [u, w]
        }).collect();
        m.faces[f].uv = uv; m.faces[f].tx.auto = false;
    }
}

pub fn reset(m: &mut EMesh, faces: &[usize]) {
    for &f in faces {
        let n = m.faces[f].v.len();
        let uv = if n == 4 { vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] } else if n == 3 { vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]] } else { (0..n).map(|k| { let a = std::f32::consts::TAU * k as f32 / n as f32; [0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5] }).collect() };
        m.faces[f].uv = uv; m.faces[f].tx.auto = false;
    }
}

pub fn follow_active(m: &mut EMesh, faces: &[usize], active: usize) -> Result<usize, &'static str> {
    if !faces.contains(&active) || m.faces[active].v.len() != 4 { return Err("The active face must be a selected quad. Click it last"); }
    let wanted: HashSet<usize> = faces.iter().copied().filter(|&f| m.faces[f].v.len() == 4).collect();
    let mut users: HashMap<emesh::Edge, Vec<usize>> = HashMap::new();
    for &f in &wanted { let v = &m.faces[f].v; for k in 0..4 { users.entry(emesh::edge_key(v[k], v[(k + 1) % 4])).or_default().push(f); } }
    let mut done: HashSet<usize> = [active].into(); let mut queue = std::collections::VecDeque::from([active]);
    m.faces[active].tx.auto = false;
    while let Some(f) = queue.pop_front() {
        for k in 0..4 {
            let (a, b) = (m.faces[f].v[k], m.faces[f].v[(k + 1) % 4]);
            let Some(list) = users.get(&emesh::edge_key(a, b)) else { continue };
            for g in list.clone() {
                if done.contains(&g) { continue; }
                let (ka, kb) = (k, (k + 1) % 4); let (behind_a, behind_b) = ((k + 3) % 4, (k + 2) % 4);
                let (ua, ub) = (at(m, (f, ka)), at(m, (f, kb))); let (away_a, away_b) = (ua - at(m, (f, behind_a)), ub - at(m, (f, behind_b)));
                let gv = m.faces[g].v.clone();
                let (Some(ia), Some(ib)) = (gv.iter().position(|x| *x == a), gv.iter().position(|x| *x == b)) else { continue };
                let other = |from: usize, not: usize| { let (p, n) = ((from + 3) % 4, (from + 1) % 4); if p == not { n } else { p } };
                let (fa, fb) = (other(ia, ib), other(ib, ia));
                let p = |v: u32| v3(m.verts[v as usize]);
                let before = (p(a).distance(p(m.faces[f].v[behind_a])) + p(b).distance(p(m.faces[f].v[behind_b]))).max(1e-6);
                let ratio = (p(a).distance(p(gv[fa])) + p(b).distance(p(gv[fb]))) / before;
                put(m, (g, ia), ua); put(m, (g, ib), ub); put(m, (g, fa), ua + away_a * ratio); put(m, (g, fb), ub + away_b * ratio);
                done.insert(g); queue.push_back(g);
            }
        }
    }
    Ok(done.len())
}

pub fn pin(m: &mut EMesh, corners: &HashSet<Corner>, on: bool) -> usize {
    let mut n = 0;
    for c in sorted(corners) { if !valid(m, &c) || c.1 >= 16 { continue; } let bit = 1u16 << c.1; let f = &mut m.faces[c.0]; let had = f.pins & bit != 0; if had != on { f.pins ^= bit; n += 1; } }
    n
}
pub fn pinned(m: &EMesh, c: Corner) -> bool { c.1 < 16 && m.faces[c.0].pins & (1 << c.1) != 0 }

fn by_vertex(m: &EMesh, corners: &HashSet<Corner>) -> Vec<(u32, Vec<Corner>)> {
    let mut out: HashMap<u32, Vec<Corner>> = HashMap::new();
    for c in sorted(corners) { if valid(m, &c) { out.entry(m.faces[c.0].v[c.1]).or_default().push(c); } }
    let mut list: Vec<(u32, Vec<Corner>)> = out.into_iter().collect(); list.sort_by_key(|x| x.0); list
}

pub fn weld(m: &mut EMesh, corners: &HashSet<Corner>) -> usize {
    let mut n = 0;
    for (_, group) in by_vertex(m, corners) {
        if group.len() < 2 { continue; }
        let fixed = group.iter().copied().find(|&c| pinned(m, c));
        let middle = fixed.map_or_else(|| group.iter().map(|&c| at(m, c)).sum::<Vec2>() / group.len() as f32, |c| at(m, c));
        for c in group { if at(m, c).distance(middle) > 1e-6 { n += 1; } put(m, c, middle); }
    }
    n
}

pub fn align(m: &mut EMesh, corners: &HashSet<Corner>, axis: usize, how: u8) -> usize {
    let list: Vec<Corner> = sorted(corners).into_iter().filter(|c| valid(m, c)).collect();
    if list.len() < 2 { return 0; }
    let k = axis.min(1);
    let values: Vec<f32> = list.iter().map(|&c| at(m, c)[k]).collect();
    let target = match how { 0 => values.iter().copied().fold(f32::MAX, f32::min), 2 => values.iter().copied().fold(f32::MIN, f32::max), _ => values.iter().sum::<f32>() / values.len() as f32 };
    for &c in &list { let mut p = at(m, c); p[k] = target; put(m, c, p); }
    list.len()
}

pub fn straighten(m: &mut EMesh, corners: &HashSet<Corner>) -> usize {
    let list: Vec<Corner> = sorted(corners).into_iter().filter(|c| valid(m, c)).collect();
    if list.len() < 3 { return 0; }
    let middle = list.iter().map(|&c| at(m, c)).sum::<Vec2>() / list.len() as f32;
    let (mut xx, mut xy, mut yy) = (0.0f32, 0.0, 0.0);
    for &c in &list { let d = at(m, c) - middle; xx += d.x * d.x; xy += d.x * d.y; yy += d.y * d.y; }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy); let along = Vec2::new(angle.cos(), angle.sin());
    for &c in &list { let d = at(m, c) - middle; put(m, c, middle + along * d.dot(along)); }
    list.len()
}

fn similarity(pairs: &[(Vec2, Vec2)]) -> Option<(Vec2, Vec2, Vec2)> {
    let n = pairs.len() as f32; if pairs.len() < 2 { return None; }
    let (from, to) = pairs.iter().fold((Vec2::ZERO, Vec2::ZERO), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let (mut re, mut im, mut size) = (0.0, 0.0, 0.0);
    for &(x, y) in pairs { let (x, y) = (x - from, y - to); re += x.dot(y); im += x.perp_dot(y); size += x.length_squared(); }
    (size > 1e-12).then(|| (from, to, Vec2::new(re / size, im / size)))
}
fn moved(t: &(Vec2, Vec2, Vec2), p: Vec2) -> Vec2 { let d = p - t.0; t.1 + Vec2::new(d.x * t.2.x - d.y * t.2.y, d.x * t.2.y + d.y * t.2.x) }

pub fn stitch(m: &mut EMesh, faces: &[usize], corners: &HashSet<Corner>) -> Result<usize, &'static str> {
    let islands = unwrap::uv_islands(m, faces);
    let home: HashMap<usize, usize> = islands.iter().enumerate().flat_map(|(i, f)| f.iter().map(move |&f| (f, i))).collect();
    let mut weight = vec![0usize; islands.len()]; for c in corners { if let Some(&i) = home.get(&c.0) { weight[i] += 1; } }
    let Some(base) = (0..islands.len()).filter(|&i| weight[i] > 0).max_by_key(|&i| (weight[i], std::cmp::Reverse(i))) else { return Err("Select the edge or points to stitch from") };
    let mut wanted: HashMap<u32, Vec2> = HashMap::new();
    for c in sorted(corners) { if valid(m, &c) && home.get(&c.0) == Some(&base) { wanted.insert(m.faces[c.0].v[c.1], at(m, c)); } }
    let mut joined = 0;
    for (i, island) in islands.iter().enumerate() {
        if i == base { continue; }
        let mut found: HashMap<u32, Vec<Corner>> = HashMap::new();
        for &f in island { for (k, v) in m.faces[f].v.iter().enumerate() { if wanted.contains_key(v) { found.entry(*v).or_default().push((f, k)); } } }
        let mut keys: Vec<u32> = found.keys().copied().collect(); keys.sort_unstable();
        let pairs: Vec<(Vec2, Vec2)> = keys.iter().map(|v| (at(m, found[v][0]), wanted[v])).collect();
        let Some(t) = similarity(&pairs) else { continue };
        for &f in island { for k in 0..m.faces[f].uv.len() { let p = moved(&t, at(m, (f, k))); put(m, (f, k), p); } }
        for v in keys { for c in &found[&v] { put(m, *c, wanted[&v]); } }
        joined += 1;
    }
    if joined == 0 { return Err("No other island shares two or more of those points"); }
    Ok(joined)
}

fn clusters(m: &EMesh, faces: &[usize]) -> (Vec<Vec<Corner>>, HashMap<Corner, usize>) {
    let mut seen: HashMap<(u32, i64, i64), usize> = HashMap::new(); let mut list: Vec<Vec<Corner>> = vec![]; let mut of = HashMap::new();
    for &f in faces { for k in 0..m.faces[f].v.len() {
        let u = m.faces[f].uv[k]; let key = (m.faces[f].v[k], (u[0] * 100_000.0).round() as i64, (u[1] * 100_000.0).round() as i64);
        let i = *seen.entry(key).or_insert_with(|| { list.push(vec![]); list.len() - 1 });
        list[i].push((f, k)); of.insert((f, k), i);
    } }
    (list, of)
}

pub fn relax(m: &mut EMesh, faces: &[usize], only: &HashSet<Corner>, repeat: u32) -> usize {
    let (list, of) = clusters(m, faces);
    let mut links: Vec<HashMap<usize, f32>> = vec![HashMap::new(); list.len()];
    let mut uses: HashMap<(usize, usize), u32> = HashMap::new();
    for &f in faces {
        let n = m.faces[f].v.len();
        for k in 0..n { let (a, b) = (of[&(f, k)], of[&(f, (k + 1) % n)]); *uses.entry((a.min(b), a.max(b))).or_default() += 1; }
        for i in 1..n.saturating_sub(1) {
            let tri = [0, i, i + 1];
            for r in 0..3 {
                let (c, x, y) = (tri[r], tri[(r + 1) % 3], tri[(r + 2) % 3]);
                let p = |k: usize| v3(m.verts[m.faces[f].v[k] as usize]);
                let (ex, ey) = (p(x) - p(c), p(y) - p(c)); let half = (ex.angle_between(ey) * 0.5).tan().clamp(0.0, 50.0);
                for (other, edge) in [(x, ex), (y, ey)] { let w = half / edge.length().max(1e-6); *links[of[&(f, c)]].entry(of[&(f, other)]).or_default() += w; }
            }
        }
    }
    let mut border = vec![false; list.len()]; for ((a, b), n) in &uses { if *n == 1 { border[*a] = true; border[*b] = true; } }
    let held: Vec<bool> = list.iter().enumerate().map(|(i, g)| border[i] || g.iter().any(|&c| pinned(m, c)) || (!only.is_empty() && !g.iter().any(|c| only.contains(c)))).collect();
    let mut place: Vec<Vec2> = list.iter().map(|g| at(m, g[0])).collect();
    let ordered: Vec<Vec<(usize, f32)>> = links.into_iter().map(|l| { let mut v: Vec<(usize, f32)> = l.into_iter().collect(); v.sort_by_key(|x| x.0); v }).collect();
    for _ in 0..repeat.min(2000) {
        for i in 0..list.len() {
            if held[i] { continue; }
            let (mut sum, mut total) = (Vec2::ZERO, 0.0);
            for &(j, w) in &ordered[i] { if w.is_finite() { sum += place[j] * w; total += w; } }
            if total > 1e-9 { place[i] = sum / total; }
        }
    }
    let mut moved = 0;
    for (i, g) in list.iter().enumerate() { if !held[i] { moved += 1; for &c in g { put(m, c, place[i]); } } }
    moved
}

pub fn stretch(m: &EMesh, f: usize) -> f32 {
    let face = &m.faces[f]; let n = face.v.len(); if n < 3 { return 0.0; }
    let mut total = 0.0;
    for k in 0..n {
        let (p, q) = ((k + n - 1) % n, (k + 1) % n);
        let s = |i: usize| v3(m.verts[face.v[i] as usize]); let t = |i: usize| Vec2::from(face.uv[i]);
        let solid = (s(p) - s(k)).angle_between(s(q) - s(k));
        let (a, b) = (t(p) - t(k), t(q) - t(k));
        let flat = if a.length() < 1e-7 || b.length() < 1e-7 { 0.0 } else { a.angle_to(b).abs() };
        if solid.is_finite() { total += (solid - flat).abs(); }
    }
    (total / n as f32 / 0.6).clamp(0.0, 1.0)
}

pub fn heat(amount: f32) -> [u8; 3] {
    let t = amount.clamp(0.0, 1.0);
    let stops = [[30.0, 80.0, 190.0], [40.0, 170.0, 120.0], [230.0, 200.0, 60.0], [215.0, 60.0, 40.0]];
    let x = t * 3.0; let i = (x.floor() as usize).min(2); let f = x - i as f32;
    [0, 1, 2].map(|c| (stops[i][c] + (stops[i + 1][c] - stops[i][c]) * f) as u8)
}

pub fn checker_pixels(size: u32) -> Vec<u8> {
    let size = size.max(64); let cell = size / 8;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size { for x in 0..size {
        let (cx, cy) = (x / cell, y / cell); let dark = (cx + cy) % 2 == 1;
        let hue = [(cx * 28 + 40) as u8, (cy * 24 + 60) as u8, 150];
        let rim = x % cell == 0 || y % cell == 0 || (x % cell < cell / 3 && y % cell < cell / 12);
        let c = if rim { [245, 245, 245] } else if dark { [hue[0] / 3 + 20, hue[1] / 3 + 20, hue[2] / 3 + 20] } else { hue };
        out.extend_from_slice(&[c[0], c[1], c[2], 255]);
    } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(m: &EMesh) -> Vec<usize> { (0..m.faces.len()).collect() }
    fn corners_of(m: &EMesh, f: usize) -> HashSet<Corner> { (0..m.faces[f].v.len()).map(|k| (f, k)).collect() }

    #[test] fn cube_and_reset_stay_inside_the_square() {
        let mut m = emesh::make_box(2.0, 3.0, 1.0); let f = all(&m); cube_project(&mut m, &f);
        assert!(m.faces.iter().all(|f| !f.tx.auto && f.uv.iter().all(|u| (-1e-4..=1.0001).contains(&u[0]) && (-1e-4..=1.0001).contains(&u[1]))));
        reset(&mut m, &f); assert_eq!(m.faces[0].uv, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    }
    #[test] fn following_the_active_quad_lays_a_strip_out_straight() {
        let mut m = emesh::make_plane(4.0, 1.0, 4, 1); let f = all(&m);
        let first = m.faces[0].v.iter().map(|&v| [m.verts[v as usize][0], -m.verts[v as usize][2]]).collect(); m.faces[0].uv = first;
        assert_eq!(follow_active(&mut m, &f, 0).unwrap(), 4);
        for face in &m.faces { for (k, &v) in face.v.iter().enumerate() { let p = m.verts[v as usize]; assert!((face.uv[k][0] - p[0]).abs() < 1e-4 && (face.uv[k][1] + p[2]).abs() < 1e-4, "{:?} {p:?}", face.uv[k]); } }
    }
    #[test] fn stitching_brings_an_island_back_edge_to_edge() {
        let mut m = emesh::make_plane(2.0, 1.0, 2, 1); let f = all(&m);
        for face in 0..2 { let uv = m.faces[face].v.iter().map(|&v| [m.verts[v as usize][0] * 0.4, -m.verts[v as usize][2] * 0.4]).collect(); m.faces[face].uv = uv; }
        let want = m.faces[1].uv.clone();
        for u in m.faces[1].uv.iter_mut() { *u = [u[1] + 0.6, -u[0] + 0.2]; }
        assert_eq!(unwrap::uv_islands(&m, &f).len(), 2);
        let picked = corners_of(&m, 0); assert_eq!(stitch(&mut m, &f, &picked).unwrap(), 1);
        assert_eq!(unwrap::uv_islands(&m, &f).len(), 1); for (a, b) in m.faces[1].uv.iter().zip(&want) { assert!(Vec2::from(*a).distance(Vec2::from(*b)) < 1e-4, "{a:?} {b:?}"); }
    }
    #[test] fn weld_align_pin_and_relax() {
        let mut m = emesh::make_plane(3.0, 3.0, 3, 3); let f = all(&m);
        for face in 0..m.faces.len() { let uv = m.faces[face].v.iter().map(|&v| [m.verts[v as usize][0] / 3.0 + 0.5, -m.verts[v as usize][2] / 3.0 + 0.5]).collect(); m.faces[face].uv = uv; }
        let clean = m.clone();
        let inner = m.faces[4].v[0];
        for face in m.faces.iter_mut() { for k in 0..face.v.len() { if face.v[k] == inner { face.uv[k] = [face.uv[k][0] + 0.15, face.uv[k][1] + 0.1]; } } }
        assert!(relax(&mut m, &f, &HashSet::new(), 200) >= 1);
        for (a, b) in m.faces.iter().zip(&clean.faces) { for (x, y) in a.uv.iter().zip(&b.uv) { assert!(Vec2::from(*x).distance(Vec2::from(*y)) < 2e-3, "{x:?} {y:?}"); } }
        let some = corners_of(&m, 0); assert_eq!(pin(&mut m, &some, true), 4); assert!(pinned(&m, (0, 2))); assert_eq!(pin(&mut m, &some, false), 4);
        align(&mut m, &some, 0, 0); assert!(m.faces[0].uv.iter().all(|u| (u[0] - m.faces[0].uv[0][0]).abs() < 1e-6));
        let all_corners: HashSet<Corner> = (0..m.faces.len()).flat_map(|f| (0..4).map(move |k| (f, k))).collect(); weld(&mut m, &all_corners); assert_eq!(unwrap::uv_islands(&m, &f).len(), 1);
        assert!(stretch(&clean, 0) < 1e-3); assert!(stretch(&m, 0) > 0.5);
        assert_eq!(checker_pixels(64).len(), 64 * 64 * 4); assert_ne!(heat(0.0), heat(1.0));
    }
}
