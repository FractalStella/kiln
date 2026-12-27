use super::emesh::*;
use anyhow::Context as _;
use glam::Vec3;
use std::collections::HashMap;

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

pub(super) fn insert_on_edge(m: &mut EMesh, a: u32, b: u32, t: f32) -> u32 {
    let p = v3(m.verts[a as usize]).lerp(v3(m.verts[b as usize]), t);
    m.verts.push(p.to_array());
    let id = m.verts.len() as u32 - 1;
    for f in &mut m.faces {
        let n = f.v.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let (x, y) = (f.v[i], f.v[j]);
            if edge_key(x, y) != edge_key(a, b) {
                continue;
            }
            let u = if x == a { t } else { 1.0 - t };
            let uv = lerp2(f.uv[i], f.uv[j], u);
            f.uv.insert(i + 1, uv);
            if let Some(c) = &mut f.c {
                let k = lerp3(c[i], c[j], u);
                c.insert(i + 1, k);
            }
            f.v.insert(i + 1, id);
            break;
        }
    }
    m.split_marked(a, b, &[id]);
    id
}
pub(super) fn split_face(m: &mut EMesh, fi: usize, a: u32, b: u32) -> bool {
    let f = m.faces[fi].clone();
    let n = f.v.len();
    let (Some(i), Some(j)) = (f.v.iter().position(|v| *v == a), f.v.iter().position(|v| *v == b)) else { return false };
    let (lo, hi) = (i.min(j), i.max(j));
    if hi - lo <= 1 || hi - lo == n - 1 {
        return false;
    }
    let part = |ids: Vec<usize>| {
        let mut q = f.clone();
        q.v = ids.iter().map(|k| f.v[*k]).collect();
        q.uv = ids.iter().map(|k| f.uv[*k]).collect();
        q.c = f.c.as_ref().map(|c| ids.iter().map(|k| c[*k]).collect());
        q
    };
    m.faces[fi] = part((lo..=hi).collect());
    let other = part((hi..n).chain(0..=lo).collect());
    m.faces.push(other);
    true
}
fn resolve(m: &mut EMesh, p: Vec3, eps: f32) -> Option<u32> {
    if let Some(i) = m.faces.iter().flat_map(|f| f.v.iter().copied()).find(|i| v3(m.verts[*i as usize]).distance(p) <= eps) {
        return Some(i);
    }
    let mut best: Option<(f32, u32, u32, f32)> = None;
    for f in &m.faces {
        let n = f.v.len();
        for i in 0..n {
            let (a, b) = (f.v[i], f.v[(i + 1) % n]);
            let (pa, pb) = (v3(m.verts[a as usize]), v3(m.verts[b as usize]));
            let e = pb - pa;
            let l = e.length_squared();
            if l < 1e-12 {
                continue;
            }
            let t = ((p - pa).dot(e) / l).clamp(0.0, 1.0);
            let d = (pa + e * t).distance(p);
            if d <= eps && best.is_none_or(|x| d < x.0) {
                best = Some((d, a, b, t));
            }
        }
    }
    best.map(|(_, a, b, t)| insert_on_edge(m, a, b, t))
}
fn is_front(m: &EMesh, f: &Face, eye: Vec3) -> bool {
    (m.face_center(f) - eye).dot(m.face_normal(f)) < 0.0
}

fn connect(m: &mut EMesh, v1: u32, v2: u32, eye: Vec3, eps: f32) -> anyhow::Result<usize> {
    let (p1, p2) = (v3(m.verts[v1 as usize]), v3(m.verts[v2 as usize]));
    let len = p1.distance(p2);
    if len <= eps {
        return Ok(0);
    }
    let dn = (p2 - p1) / len;
    let n = (p1 - eye).cross(p2 - eye).normalize_or_zero();
    if n == Vec3::ZERO {
        return Err(anyhow::anyhow!("Look at the cut from another angle: it lines up with the view"));
    }
    let (mut cur, mut prog, mut cuts) = (v1, 0.0f32, 0);
    for _ in 0..100_000 {
        if cur == v2 {
            return Ok(cuts);
        }
        let shared: Vec<usize> = (0..m.faces.len()).filter(|i| m.faces[*i].v.contains(&cur) && m.faces[*i].v.contains(&v2)).collect();
        if let Some(fi) = shared.iter().copied().find(|i| is_front(m, &m.faces[*i], eye)).or(shared.first().copied()) {
            if split_face(m, fi, cur, v2) {
                cuts += 1;
            }
            return Ok(cuts);
        }
        let mut best: Option<(f32, usize, u32, u32, f32, f32)> = None;
        let cp = v3(m.verts[cur as usize]);
        for front_only in [true, false] {
            for (fi, f) in m.faces.iter().enumerate() {
                if !f.v.contains(&cur) || (front_only && !is_front(m, f, eye)) {
                    continue;
                }
                let l = f.v.len();
                for i in 0..l {
                    let (a, b) = (f.v[i], f.v[(i + 1) % l]);
                    if a == cur || b == cur {
                        continue;
                    }
                    let (pa, pb) = (v3(m.verts[a as usize]), v3(m.verts[b as usize]));
                    let (sa, sb) = ((pa - p1).dot(n), (pb - p1).dot(n));
                    if (sa > eps && sb > eps) || (sa < -eps && sb < -eps) || (sa - sb).abs() < 1e-9 {
                        continue;
                    }
                    let t = (sa / (sa - sb)).clamp(0.0, 1.0);
                    let x = pa.lerp(pb, t);
                    let pr = (x - p1).dot(dn);
                    if pr <= prog + eps || pr > len + eps {
                        continue;
                    }
                    let al = (x - cp).normalize_or_zero().dot(dn);
                    if best.is_none_or(|q| al > q.0) {
                        best = Some((al, fi, a, b, t, pr));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        let Some((_, fi, a, b, t, pr)) = best else {
            return Err(anyhow::anyhow!("The cut leaves the surface: click points closer together"));
        };
        let x = if t < 1e-3 {
            a
        } else if t > 1.0 - 1e-3 {
            b
        } else {
            insert_on_edge(m, a, b, t)
        };
        if split_face(m, fi, cur, x) {
            cuts += 1;
        }
        cur = x;
        prog = pr;
    }
    Err(anyhow::anyhow!("The cut did not finish"))
}
pub fn cut_path(src: &EMesh, pts: &[Vec3], eye: Vec3) -> anyhow::Result<EMesh> {
    let mut m = src.clone();
    let b = m.bounds();
    let eps = (b.max.distance(b.min) * 1e-4).max(1e-5);
    let mut cuts = 0;
    let mut prev = resolve(&mut m, pts[0], eps).context("A knife point is no longer on the mesh")?;
    for p in &pts[1..] {
        let v = resolve(&mut m, *p, eps).context("A knife point is no longer on the mesh")?;
        cuts += connect(&mut m, prev, v, eye, eps)?;
        prev = v;
    }
    if cuts == 0 {
        return Err(anyhow::anyhow!("Nothing to cut: pick points across a face, not along an edge"));
    }
    Ok(m)
}

pub fn catmull_clark(m: &EMesh) -> EMesh {
    let n = m.verts.len();
    let fp: Vec<Vec3> = m.faces.iter().map(|f| m.face_center(f)).collect();
    let mut edges: std::collections::BTreeMap<Edge, (Vec3, u32)> = Default::default();
    let (mut fsum, mut fcnt, mut rsum, mut rcnt, mut bsum, mut bcnt) =
        (vec![Vec3::ZERO; n], vec![0u32; n], vec![Vec3::ZERO; n], vec![0u32; n], vec![Vec3::ZERO; n], vec![0u32; n]);
    for (fi, f) in m.faces.iter().enumerate() {
        for (i, v) in f.v.iter().enumerate() {
            let e = edges.entry(edge_key(*v, f.v[(i + 1) % f.v.len()])).or_insert((Vec3::ZERO, 0));
            e.0 += fp[fi];
            e.1 += 1;
            fsum[*v as usize] += fp[fi];
            fcnt[*v as usize] += 1;
        }
    }
    for (e, (_, c)) in &edges {
        let (a, b) = (e.0 as usize, e.1 as usize);
        let (pa, pb) = (v3(m.verts[a]), v3(m.verts[b]));
        let mid = (pa + pb) * 0.5;
        rsum[a] += mid;
        rcnt[a] += 1;
        rsum[b] += mid;
        rcnt[b] += 1;
        if *c != 2 {
            bsum[a] += pb;
            bcnt[a] += 1;
            bsum[b] += pa;
            bcnt[b] += 1;
        }
    }
    let mut out = EMesh { wires: m.wires.clone(), ..Default::default() };
    let marks = m.mark_map();
    let crease = |e: &Edge| marks.get(e).map_or(0.0, |k| k.crease.clamp(0.0, 1.0));
    let mut folds: Vec<Vec<(f32, Vec3)>> = vec![vec![]; if marks.is_empty() { 0 } else { n }];
    if !marks.is_empty() {
        for e in edges.keys() {
            let c = crease(e);
            if c > 0.0 {
                folds[e.0 as usize].push((c, v3(m.verts[e.1 as usize])));
                folds[e.1 as usize].push((c, v3(m.verts[e.0 as usize])));
            }
        }
        for f in &mut folds {
            f.sort_by(|a, b| a.1.to_array().partial_cmp(&b.1.to_array()).unwrap_or(std::cmp::Ordering::Equal));
        }
    }
    out.verts = (0..n)
        .map(|i| {
            let p = v3(m.verts[i]);
            let k = fcnt[i] as f32;
            (if bcnt[i] == 2 {
                p * 0.75 + bsum[i] * 0.125
            } else if bcnt[i] > 0 || fcnt[i] < 3 {
                p
            } else {
                (fsum[i] / k + rsum[i] / rcnt[i] as f32 * 2.0 + p * (k - 3.0)) / k
            })
            .to_array()
        })
        .collect();
    for (i, fold) in folds.iter().enumerate() {
        if fold.is_empty() || bcnt[i] == 2 {
            continue;
        }
        let strength = fold.iter().map(|f| f.0).sum::<f32>() / fold.len() as f32;
        let held = match fold.len() {
            1 => continue,
            2 => (v3(m.verts[i]) * 6.0 + fold[0].1 + fold[1].1) / 8.0,
            _ => v3(m.verts[i]),
        };
        out.verts[i] = v3(out.verts[i]).lerp(held, strength).to_array();
    }
    let fbase = out.verts.len() as u32;
    out.verts.extend(fp.iter().map(|p| p.to_array()));
    let mut emap: HashMap<Edge, u32> = HashMap::new();
    for (e, (s, c)) in &edges {
        let mid = (v3(m.verts[e.0 as usize]) + v3(m.verts[e.1 as usize])) * 0.5;
        let p = if *c == 2 { ((mid * 2.0 + *s) * 0.25).lerp(mid, crease(e)) } else { mid };
        out.verts.push(p.to_array());
        emap.insert(*e, out.verts.len() as u32 - 1);
    }
    for (fi, f) in m.faces.iter().enumerate() {
        let l = f.v.len();
        let k = 1.0 / l as f32;
        let uvc = f.uv.iter().fold([0.0f32; 2], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k]);
        let cc = f.c.as_ref().map(|c| c.iter().fold([0.0f32; 3], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k, a[2] + u[2] * k]));
        for i in 0..l {
            let (nx, pv) = ((i + 1) % l, (i + l - 1) % l);
            let mut q = Face::new(vec![f.v[i], emap[&edge_key(f.v[i], f.v[nx])], fbase + fi as u32, emap[&edge_key(f.v[pv], f.v[i])]], f.m);
            q.tx = f.tx;
            q.tag = f.tag;
            q.uv = vec![f.uv[i], lerp2(f.uv[i], f.uv[nx], 0.5), uvc, lerp2(f.uv[pv], f.uv[i], 0.5)];
            if let (Some(c), Some(cc)) = (&f.c, cc) {
                q.c = Some(vec![c[i], lerp3(c[i], c[nx], 0.5), cc, lerp3(c[pv], c[i], 0.5)]);
            }
            out.faces.push(q);
        }
    }
    let halves = |a: u32, b: u32| emap.get(&edge_key(a, b)).map(|&mid| [(a.min(mid), a.max(mid)), (b.min(mid), b.max(mid))]);
    for s in &m.seams {
        if let Some(parts) = halves(s[0], s[1]) {
            out.seams.extend(parts.iter().map(|p| [p.0, p.1]));
        }
    }
    for k in &m.marks {
        if let Some(parts) = halves(k.a, k.b) {
            out.marks.extend(parts.iter().map(|p| Mark { a: p.0, b: p.1, ..*k }));
        }
    }
    out.seams.sort_unstable();
    out.marks.sort_by_key(|k| (k.a, k.b));
    if !m.groups.is_empty() {
        out.groups = m.groups.clone();
        let mut between: Vec<(u32, [u32; 2])> = emap.iter().map(|(e, &mid)| (mid, [e.0, e.1])).collect();
        between.sort_unstable();
        for (fi, f) in m.faces.iter().enumerate() {
            out.blend_vert_data(fbase + fi as u32, &f.v);
        }
        for (mid, ends) in between {
            out.blend_vert_data(mid, &ends);
        }
    }
    out
}

fn edge_faces(m: &EMesh) -> HashMap<Edge, Vec<usize>> {
    let mut e: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (i, f) in m.faces.iter().enumerate() {
        let l = f.v.len();
        for k in 0..l {
            e.entry(edge_key(f.v[k], f.v[(k + 1) % l])).or_default().push(i);
        }
    }
    e
}
pub(super) fn has_directed(m: &EMesh, a: u32, b: u32) -> bool {
    m.faces.iter().any(|f| {
        let l = f.v.len();
        (0..l).any(|k| f.v[k] == a && f.v[(k + 1) % l] == b)
    })
}
pub fn fill(m: &mut EMesh, set: &std::collections::HashSet<u32>, mat: Option<u32>) -> anyhow::Result<usize> {
    if set.len() < 3 {
        return Err(anyhow::anyhow!("Fill: select at least 3 vertices or 2 connected edges"));
    }
    let ids: Vec<u32> = set.iter().copied().collect();
    let c = ids.iter().map(|i| v3(m.verts[*i as usize])).sum::<Vec3>() / ids.len() as f32;
    let mut n = Vec3::ZERO;
    for a in &ids {
        for b in &ids {
            let k = (v3(m.verts[*a as usize]) - c).cross(v3(m.verts[*b as usize]) - c);
            n += if k.dot(n) < 0.0 { -k } else { k };
        }
    }
    let n = n.try_normalize().context("Fill: these vertices are in a straight line")?;
    let u = n.any_orthonormal_vector();
    let w = n.cross(u);
    let mut ord = ids;
    ord.sort_by(|a, b| {
        let ang = |i: u32| {
            let d = v3(m.verts[i as usize]) - c;
            d.dot(w).atan2(d.dot(u))
        };
        ang(*a).total_cmp(&ang(*b))
    });
    let l = ord.len();
    let same = (0..l).filter(|k| has_directed(m, ord[*k], ord[(*k + 1) % l])).count();
    let opposite = (0..l).filter(|k| has_directed(m, ord[(*k + 1) % l], ord[*k])).count();
    let centre = if m.verts.is_empty() { Vec3::ZERO } else { m.verts.iter().map(|p| v3(*p)).sum::<Vec3>() / m.verts.len() as f32 };
    if same > opposite || (same == opposite && (c - centre).dot(n) < 0.0) {
        ord.reverse();
    }
    m.faces.push(Face::new(ord, mat));
    Ok(m.faces.len() - 1)
}
pub(super) fn chains(edges: &std::collections::HashSet<Edge>) -> Vec<(Vec<u32>, bool)> {
    let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in edges {
        adj.entry(e.0).or_default().push(e.1);
        adj.entry(e.1).or_default().push(e.0);
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    let mut keys: Vec<u32> = adj.keys().copied().collect();
    keys.sort_by_key(|k| (adj[k].len() != 1, *k));
    for k in keys {
        if seen.contains(&k) {
            continue;
        }
        let mut path = vec![k];
        seen.insert(k);
        let mut cur = k;
        loop {
            let Some(nx) = adj[&cur].iter().copied().find(|x| !seen.contains(x)) else { break };
            seen.insert(nx);
            path.push(nx);
            cur = nx;
        }
        let closed = path.len() > 2 && adj[&cur].contains(&k);
        out.push((path, closed));
    }
    out
}
pub fn bridge(m: &mut EMesh, edges: &std::collections::HashSet<Edge>) -> anyhow::Result<usize> {
    let ch = chains(edges);
    if ch.len() != 2 {
        return Err(anyhow::anyhow!("Bridge: select two separate edge loops"));
    }
    let (a, closed) = (&ch[0].0, ch[0].1);
    let mut b = ch[1].0.clone();
    if a.len() != b.len() || closed != ch[1].1 {
        return Err(anyhow::anyhow!("Bridge: both loops need the same number of edges"));
    }
    let n = a.len();
    let dist = |b: &[u32], off: usize| -> f32 {
        (0..n).map(|i| v3(m.verts[a[i] as usize]).distance(v3(m.verts[b[(i + off) % n] as usize]))).sum()
    };
    let (mut best, mut bo, mut rev) = (f32::MAX, 0, false);
    for r in [false, true] {
        let c: Vec<u32> = if r { b.iter().rev().copied().collect() } else { b.clone() };
        for off in 0..if closed { n } else { 1 } {
            let d = dist(&c, off);
            if d < best {
                best = d;
                bo = off;
                rev = r;
            }
        }
    }
    if rev {
        b.reverse();
    }
    let bb: Vec<u32> = (0..n).map(|i| b[(i + bo) % n]).collect();
    let ef = edge_faces(m);
    let mat = ef.get(&edge_key(a[0], a[1])).and_then(|f| f.first()).and_then(|f| m.faces[*f].m);
    let flip = has_directed(m, a[0], a[1]);
    let mut made = 0;
    for i in 0..if closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let q = if flip { vec![a[j], a[i], bb[i], bb[j]] } else { vec![a[i], a[j], bb[j], bb[i]] };
        m.faces.push(Face::new(q, mat));
        made += 1;
    }
    Ok(made)
}
fn dissolve_edge(m: &mut EMesh, e: Edge) -> bool {
    let fs: Vec<usize> = (0..m.faces.len())
        .filter(|i| {
            let f = &m.faces[*i];
            let l = f.v.len();
            (0..l).any(|k| edge_key(f.v[k], f.v[(k + 1) % l]) == e)
        })
        .collect();
    if fs.len() != 2 {
        return false;
    }
    let walk = |f: &Face| -> Vec<usize> {
        let l = f.v.len();
        let s = (0..l).find(|k| edge_key(f.v[*k], f.v[(*k + 1) % l]) == e).unwrap();
        (0..l).map(|i| (s + 1 + i) % l).collect()
    };
    let (a, b) = (m.faces[fs[0]].clone(), m.faces[fs[1]].clone());
    let (wa, wb) = (walk(&a), walk(&b));
    let mut nf = a.clone();
    nf.v.clear();
    nf.uv.clear();
    let mut cs: Vec<[f32; 3]> = vec![];
    for (f, w) in [(&a, &wa), (&b, &wb)] {
        for &k in &w[..w.len() - 1] {
            nf.v.push(f.v[k]);
            nf.uv.push(f.uv[k]);
            cs.push(f.c.as_ref().map_or([1.0; 3], |c| c[k]));
        }
    }
    if a.c.is_some() || b.c.is_some() {
        nf.c = Some(cs);
    } else {
        nf.c = None;
    }
    m.faces[fs[0]] = nf;
    m.faces.remove(fs[1]);
    true
}
pub fn dissolve(m: &mut EMesh, edges: &[Edge], verts: &[u32]) -> usize {
    let mut n = 0;
    for e in edges {
        if dissolve_edge(m, *e) {
            n += 1;
        }
    }
    for &v in verts {
        if m.wires.is_empty() || m.faces.iter().any(|f| f.v.contains(&v)) {
            continue;
        }
        let ends: Vec<u32> = m
            .wire_edges()
            .filter_map(|e| {
                if e.0 == v {
                    Some(e.1)
                } else if e.1 == v {
                    Some(e.0)
                } else {
                    None
                }
            })
            .collect();
        if ends.len() == 2 {
            m.wires.retain(|w| !w.contains(&v));
            m.add_wire(ends[0], ends[1]);
            n += 1;
        }
    }
    for &v in verts {
        for _ in 0..64 {
            let es: Vec<Edge> = edge_faces(m).into_iter().filter(|(k, f)| (k.0 == v || k.1 == v) && f.len() == 2).map(|x| x.0).collect();
            let Some(e) = es.first() else { break };
            if !dissolve_edge(m, *e) {
                break;
            }
            n += 1;
        }
        for f in &mut m.faces {
            if f.v.len() > 3 {
                if let Some(k) = f.v.iter().position(|x| *x == v) {
                    f.v.remove(k);
                    f.uv.remove(k);
                    if let Some(c) = &mut f.c {
                        c.remove(k);
                    }
                }
            }
        }
    }
    remove_degenerate(m);
    tidy_wires(m);
    compact(m);
    n
}
pub fn inner_edges(m: &EMesh, faces: &std::collections::HashSet<usize>) -> Vec<Edge> {
    edge_faces(m).into_iter().filter(|(_, f)| f.len() == 2 && f.iter().all(|x| faces.contains(x))).map(|x| x.0).collect()
}
pub fn recalc_normals(m: &mut EMesh) {
    let mut done = vec![false; m.faces.len()];
    for s in 0..m.faces.len() {
        if done[s] {
            continue;
        }
        done[s] = true;
        let (mut stack, mut part) = (vec![s], vec![s]);
        while let Some(f) = stack.pop() {
            let ef = edge_faces(m);
            let fv = m.faces[f].v.clone();
            let l = fv.len();
            for k in 0..l {
                let (a, b) = (fv[k], fv[(k + 1) % l]);
                for &g in ef.get(&edge_key(a, b)).map_or(&[][..], |x| x.as_slice()) {
                    if done[g] {
                        continue;
                    }
                    let gv = &m.faces[g].v;
                    let gl = gv.len();
                    if (0..gl).any(|i| gv[i] == a && gv[(i + 1) % gl] == b) {
                        flip_faces(m, &[g]);
                    }
                    done[g] = true;
                    part.push(g);
                    stack.push(g);
                }
            }
        }
        let vol: f32 = part
            .iter()
            .map(|i| {
                let f = &m.faces[*i];
                let p0 = v3(m.verts[f.v[0] as usize]);
                (1..f.v.len() - 1).map(|k| p0.dot(v3(m.verts[f.v[k] as usize]).cross(v3(m.verts[f.v[k + 1] as usize])))).sum::<f32>()
            })
            .sum();
        if vol < 0.0 {
            flip_faces(m, &part);
        }
    }
}
pub fn edge_loop(m: &EMesh, e: Edge) -> std::collections::HashSet<Edge> {
    let ef = edge_faces(m);
    let mut at: HashMap<u32, Vec<Edge>> = HashMap::new();
    for k in ef.keys() {
        at.entry(k.0).or_default().push(*k);
        at.entry(k.1).or_default().push(*k);
    }
    let mut out: std::collections::HashSet<Edge> = [e].into();
    for start in [e.1, e.0] {
        let (mut cur, mut v) = (e, start);
        for _ in 0..100000 {
            let Some(list) = at.get(&v) else { break };
            if list.len() != 4 {
                break;
            }
            let f0 = &ef[&cur];
            let nx = list.iter().copied().find(|x| *x != cur && !ef[x].iter().any(|f| f0.contains(f)));
            let Some(nx) = nx else { break };
            if !out.insert(nx) {
                break;
            }
            v = if nx.0 == v { nx.1 } else { nx.0 };
            cur = nx;
        }
    }
    out
}
pub fn face_ring(m: &EMesh, f: usize, p: Vec3) -> std::collections::HashSet<usize> {
    let mut out: std::collections::HashSet<usize> = [f].into();
    let ef = edge_faces(m);
    let fc = &m.faces[f];
    let l = fc.v.len();
    if l != 4 {
        return out;
    }
    let e0 = (0..4)
        .min_by(|a, b| {
            let d = |k: usize| {
                let (x, y) = (v3(m.verts[fc.v[k] as usize]), v3(m.verts[fc.v[(k + 1) % l] as usize]));
                ((x + y) * 0.5).distance(p)
            };
            d(*a).total_cmp(&d(*b))
        })
        .unwrap();
    for s in [e0, (e0 + 2) % 4] {
        let (mut cur, mut ed) = (f, edge_key(fc.v[s], fc.v[(s + 1) % 4]));
        for _ in 0..100000 {
            let Some(nx) = ef.get(&ed).and_then(|x| x.iter().copied().find(|g| *g != cur)) else { break };
            let g = &m.faces[nx];
            if g.v.len() != 4 || !out.insert(nx) {
                break;
            }
            let k = (0..4).find(|k| edge_key(g.v[*k], g.v[(*k + 1) % 4]) == ed).unwrap();
            ed = edge_key(g.v[(k + 2) % 4], g.v[(k + 3) % 4]);
            cur = nx;
        }
    }
    out
}
fn mirror_vert_map(m: &EMesh) -> HashMap<u32, u32> {
    let q = |p: Vec3| ((p.x * 1000.0).round() as i64, (p.y * 1000.0).round() as i64, (p.z * 1000.0).round() as i64);
    let idx: HashMap<_, u32> = m.verts.iter().enumerate().map(|(i, p)| (q(v3(*p)), i as u32)).collect();
    m.verts
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let v = v3(*p);
            idx.get(&q(Vec3::new(-v.x, v.y, v.z))).map(|o| (i as u32, *o))
        })
        .collect()
}
pub fn mirror_faces(m: &EMesh, set: &std::collections::HashSet<usize>) -> std::collections::HashSet<usize> {
    let map = mirror_vert_map(m);
    let key = |v: Vec<u32>| {
        let mut v = v;
        v.sort_unstable();
        v
    };
    let by: HashMap<Vec<u32>, usize> = m.faces.iter().enumerate().map(|(i, f)| (key(f.v.clone()), i)).collect();
    set.iter()
        .filter_map(|i| {
            let f = m.faces.get(*i)?;
            let v: Option<Vec<u32>> = f.v.iter().map(|x| map.get(x).copied()).collect();
            by.get(&key(v?)).copied()
        })
        .filter(|i| !set.contains(i))
        .collect()
}
pub fn mirror_edge(m: &EMesh, e: Edge) -> Option<(Edge, bool)> {
    let map = mirror_vert_map(m);
    let (a, b) = (*map.get(&e.0)?, *map.get(&e.1)?);
    let k = edge_key(a, b);
    if k == e || !edge_faces(m).contains_key(&k) {
        return None;
    }
    Some((k, k.0 == a))
}
pub fn mirror_edges(m: &EMesh, set: &std::collections::HashSet<Edge>) -> std::collections::HashSet<Edge> {
    set.iter().filter_map(|e| mirror_edge(m, *e).map(|x| x.0)).filter(|k| !set.contains(k)).collect()
}
pub fn extrude_edges(m: &mut EMesh, edges: &std::collections::HashSet<Edge>, delta: Vec3) -> std::collections::HashSet<Edge> {
    let mut map: HashMap<u32, u32> = HashMap::new();
    let mut out = std::collections::HashSet::new();
    let mut list: Vec<Edge> = edges.iter().copied().collect();
    list.sort_unstable();
    for e in list {
        let flip = has_directed(m, e.0, e.1);
        let mat = edge_faces(m).get(&e).and_then(|f| f.first()).and_then(|f| m.faces[*f].m);
        let mut new = |m: &mut EMesh, v: u32| {
            *map.entry(v).or_insert_with(|| {
                let p = v3(m.verts[v as usize]) + delta;
                m.verts.push(p.to_array());
                m.verts.len() as u32 - 1
            })
        };
        let (a, b) = (new(m, e.0), new(m, e.1));
        m.faces.push(Face::new(if flip { vec![e.1, e.0, a, b] } else { vec![e.0, e.1, b, a] }, mat));
        out.insert(edge_key(a, b));
    }
    if !m.groups.is_empty() {
        let mut pairs: Vec<(u32, u32)> = map.into_iter().collect();
        pairs.sort_unstable();
        m.copy_vert_data(&pairs);
    }
    out
}

pub fn smooth(m: &mut EMesh, only: Option<&std::collections::HashSet<u32>>, amount: f32) {
    let ef = edge_faces(m);
    let mut sum = vec![(Vec3::ZERO, 0u32); m.verts.len()];
    let mut border = vec![false; m.verts.len()];
    for (e, f) in &ef {
        let (a, b) = (e.0 as usize, e.1 as usize);
        sum[a].0 += v3(m.verts[b]);
        sum[a].1 += 1;
        sum[b].0 += v3(m.verts[a]);
        sum[b].1 += 1;
        if f.len() < 2 {
            border[a] = true;
            border[b] = true;
        }
    }
    for i in 0..m.verts.len() {
        if border[i] || sum[i].1 == 0 || only.is_some_and(|o| !o.contains(&(i as u32))) {
            continue;
        }
        m.verts[i] = v3(m.verts[i]).lerp(sum[i].0 / sum[i].1 as f32, amount).to_array();
    }
}
pub fn triangulate(m: &mut EMesh, faces: &std::collections::HashSet<usize>) -> usize {
    let mut out = vec![];
    let mut n = 0;
    for (i, f) in m.faces.iter().enumerate() {
        if f.v.len() <= 3 || !(faces.is_empty() || faces.contains(&i)) {
            out.push(f.clone());
            continue;
        }
        for k in 1..f.v.len() - 1 {
            let mut t = f.clone();
            let id = [0, k, k + 1];
            t.v = id.iter().map(|x| f.v[*x]).collect();
            t.uv = id.iter().map(|x| f.uv[*x]).collect();
            t.c = f.c.as_ref().map(|c| id.iter().map(|x| c[*x]).collect());
            out.push(t);
            n += 1;
        }
    }
    m.faces = out;
    n
}
pub fn tris_to_quads(m: &mut EMesh) -> usize {
    let mut n = 0;
    for _ in 0..100000 {
        let ef = edge_faces(m);
        let mut best: Option<(f32, Edge)> = None;
        for (e, f) in &ef {
            if f.len() != 2 || m.faces[f[0]].v.len() != 3 || m.faces[f[1]].v.len() != 3 {
                continue;
            }
            let d = m.face_normal(&m.faces[f[0]]).normalize_or_zero().dot(m.face_normal(&m.faces[f[1]]).normalize_or_zero());
            if d > 0.77 && best.is_none_or(|b| d > b.0 || (d == b.0 && *e < b.1)) {
                best = Some((d, *e));
            }
        }
        let Some((_, e)) = best else { break };
        if !dissolve_edge(m, e) {
            break;
        }
        n += 1;
    }
    n
}
pub fn open_edges(m: &EMesh) -> std::collections::HashSet<Edge> {
    edge_faces(m).into_iter().filter(|(_, f)| f.len() == 1).map(|x| x.0).collect()
}
pub fn auto_weights(m: &EMesh, bones: &[(Vec3, Vec3)]) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) {
    m.verts
        .iter()
        .map(|p| {
            let p = v3(*p);
            let mut d: Vec<(usize, f32)> = bones
                .iter()
                .enumerate()
                .map(|(i, (a, b))| {
                    let e = *b - *a;
                    let t = ((p - *a).dot(e) / e.length_squared().max(1e-8)).clamp(0.0, 1.0);
                    (i, (*a + e * t).distance(p))
                })
                .collect();
            d.sort_by(|x, y| x.1.total_cmp(&y.1));
            let near = d[0].1.max(1e-4);
            let mut j = [0u16; 4];
            let mut w = [0f32; 4];
            let mut sum = 0.0;
            for k in 0..4.min(d.len()) {
                j[k] = d[k].0 as u16;
                let r = near / d[k].1.max(1e-4);
                w[k] = r.powi(4);
                if w[k] < 0.02 {
                    w[k] = 0.0;
                }
                sum += w[k];
            }
            for x in &mut w {
                *x /= sum;
            }
            (j, w)
        })
        .unzip()
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/meshtools/tests.rs"]
mod tests;
