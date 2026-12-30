//! Ready shapes to start from, around the origin, with a UV map. Sizes are in metres.
use super::{Mesh, layers::UV};
use glam::{Vec2, Vec3};
use std::{collections::HashMap, f32::consts::TAU};

/// The name of the UV map that a new shape gets, as Blender calls it: files from there match.
pub const FIRST_UV: &str = "UVMap";
const FEWEST_SIDES: u32 = 3;
/// A ball needs a ring between its poles.
const FEWEST_RINGS: u32 = 2;
/// More would take minutes and gigabytes: each step makes four times the faces.
const MOST_DIVISIONS: u32 = 7;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Plane { size: f32 },
    Cube { size: f32 },
    Circle { radius: f32, sides: u32, filled: bool },
    Cylinder { radius: f32, height: f32, sides: u32, filled: bool },
    Cone { radius: f32, top: f32, height: f32, sides: u32, filled: bool },
    Ball { radius: f32, sides: u32, rings: u32 },
    Icosphere { radius: f32, divisions: u32 },
    Torus { radius: f32, tube: f32, sides: u32, tube_sides: u32 },
    Grid { size: f32, across: u32, deep: u32 },
    Edge { length: f32 },
    Point,
}

#[derive(Default)]
struct Build {
    points: Vec<Vec3>,
    faces: Vec<Vec<u32>>,
    uvs: Vec<[f32; 2]>,
}
impl Build {
    fn point(&mut self, at: Vec3) -> u32 {
        self.points.push(at);
        self.points.len() as u32 - 1
    }
    fn face(&mut self, corners: &[(u32, Vec2)]) {
        self.faces.push(corners.iter().map(|c| c.0).collect());
        self.uvs.extend(corners.iter().map(|c| c.1.to_array()));
    }
    /// A circle of points around the Y axis. It runs so that a face through them in order looks up.
    fn ring(&mut self, radius: f32, y: f32, sides: u32) -> Vec<u32> {
        (0..sides).map(|k| turn(k, sides)).map(|d| self.point(Vec3::new(d.x * radius, y, d.y * radius))).collect()
    }
    /// A lid on a ring, laid flat in a circle on the picture.
    fn lid(&mut self, ring: &[u32], up: bool, middle: Vec2, size: f32) {
        let sides = ring.len() as u32;
        let mut corners: Vec<(u32, Vec2)> = (0..).zip(ring).map(|(k, p)| (*p, middle + turn(k, sides) * size)).collect();
        if !up {
            corners.reverse();
        }
        self.face(&corners);
    }
    /// Walls between two rings. `v` is how high on the picture each of them is.
    fn walls(&mut self, low: &[u32], high: &[u32], v: (f32, f32)) {
        let sides = low.len();
        let u = |k: usize| k as f32 / sides as f32;
        for k in 0..sides {
            let next = (k + 1) % sides;
            self.face(&[
                (low[k], Vec2::new(u(k), v.0)),
                (low[next], Vec2::new(u(k + 1), v.0)),
                (high[next], Vec2::new(u(k + 1), v.1)),
                (high[k], Vec2::new(u(k), v.1)),
            ]);
        }
    }
    /// Triangles from a ring to a tip.
    fn tip(&mut self, ring: &[u32], tip: u32, up: bool, v: (f32, f32)) {
        let sides = ring.len();
        let u = |k: f32| k / sides as f32;
        for k in 0..sides {
            let (here, next) = ((ring[k], Vec2::new(u(k as f32), v.0)), (ring[(k + 1) % sides], Vec2::new(u(k as f32 + 1.0), v.0)));
            let top = (tip, Vec2::new(u(k as f32 + 0.5), v.1));
            self.face(&if up { [here, next, top] } else { [next, here, top] });
        }
    }
    fn finish(self, loose: &[super::Edge]) -> Mesh {
        let (mut mesh, _) = Mesh::new(self.points, loose, &self.faces);
        if !self.uvs.is_empty() {
            mesh.layer_mut(UV, FIRST_UV).copy_from_slice(&self.uvs);
        }
        mesh
    }
}
fn turn(k: u32, sides: u32) -> Vec2 {
    let (sin, cos) = (TAU * k as f32 / sides as f32).sin_cos();
    Vec2::new(sin, cos)
}

impl Shape {
    /// How the shape is called in the Add menu, and in the scene.
    pub fn label(self) -> &'static str {
        match self {
            Shape::Plane { .. } => "Plane",
            Shape::Cube { .. } => "Cube",
            Shape::Circle { .. } => "Circle",
            Shape::Cylinder { .. } => "Cylinder",
            Shape::Cone { .. } => "Cone",
            Shape::Ball { .. } => "UV sphere",
            Shape::Icosphere { .. } => "Icosphere",
            Shape::Torus { .. } => "Torus",
            Shape::Grid { .. } => "Grid",
            Shape::Edge { .. } => "Single edge",
            Shape::Point => "Single vertex",
        }
    }
    /// Every shape as it is first added, in the order of the Add menu.
    pub const ALL: [Shape; 11] = [
        Shape::Plane { size: 1.0 },
        Shape::Cube { size: 1.0 },
        Shape::Circle { radius: 0.5, sides: 32, filled: false },
        Shape::Cylinder { radius: 0.5, height: 1.0, sides: 32, filled: true },
        Shape::Cone { radius: 0.5, top: 0.0, height: 1.0, sides: 32, filled: true },
        Shape::Ball { radius: 0.5, sides: 32, rings: 16 },
        Shape::Icosphere { radius: 0.5, divisions: 2 },
        Shape::Torus { radius: 0.5, tube: 0.125, sides: 48, tube_sides: 12 },
        Shape::Grid { size: 1.0, across: 10, deep: 10 },
        Shape::Edge { length: 1.0 },
        Shape::Point,
    ];

    pub fn mesh(self) -> Mesh {
        let mut b = Build::default();
        let mut loose = vec![];
        match self {
            Shape::Plane { size } => grid(&mut b, size, 1, 1),
            Shape::Grid { size, across, deep } => grid(&mut b, size, across.max(1), deep.max(1)),
            Shape::Cube { size } => cube(&mut b, size),
            Shape::Circle { radius, sides, filled } => {
                let ring = b.ring(radius, 0.0, sides.max(FEWEST_SIDES));
                if filled {
                    b.lid(&ring, true, Vec2::splat(0.5), 0.5);
                } else {
                    loose = (0..ring.len()).map(|k| super::edge(ring[k], ring[(k + 1) % ring.len()])).collect();
                }
            }
            Shape::Cylinder { radius, height, sides, filled } => cone(&mut b, radius, radius, height, sides, filled),
            Shape::Cone { radius, top, height, sides, filled } => cone(&mut b, radius, top, height, sides, filled),
            Shape::Ball { radius, sides, rings } => ball(&mut b, radius, sides.max(FEWEST_SIDES), rings.max(FEWEST_RINGS)),
            Shape::Icosphere { radius, divisions } => icosphere(&mut b, radius, divisions.min(MOST_DIVISIONS)),
            Shape::Torus { radius, tube, sides, tube_sides } => {
                torus(&mut b, radius, tube, sides.max(FEWEST_SIDES), tube_sides.max(FEWEST_SIDES));
            }
            Shape::Edge { length } => {
                b.points = vec![Vec3::X * -length / 2.0, Vec3::X * length / 2.0];
                loose = vec![(0, 1)];
            }
            Shape::Point => b.points = vec![Vec3::ZERO],
        }
        b.finish(&loose)
    }
}

fn grid(b: &mut Build, size: f32, across: u32, deep: u32) {
    let at = |x: u32, z: u32| Vec2::new(x as f32 / across as f32, z as f32 / deep as f32);
    for z in 0..=deep {
        for x in 0..=across {
            let p = (at(x, z) - 0.5) * size;
            b.point(Vec3::new(p.x, 0.0, p.y));
        }
    }
    for z in 0..deep {
        for x in 0..across {
            b.face(&[(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)].map(|(x, z)| (z * (across + 1) + x, at(x, z))));
        }
    }
}
/// Unfolded as a cross: four sides in a row, the top above and the bottom below the second.
fn cube(b: &mut Build, size: f32) {
    for i in 0..8u32 {
        let side = |bit: u32| if i >> bit & 1 == 1 { size / 2.0 } else { -size / 2.0 };
        b.point(Vec3::new(side(0), side(1), side(2)));
    }
    let faces: [([u32; 4], (u8, u8)); 6] = [
        ([0, 4, 6, 2], (0, 1)),
        ([4, 5, 7, 6], (1, 1)),
        ([5, 1, 3, 7], (2, 1)),
        ([1, 0, 2, 3], (3, 1)),
        ([6, 7, 3, 2], (1, 0)),
        ([0, 1, 5, 4], (1, 2)),
    ];
    // The picture is four by four squares, and the cross is three high: it starts at a quarter of that rest.
    let square = |x: f32, y: f32| Vec2::new(x / 4.0, (y + 0.5) / 4.0);
    for (points, (x, y)) in faces {
        let (x, y) = (f32::from(x), f32::from(y));
        let corners = [square(x, y + 1.0), square(x + 1.0, y + 1.0), square(x + 1.0, y), square(x, y)];
        b.face(&std::array::from_fn::<_, 4, _>(|k| (points[k], corners[k])));
    }
}
/// The walls fill the lower half of the picture, and the lids lie side by side above them.
fn cone(b: &mut Build, radius: f32, top: f32, height: f32, sides: u32, filled: bool) {
    let sides = sides.max(FEWEST_SIDES);
    let (walls, lid) = ((1.0, 0.5), 0.25);
    let half = height / 2.0;
    let is_tip = |r: f32| r <= 0.0;
    let low = if is_tip(radius) { vec![b.point(Vec3::Y * -half)] } else { b.ring(radius, -half, sides) };
    let high = if is_tip(top) { vec![b.point(Vec3::Y * half)] } else { b.ring(top, half, sides) };
    match (is_tip(radius), is_tip(top)) {
        (false, false) => b.walls(&low, &high, walls),
        (false, true) => b.tip(&low, high[0], true, walls),
        (true, false) => b.tip(&high, low[0], false, (walls.1, walls.0)),
        (true, true) => {}
    }
    if filled && !is_tip(top) {
        b.lid(&high, true, Vec2::splat(lid), lid);
    }
    if filled && !is_tip(radius) {
        b.lid(&low, false, Vec2::new(3.0 * lid, lid), lid);
    }
}
fn ball(b: &mut Build, radius: f32, sides: u32, rings: u32) {
    let height = |r: u32| r as f32 / rings as f32;
    let bottom = b.point(Vec3::Y * -radius);
    let circles: Vec<Vec<u32>> = (1..rings)
        .map(|r| {
            let (sin, cos) = (TAU / 2.0 * height(r)).sin_cos();
            b.ring(radius * sin, -radius * cos, sides)
        })
        .collect();
    let top = b.point(Vec3::Y * radius);
    b.tip(&circles[0], bottom, false, (1.0 - height(1), 1.0));
    for (r, pair) in (1..).zip(circles.windows(2)) {
        b.walls(&pair[0], &pair[1], (1.0 - height(r), 1.0 - height(r + 1)));
    }
    b.tip(&circles[circles.len() - 1], top, true, (height(1), 0.0));
}
fn torus(b: &mut Build, radius: f32, tube: f32, sides: u32, tube_sides: u32) {
    let circles: Vec<Vec<u32>> = (0..tube_sides)
        .map(|r| {
            let (sin, cos) = (TAU * r as f32 / tube_sides as f32).sin_cos();
            b.ring(radius + tube * cos, tube * sin, sides)
        })
        .collect();
    for r in 0..circles.len() {
        let v = |r: usize| 1.0 - r as f32 / circles.len() as f32;
        b.walls(&circles[r], &circles[(r + 1) % circles.len()], (v(r), v(r + 1)));
    }
}
/// Twenty triangles, each cut into four again and again. Each of the twenty has a place of its own on the picture, five
/// by four.
fn icosphere(b: &mut Build, radius: f32, divisions: u32) {
    let ring_height = 1.0 / 5f32.sqrt();
    let ring_radius = 2.0 * ring_height;
    let ring = |y: f32, shift: f32| {
        (0..5u8).map(move |k| {
            let (sin, cos) = ((f32::from(k) + shift) / 5.0 * TAU).sin_cos();
            Vec3::new(sin * ring_radius, y, cos * ring_radius)
        })
    };
    let points: Vec<Vec3> =
        std::iter::once(Vec3::NEG_Y).chain(ring(-ring_height, 0.0)).chain(ring(ring_height, 0.5)).chain([Vec3::Y]).collect();
    let (low, high) = (|k: usize| 1 + k % 5, |k: usize| 6 + k % 5);
    let rows: [fn(usize, &dyn Fn(usize) -> usize, &dyn Fn(usize) -> usize) -> [usize; 3]; 4] = [
        |k, low, _| [low(k + 1), low(k), 0],
        |k, low, high| [low(k), low(k + 1), high(k)],
        |k, low, high| [high(k + 1), high(k), low(k + 1)],
        |k, _, high| [high(k), high(k + 1), 11],
    ];
    let steps = 1u32 << divisions;
    let mut known: HashMap<[i32; 3], u32> = HashMap::new();
    // Neighbours work the points between them out in another order, so they are matched by rounded places.
    let fine = 1.0 / f64::from(1 << 18);
    for (row, triangle) in rows.iter().enumerate() {
        for k in 0..5 {
            let corner = triangle(k, &low, &high).map(|i| points[i]);
            let place = |x: f32, y: f32| Vec2::new((k as f32 + 0.05 + 0.9 * x) / 5.0, (row as f32 + 0.95 - 0.9 * y) / 4.0);
            let mut at = |i: u32, j: u32| {
                let (x, y) = (i as f32 / steps as f32, j as f32 / steps as f32);
                let p = (corner[0] * (1.0 - x - y) + corner[1] * x + corner[2] * y).normalize();
                let key = p.to_array().map(|v| (f64::from(v) / fine).round() as i32);
                let point = near(&mut known, key, || b.point(p * radius));
                (point, place(x + y / 2.0, y))
            };
            let mut made = vec![];
            for j in 0..steps {
                for i in 0..steps - j {
                    made.push([at(i, j), at(i + 1, j), at(i, j + 1)]);
                    if i + j + 1 < steps {
                        made.push([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                    }
                }
            }
            made.iter().for_each(|t| b.face(t));
        }
    }
}
/// The point known at a rounded place or right next to it.
fn near(known: &mut HashMap<[i32; 3], u32>, key: [i32; 3], make: impl FnOnce() -> u32) -> u32 {
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if let Some(p) = known.get(&[key[0] + x, key[1] + y, key[2] + z]) {
                    return *p;
                }
            }
        }
    }
    let p = make();
    known.insert(key, p);
    p
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/shapes/tests.rs"]
mod tests;
