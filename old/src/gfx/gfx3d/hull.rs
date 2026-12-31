//! The smallest shape without hollows around some points, simple enough for a game to test collisions with.
use glam::{DVec3, Vec3};
use std::{collections::BTreeSet, f64::consts::PI};

/// The directions that corners are looked for in, so there are never more corners than this.
const DIRECTIONS: u32 = 128;
/// How near a point may lie to a side and still count as on it, as a share of the size of everything.
const FLAT: f64 = 1e-5;

/// Triangles that look outwards. None when the points lie in one plane.
pub fn hull(points: &[Vec3]) -> Vec<[Vec3; 3]> {
    let all = corners(points);
    let Some(start) = tetrahedron(&all) else { return vec![] };
    let size = all.iter().map(|p| p.distance(all[0])).fold(0.0, f64::max);
    let middle = start.iter().map(|p| all[*p]).sum::<DVec3>() / start.len() as f64;
    let normal = |[a, b, c]: [usize; 3]| (all[b] - all[a]).cross(all[c] - all[a]).normalize_or_zero();
    let out = |[a, b, c]: [usize; 3]| if normal([a, b, c]).dot(all[a] - middle) < 0.0 { [a, c, b] } else { [a, b, c] };
    let [a, b, c, d] = start;
    let mut sides: Vec<[usize; 3]> = [[a, b, c], [a, b, d], [a, c, d], [b, c, d]].map(out).to_vec();
    for p in (0..all.len()).filter(|p| !start.contains(p)) {
        let sees = |side: &[usize; 3]| normal(*side).dot(all[p] - all[side[0]]) > size * FLAT;
        let (seen, kept): (Vec<_>, Vec<_>) = sides.into_iter().partition(sees);
        let edges: BTreeSet<(usize, usize)> = seen.iter().flat_map(|[a, b, c]| [(*a, *b), (*b, *c), (*c, *a)]).collect();
        sides = kept;
        // The rim of what the point sees: edges that have no twin the other way round.
        sides.extend(edges.iter().filter(|(a, b)| !edges.contains(&(*b, *a))).map(|(a, b)| [*a, *b, p]));
    }
    sides.into_iter().map(|side| side.map(|p| all[p].as_vec3())).collect()
}
/// The edges of a hull, without those that only cut a flat side.
pub fn hull_edges(sides: &[[Vec3; 3]]) -> Vec<[Vec3; 2]> {
    let key = |p: Vec3| p.to_array().map(f32::to_bits);
    let normal = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a).normalize_or_zero();
    let all: std::collections::HashMap<_, _> =
        sides.iter().flat_map(|s| [(s[0], s[1]), (s[1], s[2]), (s[2], s[0])].map(|(a, b)| ((key(a), key(b)), normal(*s)))).collect();
    let folds = |a: Vec3, b: Vec3| {
        let (here, there) = (all.get(&(key(a), key(b))), all.get(&(key(b), key(a))));
        here.zip(there).is_none_or(|(n, m)| n.dot(*m) < 1.0 - FLAT as f32)
    };
    let edges = sides.iter().flat_map(|s| [[s[0], s[1]], [s[1], s[2]], [s[2], s[0]]]);
    edges.filter(|[a, b]| key(*a) < key(*b) && folds(*a, *b)).collect()
}

/// The points that lie furthest out in some direction.
fn corners(points: &[Vec3]) -> Vec<DVec3> {
    let turn = PI * (3.0 - 5f64.sqrt());
    let around = (0..DIRECTIONS).map(|i| {
        let y = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(DIRECTIONS);
        let (sin, cos) = (turn * f64::from(i)).sin_cos();
        DVec3::new(cos * (1.0 - y * y).sqrt(), y, sin * (1.0 - y * y).sqrt()).as_vec3()
    });
    let furthest = |way: Vec3| (0..points.len()).max_by(|a, b| points[*a].dot(way).total_cmp(&points[*b].dot(way)));
    let found: BTreeSet<usize> = around.filter_map(furthest).collect();
    found.into_iter().map(|p| points[p].as_dvec3()).collect()
}
/// Four points that hold some room between them.
fn tetrahedron(all: &[DVec3]) -> Option<[usize; 4]> {
    let furthest = |by: &dyn Fn(DVec3) -> f64| (0..all.len()).max_by(|a, b| by(all[*a]).total_cmp(&by(all[*b])));
    let first = *all.first()?;
    let b = furthest(&|p| p.distance(first))?;
    let size = all[b].distance(first);
    let line = (all[b] - first).normalize_or_zero();
    let c = furthest(&|p| (p - first).cross(line).length())?;
    let up = (all[c] - first).cross(line).normalize_or_zero();
    let d = furthest(&|p| (p - first).dot(up).abs())?;
    ((all[d] - first).dot(up).abs() > size * FLAT).then_some([0, b, c, d])
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/hull/tests.rs"]
mod tests;
