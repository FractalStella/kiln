use super::emesh::{self, v3, EMesh, Edge};
use glam::{DVec2, DVec3};
use std::collections::{HashMap, HashSet};

struct Sets(Vec<usize>);
impl Sets {
    fn new(n: usize) -> Sets { Sets((0..n).collect()) }
    fn root(&mut self, mut i: usize) -> usize { while self.0[i] != i { self.0[i] = self.0[self.0[i]]; i = self.0[i]; } i }
    fn join(&mut self, a: usize, b: usize) { let (a, b) = (self.root(a), self.root(b)); if a != b { self.0[a.max(b)] = a.min(b); } }
}

struct Chart { faces: Vec<usize>, loops: Vec<Vec<usize>>, points: Vec<DVec3> }

pub fn seam_set(m: &EMesh) -> HashSet<Edge> { m.seams.iter().map(|s| emesh::edge_key(s[0], s[1])).collect() }

pub fn mark(m: &mut EMesh, edges: &HashSet<Edge>, on: bool) -> usize {
    let mut have = seam_set(m); let before = have.len();
    for e in edges { if on { have.insert(*e); } else { have.remove(e); } }
    let mut list: Vec<[u32; 2]> = have.iter().map(|e| [e.0, e.1]).collect(); list.sort_unstable(); m.seams = list;
    have.len().abs_diff(before)
}

fn split(m: &EMesh, faces: &[usize], seams: &HashSet<Edge>, group: &dyn Fn(usize) -> u8) -> Vec<Chart> {
    let mut first = Vec::with_capacity(faces.len()); let mut corners = 0;
    for &f in faces { first.push(corners); corners += m.faces[f].v.len(); }
    let mut users: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() { let v = &m.faces[f].v; for i in 0..v.len() { users.entry(emesh::edge_key(v[i], v[(i + 1) % v.len()])).or_default().push(k); } }
    let (mut joined, mut welded) = (Sets::new(faces.len()), Sets::new(corners));
    let mut edges: Vec<(&Edge, &Vec<usize>)> = users.iter().collect(); edges.sort_unstable_by_key(|e| *e.0);
    for (edge, who) in edges {
        if who.len() != 2 || who[0] == who[1] || seams.contains(edge) || group(faces[who[0]]) != group(faces[who[1]]) { continue; }
        joined.join(who[0], who[1]);
        for end in [edge.0, edge.1] {
            let at = |k: usize| m.faces[faces[k]].v.iter().position(|v| *v == end).map(|i| first[k] + i);
            if let (Some(a), Some(b)) = (at(who[0]), at(who[1])) { welded.join(a, b); }
        }
    }
    let mut charts: Vec<Chart> = vec![]; let mut of_root: HashMap<usize, usize> = HashMap::new(); let mut point_of: HashMap<usize, (usize, usize)> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() {
        let root = joined.root(k); let c = *of_root.entry(root).or_insert_with(|| { charts.push(Chart { faces: vec![], loops: vec![], points: vec![] }); charts.len() - 1 });
        let mut round = Vec::with_capacity(m.faces[f].v.len());
        for (i, &v) in m.faces[f].v.iter().enumerate() {
            let corner = welded.root(first[k] + i); let points = &mut charts[c].points;
            round.push(point_of.entry(corner).or_insert_with(|| { points.push(v3(m.verts[v as usize]).as_dvec3()); (c, points.len() - 1) }).1);
        }
        charts[c].faces.push(f); charts[c].loops.push(round);
    }
    charts
}

fn rim(chart: &Chart) -> HashMap<(usize, usize), usize> {
    let mut count: HashMap<(usize, usize), usize> = HashMap::new();
    for l in &chart.loops { for i in 0..l.len() { let (a, b) = (l[i], l[(i + 1) % l.len()]); *count.entry((a.min(b), a.max(b))).or_default() += 1; } }
    count
}

fn is_disk(chart: &Chart) -> bool {
    let edges = rim(chart);
    edges.values().all(|n| *n <= 2) && edges.values().any(|n| *n == 1) && chart.points.len() as i64 - edges.len() as i64 + chart.loops.len() as i64 == 1
}

fn side(m: &EMesh, f: usize) -> u8 {
    let n = m.face_normal(&m.faces[f]); let a = n.abs();
    let (axis, value) = if a.x >= a.y && a.x >= a.z { (0, n.x) } else if a.y >= a.z { (1, n.y) } else { (2, n.z) };
    axis * 2 + u8::from(value < 0.0)
}

fn loop_normal(points: &[DVec3], l: &[usize]) -> DVec3 {
    let mut n = DVec3::ZERO;
    for i in 0..l.len() { let (a, b) = (points[l[i]], points[l[(i + 1) % l.len()]]); n += DVec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)); }
    n
}

struct Row { at: [usize; 6], by: [f64; 6], len: usize }
impl Row {
    fn dot(&self, x: &[f64]) -> f64 { (0..self.len).map(|k| self.by[k] * x[self.at[k]]).sum() }
}

fn least_squares(rows: &[Row], rhs: &[f64], x: &mut [f64]) {
    let n = x.len(); if n == 0 { return; }
    let mut diagonal = vec![0.0; n]; for r in rows { for k in 0..r.len { diagonal[r.at[k]] += r.by[k] * r.by[k]; } }
    let back = |r: &[f64], out: &mut Vec<f64>| { out.iter_mut().for_each(|v| *v = 0.0); for (row, value) in rows.iter().zip(r) { for k in 0..row.len { out[row.at[k]] += row.by[k] * value; } } };
    let mut r: Vec<f64> = rows.iter().zip(rhs).map(|(row, b)| b - row.dot(x)).collect();
    let mut s = vec![0.0; n]; back(&r, &mut s);
    let mut z: Vec<f64> = s.iter().zip(&diagonal).map(|(s, d)| s / d.max(1e-12)).collect();
    let mut p = z.clone(); let mut gamma: f64 = s.iter().zip(&z).map(|(a, b)| a * b).sum(); let start = gamma;
    for _ in 0..(8 * n + 200).min(6000) {
        if gamma <= start * 1e-18 || gamma <= 1e-24 { break; }
        let q: Vec<f64> = rows.iter().map(|row| row.dot(&p)).collect();
        let size: f64 = q.iter().map(|v| v * v).sum(); if size <= 0.0 { break; }
        let step = gamma / size;
        for (x, p) in x.iter_mut().zip(&p) { *x += step * p; }
        for (r, q) in r.iter_mut().zip(&q) { *r -= step * q; }
        back(&r, &mut s);
        z = s.iter().zip(&diagonal).map(|(s, d)| s / d.max(1e-12)).collect();
        let next: f64 = s.iter().zip(&z).map(|(a, b)| a * b).sum();
        let keep = next / gamma; gamma = next;
        for (p, z) in p.iter_mut().zip(&z) { *p = z + keep * *p; }
    }
}

fn flatten(chart: &Chart) -> Vec<DVec2> { flatten_held(chart, &HashMap::new()) }

fn flatten_held(chart: &Chart, held: &HashMap<usize, DVec2>) -> Vec<DVec2> {
    let points = &chart.points;
    let mut normal: DVec3 = chart.loops.iter().map(|l| loop_normal(points, l)).sum();
    if normal.length() < 1e-9 { normal = chart.loops.first().map_or(DVec3::Y, |l| loop_normal(points, l)); }
    let normal = normal.try_normalize().unwrap_or(DVec3::Y);
    let edges = rim(chart);
    let mut border: Vec<usize> = edges.iter().filter(|e| *e.1 == 1).flat_map(|e| [e.0.0, e.0.1]).collect(); border.sort_unstable(); border.dedup();
    if border.len() < 2 { border = (0..points.len()).collect(); }
    let farthest = |from: usize| border.iter().copied().max_by(|a, b| points[*a].distance_squared(points[from]).total_cmp(&points[*b].distance_squared(points[from]))).unwrap_or(from);
    let one = farthest(border[0]); let two = farthest(one);
    let span = points[one].distance(points[two]).max(1e-9);
    let across = { let d = points[two] - points[one]; (d - normal * d.dot(normal)).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector()) };
    let up = normal.cross(across);
    let flat: Vec<DVec2> = points.iter().map(|p| { let d = *p - points[one]; DVec2::new(d.dot(across), d.dot(up)) }).collect();
    let anchored = held.len() >= 2;
    if !anchored && (chart.loops.len() == 1 || one == two) { return flat; }

    let pinned = |i: usize| if anchored { held.get(&i).copied() } else if i == one { Some(DVec2::ZERO) } else if i == two { Some(DVec2::new(span, 0.0)) } else { None };
    let mut slot = vec![usize::MAX; points.len()]; let mut free = 0;
    for i in 0..points.len() { if pinned(i).is_none() { slot[i] = free; free += 1; } }
    let mut rows = vec![]; let mut rhs = vec![];
    for l in &chart.loops {
        let face = loop_normal(points, l).try_normalize().unwrap_or(normal);
        for i in 1..l.len().saturating_sub(1) {
            let ids = [l[0], l[i], l[i + 1]]; let origin = points[ids[0]];
            let Some(x) = (points[ids[1]] - origin).try_normalize() else { continue }; let y = face.cross(x);
            let local = ids.map(|id| { let d = points[id] - origin; DVec2::new(d.dot(x), d.dot(y)) });
            let doubled = (local[1] - local[0]).perp_dot(local[2] - local[0]).abs(); if doubled < 1e-14 { continue; }
            let weight: [DVec2; 3] = [local[2] - local[1], local[0] - local[2], local[1] - local[0]].map(|w| w / doubled.sqrt());
            for imaginary in [false, true] {
                let mut row = Row { at: [0; 6], by: [0.0; 6], len: 0 }; let mut right = 0.0;
                for k in 0..3 {
                    let (by_u, by_v) = if imaginary { (weight[k].y, weight[k].x) } else { (weight[k].x, -weight[k].y) };
                    match pinned(ids[k]) {
                        Some(at) => right -= by_u * at.x + by_v * at.y,
                        None => for (offset, by) in [(0, by_u), (1, by_v)] { row.at[row.len] = slot[ids[k]] * 2 + offset; row.by[row.len] = by; row.len += 1; },
                    }
                }
                rows.push(row); rhs.push(right);
            }
        }
    }
    let scale = { let reach = flat[two].length(); if reach > span * 0.2 { span / reach } else { 1.0 } };
    let mut x = vec![0.0; free * 2];
    let start = if anchored { held.values().copied().sum::<DVec2>() / held.len() as f64 } else { DVec2::ZERO };
    for i in 0..points.len() { if pinned(i).is_none() { let guess = if anchored { start } else { flat[i] * scale }; x[slot[i] * 2] = guess.x; x[slot[i] * 2 + 1] = guess.y; } }
    least_squares(&rows, &rhs, &mut x);
    (0..points.len()).map(|i| pinned(i).unwrap_or_else(|| DVec2::new(x[slot[i] * 2], x[slot[i] * 2 + 1]))).collect()
}

fn area(loops: &[Vec<usize>], at: &[DVec2]) -> f64 {
    loops.iter().map(|l| (0..l.len()).map(|i| at[l[i]].perp_dot(at[l[(i + 1) % l.len()]])).sum::<f64>() * 0.5).sum()
}

fn size_of(at: &[DVec2]) -> (DVec2, DVec2) {
    at.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

struct Island { chart: Chart, at: Vec<DVec2>, size: DVec2 }

fn hull(at: &[DVec2]) -> Vec<DVec2> {
    let mut sorted = at.to_vec(); sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    if sorted.len() < 3 { return sorted; }
    let half = |points: &mut dyn Iterator<Item = &DVec2>| { let mut out: Vec<DVec2> = vec![]; for p in points { while out.len() >= 2 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(*p - out[out.len() - 2]) <= 0.0 { out.pop(); } out.push(*p); } out.pop(); out };
    let mut around = half(&mut sorted.iter()); around.extend(half(&mut sorted.iter().rev())); around
}

fn squarest(at: &[DVec2]) -> DVec2 {
    let around = hull(at);
    let boxed = |turn: DVec2| { let (lo, hi) = around.iter().map(|p| turn.rotate(*p)).fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p))); (hi - lo).x * (hi - lo).y };
    let mut best = (boxed(DVec2::X), DVec2::X);
    for i in 0..around.len() {
        let Some(along) = (around[(i + 1) % around.len()] - around[i]).try_normalize() else { continue };
        let turn = DVec2::new(along.x, -along.y); let size = boxed(turn);
        if size < best.0 * 0.999 { best = (size, turn); }
    }
    best.1
}

fn settle(chart: Chart) -> Island {
    let mut at = flatten(&chart);
    if area(&chart.loops, &at) < 0.0 { for p in at.iter_mut() { p.y = -p.y; } }
    let solid: f64 = chart.loops.iter().map(|l| loop_normal(&chart.points, l).length() * 0.5).sum();
    let now = area(&chart.loops, &at).abs();
    if solid > 1e-12 && now > 1e-12 { let by = (solid / now).sqrt(); for p in at.iter_mut() { *p *= by; } }
    let turn = squarest(&at); for p in at.iter_mut() { *p = turn.rotate(*p); }
    let (lo, hi) = size_of(&at);
    if (hi - lo).y > (hi - lo).x * 1.001 { at = at.iter().map(|p| DVec2::new(-p.y, p.x)).collect(); }
    let (lo, hi) = size_of(&at); for p in at.iter_mut() { *p -= lo; }
    Island { chart, at, size: hi - lo }
}

fn arrange(sizes: &[DVec2], margin: f32) -> (Vec<DVec2>, f64, f64) {
    let largest = sizes.iter().map(|s| s.x.max(s.y)).fold(0.0, f64::max).max(1e-9);
    let total: f64 = sizes.iter().map(|s| s.x * s.y).sum();
    let gap = f64::from(margin.clamp(0.0, 0.1)) * total.sqrt().max(largest);
    let mut order: Vec<usize> = (0..sizes.len()).collect(); order.sort_by(|a, b| sizes[*b].y.total_cmp(&sizes[*a].y).then(a.cmp(b)));
    let shelves = |wide: f64| {
        let (mut x, mut y, mut tall, mut reach) = (0.0f64, 0.0f64, 0.0f64, 0.0f64); let mut places = vec![DVec2::ZERO; sizes.len()];
        for &i in &order { let s = sizes[i]; if x > 0.0 && x + s.x > wide + 1e-9 { x = 0.0; y += tall + gap; tall = 0.0; } places[i] = DVec2::new(x, y); x += s.x + gap; tall = tall.max(s.y); reach = reach.max(x - gap); }
        (places, reach.max(y + tall))
    };
    let widest = sizes.iter().map(|s| s.x).fold(0.0, f64::max);
    let (places, square) = (0..24).map(|k| shelves(widest.max(total.sqrt() * (0.8 + k as f64 * 0.05)))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_else(|| shelves(widest));
    let fit = (1.0 - 2.0 * gap / square.max(1e-9)).max(0.5) / square.max(1e-9);
    (places, fit, gap * fit)
}

pub fn uv_islands(m: &EMesh, faces: &[usize]) -> Vec<Vec<usize>> {
    let mut users: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() { let v = &m.faces[f].v; for i in 0..v.len() { users.entry(emesh::edge_key(v[i], v[(i + 1) % v.len()])).or_default().push(k); } }
    let at = |f: usize, v: u32| m.faces[f].v.iter().position(|x| *x == v).and_then(|i| m.faces[f].uv.get(i)).copied();
    let same = |a: Option<[f32; 2]>, b: Option<[f32; 2]>| matches!((a, b), (Some(a), Some(b)) if (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
    let mut joined = Sets::new(faces.len());
    for (edge, who) in &users { for i in 0..who.len() { for j in i + 1..who.len() { let (a, b) = (faces[who[i]], faces[who[j]]); if same(at(a, edge.0), at(b, edge.0)) && same(at(a, edge.1), at(b, edge.1)) { joined.join(who[i], who[j]); } } } }
    let mut out: Vec<Vec<usize>> = vec![]; let mut of: HashMap<usize, usize> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() { let root = joined.root(k); let i = *of.entry(root).or_insert_with(|| { out.push(vec![]); out.len() - 1 }); out[i].push(f); }
    out
}

fn uv_box(m: &EMesh, faces: &[usize]) -> (DVec2, DVec2) {
    faces.iter().flat_map(|&f| m.faces[f].uv.iter()).fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(lo, hi), u| { let p = DVec2::new(f64::from(u[0]), f64::from(u[1])); (lo.min(p), hi.max(p)) })
}

fn uv_size(m: &EMesh, f: usize) -> f64 {
    let uv = &m.faces[f].uv; (0..uv.len()).map(|i| { let (a, b) = (uv[i], uv[(i + 1) % uv.len()]); f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1]) }).sum::<f64>().abs() * 0.5
}

fn move_island(m: &mut EMesh, faces: &[usize], to: impl Fn(DVec2) -> DVec2) {
    for &f in faces { for u in m.faces[f].uv.iter_mut() { let p = to(DVec2::new(f64::from(u[0]), f64::from(u[1]))); *u = [p.x as f32, p.y as f32]; } m.faces[f].tx = emesh::Tx { auto: false, ..Default::default() }; }
}

pub fn average_island_scale(m: &mut EMesh, faces: &[usize]) -> usize {
    let islands = uv_islands(m, faces);
    let sizes: Vec<(f64, f64)> = islands.iter().map(|i| (i.iter().map(|&f| uv_size(m, f)).sum(), i.iter().map(|&f| f64::from(emesh::newell_raw(&m.verts, &m.faces[f]).length()) * 0.5).sum())).collect();
    let (flat, solid) = sizes.iter().fold((0.0, 0.0), |a, s| (a.0 + s.0, a.1 + s.1));
    if flat <= 1e-12 || solid <= 1e-12 { return 0; }
    for (island, (own_flat, own_solid)) in islands.iter().zip(&sizes) {
        if *own_flat <= 1e-12 { continue; }
        let by = (flat / solid * own_solid / own_flat).sqrt(); let (lo, hi) = uv_box(m, island); let middle = (lo + hi) * 0.5;
        move_island(m, island, |p| middle + (p - middle) * by);
    }
    islands.len()
}

pub fn pack_islands(m: &mut EMesh, faces: &[usize], margin: f32) -> usize {
    let islands = uv_islands(m, faces); if islands.is_empty() { return 0; }
    let boxes: Vec<(DVec2, DVec2)> = islands.iter().map(|i| uv_box(m, i)).collect();
    let (places, fit, edge) = arrange(&boxes.iter().map(|b| b.1 - b.0).collect::<Vec<_>>(), margin);
    for ((island, bounds), place) in islands.iter().zip(&boxes).zip(&places) { let lo = bounds.0; move_island(m, island, |p| (p - lo + *place) * fit + DVec2::splat(edge)); }
    islands.len()
}

pub fn unwrap(m: &mut EMesh, faces: &[usize], margin: f32) -> Result<usize, &'static str> {
    let mut faces: Vec<usize> = faces.iter().copied().filter(|&f| f < m.faces.len() && m.faces[f].v.len() >= 3).collect(); faces.sort_unstable(); faces.dedup();
    if faces.is_empty() { return Err("Select some faces to unwrap"); }
    let seams = seam_set(m);
    let mut charts = vec![];
    for chart in split(m, &faces, &seams, &|_| 0) {
        if is_disk(&chart) { charts.push(chart); continue; }
        for part in split(m, &chart.faces, &seams, &|f| side(m, f)) {
            if is_disk(&part) { charts.push(part); } else { for f in part.faces { charts.extend(split(m, &[f], &seams, &|_| 0)); } }
        }
    }
    let mut loose = vec![];
    let mut anchored = 0;
    for chart in charts {
        let mut held: HashMap<usize, DVec2> = HashMap::new();
        for (&f, l) in chart.faces.iter().zip(&chart.loops) { let face = &m.faces[f]; for (j, &point) in l.iter().enumerate() { if j < 16 && face.pins & (1 << j) != 0 { if let Some(u) = face.uv.get(j) { held.insert(point, DVec2::new(f64::from(u[0]), f64::from(u[1]))); } } } }
        let spread = held.values().any(|a| held.values().any(|b| a.distance_squared(*b) > 1e-12));
        if held.len() < 2 || !spread { loose.push(chart); continue; }
        let at = flatten_held(&chart, &held); anchored += 1;
        for (&f, l) in chart.faces.iter().zip(&chart.loops) { let face = &mut m.faces[f]; face.uv = l.iter().map(|&p| [at[p].x as f32, at[p].y as f32]).collect(); face.tx = emesh::Tx { auto: false, ..Default::default() }; }
    }
    if loose.is_empty() { return Ok(anchored); }
    let mut islands: Vec<Island> = loose.into_iter().map(settle).collect();
    islands.sort_by(|a, b| b.size.y.total_cmp(&a.size.y).then_with(|| a.chart.faces[0].cmp(&b.chart.faces[0])));
    let (places, fit, edge) = arrange(&islands.iter().map(|i| i.size).collect::<Vec<_>>(), margin);
    for (island, place) in islands.iter().zip(&places) {
        for (&f, l) in island.chart.faces.iter().zip(&island.chart.loops) {
            let face = &mut m.faces[f];
            face.uv = l.iter().map(|&p| { let q = (island.at[p] + *place) * fit + DVec2::splat(edge); [q.x as f32, q.y as f32] }).collect();
            face.tx = emesh::Tx { auto: false, ..Default::default() };
        }
    }
    Ok(islands.len() + anchored)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn uv_area(m: &EMesh, f: usize) -> f64 { let uv = &m.faces[f].uv; (0..uv.len()).map(|i| { let (a, b) = (uv[i], uv[(i + 1) % uv.len()]); f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1]) }).sum::<f64>() * 0.5 }
    fn solid_area(m: &EMesh, f: usize) -> f64 { f64::from(emesh::newell_raw(&m.verts, &m.faces[f]).length()) * 0.5 }
    fn inside(m: &EMesh) -> bool { m.faces.iter().all(|f| f.uv.iter().all(|u| (-1e-4..=1.0001).contains(&u[0]) && (-1e-4..=1.0001).contains(&u[1]))) }
    fn same_density(m: &EMesh) -> (f64, f64) { let r: Vec<f64> = (0..m.faces.len()).map(|f| uv_area(m, f).abs() / solid_area(m, f)).collect(); (r.iter().copied().fold(f64::MAX, f64::min), r.iter().copied().fold(0.0, f64::max)) }
    fn covers(m: &EMesh, f: usize, p: [f32; 2]) -> bool { crate::geom::inside_polygon(p, m.faces[f].uv.iter().copied()) }
    fn no_two_faces_share_space(m: &EMesh) {
        for f in 0..m.faces.len() { let n = m.faces[f].uv.len() as f32; let mid = m.faces[f].uv.iter().fold([0.0, 0.0], |a, u| [a[0] + u[0] / n, a[1] + u[1] / n]); for g in 0..m.faces.len() { if g != f { assert!(!covers(m, g, mid), "face {f} lies under face {g}"); } } }
    }

    #[test] fn seams_survive_saving_and_renumbered_corners() {
        let mut m = emesh::make_box(2.0, 2.0, 2.0); let far = m.faces.iter().position(|f| !f.v.contains(&0)).expect("a face away from corner 0"); let cut = emesh::edge_key(m.faces[far].v[0], m.faces[far].v[1]);
        mark(&mut m, &[cut].into(), true); let ends = |m: &EMesh| { let mut e = [m.verts[m.seams[0][0] as usize], m.verts[m.seams[0][1] as usize]]; e.sort_by(|a, b| a.iter().zip(b).fold(std::cmp::Ordering::Equal, |o, (x, y)| o.then(x.total_cmp(y)))); e };
        let before = ends(&m); let bytes = crate::tabs::build::model::encode_mesh(&m, &[]); let back = crate::tabs::build::model::decode_mesh(&bytes, &mut []).expect("reads back"); assert_eq!(back.seams, m.seams);
        emesh::delete_verts(&mut m, &[0].into()); assert_eq!((m.seams.len(), ends(&m)), (1, before));
        let mut joined = emesh::make_box(1.0, 1.0, 1.0); emesh::append_mesh(&mut joined, &m, &|p| p, false); assert_eq!(joined.seams.len(), 1); assert!(joined.seams[0].iter().all(|v| *v >= 8));
    }
    #[test] fn islands_even_out_and_pack_inside_the_square() {
        let mut m = emesh::make_box(2.0, 2.0, 2.0); let all: Vec<usize> = (0..6).collect(); unwrap(&mut m, &all, 0.01).unwrap(); assert_eq!(uv_islands(&m, &all).len(), 6);
        for u in m.faces[2].uv.iter_mut() { u[0] = u[0] * 3.0 + 5.0; u[1] = u[1] * 3.0; }
        assert_eq!(average_island_scale(&mut m, &all), 6); let (lo, hi) = same_density(&m); assert!(hi / lo < 1.01, "{lo} {hi}");
        assert_eq!(pack_islands(&mut m, &all, 0.01), 6); assert!(inside(&m)); no_two_faces_share_space(&m);
        let mut strip = emesh::make_plane(2.0, 2.0, 3, 1); let every: Vec<usize> = (0..3).collect(); unwrap(&mut strip, &every, 0.0).unwrap(); assert_eq!(uv_islands(&strip, &every).len(), 1);
    }
    #[test] fn a_flat_grid_stays_flat_and_square() {
        let mut m = emesh::make_plane(2.0, 2.0, 4, 4); let all: Vec<usize> = (0..m.faces.len()).collect();
        assert_eq!(unwrap(&mut m, &all, 0.0).unwrap(), 1); assert!(inside(&m));
        let sides: Vec<f32> = m.faces.iter().flat_map(|f| (0..4).map(move |i| { let (a, b) = (f.uv[i], f.uv[(i + 1) % 4]); (a[0] - b[0]).hypot(a[1] - b[1]) })).collect();
        assert!(sides.iter().all(|s| (s - 0.25).abs() < 0.003), "every square keeps its shape: {sides:?}");
        assert!((0..m.faces.len()).all(|f| uv_area(&m, f) > 0.0), "seen from its front the layout is not mirrored (V points up)");
        no_two_faces_share_space(&m);
    }
    #[test] fn a_cube_without_seams_gives_six_equal_islands() {
        let mut m = emesh::make_box(2.0, 2.0, 2.0); let all: Vec<usize> = (0..6).collect();
        assert_eq!(unwrap(&mut m, &all, 0.01).unwrap(), 6); assert!(inside(&m)); no_two_faces_share_space(&m);
        let (lo, hi) = same_density(&m); assert!(hi / lo < 1.01, "same texel density on every face: {lo} {hi}");
    }
    #[test] fn seams_cut_a_cylinder_into_a_strip_and_two_caps() {
        let mut m = emesh::make_cylinder(1.0, 2.0, 16, true, true, None); let all: Vec<usize> = (0..m.faces.len()).collect();
        let caps: HashSet<usize> = all.iter().copied().filter(|&f| m.faces[f].v.len() > 4).collect(); assert_eq!(caps.len(), 2);
        let mut cut: HashSet<Edge> = emesh::edges_of_faces(&m, &caps);
        let upright = emesh::EdgeTable::build(&m).edges.into_iter().find(|e| { let (a, b) = (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize])); (a.x - b.x).abs() < 1e-4 && (a.z - b.z).abs() < 1e-4 && (a.y - b.y).abs() > 1.0 }).expect("an upright edge");
        cut.insert(upright); assert_eq!(mark(&mut m, &cut, true), 33);
        assert_eq!(unwrap(&mut m, &all, 0.005).unwrap(), 3); assert!(inside(&m)); no_two_faces_share_space(&m);
        let strip: Vec<usize> = all.iter().copied().filter(|f| !caps.contains(f)).collect();
        let (lo, hi) = strip.iter().flat_map(|&f| m.faces[f].uv.iter()).fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), u| ([a[0].min(u[0]), a[1].min(u[1])], [b[0].max(u[0]), b[1].max(u[1])]));
        let ratio = (hi[0] - lo[0]) / (hi[1] - lo[1]); let around = 16.0 * 2.0 * (std::f32::consts::PI / 16.0).sin();
        assert!((ratio - around / 2.0).abs() < 0.05, "the side unrolls to its real length: {ratio} against {}", around / 2.0);
        let (lo, hi) = same_density(&m); assert!(hi / lo < 1.05, "{lo} {hi}");
        assert_eq!(mark(&mut m, &cut, false), 33); assert!(m.seams.is_empty());
    }
    #[test] fn an_uncut_tube_and_a_ball_still_unwrap_without_overlap() {
        for mut m in [emesh::make_cylinder(1.0, 2.0, 12, false, false, None), emesh::make_sphere(1.0, 12, 8)] {
            let all: Vec<usize> = (0..m.faces.len()).collect(); let islands = unwrap(&mut m, &all, 0.005).unwrap();
            assert!(islands > 1 && inside(&m), "{islands}");
            assert!(m.faces.iter().all(|f| !f.tx.auto && f.uv.len() == f.v.len() && f.uv.iter().all(|u| u[0].is_finite() && u[1].is_finite())));
        }
    }
    #[test] fn only_the_chosen_faces_move_and_nothing_chosen_is_refused() {
        let mut m = emesh::make_box(2.0, 2.0, 2.0); let next = (1..6).find(|&g| m.faces[g].v.iter().filter(|v| m.faces[0].v.contains(v)).count() == 2).expect("a neighbour"); let other = (1..6).find(|&g| g != next).unwrap(); let before = m.faces[other].uv.clone();
        assert_eq!(unwrap(&mut m, &[0, next], 0.01).unwrap(), 1); assert_eq!(m.faces[other].uv, before);
        assert!(unwrap(&mut m, &[], 0.01).is_err());
    }
}
