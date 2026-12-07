use super::{csg, emesh::*, graph::*, meshplus, meshtools, voxel};
use glam::{EulerRot, Quat, Vec3};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

const OPERATIONS: &[&str] = &[
    "Add",
    "Subtract",
    "Multiply",
    "Divide",
    "Power",
    "Minimum",
    "Maximum",
    "Modulo",
    "Sine",
    "Cosine",
    "Absolute",
    "Round",
    "Floor",
    "Square root",
];
const VECTOR_OPS: &[&str] = &["Add", "Subtract", "Multiply", "Scale by number", "Normalise", "Cross", "Length", "Distance", "Dot"];
const COMPARES: &[&str] = &["Greater than", "Less than", "Equal", "Not equal"];
const CUTS: &[&str] = &["Difference", "Union", "Intersect"];

const IN_SHAPE: Port = wire("Shape", Ty::Shape);

macro_rules! def {
    ($key:literal, $title:literal, $group:literal, [$($port:expr),*], [$($out:expr),*], $tip:literal) => { Def { key: $key, title: $title, group: $group, inputs: &[$($port),*], outputs: &[$($out),*], tip: $tip } };
}

pub const DEFS: &[Def] = &[
    def!("input", "Object's Mesh", "Input", [], [("Shape", Ty::Shape)], "The mesh the modifier sits on"),
    def!("output", "Result", "Output", [IN_SHAPE], [], "What the modifier gives back"),
    def!("cube", "Cube", "Shapes", [point("Size", [1.0, 1.0, 1.0])], [("Shape", Ty::Shape)], "A box"),
    def!(
        "grid",
        "Grid",
        "Shapes",
        [number("Width", 2.0, 0.0, 1000.0), number("Depth", 2.0, 0.0, 1000.0), whole("Columns", 10, 1, 512), whole("Rows", 10, 1, 512)],
        [("Shape", Ty::Shape)],
        "A flat sheet of squares"
    ),
    def!(
        "sphere",
        "Sphere",
        "Shapes",
        [number("Radius", 0.5, 0.001, 1000.0), whole("Segments", 16, 3, 256), whole("Rings", 8, 2, 128)],
        [("Shape", Ty::Shape)],
        "A ball"
    ),
    def!(
        "cylinder",
        "Cylinder",
        "Shapes",
        [number("Radius", 0.5, 0.001, 1000.0), number("Height", 1.0, 0.001, 1000.0), whole("Sides", 16, 3, 256)],
        [("Shape", Ty::Shape)],
        "A tube with caps"
    ),
    def!(
        "cone",
        "Cone",
        "Shapes",
        [number("Radius", 0.5, 0.001, 1000.0), number("Height", 1.0, 0.001, 1000.0), whole("Sides", 16, 3, 256)],
        [("Shape", Ty::Shape)],
        "A cone"
    ),
    def!(
        "torus",
        "Torus",
        "Shapes",
        [
            number("Ring radius", 0.5, 0.001, 1000.0),
            number("Tube radius", 0.15, 0.001, 1000.0),
            whole("Ring steps", 24, 3, 256),
            whole("Tube steps", 12, 3, 128)
        ],
        [("Shape", Ty::Shape)],
        "A doughnut"
    ),
    def!(
        "line",
        "Line",
        "Shapes",
        [point("From", [0.0, 0.0, 0.0]), point("To", [0.0, 2.0, 0.0]), whole("Points", 10, 2, 4096)],
        [("Shape", Ty::Shape)],
        "A line of loose points and edges"
    ),
    def!(
        "circle",
        "Circle",
        "Shapes",
        [number("Radius", 1.0, 0.001, 1000.0), whole("Points", 24, 3, 4096)],
        [("Shape", Ty::Shape)],
        "A ring of edges"
    ),
    def!(
        "transform",
        "Move, Turn, Scale",
        "Shape",
        [IN_SHAPE, point("Move", [0.0, 0.0, 0.0]), point("Turn (degrees)", [0.0, 0.0, 0.0]), point("Scale", [1.0, 1.0, 1.0])],
        [("Shape", Ty::Shape)],
        "Moves the whole shape"
    ),
    def!(
        "join",
        "Join",
        "Shape",
        [IN_SHAPE, wire("Shape 2", Ty::Shape), wire("Shape 3", Ty::Shape)],
        [("Shape", Ty::Shape)],
        "Puts shapes together"
    ),
    def!(
        "move_points",
        "Move Points",
        "Shape",
        [IN_SHAPE, number("Only where", 1.0, 0.0, 1.0), wire("New position", Ty::Vector), point("Offset", [0.0, 0.0, 0.0])],
        [("Shape", Ty::Shape)],
        "Moves each point by its own amount"
    ),
    def!(
        "extrude",
        "Extrude Faces",
        "Shape",
        [IN_SHAPE, number("Only where", 1.0, 0.0, 1.0), number("Distance", 0.2, -1000.0, 1000.0), switch("Each on its own", true)],
        [("Shape", Ty::Shape)],
        "Pulls faces out"
    ),
    def!(
        "inset",
        "Inset Faces",
        "Shape",
        [IN_SHAPE, number("Only where", 1.0, 0.0, 1.0), number("Thickness", 0.1, 0.0, 1000.0), number("Depth", 0.0, -1000.0, 1000.0)],
        [("Shape", Ty::Shape)],
        "A smaller face inside each face"
    ),
    def!(
        "subdivide",
        "Subdivide",
        "Shape",
        [IN_SHAPE, whole("Cuts", 1, 1, 32), number("Smoothness", 0.0, 0.0, 2.0)],
        [("Shape", Ty::Shape)],
        "Splits faces"
    ),
    def!("subsurf", "Subdivision Surface", "Shape", [IN_SHAPE, whole("Levels", 1, 0, 5)], [("Shape", Ty::Shape)], "Rounds the shape"),
    def!("triangulate", "Triangulate", "Shape", [IN_SHAPE], [("Shape", Ty::Shape)], "Triangles only"),
    def!(
        "delete",
        "Delete Faces",
        "Shape",
        [IN_SHAPE, number("Where", 0.0, 0.0, 1.0)],
        [("Shape", Ty::Shape)],
        "Removes faces where the value is above half"
    ),
    def!(
        "delete_points",
        "Delete Points",
        "Shape",
        [IN_SHAPE, number("Where", 0.0, 0.0, 1.0)],
        [("Shape", Ty::Shape)],
        "Removes points where the value is above half"
    ),
    def!(
        "merge",
        "Merge by Distance",
        "Shape",
        [IN_SHAPE, number("Distance", 0.001, 0.0, 100.0)],
        [("Shape", Ty::Shape)],
        "Welds close points"
    ),
    def!(
        "boolean",
        "Boolean",
        "Shape",
        [IN_SHAPE, wire("Other", Ty::Shape), pick("Operation", CUTS)],
        [("Shape", Ty::Shape)],
        "Cuts, joins or intersects two solids"
    ),
    def!("remesh", "Voxel Remesh", "Shape", [IN_SHAPE, number("Voxel size", 0.1, 0.01, 10.0)], [("Shape", Ty::Shape)], "Even quads"),
    def!("flip", "Flip Faces", "Shape", [IN_SHAPE], [("Shape", Ty::Shape)], "Turns the faces inside out"),
    def!(
        "scatter",
        "Points on Faces",
        "Instances",
        [IN_SHAPE, number("Per square metre", 10.0, 0.0, 10000.0), whole("Seed", 0, 0, 9999)],
        [("Points", Ty::Shape), ("Normal", Ty::Vector)],
        "Loose points spread over the surface"
    ),
    def!(
        "instance",
        "Copy onto Points",
        "Instances",
        [
            wire("Points", Ty::Shape),
            wire("Shape to copy", Ty::Shape),
            number("Only where", 1.0, 0.0, 1.0),
            point("Turn (degrees)", [0.0, 0.0, 0.0]),
            point("Scale", [1.0, 1.0, 1.0]),
            switch("Stand on the surface", true)
        ],
        [("Shape", Ty::Shape)],
        "One copy of a shape on every point"
    ),
    def!(
        "curve_tube",
        "Edges to Tubes",
        "Shape",
        [IN_SHAPE, number("Radius", 0.05, 0.002, 100.0)],
        [("Shape", Ty::Shape)],
        "Wraps a tube round every edge"
    ),
    def!("position", "Position", "Fields", [], [("Position", Ty::Vector)], "Where each point or face is"),
    def!("normal", "Normal", "Fields", [], [("Normal", Ty::Vector)], "Which way it faces"),
    def!("index", "Index", "Fields", [], [("Index", Ty::Number)], "Its number"),
    def!(
        "random",
        "Random",
        "Fields",
        [number("Min", 0.0, -1000.0, 1000.0), number("Max", 1.0, -1000.0, 1000.0), whole("Seed", 0, 0, 9999)],
        [("Value", Ty::Number)],
        "A different number for each element"
    ),
    def!(
        "noise",
        "Noise",
        "Fields",
        [wire("At", Ty::Vector), number("Scale", 2.0, 0.0, 1000.0), whole("Detail", 2, 1, 8), whole("Seed", 0, 0, 9999)],
        [("Value", Ty::Number)],
        "Smooth cloudy noise from 0 to 1"
    ),
    def!("value", "Number", "Values", [number("Value", 1.0, -1000000.0, 1000000.0)], [("Value", Ty::Number)], "One number to share"),
    def!(
        "math",
        "Math",
        "Values",
        [pick("Operation", OPERATIONS), number("A", 0.0, -1000000.0, 1000000.0), number("B", 1.0, -1000000.0, 1000000.0)],
        [("Value", Ty::Number)],
        "Arithmetic"
    ),
    def!(
        "vector_math",
        "Vector Math",
        "Values",
        [
            pick("Operation", VECTOR_OPS),
            point("A", [0.0, 0.0, 0.0]),
            point("B", [0.0, 0.0, 0.0]),
            number("Number", 1.0, -1000000.0, 1000000.0)
        ],
        [("Vector", Ty::Vector), ("Value", Ty::Number)],
        "Arithmetic on vectors"
    ),
    def!(
        "compare",
        "Compare",
        "Values",
        [pick("Test", COMPARES), number("A", 0.0, -1000000.0, 1000000.0), number("B", 0.5, -1000000.0, 1000000.0)],
        [("Yes", Ty::Number)],
        "1 when true, 0 when not"
    ),
    def!(
        "map",
        "Map Range",
        "Values",
        [
            number("Value", 0.0, -1000000.0, 1000000.0),
            number("From min", 0.0, -1000000.0, 1000000.0),
            number("From max", 1.0, -1000000.0, 1000000.0),
            number("To min", 0.0, -1000000.0, 1000000.0),
            number("To max", 1.0, -1000000.0, 1000000.0),
            switch("Clamp", true)
        ],
        [("Value", Ty::Number)],
        "Moves a number from one range to another"
    ),
    def!(
        "split_xyz",
        "Separate XYZ",
        "Values",
        [point("Vector", [0.0, 0.0, 0.0])],
        [("X", Ty::Number), ("Y", Ty::Number), ("Z", Ty::Number)],
        "The three parts"
    ),
    def!(
        "join_xyz",
        "Combine XYZ",
        "Values",
        [number("X", 0.0, -1000000.0, 1000000.0), number("Y", 0.0, -1000000.0, 1000000.0), number("Z", 0.0, -1000000.0, 1000000.0)],
        [("Vector", Ty::Vector)],
        "Three numbers into a vector"
    ),
];

pub const BOOK: Book = Book { defs: DEFS, output: "output" };

pub fn starter() -> Graph {
    let mut g = Graph::default();
    if let (Some(a), Some(b)) = (g.add(&BOOK, "input", [0.0, 60.0]), g.add(&BOOK, "output", [520.0, 60.0])) {
        let _ = g.connect(&BOOK, Link { from: a, out: 0, to: b, input: 0 });
    }
    g
}

#[derive(Clone, Copy)]
pub struct At {
    pub position: Vec3,
    pub normal: Vec3,
    pub index: u32,
}

fn value_noise(p: Vec3, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let s = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let corner = |x: i32, y: i32, z: i32| {
        let h = ((cell.x as i32 + x).wrapping_mul(73856093)
            ^ (cell.y as i32 + y).wrapping_mul(19349663)
            ^ (cell.z as i32 + z).wrapping_mul(83492791)) as u32;
        meshplus::noise(seed, h, 1)
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(lerp(corner(0, 0, 0), corner(1, 0, 0), s.x), lerp(corner(0, 1, 0), corner(1, 1, 0), s.x), s.y),
        lerp(lerp(corner(0, 0, 1), corner(1, 0, 1), s.x), lerp(corner(0, 1, 1), corner(1, 1, 1), s.x), s.y),
        s.z,
    )
}
pub fn fractal_noise(p: Vec3, detail: u32, seed: u32) -> f32 {
    let (mut sum, mut weight, mut scale) = (0.0, 0.0, 1.0);
    for o in 0..detail.clamp(1, 8) {
        let w = 0.5f32.powi(o as i32);
        sum += value_noise(p * scale, seed + o) * w;
        weight += w;
        scale *= 2.0;
    }
    sum / weight
}

pub fn math(op: usize, a: f32, b: f32) -> f32 {
    let v = match op {
        1 => a - b,
        2 => a * b,
        3 => {
            if b == 0.0 {
                0.0
            } else {
                a / b
            }
        }
        4 => a.powf(b),
        5 => a.min(b),
        6 => a.max(b),
        7 => {
            if b == 0.0 {
                0.0
            } else {
                a.rem_euclid(b)
            }
        }
        8 => a.sin(),
        9 => a.cos(),
        10 => a.abs(),
        11 => a.round(),
        12 => a.floor(),
        13 => a.max(0.0).sqrt(),
        _ => a + b,
    };
    if v.is_finite() { v } else { 0.0 }
}

struct Run<'a> {
    g: &'a Graph,
    base: &'a EMesh,
    made: HashMap<u32, Arc<EMesh>>,
    depth: u32,
    problem: Option<String>,
}

impl Run<'_> {
    fn field(&self, node: u32, out: usize, at: At, depth: u32) -> Vec3 {
        if depth > 64 {
            return Vec3::ZERO;
        }
        let Some(n) = self.g.node(node) else { return Vec3::ZERO };
        let get = |input: usize| self.input(node, input, at, depth + 1);
        let num = |input: usize| get(input).x;
        let int = |input: usize| num(input).round() as i32;
        match n.key.as_str() {
            "position" => at.position,
            "normal" => at.normal,
            "scatter" => at.normal,
            "index" => Vec3::splat(at.index as f32),
            "random" => Vec3::splat(num(0) + (num(1) - num(0)) * meshplus::noise(int(2).max(0) as u32, at.index, 9)),
            "noise" => {
                let p = if self.g.source(node, 0).is_some() { get(0) } else { at.position };
                Vec3::splat(fractal_noise(p * num(1), int(2).max(1) as u32, int(3).max(0) as u32))
            }
            "value" => get(0),
            "math" => Vec3::splat(math(int(0).max(0) as usize, num(1), num(2))),
            "vector_math" => {
                let (a, b, s) = (get(1), get(2), num(3));
                let v = match int(0) {
                    1 => a - b,
                    2 => a * b,
                    3 => a * s,
                    4 => a.normalize_or_zero(),
                    5 => a.cross(b),
                    _ => a + b,
                };
                let value = match int(0) {
                    6 => a.length(),
                    7 => a.distance(b),
                    8 => a.dot(b),
                    _ => v.length(),
                };
                if out == 1 { Vec3::splat(value) } else { v }
            }
            "compare" => {
                let (a, b) = (num(1), num(2));
                let yes = match int(0) {
                    1 => a < b,
                    2 => (a - b).abs() < 1e-5,
                    3 => (a - b).abs() >= 1e-5,
                    _ => a > b,
                };
                Vec3::splat(if yes { 1.0 } else { 0.0 })
            }
            "map" => {
                let (v, a, b, c, d) = (num(0), num(1), num(2), num(3), num(4));
                let mut t = if (b - a).abs() < 1e-9 { 0.0 } else { (v - a) / (b - a) };
                if num(5) > 0.5 {
                    t = t.clamp(0.0, 1.0);
                }
                Vec3::splat(c + (d - c) * t)
            }
            "split_xyz" => Vec3::splat(get(0)[out.min(2)]),
            "join_xyz" => Vec3::new(num(0), num(1), num(2)),
            _ => Vec3::ZERO,
        }
    }
    fn input(&self, node: u32, input: usize, at: At, depth: u32) -> Vec3 {
        let Some(n) = self.g.node(node) else { return Vec3::ZERO };
        match self.g.source(node, input) {
            Some(l) => self.field(l.from, l.out, at, depth),
            None => Vec3::from(self.g.value(n, &BOOK, input)),
        }
    }
    fn plain(&self, node: u32, input: usize) -> Vec3 {
        self.input(node, input, At { position: Vec3::ZERO, normal: Vec3::Y, index: 0 }, 0)
    }

    fn shape_in(&mut self, node: u32, input: usize) -> Arc<EMesh> {
        match self.g.source(node, input) {
            Some(l) => self.shape(l.from),
            None => Arc::new(EMesh::default()),
        }
    }

    fn points_of(m: &EMesh) -> Vec<At> {
        let normals = meshplus::vertex_normals(m);
        m.verts.iter().enumerate().map(|(i, p)| At { position: Vec3::from(*p), normal: normals[i], index: i as u32 }).collect()
    }
    fn faces_of(m: &EMesh) -> Vec<At> {
        m.faces.iter().enumerate().map(|(i, f)| At { position: m.face_center(f), normal: m.face_normal(f), index: i as u32 }).collect()
    }
    fn chosen_faces(&self, node: u32, input: usize, m: &EMesh) -> HashSet<usize> {
        Self::faces_of(m).into_iter().filter(|at| self.input(node, input, *at, 0).x > 0.5).map(|at| at.index as usize).collect()
    }

    fn shape(&mut self, node: u32) -> Arc<EMesh> {
        if let Some(m) = self.made.get(&node) {
            return m.clone();
        }
        if self.depth > 128 {
            return Arc::new(EMesh::default());
        }
        self.depth += 1;
        let made = self.build(node);
        self.depth -= 1;
        let made = if made.verts.len() > 2_000_000 {
            self.problem = Some("The nodes made more than two million vertices".into());
            Arc::new(EMesh::default())
        } else {
            made
        };
        self.made.insert(node, made.clone());
        made
    }

    fn build(&mut self, node: u32) -> Arc<EMesh> {
        let Some(n) = self.g.node(node) else { return Arc::new(EMesh::default()) };
        let key = n.key.clone();
        let nums: Vec<Vec3> = (0..BOOK.def(&key).map_or(0, |d| d.inputs.len())).map(|i| self.plain(node, i)).collect();
        let num = |i: usize| nums.get(i).map_or(0.0, |v| v.x);
        let int = |i: usize| num(i).round().max(0.0) as u32;
        let vec = |i: usize| nums.get(i).copied().unwrap_or(Vec3::ZERO);
        let mesh = match key.as_str() {
            "input" => self.base.clone(),
            "output" => return self.shape_in(node, 0),
            "cube" => {
                let s = vec(0).abs();
                make_box(s.x, s.y, s.z)
            }
            "grid" => make_plane(num(0), num(1), int(2).clamp(1, 512), int(3).clamp(1, 512)),
            "sphere" => make_sphere(num(0).max(0.001), int(1).clamp(3, 256), int(2).clamp(2, 128)),
            "cylinder" => make_cylinder(num(0).max(0.001), num(1).max(0.001), int(2).clamp(3, 256), true, true, None),
            "cone" => make_cone(num(0).max(0.001), num(1).max(0.001), int(2).clamp(3, 256)),
            "torus" => make_torus(num(0).max(0.001), num(1).max(0.001), int(2).clamp(3, 256), int(3).clamp(3, 128)),
            "line" => {
                let mut m = EMesh::default();
                let count = int(2).clamp(2, 4096);
                let mut last = None;
                for i in 0..count {
                    let p = vec(0).lerp(vec(1), i as f32 / (count - 1) as f32);
                    m.verts.push(p.to_array());
                    let id = m.verts.len() as u32 - 1;
                    if let Some(a) = last {
                        m.add_wire(a, id);
                    }
                    last = Some(id);
                }
                m
            }
            "circle" => {
                let mut m = EMesh::default();
                let count = int(1).clamp(3, 4096);
                for i in 0..count {
                    let a = std::f32::consts::TAU * i as f32 / count as f32;
                    m.verts.push([a.cos() * num(0), 0.0, a.sin() * num(0)]);
                }
                for i in 0..count {
                    m.add_wire(i, (i + 1) % count);
                }
                m
            }
            "transform" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                let turn = Quat::from_euler(EulerRot::XYZ, vec(2).x.to_radians(), vec(2).y.to_radians(), vec(2).z.to_radians());
                let (shift, scale) = (vec(1), vec(3));
                for p in m.verts.iter_mut() {
                    *p = (shift + turn * (Vec3::from(*p) * scale)).to_array();
                }
                if scale.x * scale.y * scale.z < 0.0 {
                    let all: Vec<usize> = (0..m.faces.len()).collect();
                    flip_faces(&mut m, &all);
                }
                m
            }
            "join" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                for i in 1..3 {
                    let other = self.shape_in(node, i);
                    append_mesh(&mut m, &other, &|p| p, false);
                }
                m
            }
            "move_points" => {
                let source = self.shape_in(node, 0);
                let mut m = (*source).clone();
                let placed = self.g.source(node, 2).is_some();
                for at in Self::points_of(&source) {
                    if self.input(node, 1, at, 0).x <= 0.5 {
                        continue;
                    }
                    let base = if placed { self.input(node, 2, at, 0) } else { at.position };
                    let to = base + self.input(node, 3, at, 0);
                    if to.is_finite() {
                        m.verts[at.index as usize] = to.to_array();
                    }
                }
                m
            }
            "extrude" => {
                let source = self.shape_in(node, 0);
                let mut m = (*source).clone();
                let chosen = self.chosen_faces(node, 1, &source);
                if int(3) > 0 {
                    let amounts: HashMap<usize, f32> = Self::faces_of(&source)
                        .into_iter()
                        .filter(|a| chosen.contains(&(a.index as usize)))
                        .map(|a| (a.index as usize, self.input(node, 2, a, 0).x))
                        .collect();
                    let mut order: Vec<usize> = chosen.into_iter().collect();
                    order.sort_unstable();
                    for f in order {
                        extrude_faces(&mut m, &[f].into(), amounts.get(&f).copied().unwrap_or(0.0));
                    }
                } else {
                    extrude_faces(&mut m, &chosen, num(2));
                }
                m
            }
            "inset" => {
                let source = self.shape_in(node, 0);
                let mut m = (*source).clone();
                let chosen = self.chosen_faces(node, 1, &source);
                super::meshcut::inset(&mut m, &chosen, num(2), num(3), false, true);
                m
            }
            "subdivide" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                let all: HashSet<usize> = (0..m.faces.len()).collect();
                let cuts = int(1).clamp(1, 32);
                if m.faces.len() * (cuts as usize + 1).pow(2) <= 600_000 {
                    super::meshcut::subdivide_cuts(&mut m, &all, cuts, num(2), 0.0, 0);
                } else {
                    self.problem = Some("Too many faces to subdivide that much".into());
                }
                m
            }
            "subsurf" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                for _ in 0..int(1).min(5) {
                    if m.faces.len() > 400_000 || m.faces.is_empty() {
                        break;
                    }
                    m = meshtools::catmull_clark(&m);
                }
                m
            }
            "triangulate" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                meshtools::triangulate(&mut m, &HashSet::new());
                m
            }
            "delete" => {
                let source = self.shape_in(node, 0);
                let mut m = (*source).clone();
                let chosen = self.chosen_faces(node, 1, &source);
                if chosen.len() == m.faces.len() && m.wires.is_empty() {
                    EMesh::default()
                } else {
                    delete_faces(&mut m, &chosen);
                    m
                }
            }
            "delete_points" => {
                let source = self.shape_in(node, 0);
                let mut m = (*source).clone();
                let gone: HashSet<u32> =
                    Self::points_of(&source).into_iter().filter(|a| self.input(node, 1, *a, 0).x > 0.5).map(|a| a.index).collect();
                delete_verts(&mut m, &gone);
                m
            }
            "merge" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                merge_verts(&mut m, num(1).max(1e-6), None);
                m
            }
            "boolean" => {
                let (a, b) = (self.shape_in(node, 0), self.shape_in(node, 1));
                let op = match int(2) {
                    1 => csg::BoolOp::Union,
                    2 => csg::BoolOp::Intersect,
                    _ => csg::BoolOp::Subtract,
                };
                if a.faces.is_empty() || b.faces.is_empty() {
                    (*a).clone()
                } else {
                    csg::boolean(&a, &b, glam::Mat4::IDENTITY, op).unwrap_or_else(|_| (*a).clone())
                }
            }
            "remesh" => {
                let source = self.shape_in(node, 0);
                match voxel::Field::of_mesh(&source, num(1)) {
                    Ok(f) => f.surface(),
                    Err(e) => {
                        self.problem = Some(format!("{e:#}"));
                        (*source).clone()
                    }
                }
            }
            "flip" => {
                let mut m = (*self.shape_in(node, 0)).clone();
                let all: Vec<usize> = (0..m.faces.len()).collect();
                flip_faces(&mut m, &all);
                m
            }
            "scatter" => {
                let source = self.shape_in(node, 0);
                scatter(&source, num(1), int(2))
            }
            "instance" => {
                let (points, copy) = (self.shape_in(node, 0), self.shape_in(node, 1));
                let mut m = EMesh::default();
                let stand = int(5) > 0;
                let facing = Self::points_of(&points);
                for at in facing {
                    if self.input(node, 2, at, 0).x <= 0.5 {
                        continue;
                    }
                    if m.verts.len() + copy.verts.len() > 2_000_000 {
                        self.problem = Some("Too many copies".into());
                        break;
                    }
                    let degrees = self.input(node, 3, at, 0);
                    let scale = self.input(node, 4, at, 0);
                    let up = scatter_normal(&points, at.index).unwrap_or(at.normal);
                    let lean =
                        if stand && up.length_squared() > 0.5 { Quat::from_rotation_arc(Vec3::Y, up.normalize()) } else { Quat::IDENTITY };
                    let turn =
                        lean * Quat::from_euler(EulerRot::XYZ, degrees.x.to_radians(), degrees.y.to_radians(), degrees.z.to_radians());
                    append_mesh(
                        &mut m,
                        &copy,
                        &|p| (at.position + turn * (Vec3::from(p) * scale)).to_array(),
                        scale.x * scale.y * scale.z < 0.0,
                    );
                }
                m
            }
            "curve_tube" => {
                let source = self.shape_in(node, 0);
                let r = num(1).max(0.002);
                let segments: Vec<(Vec3, Vec3, f32, f32)> = source
                    .all_edges()
                    .iter()
                    .map(|e| (Vec3::from(source.verts[e.0 as usize]), Vec3::from(source.verts[e.1 as usize]), r, r))
                    .collect();
                let mut step = r / 2.5;
                let mut made = EMesh::default();
                for _ in 0..10 {
                    match voxel::Field::of_segments(&segments, step) {
                        Ok(f) => {
                            made = f.surface();
                            break;
                        }
                        Err(_) => step *= 1.4,
                    }
                }
                meshtools::smooth(&mut made, None, 0.5);
                made
            }
            _ => EMesh::default(),
        };
        Arc::new(mesh)
    }
}

fn normal_group(i: usize) -> String {
    format!(".n{i}")
}

pub fn scatter(m: &EMesh, density: f32, seed: u32) -> EMesh {
    let tris = m.triangles();
    let areas: Vec<f32> = tris
        .iter()
        .map(|t| {
            (Vec3::from(m.verts[t.2 as usize]) - Vec3::from(m.verts[t.1 as usize]))
                .cross(Vec3::from(m.verts[t.3 as usize]) - Vec3::from(m.verts[t.1 as usize]))
                .length()
                * 0.5
        })
        .collect();
    let total: f32 = areas.iter().sum();
    let count = ((total * density.max(0.0)).round() as usize).min(200_000);
    let mut out = EMesh::default();
    let mut normals: [Vec<(u32, f32)>; 3] = Default::default();
    if count == 0 || total <= 0.0 {
        return out;
    }
    let mut sum = 0.0;
    let mut next = 0usize;
    for (t, area) in tris.iter().zip(&areas) {
        sum += area;
        while next < count && (next as f32 + 0.5) / count as f32 * total <= sum {
            let (a, b, c) = (Vec3::from(m.verts[t.1 as usize]), Vec3::from(m.verts[t.2 as usize]), Vec3::from(m.verts[t.3 as usize]));
            let (mut u, mut v) = (meshplus::noise(seed, next as u32, 31), meshplus::noise(seed, next as u32, 47));
            if u + v > 1.0 {
                u = 1.0 - u;
                v = 1.0 - v;
            }
            let id = out.add_vert((a + (b - a) * u + (c - a) * v).to_array());
            let n = (b - a).cross(c - a).normalize_or_zero();
            for k in 0..3 {
                normals[k].push((id, n[k] * 0.5 + 0.5));
            }
            next += 1;
        }
    }
    out.groups = normals.into_iter().enumerate().map(|(i, w)| VGroup { name: normal_group(i), w }).collect();
    out
}

fn scatter_normal(points: &EMesh, v: u32) -> Option<Vec3> {
    let part = |i: usize| points.group(&normal_group(i)).map(|g| g.weight(v) * 2.0 - 1.0);
    Some(Vec3::new(part(0)?, part(1)?, part(2)?))
}

pub fn evaluate(g: &Graph, base: &EMesh) -> (EMesh, Option<String>) {
    let Some(end) = g.output_node(&BOOK) else { return (base.clone(), Some("Add a Result node".into())) };
    if g.source(end, 0).is_none() {
        return (base.clone(), Some("Nothing is wired into Result".into()));
    }
    let mut run = Run { g, base, made: HashMap::new(), depth: 0, problem: None };
    let mut out = (*run.shape(end)).clone();
    out.groups.retain(|x| !x.name.starts_with(".n"));
    (out, run.problem)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/geonodes/tests.rs"]
mod tests;
