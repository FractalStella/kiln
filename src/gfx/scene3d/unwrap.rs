use super::emesh::{self, EMesh, Edge, v3};
use crate::gfx::gfx3d::flatten::{Sets, Surface, area, loop_normal, squarest};
use glam::DVec2;
use std::collections::{HashMap, HashSet};

struct Chart {
    faces: Vec<usize>,
    surface: Surface,
}

pub fn seam_set(m: &EMesh) -> HashSet<Edge> {
    m.seams.iter().map(|s| emesh::edge_key(s[0], s[1])).collect()
}

pub fn mark(m: &mut EMesh, edges: &HashSet<Edge>, on: bool) -> usize {
    let mut have = seam_set(m);
    let before = have.len();
    for e in edges {
        if on {
            have.insert(*e);
        } else {
            have.remove(e);
        }
    }
    let mut list: Vec<[u32; 2]> = have.iter().map(|e| [e.0, e.1]).collect();
    list.sort_unstable();
    m.seams = list;
    have.len().abs_diff(before)
}

fn split(m: &EMesh, faces: &[usize], seams: &HashSet<Edge>, group: &dyn Fn(usize) -> u8) -> Vec<Chart> {
    let mut first = Vec::with_capacity(faces.len());
    let mut corners = 0;
    for &f in faces {
        first.push(corners);
        corners += m.faces[f].v.len();
    }
    let mut users: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() {
        let v = &m.faces[f].v;
        for i in 0..v.len() {
            users.entry(emesh::edge_key(v[i], v[(i + 1) % v.len()])).or_default().push(k);
        }
    }
    let (mut joined, mut welded) = (Sets::new(faces.len()), Sets::new(corners));
    let mut edges: Vec<(&Edge, &Vec<usize>)> = users.iter().collect();
    edges.sort_unstable_by_key(|e| *e.0);
    for (edge, who) in edges {
        if who.len() != 2 || who[0] == who[1] || seams.contains(edge) || group(faces[who[0]]) != group(faces[who[1]]) {
            continue;
        }
        joined.join(who[0], who[1]);
        for end in [edge.0, edge.1] {
            let at = |k: usize| m.faces[faces[k]].v.iter().position(|v| *v == end).map(|i| first[k] + i);
            if let (Some(a), Some(b)) = (at(who[0]), at(who[1])) {
                welded.join(a, b);
            }
        }
    }
    let mut charts: Vec<Chart> = vec![];
    let mut of_root: HashMap<usize, usize> = HashMap::new();
    let mut point_of: HashMap<usize, (usize, usize)> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() {
        let root = joined.root(k);
        let c = *of_root.entry(root).or_insert_with(|| {
            charts.push(Chart { faces: vec![], surface: Surface::default() });
            charts.len() - 1
        });
        let mut round = Vec::with_capacity(m.faces[f].v.len());
        for (i, &v) in m.faces[f].v.iter().enumerate() {
            let corner = welded.root(first[k] + i);
            let points = &mut charts[c].surface.points;
            round.push(
                point_of
                    .entry(corner)
                    .or_insert_with(|| {
                        points.push(v3(m.verts[v as usize]).as_dvec3());
                        (c, points.len() - 1)
                    })
                    .1,
            );
        }
        charts[c].faces.push(f);
        charts[c].surface.loops.push(round);
    }
    charts
}

fn side(m: &EMesh, f: usize) -> u8 {
    let n = m.face_normal(&m.faces[f]);
    let a = n.abs();
    let (axis, value) = if a.x >= a.y && a.x >= a.z {
        (0, n.x)
    } else if a.y >= a.z {
        (1, n.y)
    } else {
        (2, n.z)
    };
    axis * 2 + u8::from(value < 0.0)
}

fn size_of(at: &[DVec2]) -> (DVec2, DVec2) {
    at.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

struct Island {
    chart: Chart,
    at: Vec<DVec2>,
    size: DVec2,
}

fn settle(chart: Chart) -> Island {
    let mut at = chart.surface.flatten(&HashMap::new());
    if area(&chart.surface.loops, &at) < 0.0 {
        for p in at.iter_mut() {
            p.y = -p.y;
        }
    }
    let solid: f64 = chart.surface.loops.iter().map(|l| loop_normal(&chart.surface.points, l).length() * 0.5).sum();
    let now = area(&chart.surface.loops, &at).abs();
    if solid > 1e-12 && now > 1e-12 {
        let by = (solid / now).sqrt();
        for p in at.iter_mut() {
            *p *= by;
        }
    }
    let turn = squarest(&at);
    for p in at.iter_mut() {
        *p = turn.rotate(*p);
    }
    let (lo, hi) = size_of(&at);
    if (hi - lo).y > (hi - lo).x * 1.001 {
        at = at.iter().map(|p| DVec2::new(-p.y, p.x)).collect();
    }
    let (lo, hi) = size_of(&at);
    for p in at.iter_mut() {
        *p -= lo;
    }
    Island { chart, at, size: hi - lo }
}

fn arrange(sizes: &[DVec2], margin: f32) -> (Vec<DVec2>, f64, f64) {
    let largest = sizes.iter().map(|s| s.x.max(s.y)).fold(0.0, f64::max).max(1e-9);
    let total: f64 = sizes.iter().map(|s| s.x * s.y).sum();
    let gap = f64::from(margin.clamp(0.0, 0.1)) * total.sqrt().max(largest);
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|a, b| sizes[*b].y.total_cmp(&sizes[*a].y).then(a.cmp(b)));
    let shelves = |wide: f64| {
        let (mut x, mut y, mut tall, mut reach) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut places = vec![DVec2::ZERO; sizes.len()];
        for &i in &order {
            let s = sizes[i];
            if x > 0.0 && x + s.x > wide + 1e-9 {
                x = 0.0;
                y += tall + gap;
                tall = 0.0;
            }
            places[i] = DVec2::new(x, y);
            x += s.x + gap;
            tall = tall.max(s.y);
            reach = reach.max(x - gap);
        }
        (places, reach.max(y + tall))
    };
    let widest = sizes.iter().map(|s| s.x).fold(0.0, f64::max);
    let (places, square) = (0..24)
        .map(|k| shelves(widest.max(total.sqrt() * (0.8 + k as f64 * 0.05))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_else(|| shelves(widest));
    let fit = (1.0 - 2.0 * gap / square.max(1e-9)).max(0.5) / square.max(1e-9);
    (places, fit, gap * fit)
}

pub fn uv_islands(m: &EMesh, faces: &[usize]) -> Vec<Vec<usize>> {
    let mut users: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() {
        let v = &m.faces[f].v;
        for i in 0..v.len() {
            users.entry(emesh::edge_key(v[i], v[(i + 1) % v.len()])).or_default().push(k);
        }
    }
    let at = |f: usize, v: u32| m.faces[f].v.iter().position(|x| *x == v).and_then(|i| m.faces[f].uv.get(i)).copied();
    let same = |a: Option<[f32; 2]>, b: Option<[f32; 2]>| matches!((a, b), (Some(a), Some(b)) if (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
    let mut joined = Sets::new(faces.len());
    for (edge, who) in &users {
        for i in 0..who.len() {
            for j in i + 1..who.len() {
                let (a, b) = (faces[who[i]], faces[who[j]]);
                if same(at(a, edge.0), at(b, edge.0)) && same(at(a, edge.1), at(b, edge.1)) {
                    joined.join(who[i], who[j]);
                }
            }
        }
    }
    let mut out: Vec<Vec<usize>> = vec![];
    let mut of: HashMap<usize, usize> = HashMap::new();
    for (k, &f) in faces.iter().enumerate() {
        let root = joined.root(k);
        let i = *of.entry(root).or_insert_with(|| {
            out.push(vec![]);
            out.len() - 1
        });
        out[i].push(f);
    }
    out
}

fn uv_box(m: &EMesh, faces: &[usize]) -> (DVec2, DVec2) {
    faces.iter().flat_map(|&f| m.faces[f].uv.iter()).fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(lo, hi), u| {
        let p = DVec2::new(f64::from(u[0]), f64::from(u[1]));
        (lo.min(p), hi.max(p))
    })
}

fn uv_size(m: &EMesh, f: usize) -> f64 {
    let uv = &m.faces[f].uv;
    (0..uv.len())
        .map(|i| {
            let (a, b) = (uv[i], uv[(i + 1) % uv.len()]);
            f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1])
        })
        .sum::<f64>()
        .abs()
        * 0.5
}

fn move_island(m: &mut EMesh, faces: &[usize], to: impl Fn(DVec2) -> DVec2) {
    for &f in faces {
        for u in m.faces[f].uv.iter_mut() {
            let p = to(DVec2::new(f64::from(u[0]), f64::from(u[1])));
            *u = [p.x as f32, p.y as f32];
        }
        m.faces[f].tx = emesh::Tx { auto: false, ..Default::default() };
    }
}

pub fn average_island_scale(m: &mut EMesh, faces: &[usize]) -> usize {
    let islands = uv_islands(m, faces);
    let sizes: Vec<(f64, f64)> = islands
        .iter()
        .map(|i| {
            (
                i.iter().map(|&f| uv_size(m, f)).sum(),
                i.iter().map(|&f| f64::from(emesh::newell_raw(&m.verts, &m.faces[f]).length()) * 0.5).sum(),
            )
        })
        .collect();
    let (flat, solid) = sizes.iter().fold((0.0, 0.0), |a, s| (a.0 + s.0, a.1 + s.1));
    if flat <= 1e-12 || solid <= 1e-12 {
        return 0;
    }
    for (island, (own_flat, own_solid)) in islands.iter().zip(&sizes) {
        if *own_flat <= 1e-12 {
            continue;
        }
        let by = (flat / solid * own_solid / own_flat).sqrt();
        let (lo, hi) = uv_box(m, island);
        let middle = (lo + hi) * 0.5;
        move_island(m, island, |p| middle + (p - middle) * by);
    }
    islands.len()
}

pub fn pack_islands(m: &mut EMesh, faces: &[usize], margin: f32) -> usize {
    let islands = uv_islands(m, faces);
    if islands.is_empty() {
        return 0;
    }
    let boxes: Vec<(DVec2, DVec2)> = islands.iter().map(|i| uv_box(m, i)).collect();
    let (places, fit, edge) = arrange(&boxes.iter().map(|b| b.1 - b.0).collect::<Vec<_>>(), margin);
    for ((island, bounds), place) in islands.iter().zip(&boxes).zip(&places) {
        let lo = bounds.0;
        move_island(m, island, |p| (p - lo + *place) * fit + DVec2::splat(edge));
    }
    islands.len()
}

pub fn unwrap(m: &mut EMesh, faces: &[usize], margin: f32) -> Result<usize, &'static str> {
    let mut faces: Vec<usize> = faces.iter().copied().filter(|&f| f < m.faces.len() && m.faces[f].v.len() >= 3).collect();
    faces.sort_unstable();
    faces.dedup();
    if faces.is_empty() {
        return Err("Select some faces to unwrap");
    }
    let seams = seam_set(m);
    let mut charts = vec![];
    for chart in split(m, &faces, &seams, &|_| 0) {
        if chart.surface.is_disk() {
            charts.push(chart);
            continue;
        }
        for part in split(m, &chart.faces, &seams, &|f| side(m, f)) {
            if part.surface.is_disk() {
                charts.push(part);
            } else {
                for f in part.faces {
                    charts.extend(split(m, &[f], &seams, &|_| 0));
                }
            }
        }
    }
    let mut loose = vec![];
    let mut anchored = 0;
    for chart in charts {
        let mut held: HashMap<usize, DVec2> = HashMap::new();
        for (&f, l) in chart.faces.iter().zip(&chart.surface.loops) {
            let face = &m.faces[f];
            for (j, &point) in l.iter().enumerate() {
                if j < 16 && face.pins & (1 << j) != 0 {
                    if let Some(u) = face.uv.get(j) {
                        held.insert(point, DVec2::new(f64::from(u[0]), f64::from(u[1])));
                    }
                }
            }
        }
        let spread = held.values().any(|a| held.values().any(|b| a.distance_squared(*b) > 1e-12));
        if held.len() < 2 || !spread {
            loose.push(chart);
            continue;
        }
        let at = chart.surface.flatten(&held);
        anchored += 1;
        for (&f, l) in chart.faces.iter().zip(&chart.surface.loops) {
            let face = &mut m.faces[f];
            face.uv = l.iter().map(|&p| [at[p].x as f32, at[p].y as f32]).collect();
            face.tx = emesh::Tx { auto: false, ..Default::default() };
        }
    }
    if loose.is_empty() {
        return Ok(anchored);
    }
    let mut islands: Vec<Island> = loose.into_iter().map(settle).collect();
    islands.sort_by(|a, b| b.size.y.total_cmp(&a.size.y).then_with(|| a.chart.faces[0].cmp(&b.chart.faces[0])));
    let (places, fit, edge) = arrange(&islands.iter().map(|i| i.size).collect::<Vec<_>>(), margin);
    for (island, place) in islands.iter().zip(&places) {
        for (&f, l) in island.chart.faces.iter().zip(&island.chart.surface.loops) {
            let face = &mut m.faces[f];
            face.uv = l
                .iter()
                .map(|&p| {
                    let q = (island.at[p] + *place) * fit + DVec2::splat(edge);
                    [q.x as f32, q.y as f32]
                })
                .collect();
            face.tx = emesh::Tx { auto: false, ..Default::default() };
        }
    }
    Ok(islands.len() + anchored)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/unwrap/tests.rs"]
mod tests;
