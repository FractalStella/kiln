//! Even faces for a form of any kind: closed parts that run into each other become one skin of squares.
//!
//! A grid of places in and out of the form gives the squares (surface nets), which are then evened out on the surface itself.
use super::{
    Mesh,
    draft::{Corner, Draft, Origin},
    layers::{MASK, Role},
    levels::{Levels, MOST_FACES, Refusal},
};
use crate::gfx::gfx3d::pick::{MeshBvh, nearest_on_triangle};
use glam::{DVec2, Vec3};
use rayon::prelude::*;
use std::ops::Range;

/// More places in the grid than this take too much memory.
const MOST_PLACES: f32 = 32_000_000.0;
/// The fewest faces to ask for.
pub const LEAST_FACES: usize = 24;
/// How near the number of faces comes to the one asked for, and how often the grid is made anew for it.
const NEAR_ENOUGH: Range<f32> = 0.9..1.1;
const TRIES: usize = 4;
/// Squares of a grid in the space of a square of slanting surface, about.
const SLANT: f32 = 1.5;
/// How often the points are evened out.
const ROUNDS: usize = 3;
/// Room around the form, in steps, and a shift that keeps the grid off the round numbers that points often lie on.
const ROOM: f32 = 1.5;
const SHIFT: Vec3 = Vec3::new(0.137, 0.171, 0.193);

const NOT_CLOSED: Refusal = "Nothing closed to rebuild: it needs a form with an inside, not a single sheet";

/// About `faces` even faces for the form of a mesh. Materials, weights, colours and face sets come along; UVs and seams
/// have no meaning on other faces and go.
pub fn remesh(mesh: &Mesh, faces: usize) -> Result<Mesh, Refusal> {
    let wanted = faces.clamp(LEAST_FACES, MOST_FACES) as f32;
    let surface = surface(mesh);
    let area: f32 = surface.triangles().iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).length() * 0.5).sum();
    let mut step = (area * SLANT / wanted).sqrt();
    let (low, high) = surface.bounds();
    let finest = ((high - low).max(Vec3::splat(step)).element_product() / MOST_PLACES).cbrt();
    if !(step > 0.0 && step.is_finite()) {
        return Err(NOT_CLOSED);
    }
    let mut made = Grid::of(&surface, step.max(finest)).skin();
    for _ in 1..TRIES {
        let ratio = made.1.len() as f32 / wanted;
        if NEAR_ENOUGH.contains(&ratio) || (ratio < 1.0 && step <= finest) {
            break;
        }
        // A form that is thinner than a step comes out with too few faces, or none.
        step = (step * ratio.sqrt().clamp(0.25, 4.0)).max(finest);
        made = Grid::of(&surface, step).skin();
    }
    let (points, squares) = made;
    if squares.is_empty() {
        return Err(NOT_CLOSED);
    }
    let mut even = Mesh::new(points, &[], squares).0;
    settle(&mut even, &surface);
    for _ in 0..ROUNDS {
        let middle = |p: u32| {
            let (sum, count) = even.neighbours(p).fold((Vec3::ZERO, 0.0), |(s, n), q| (s + even.point(q), n + 1.0));
            if count > 0.0 { even.point(p).lerp(sum / count, 0.5) } else { even.point(p) }
        };
        let to: Vec<Vec3> = (0..even.points().len() as u32).into_par_iter().map(middle).collect();
        even.points_mut().copy_from_slice(&to);
        settle(&mut even, &surface);
    }
    Ok(like(mesh, &surface, &even))
}
/// Finer levels over a mesh until they can hold the detail of another one of the same form, which they take over. Gives
/// the finest one too.
pub fn detail_of(simple: &Mesh, detail: &Mesh) -> Result<(Levels, Mesh), Refusal> {
    let (surface, mut levels) = (surface(detail), Levels::new(simple));
    let mut shown = simple.clone();
    while shown.face_count() < detail.face_count() {
        let Ok(mut finer) = levels.add_level(&shown) else { break };
        settle(&mut finer, &surface);
        shown = finer;
    }
    levels.take(&shown)?;
    if levels.is_detailed() { Ok((levels, shown)) } else { Err("It has too few faces for detail: ask for a simpler mesh") }
}

/// All of the surface, hidden faces too: with holes in it nothing would be inside.
fn surface(mesh: &Mesh) -> MeshBvh {
    let cut = mesh.triangles();
    MeshBvh::new(cut.corners.par_iter().map(|t| t.map(|c| mesh.point(mesh.corner_point(c)))).collect(), cut.face)
}
/// Puts every point on the surface.
fn settle(mesh: &mut Mesh, surface: &MeshBvh) {
    mesh.points_mut().par_iter_mut().for_each(|p| *p = surface.nearest(*p).map_or(*p, |(at, _)| at));
}
/// The mesh `new` with what `old` has on the same places.
fn like(old: &Mesh, surface: &MeshBvh, new: &Mesh) -> Mesh {
    if old.layers().is_empty() {
        return new.clone();
    }
    let at_place = |at: Vec3| surface.nearest(at).map_or(0, |(_, face)| face);
    let points: Vec<u32> = new.points().par_iter().map(|p| at_place(*p)).collect();
    let faces: Vec<u32> = (0..new.face_count() as u32).into_par_iter().map(|f| at_place(new.face_centre(f))).collect();
    let mut draft = Draft::new(old);
    (0..old.face_count() as u32).for_each(|f| draft.remove_face(f));
    (0..old.points().len() as u32).for_each(|p| draft.remove_point(p));
    let first = old.points().len() as u32;
    for (at, face) in new.points().iter().zip(&points) {
        draft.add_point(*at, old.point_at(*face, *at));
    }
    for (f, face) in (0u32..).zip(faces) {
        let corner = |p: &u32| Corner { point: first + p, from: old.corner_at(points[*p as usize], new.point(*p)) };
        draft.add_face(new.face(f).iter().map(corner).collect(), Origin::Same(face));
    }
    let mut made = draft.finish().mesh;
    let is_lost = |role: Role| matches!(role, Role::Uv | Role::Pinned | Role::Seam | Role::Sharp | Role::Crease | Role::Bevel);
    let gone: Vec<(Role, String)> = made.layers().iter().filter(|l| is_lost(l.role)).map(|l| (l.role, l.name.clone())).collect();
    gone.iter().for_each(|(role, name)| made.remove_layer(*role, name));
    if made.layer(MASK, "").is_some_and(|m| m.iter().all(|v| *v == 0.0)) {
        made.remove_layer(Role::Mask, "");
    }
    made
}

/// How far the surface is from places in even steps: less than nothing inside.
struct Grid {
    origin: Vec3,
    step: f32,
    size: [usize; 3],
    far: Vec<f32>,
}
impl Grid {
    fn of(surface: &MeshBvh, step: f32) -> Grid {
        let (low, high) = surface.bounds();
        let origin = low - (SHIFT + ROOM) * step;
        let size = ((high - origin) / step + ROOM).ceil().to_array().map(|n| n as usize + 1);
        let mut grid = Grid { origin, step, size, far: vec![] };
        let tris = surface.triangles();
        // The triangles that each layer of the grid can meet.
        let mut met: Vec<Vec<u32>> = vec![vec![]; size[2]];
        for (i, t) in (0u32..).zip(tris) {
            let z = t.map(|p| p.z);
            grid.near(2, z).for_each(|k| met[k].push(i));
        }
        let mut far = vec![step; size.iter().product()];
        let layers = far.par_chunks_mut(size[0] * size[1]).zip(met).enumerate();
        layers.for_each(|(z, (far, met))| grid.fill(z, met.iter().map(|i| &tris[*i as usize]), far));
        grid.far = far;
        grid
    }
    fn point(&self, at: [usize; 3]) -> Vec3 {
        self.origin + Vec3::from(at.map(|n| n as f32)) * self.step
    }
    /// The places along an axis within a step of a triangle.
    fn near(&self, axis: usize, t: [f32; 3]) -> Range<usize> {
        let place = |v: f32| (v - self.origin[axis]) / self.step;
        let low = place(t[0].min(t[1]).min(t[2])) - 1.0;
        let high = place(t[0].max(t[1]).max(t[2])) + 1.0;
        low.floor().max(0.0) as usize..(high.ceil() as usize + 1).min(self.size[axis])
    }
    /// One layer: how far each place is from the triangles near it, and which lie inside.
    fn fill<'a>(&self, z: usize, tris: impl Iterator<Item = &'a [Vec3; 3]>, far: &mut [f32]) {
        let width = self.size[0];
        // Where a line along X goes through the surface, row by row, and whether it goes in or out there.
        let mut met: Vec<Vec<(f32, i32)>> = vec![vec![]; self.size[1]];
        for t in tris {
            let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            for y in self.near(1, t.map(|p| p.y)) {
                let start = self.point([0, y, z]);
                met[y].extend(crossing(t, DVec2::new(start.y as f64, start.z as f64)));
                for x in self.near(0, t.map(|p| p.x)) {
                    let at = self.point([x, y, z]);
                    if (at - t[0]).dot(normal).abs() < self.step {
                        let far = &mut far[y * width + x];
                        *far = far.min(at.distance(nearest_on_triangle(at, t)));
                    }
                }
            }
        }
        for (row, met) in far.chunks_mut(width).zip(&mut met) {
            met.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut before, mut after) = (0, met.iter().map(|m| m.1).sum::<i32>());
            let mut next = met.iter().peekable();
            for (x, far) in row.iter_mut().enumerate() {
                let at = self.origin.x + x as f32 * self.step;
                while let Some((_, way)) = next.next_if(|m| m.0 < at) {
                    (before, after) = (before + way, after - way);
                }
                // Behind a wall and in front of another one. Parts that run into each other count as one.
                if before != 0 && after != 0 {
                    *far = -*far;
                }
            }
        }
    }
    /// The skin between inside and outside: a point in each box of the grid that it goes through, and a square around
    /// each step that goes through it.
    fn skin(&self) -> (Vec<Vec3>, Vec<[u32; 4]>) {
        const NONE: u32 = u32::MAX;
        const EDGES: [(usize, usize); 12] =
            [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
        let [width, height, depth] = self.size;
        let index = |[x, y, z]: [usize; 3]| (z * height + y) * width + x;
        let (mut points, mut squares) = (vec![], vec![]);
        // The points of the boxes of this layer and of the one before.
        let (mut here, mut before) = (vec![NONE; width * height], vec![NONE; width * height]);
        for z in 0..depth - 1 {
            std::mem::swap(&mut here, &mut before);
            here.fill(NONE);
            for y in 0..height - 1 {
                for x in 0..width - 1 {
                    let corner = |i: usize| [x + (i & 1), y + (i >> 1 & 1), z + (i >> 2)];
                    let far: [f32; 8] = std::array::from_fn(|i| self.far[index(corner(i))]);
                    if far.iter().all(|f| *f < 0.0) || far.iter().all(|f| *f >= 0.0) {
                        continue;
                    }
                    let cut = EDGES.iter().filter(|(a, b)| (far[*a] < 0.0) != (far[*b] < 0.0));
                    let place =
                        |(a, b): &(usize, usize)| self.point(corner(*a)).lerp(self.point(corner(*b)), far[*a] / (far[*a] - far[*b]));
                    let (sum, count) = cut.map(place).fold((Vec3::ZERO, 0.0), |(s, n), p| (s + p, n + 1.0));
                    here[y * width + x] = points.len() as u32;
                    points.push(sum / count);
                }
            }
            for y in 1..height - 1 {
                for x in 1..width - 1 {
                    let is_in = |at: [usize; 3]| self.far[index(at)] < 0.0;
                    let at = [x, y, z];
                    for axis in 0..3 {
                        let mut next = at;
                        next[axis] += 1;
                        if is_in(at) == is_in(next) {
                            continue;
                        }
                        // The four boxes around this step.
                        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                        let mut around = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(du, dw)| {
                            let mut back = [0; 3];
                            (back[u], back[w]) = (du, dw);
                            let layer = if back[2] == 1 { &before } else { &here };
                            layer[(y - back[1]) * width + x - back[0]]
                        });
                        if around.contains(&NONE) {
                            continue;
                        }
                        if !is_in(at) {
                            around.reverse();
                        }
                        squares.push(around);
                    }
                }
            }
        }
        (points, squares)
    }
}
/// Where a line along X through `at` (Y and Z) meets a triangle: how far along, and 1 or -1 for the side it comes from.
/// Two triangles never both miss or both meet a line that goes through the edge between them.
fn crossing(t: &[Vec3; 3], at: DVec2) -> Option<(f32, i32)> {
    let flat = t.map(|p| DVec2::new(p.y as f64, p.z as f64) - at);
    let side = |a: DVec2, b: DVec2| {
        // Always worked out in the same order, so that rounding is the same from both sides.
        if (a.x, a.y) < (b.x, b.y) { a.perp_dot(b) } else { -b.perp_dot(a) }
    };
    let shares = [side(flat[1], flat[2]), side(flat[2], flat[0]), side(flat[0], flat[1])];
    let way = if shares.iter().all(|s| *s > 0.0) {
        1
    } else if shares.iter().all(|s| *s < 0.0) {
        -1
    } else {
        return None;
    };
    let whole: f64 = shares.iter().sum();
    let along: f64 = shares.iter().zip(t).map(|(s, p)| s / whole * p.x as f64).sum();
    Some((along as f32, way))
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/remesh/tests.rs"]
mod tests;
