//! Laying a curved surface flat with as little change to its angles as can be, or with its lengths evened out too.
use glam::{DVec2, DVec3};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// The most steps towards a flat piece, and those of each round that evens its lengths out.
const MOST_STEPS: usize = 6000;
const STEPS_EACH: usize = 40;

/// Things that are joined into groups, two at a time.
pub struct Sets(Vec<usize>);
impl Sets {
    pub fn new(n: usize) -> Sets {
        Sets((0..n).collect())
    }
    /// The one that stands for the group.
    pub fn root(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    pub fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// A connected piece of a surface: its points, and the corners of its faces as numbers of points.
#[derive(Clone, Default, Debug)]
pub struct Surface {
    pub loops: Vec<Vec<usize>>,
    pub points: Vec<DVec3>,
}
impl Surface {
    /// How many faces use each edge.
    fn edge_uses(&self) -> HashMap<(usize, usize), usize> {
        let mut count: HashMap<(usize, usize), usize> = HashMap::new();
        for l in &self.loops {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                *count.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        count
    }
    /// Whether it lies flat without a cut: one border, no holes and no handles.
    pub fn is_disk(&self) -> bool {
        let edges = self.edge_uses();
        edges.values().all(|n| *n <= 2)
            && edges.values().any(|n| *n == 1)
            && self.points.len() as i64 - edges.len() as i64 + self.loops.len() as i64 == 1
    }
    /// Whether it can be laid flat: a sheet, with or without holes, that is not closed around itself.
    pub fn is_sheet(&self) -> bool {
        let edges = self.edge_uses();
        if edges.values().any(|n| *n > 2) {
            return false;
        }
        // Each border is a ring of edges.
        let mut ring = Sets::new(self.points.len());
        let border: Vec<usize> = edges
            .iter()
            .filter(|e| *e.1 == 1)
            .map(|((a, b), _)| {
                ring.join(*a, *b);
                *a
            })
            .collect();
        let rings: HashSet<usize> = border.iter().map(|p| ring.root(*p)).collect();
        let shape = self.points.len() as i64 - edges.len() as i64 + self.loops.len() as i64;
        !rings.is_empty() && shape == 2 - rings.len() as i64
    }
    /// Flat places whose edges are as long as those of the surface, as near as can be: `at` from `flatten`, improved in
    /// so many rounds. It keeps angles less well.
    pub fn even_out(&self, mut at: Vec<DVec2>, held: &HashMap<usize, DVec2>, rounds: usize) -> Vec<DVec2> {
        struct Side {
            ends: [usize; 2],
            weight: f64,
            way: DVec2,
        }
        // Each triangle by itself lies flat without any change; the best map turns each a little to fit its neighbours.
        let mut triangles: Vec<[Side; 3]> = vec![];
        for l in &self.loops {
            let Some(face) = loop_normal(&self.points, l).try_normalize() else { continue };
            for i in 1..l.len().saturating_sub(1) {
                let ids = [l[0], l[i], l[i + 1]];
                let p = ids.map(|id| self.points[id]);
                let Some(x) = (p[1] - p[0]).try_normalize() else { continue };
                let y = face.cross(x);
                let flat = p.map(|q| DVec2::new((q - p[0]).dot(x), (q - p[0]).dot(y)));
                triangles.push([0, 1, 2].map(|k| {
                    let (a, b, c) = (flat[k], flat[(k + 1) % 3], flat[(k + 2) % 3]);
                    let across = (a - c).perp_dot(b - c).abs().max(1e-12);
                    // The usual weight, half the cotangent of the angle across; below zero it would push things apart.
                    let weight = ((a - c).dot(b - c) / across / 2.0).clamp(1e-3, 1e3);
                    Side { ends: [ids[k], ids[(k + 1) % 3]], weight, way: b - a }
                }));
            }
        }
        let sides = || triangles.iter().flatten();
        let place = |at: &[DVec2], held: &HashMap<usize, DVec2>, i: usize| held.get(&i).copied().unwrap_or(at[i]);
        // Something has to stay where it is.
        let first = HashMap::from([(0, at.first().copied().unwrap_or_default())]);
        let held = if held.is_empty() { &first } else { held };
        for _ in 0..rounds {
            let turns: Vec<DVec2> = triangles
                .iter()
                .map(|t| {
                    let sum: DVec2 = t
                        .iter()
                        .map(|s| {
                            let now = place(&at, held, s.ends[1]) - place(&at, held, s.ends[0]);
                            DVec2::new(s.way.dot(now), s.way.perp_dot(now)) * s.weight
                        })
                        .sum();
                    sum.try_normalize().unwrap_or(DVec2::X)
                })
                .collect();
            let wanted: Vec<DVec2> = triangles.iter().zip(&turns).flat_map(|(t, turn)| t.each_ref().map(|s| turn.rotate(s.way))).collect();
            let solved: Vec<Vec<f64>> = [0, 1]
                .into_par_iter()
                .map(|axis| {
                    let (mut rows, mut rhs) = (vec![], vec![]);
                    for (side, way) in sides().zip(&wanted) {
                        let root = side.weight.sqrt();
                        let mut row = Row { at: [0; 6], by: [0.0; 6], len: 0 };
                        let mut right = way[axis] * root;
                        for (end, sign) in side.ends.into_iter().zip([-root, root]) {
                            match held.get(&end) {
                                Some(place) => right -= sign * place[axis],
                                None => {
                                    (row.at[row.len], row.by[row.len]) = (end, sign);
                                    row.len += 1;
                                }
                            }
                        }
                        rows.push(row);
                        rhs.push(right);
                    }
                    let mut x: Vec<f64> = (0..at.len()).map(|i| place(&at, held, i)[axis]).collect();
                    // Each round starts from the one before, so it need not go all the way.
                    least_squares(&rows, &rhs, &mut x, STEPS_EACH);
                    x
                })
                .collect();
            at = solved[0].iter().zip(&solved[1]).map(|(x, y)| DVec2::new(*x, *y)).collect();
        }
        at
    }
    /// Turns, mirrors and scales flat places so that they face up, are as large as the surface, and stand squarely with
    /// the lowest corner at the origin.
    pub fn stand_up(&self, at: &mut [DVec2]) {
        let flat = area(&self.loops, at);
        let solid: f64 = self.loops.iter().map(|l| loop_normal(&self.points, l).length() / 2.0).sum();
        let by = if flat.abs() > 1e-12 && solid > 1e-12 { (solid / flat.abs()).sqrt() } else { 1.0 };
        at.iter_mut().for_each(|p| *p *= DVec2::new(by, by * if flat < 0.0 { -1.0 } else { 1.0 }));
        let turn = squarest(at);
        at.iter_mut().for_each(|p| *p = turn.rotate(*p));
        let low = at.iter().copied().reduce(DVec2::min).unwrap_or_default();
        at.iter_mut().for_each(|p| *p -= low);
    }
    /// Where each point goes. `held`: points that have a place already, which count from two on.
    pub fn flatten(&self, held: &HashMap<usize, DVec2>) -> Vec<DVec2> {
        let points = &self.points;
        let mut normal: DVec3 = self.loops.iter().map(|l| loop_normal(points, l)).sum();
        if normal.length() < 1e-9 {
            normal = self.loops.first().map_or(DVec3::Y, |l| loop_normal(points, l));
        }
        let normal = normal.try_normalize().unwrap_or(DVec3::Y);
        let edges = self.edge_uses();
        let mut border: Vec<usize> = edges.iter().filter(|e| *e.1 == 1).flat_map(|e| [e.0.0, e.0.1]).collect();
        border.sort_unstable();
        border.dedup();
        if border.len() < 2 {
            border = (0..points.len()).collect();
        }
        let farthest = |from: usize| {
            border
                .iter()
                .copied()
                .max_by(|a, b| points[*a].distance_squared(points[from]).total_cmp(&points[*b].distance_squared(points[from])))
                .unwrap_or(from)
        };
        let one = farthest(border[0]);
        let two = farthest(one);
        let span = points[one].distance(points[two]).max(1e-9);
        let across = {
            let d = points[two] - points[one];
            (d - normal * d.dot(normal)).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector())
        };
        let up = normal.cross(across);
        let flat: Vec<DVec2> = points
            .iter()
            .map(|p| {
                let d = *p - points[one];
                DVec2::new(d.dot(across), d.dot(up))
            })
            .collect();
        let anchored = held.len() >= 2;
        if !anchored && (self.loops.len() == 1 || one == two) {
            return flat;
        }

        let pinned = |i: usize| {
            if anchored {
                held.get(&i).copied()
            } else if i == one {
                Some(DVec2::ZERO)
            } else if i == two {
                Some(DVec2::new(span, 0.0))
            } else {
                None
            }
        };
        let mut slot = vec![usize::MAX; points.len()];
        let mut free = 0;
        for i in 0..points.len() {
            if pinned(i).is_none() {
                slot[i] = free;
                free += 1;
            }
        }
        let mut rows = vec![];
        let mut rhs = vec![];
        for l in &self.loops {
            let face = loop_normal(points, l).try_normalize().unwrap_or(normal);
            for i in 1..l.len().saturating_sub(1) {
                let ids = [l[0], l[i], l[i + 1]];
                let origin = points[ids[0]];
                let Some(x) = (points[ids[1]] - origin).try_normalize() else { continue };
                let y = face.cross(x);
                let local = ids.map(|id| {
                    let d = points[id] - origin;
                    DVec2::new(d.dot(x), d.dot(y))
                });
                let doubled = (local[1] - local[0]).perp_dot(local[2] - local[0]).abs();
                if doubled < 1e-14 {
                    continue;
                }
                let weight: [DVec2; 3] = [local[2] - local[1], local[0] - local[2], local[1] - local[0]].map(|w| w / doubled.sqrt());
                for imaginary in [false, true] {
                    let mut row = Row { at: [0; 6], by: [0.0; 6], len: 0 };
                    let mut right = 0.0;
                    for k in 0..3 {
                        let (by_u, by_v) = if imaginary { (weight[k].y, weight[k].x) } else { (weight[k].x, -weight[k].y) };
                        match pinned(ids[k]) {
                            Some(at) => right -= by_u * at.x + by_v * at.y,
                            None => {
                                for (offset, by) in [(0, by_u), (1, by_v)] {
                                    row.at[row.len] = slot[ids[k]] * 2 + offset;
                                    row.by[row.len] = by;
                                    row.len += 1;
                                }
                            }
                        }
                    }
                    rows.push(row);
                    rhs.push(right);
                }
            }
        }
        let scale = {
            let reach = flat[two].length();
            if reach > span * 0.2 { span / reach } else { 1.0 }
        };
        let mut x = vec![0.0; free * 2];
        let start = if anchored { held.values().copied().sum::<DVec2>() / held.len() as f64 } else { DVec2::ZERO };
        for i in 0..points.len() {
            if pinned(i).is_none() {
                let guess = if anchored { start } else { flat[i] * scale };
                x[slot[i] * 2] = guess.x;
                x[slot[i] * 2 + 1] = guess.y;
            }
        }
        least_squares(&rows, &rhs, &mut x, (16 * free + 200).min(MOST_STEPS));
        (0..points.len()).map(|i| pinned(i).unwrap_or_else(|| DVec2::new(x[slot[i] * 2], x[slot[i] * 2 + 1]))).collect()
    }
}

/// Along the normal, as long as twice the area.
pub fn loop_normal(points: &[DVec3], l: &[usize]) -> DVec3 {
    let mut n = DVec3::ZERO;
    for i in 0..l.len() {
        let (a, b) = (points[l[i]], points[l[(i + 1) % l.len()]]);
        n += DVec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
    }
    n
}

struct Row {
    at: [usize; 6],
    by: [f64; 6],
    len: usize,
}
impl Row {
    fn dot(&self, x: &[f64]) -> f64 {
        (0..self.len).map(|k| self.by[k] * x[self.at[k]]).sum()
    }
}

/// Brings `x` as near as can be to what the rows ask for, in at most so many steps.
fn least_squares(rows: &[Row], rhs: &[f64], x: &mut [f64], most: usize) {
    let n = x.len();
    if n == 0 {
        return;
    }
    let mut diagonal = vec![0.0; n];
    for r in rows {
        for k in 0..r.len {
            diagonal[r.at[k]] += r.by[k] * r.by[k];
        }
    }
    let back = |r: &[f64], out: &mut Vec<f64>| {
        out.iter_mut().for_each(|v| *v = 0.0);
        for (row, value) in rows.iter().zip(r) {
            for k in 0..row.len {
                out[row.at[k]] += row.by[k] * value;
            }
        }
    };
    let mut r: Vec<f64> = rows.iter().zip(rhs).map(|(row, b)| b - row.dot(x)).collect();
    let mut s = vec![0.0; n];
    back(&r, &mut s);
    let mut z: Vec<f64> = s.iter().zip(&diagonal).map(|(s, d)| s / d.max(1e-12)).collect();
    let mut p = z.clone();
    let mut gamma: f64 = s.iter().zip(&z).map(|(a, b)| a * b).sum();
    let start = gamma;
    for _ in 0..most {
        if gamma <= start * 1e-18 || gamma <= 1e-24 {
            break;
        }
        let q: Vec<f64> = rows.iter().map(|row| row.dot(&p)).collect();
        let size: f64 = q.iter().map(|v| v * v).sum();
        if size <= 0.0 {
            break;
        }
        let step = gamma / size;
        for (x, p) in x.iter_mut().zip(&p) {
            *x += step * p;
        }
        for (r, q) in r.iter_mut().zip(&q) {
            *r -= step * q;
        }
        back(&r, &mut s);
        z = s.iter().zip(&diagonal).map(|(s, d)| s / d.max(1e-12)).collect();
        let next: f64 = s.iter().zip(&z).map(|(a, b)| a * b).sum();
        let keep = next / gamma;
        gamma = next;
        for (p, z) in p.iter_mut().zip(&z) {
            *p = z + keep * *p;
        }
    }
}

/// The area of a flat piece, below zero when it lies on its face.
pub fn area(loops: &[Vec<usize>], at: &[DVec2]) -> f64 {
    loops.iter().map(|l| (0..l.len()).map(|i| at[l[i]].perp_dot(at[l[(i + 1) % l.len()]])).sum::<f64>() * 0.5).sum()
}

/// The outline around flat points.
fn hull(at: &[DVec2]) -> Vec<DVec2> {
    let mut sorted = at.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    if sorted.len() < 3 {
        return sorted;
    }
    let half = |points: &mut dyn Iterator<Item = &DVec2>| {
        let mut out: Vec<DVec2> = vec![];
        for p in points {
            while out.len() >= 2 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(*p - out[out.len() - 2]) <= 0.0 {
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
        out
    };
    let mut around = half(&mut sorted.iter());
    around.extend(half(&mut sorted.iter().rev()));
    around
}

/// The turn that gives the smallest box around flat points.
pub fn squarest(at: &[DVec2]) -> DVec2 {
    let around = hull(at);
    let boxed = |turn: DVec2| {
        let (lo, hi) = around
            .iter()
            .map(|p| turn.rotate(*p))
            .fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        (hi - lo).x * (hi - lo).y
    };
    let mut best = (boxed(DVec2::X), DVec2::X);
    for i in 0..around.len() {
        let Some(along) = (around[(i + 1) % around.len()] - around[i]).try_normalize() else { continue };
        let turn = DVec2::new(along.x, -along.y);
        let size = boxed(turn);
        if size < best.0 * 0.999 {
            best = (size, turn);
        }
    }
    best.1
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/flatten/tests.rs"]
mod tests;
