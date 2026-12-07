use super::{emesh::*, meshtools, modifiers, sel::Mode};
use glam::{Quat, Vec3};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plus {
    Poke,
    Beautify,
    GridFill,
    FillHoles,
    LimitedDissolve,
    UnSubdivide,
    OffsetLoops,
    ToSphere,
    Shear,
    Bend,
    PushPull,
    Randomise,
    Spin,
    Screw,
    Bisect,
    Symmetrize,
    AlongNormals,
    Flatten,
    Crease,
    BevelWeight,
    MarkSharp,
    ClearSharp,
    SharpByAngle,
    SelectRing,
    SelectBoundary,
    SelectSimilar,
    SelectNonManifold,
    SelectLoose,
    SelectSides,
    SelectSharp,
    SelectInterior,
    SelectRandom,
    CheckerDeselect,
    SelectMirror,
    SelectMaterial,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Num { min: f32, max: f32, speed: f32 },
    Whole { min: i32, max: i32 },
    Flag,
    Choice(&'static [&'static str]),
    Axis,
}

pub struct Param {
    pub label: &'static str,
    pub default: f32,
    pub kind: Kind,
}

const fn num(label: &'static str, default: f32, min: f32, max: f32, speed: f32) -> Param {
    Param { label, default, kind: Kind::Num { min, max, speed } }
}
const fn whole(label: &'static str, default: i32, min: i32, max: i32) -> Param {
    Param { label, default: default as f32, kind: Kind::Whole { min, max } }
}
const fn flag(label: &'static str, default: bool) -> Param {
    Param { label, default: if default { 1.0 } else { 0.0 }, kind: Kind::Flag }
}
const fn choice(label: &'static str, default: usize, of: &'static [&'static str]) -> Param {
    Param { label, default: default as f32, kind: Kind::Choice(of) }
}
const fn axis(label: &'static str, default: usize) -> Param {
    Param { label, default: default as f32, kind: Kind::Axis }
}

const SIMILAR: &[&str] = &["Normal", "Area", "Perimeter", "Sides", "Material", "Length", "Coplanar"];
const SIDES: &[&str] = &["Equal to", "Not equal to", "Less than", "More than"];
const DIRECTIONS: &[&str] = &["+ side onto - side", "- side onto + side"];

impl Plus {
    pub const ALL: [Plus; 35] = [
        Plus::Flatten,
        Plus::Crease,
        Plus::BevelWeight,
        Plus::MarkSharp,
        Plus::ClearSharp,
        Plus::SharpByAngle,
        Plus::Poke,
        Plus::Beautify,
        Plus::GridFill,
        Plus::FillHoles,
        Plus::LimitedDissolve,
        Plus::UnSubdivide,
        Plus::OffsetLoops,
        Plus::ToSphere,
        Plus::Shear,
        Plus::Bend,
        Plus::PushPull,
        Plus::Randomise,
        Plus::Spin,
        Plus::Screw,
        Plus::Bisect,
        Plus::Symmetrize,
        Plus::AlongNormals,
        Plus::SelectRing,
        Plus::SelectBoundary,
        Plus::SelectSimilar,
        Plus::SelectNonManifold,
        Plus::SelectLoose,
        Plus::SelectSides,
        Plus::SelectSharp,
        Plus::SelectInterior,
        Plus::SelectRandom,
        Plus::CheckerDeselect,
        Plus::SelectMirror,
        Plus::SelectMaterial,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Plus::Poke => "Poke Faces",
            Plus::Beautify => "Beautify Faces",
            Plus::GridFill => "Grid Fill",
            Plus::FillHoles => "Fill Holes",
            Plus::LimitedDissolve => "Limited Dissolve",
            Plus::UnSubdivide => "Un-Subdivide",
            Plus::OffsetLoops => "Offset Edge Loops",
            Plus::ToSphere => "To Sphere",
            Plus::Shear => "Shear",
            Plus::Bend => "Bend Selection",
            Plus::PushPull => "Push / Pull",
            Plus::Randomise => "Randomise Vertices",
            Plus::Spin => "Spin",
            Plus::Screw => "Screw",
            Plus::Bisect => "Bisect",
            Plus::Symmetrize => "Symmetrize",
            Plus::AlongNormals => "Extrude Along Normals",
            Plus::Crease => "Edge Crease",
            Plus::BevelWeight => "Edge Bevel Weight",
            Plus::MarkSharp => "Mark Sharp",
            Plus::ClearSharp => "Clear Sharp",
            Plus::SharpByAngle => "Mark Sharp by Angle",
            Plus::Flatten => "Make Faces Flat",
            Plus::SelectRing => "Select Edge Ring",
            Plus::SelectBoundary => "Select Boundary Loop",
            Plus::SelectSimilar => "Select Similar",
            Plus::SelectNonManifold => "Select Non Manifold",
            Plus::SelectLoose => "Select Loose Geometry",
            Plus::SelectSides => "Select Faces by Sides",
            Plus::SelectSharp => "Select Sharp Edges",
            Plus::SelectInterior => "Select Interior Faces",
            Plus::SelectRandom => "Select Random",
            Plus::CheckerDeselect => "Checker Deselect",
            Plus::SelectMirror => "Select Mirror",
            Plus::SelectMaterial => "Select Same Material",
        }
    }

    pub fn only_selects(self) -> bool {
        matches!(
            self,
            Plus::SelectRing
                | Plus::SelectBoundary
                | Plus::SelectSimilar
                | Plus::SelectNonManifold
                | Plus::SelectLoose
                | Plus::SelectSides
                | Plus::SelectSharp
                | Plus::SelectInterior
                | Plus::SelectRandom
                | Plus::CheckerDeselect
                | Plus::SelectMirror
                | Plus::SelectMaterial
        )
    }

    pub fn params(self) -> &'static [Param] {
        const VALUE: &[Param] = &[num("Value", 1.0, 0.0, 1.0, 0.01)];
        const ANGLE: &[Param] = &[num("Angle above", 30.0, 0.0, 180.0, 1.0), flag("Clear the others", true)];
        const FLAT: &[Param] = &[num("Factor", 0.5, 0.0, 1.0, 0.01), whole("Repeat", 20, 1, 200)];
        const POKE: &[Param] = &[num("Point offset", 0.0, -100.0, 100.0, 0.01)];
        const BEAUTIFY: &[Param] = &[num("Max angle", 180.0, 0.0, 180.0, 1.0)];
        const GRID: &[Param] = &[whole("Span", 0, 0, 512), whole("Offset", 0, -512, 512)];
        const HOLES: &[Param] = &[whole("Max sides", 0, 0, 1024)];
        const DISSOLVE: &[Param] = &[num("Max angle", 5.0, 0.0, 90.0, 0.5)];
        const UNSUB: &[Param] = &[whole("Iterations", 1, 1, 6)];
        const OFFSET: &[Param] = &[num("Offset", 0.2, 0.01, 0.95, 0.005)];
        const SPHERE: &[Param] = &[num("Factor", 1.0, 0.0, 1.0, 0.01)];
        const SHEAR: &[Param] = &[num("Amount", 0.5, -100.0, 100.0, 0.01), axis("Slide along", 0), axis("Measured on", 2)];
        const BEND: &[Param] = &[num("Angle", 90.0, -360.0, 360.0, 1.0), axis("Around", 1), axis("Length along", 0)];
        const PUSH: &[Param] = &[num("Distance", 0.2, -100.0, 100.0, 0.01)];
        const RANDOM: &[Param] = &[
            num("Amount", 0.1, 0.0, 100.0, 0.005),
            num("Along normal", 0.0, 0.0, 1.0, 0.01),
            flag("Same distance", false),
            whole("Seed", 1, 0, 9999),
        ];
        const SPIN: &[Param] =
            &[whole("Steps", 12, 1, 256), num("Angle", 360.0, -360.0, 360.0, 1.0), axis("Axis", 2), flag("Copies, no walls", false)];
        const SCREW: &[Param] = &[
            whole("Steps per turn", 16, 3, 256),
            num("Turns", 2.0, 0.05, 100.0, 0.05),
            num("Rise per turn", 1.0, -100.0, 100.0, 0.02),
            axis("Axis", 2),
        ];
        const BISECT: &[Param] = &[
            axis("Plane faces", 0),
            num("Offset", 0.0, -1000.0, 1000.0, 0.01),
            num("Tilt", 0.0, -180.0, 180.0, 1.0),
            flag("Fill the cut", false),
            flag("Clear below", false),
            flag("Clear above", false),
        ];
        const SYM: &[Param] = &[axis("Axis", 0), choice("Direction", 0, DIRECTIONS)];
        const NORMALS: &[Param] = &[num("Distance", 0.25, -100.0, 100.0, 0.01), flag("Even thickness", true)];
        const SIM: &[Param] = &[choice("Compare", 0, SIMILAR), num("Threshold", 0.02, 0.0, 1.0, 0.002)];
        const BYSIDES: &[Param] = &[whole("Sides", 4, 3, 128), choice("Pick", 1, SIDES)];
        const SHARP: &[Param] = &[num("Angle above", 30.0, 0.0, 180.0, 1.0)];
        const RAND: &[Param] = &[num("Ratio", 0.5, 0.0, 1.0, 0.01), whole("Seed", 1, 0, 9999)];
        const CHECK: &[Param] = &[whole("Selected", 1, 1, 32), whole("Skipped", 1, 1, 32), whole("Offset", 0, 0, 64)];
        const MIRROR: &[Param] = &[axis("Axis", 0), flag("Keep the first side", false)];
        match self {
            Plus::Crease | Plus::BevelWeight => VALUE,
            Plus::SharpByAngle => ANGLE,
            Plus::MarkSharp | Plus::ClearSharp => &[],
            Plus::Flatten => FLAT,
            Plus::Poke => POKE,
            Plus::Beautify => BEAUTIFY,
            Plus::GridFill => GRID,
            Plus::FillHoles => HOLES,
            Plus::LimitedDissolve => DISSOLVE,
            Plus::UnSubdivide => UNSUB,
            Plus::OffsetLoops => OFFSET,
            Plus::ToSphere => SPHERE,
            Plus::Shear => SHEAR,
            Plus::Bend => BEND,
            Plus::PushPull => PUSH,
            Plus::Randomise => RANDOM,
            Plus::Spin => SPIN,
            Plus::Screw => SCREW,
            Plus::Bisect => BISECT,
            Plus::Symmetrize => SYM,
            Plus::AlongNormals => NORMALS,
            Plus::SelectSimilar => SIM,
            Plus::SelectSides => BYSIDES,
            Plus::SelectSharp => SHARP,
            Plus::SelectRandom => RAND,
            Plus::CheckerDeselect => CHECK,
            Plus::SelectMirror => MIRROR,
            Plus::SelectRing
            | Plus::SelectBoundary
            | Plus::SelectNonManifold
            | Plus::SelectLoose
            | Plus::SelectInterior
            | Plus::SelectMaterial => &[],
        }
    }

    pub fn defaults(self) -> Vec<f32> {
        self.params().iter().map(|p| p.default).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub mode: Mode,
    pub verts: HashSet<u32>,
    pub edges: HashSet<Edge>,
    pub faces: HashSet<usize>,
}

impl Pick {
    pub fn new(mode: Mode) -> Pick {
        Pick { mode, verts: HashSet::new(), edges: HashSet::new(), faces: HashSet::new() }
    }
    pub fn of_faces(faces: HashSet<usize>) -> Pick {
        Pick { faces, ..Pick::new(Mode::Face) }
    }
    pub fn of_edges(edges: HashSet<Edge>) -> Pick {
        Pick { edges, ..Pick::new(Mode::Edge) }
    }
    pub fn of_verts(verts: HashSet<u32>) -> Pick {
        Pick { verts, ..Pick::new(Mode::Vertex) }
    }
    pub fn sel_verts(&self, m: &EMesh) -> HashSet<u32> {
        match self.mode {
            Mode::Vertex => self.verts.clone(),
            Mode::Edge => verts_of_edges(&self.edges),
            Mode::Face => verts_of_faces(m, &self.faces),
            Mode::Object => (0..m.verts.len() as u32).collect(),
        }
    }
    pub fn faces_in(&self, m: &EMesh) -> HashSet<usize> {
        match self.mode {
            Mode::Face => self.faces.clone(),
            Mode::Vertex => faces_of_verts(m, &self.verts, true),
            Mode::Edge => {
                m.faces.iter().enumerate().filter(|(_, f)| face_edges(f).all(|e| self.edges.contains(&e))).map(|(i, _)| i).collect()
            }
            Mode::Object => (0..m.faces.len()).collect(),
        }
    }
    pub fn edges_in(&self, m: &EMesh) -> HashSet<Edge> {
        match self.mode {
            Mode::Edge => self.edges.clone(),
            Mode::Face => edges_of_faces(m, &self.faces),
            Mode::Vertex => edges_of_verts(m, &self.verts),
            Mode::Object => m.all_edges().into_iter().collect(),
        }
    }
    fn in_mode(&self, m: &EMesh, verts: HashSet<u32>) -> Pick {
        match self.mode {
            Mode::Face => Pick::of_faces(faces_of_verts(m, &verts, true)),
            Mode::Edge => Pick::of_edges(edges_of_verts(m, &verts)),
            _ => Pick::of_verts(verts),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.verts.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub cursor: Vec3,
    pub zup: bool,
    pub active: Option<Anchor>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    Vert(u32),
    Edge(Edge),
    Face(usize),
}

impl Frame {
    pub fn stored(&self, shown: f32) -> (usize, f32) {
        let k = (shown.round() as usize).min(2);
        if self.zup { [(0, 1.0), (2, -1.0), (1, 1.0)][k] } else { (k, 1.0) }
    }
    pub fn unit(&self, shown: f32) -> Vec3 {
        let (k, s) = self.stored(shown);
        let mut v = Vec3::ZERO;
        v[k] = s;
        v
    }
}

fn face_edges(f: &Face) -> impl Iterator<Item = Edge> + '_ {
    let n = f.v.len();
    (0..n).map(move |k| edge_key(f.v[k], f.v[(k + 1) % n]))
}
fn edge_map(m: &EMesh) -> HashMap<Edge, Vec<usize>> {
    let mut e: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (i, f) in m.faces.iter().enumerate() {
        for k in face_edges(f) {
            e.entry(k).or_default().push(i);
        }
    }
    e
}
fn directed(m: &EMesh, a: u32, b: u32) -> bool {
    m.faces.iter().any(|f| {
        let n = f.v.len();
        (0..n).any(|k| f.v[k] == a && f.v[(k + 1) % n] == b)
    })
}
fn middle(m: &EMesh, vs: &HashSet<u32>) -> Vec3 {
    if vs.is_empty() {
        return Vec3::ZERO;
    }
    vs.iter().map(|&i| v3(m.verts[i as usize])).sum::<Vec3>() / vs.len() as f32
}
fn newest(m: &EMesh) -> u32 {
    m.verts.len() as u32 - 1
}

pub fn vertex_normals(m: &EMesh) -> Vec<Vec3> {
    let mut out = vec![Vec3::ZERO; m.verts.len()];
    for f in &m.faces {
        let n = newell_raw(&m.verts, f);
        for &v in &f.v {
            out[v as usize] += n;
        }
    }
    for n in &mut out {
        *n = n.normalize_or_zero();
    }
    out
}

pub fn noise(seed: u32, i: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E3779B1) ^ i.wrapping_mul(0x85EBCA77) ^ k.wrapping_mul(0xC2B2AE3D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / 16_777_216.0
}

pub fn run(tool: Plus, m: &mut EMesh, pick: &Pick, values: &[f32], frame: &Frame) -> anyhow::Result<Pick> {
    let given = tool.defaults();
    let v = |i: usize| values.get(i).or_else(|| given.get(i)).copied().unwrap_or(0.0);
    let n = |i: usize| v(i).round() as i32;
    let on = |i: usize| v(i) > 0.5;
    let need_faces =
        |faces: &HashSet<usize>| if faces.is_empty() { Err(anyhow::anyhow!("Select one or more whole faces first")) } else { Ok(()) };
    let need_verts = |verts: &HashSet<u32>| if verts.is_empty() { Err(anyhow::anyhow!("Select something first")) } else { Ok(()) };
    let out = match tool {
        Plus::Crease | Plus::BevelWeight | Plus::MarkSharp | Plus::ClearSharp => {
            let edges = pick.edges_in(m);
            if edges.is_empty() {
                return Err(anyhow::anyhow!("Select one or more edges first"));
            }
            let value = v(0).clamp(0.0, 1.0);
            m.set_marks(&edges, |k| match tool {
                Plus::Crease => k.crease = value,
                Plus::BevelWeight => k.weight = value,
                Plus::MarkSharp => k.sharp = true,
                _ => k.sharp = false,
            });
            pick.clone()
        }
        Plus::SharpByAngle => {
            let limit = v(0).to_radians().cos();
            let normals: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f)).collect();
            let all: HashSet<Edge> = edge_map(m)
                .into_iter()
                .filter(|(_, f)| f.len() == 2 && normals[f[0]].dot(normals[f[1]]) < limit - 1e-5)
                .map(|(e, _)| e)
                .collect();
            if on(1) {
                let had: HashSet<Edge> = m.marks.iter().filter(|k| k.sharp).map(|k| k.edge()).collect();
                m.set_marks(&had, |k| k.sharp = false);
            }
            if all.is_empty() && !on(1) {
                return Err(anyhow::anyhow!("No edge is sharper than that"));
            }
            m.set_marks(&all, |k| k.sharp = true);
            pick.clone()
        }
        Plus::Flatten => {
            let f = pick.faces_in(m);
            need_faces(&f)?;
            super::meshcut::flatten_faces(m, &f, v(0), n(1).max(1) as u32);
            pick.clone()
        }
        Plus::Poke => {
            let f = pick.faces_in(m);
            need_faces(&f)?;
            poke(m, &f, v(0))
        }
        Plus::Beautify => {
            let f = pick.faces_in(m);
            need_faces(&f)?;
            if beautify(m, &f, v(0)) == 0 {
                return Err(anyhow::anyhow!("Nothing to improve: pick neighbouring triangles"));
            }
            Pick::of_faces(f)
        }
        Plus::GridFill => grid_fill(m, &pick.edges_in(m), n(0).max(0) as usize, n(1))?,
        Plus::FillHoles => fill_holes(m, pick, n(0).max(0) as usize)?,
        Plus::LimitedDissolve => {
            let before = m.faces.len();
            modifiers::planar_dissolve(m, v(0));
            if m.faces.len() == before {
                return Err(anyhow::anyhow!("No faces are flat enough to join at this angle"));
            }
            Pick::new(pick.mode)
        }
        Plus::UnSubdivide => {
            let before = m.faces.len();
            for _ in 0..n(0).clamp(1, 6) {
                if !unsubdivide(m) {
                    break;
                }
            }
            if m.faces.len() == before {
                return Err(anyhow::anyhow!("Un-Subdivide needs a mesh made of quads that was subdivided"));
            }
            Pick::new(pick.mode)
        }
        Plus::OffsetLoops => offset_loops(m, &pick.edges_in(m), v(0).clamp(0.01, 0.95))?,
        Plus::ToSphere => {
            let vs = pick.sel_verts(m);
            need_verts(&vs)?;
            let c = middle(m, &vs);
            let r = vs.iter().map(|&i| v3(m.verts[i as usize]).distance(c)).sum::<f32>() / vs.len() as f32;
            for &i in &vs {
                let p = v3(m.verts[i as usize]);
                if let Some(d) = (p - c).try_normalize() {
                    m.verts[i as usize] = p.lerp(c + d * r, v(0).clamp(0.0, 1.0)).to_array();
                }
            }
            pick.clone()
        }
        Plus::Shear => {
            let vs = pick.sel_verts(m);
            need_verts(&vs)?;
            let c = middle(m, &vs);
            let (a, sa) = frame.stored(v(1));
            let (b, sb) = frame.stored(v(2));
            if a == b {
                return Err(anyhow::anyhow!("Shear needs two different axes"));
            }
            for &i in &vs {
                let d = (m.verts[i as usize][b] - c[b]) * sb;
                m.verts[i as usize][a] += sa * v(0) * d;
            }
            pick.clone()
        }
        Plus::Bend => {
            let vs = pick.sel_verts(m);
            need_verts(&vs)?;
            bend(m, &vs, v(0).to_radians(), frame.unit(v(1)), frame.unit(v(2)), frame.cursor)?;
            pick.clone()
        }
        Plus::PushPull => {
            let vs = pick.sel_verts(m);
            need_verts(&vs)?;
            let c = middle(m, &vs);
            for &i in &vs {
                let p = v3(m.verts[i as usize]);
                if let Some(d) = (p - c).try_normalize() {
                    m.verts[i as usize] = (p + d * v(0)).to_array();
                }
            }
            pick.clone()
        }
        Plus::Randomise => {
            let vs = pick.sel_verts(m);
            need_verts(&vs)?;
            let normals = vertex_normals(m);
            let seed = n(3).max(0) as u32;
            for &i in &vs {
                let free = Vec3::new(noise(seed, i, 0), noise(seed, i, 1), noise(seed, i, 2)) * 2.0 - Vec3::ONE;
                let free = if on(2) { free.normalize_or_zero() } else { free };
                let along = if on(2) { if noise(seed, i, 3) < 0.5 { -1.0 } else { 1.0 } } else { noise(seed, i, 3) * 2.0 - 1.0 };
                let offset = free.lerp(normals[i as usize] * along, v(1).clamp(0.0, 1.0)) * v(0);
                m.verts[i as usize] = (v3(m.verts[i as usize]) + offset).to_array();
            }
            pick.clone()
        }
        Plus::Spin => {
            let steps = n(0).clamp(1, 256) as usize;
            spin(
                m,
                pick,
                frame.cursor,
                frame.unit(v(2)),
                v(1).to_radians() / steps as f32,
                steps,
                0.0,
                on(3),
                (v(1).abs() - 360.0).abs() < 0.01,
            )?
        }
        Plus::Screw => {
            let per = n(0).clamp(3, 256) as usize;
            let turns = v(1).clamp(0.05, 100.0);
            let steps = ((per as f32 * turns).round() as usize).clamp(1, 4096);
            let each = turns / steps as f32;
            spin(m, pick, frame.cursor, frame.unit(v(3)), std::f32::consts::TAU * each, steps, v(2) * each, false, false)?
        }
        Plus::Bisect => {
            let normal = frame.unit(v(0));
            let tilt_around = frame.unit((v(0).round() + 1.0) % 3.0);
            let normal = Quat::from_axis_angle(tilt_around, v(2).to_radians()) * normal;
            bisect(m, pick, frame.cursor + normal * v(1), normal, on(3), on(4), on(5))?
        }
        Plus::Symmetrize => {
            let (k, s) = frame.stored(v(0));
            let dir = if on(1) { -1.0 } else { 1.0 };
            symmetrize(m, dir * s, k);
            if !m.has_geometry() {
                return Err(anyhow::anyhow!("Nothing is on that side"));
            }
            Pick::new(pick.mode)
        }
        Plus::AlongNormals => {
            let f = pick.faces_in(m);
            need_faces(&f)?;
            along_normals(m, &f, v(0), on(1));
            Pick::of_faces(f)
        }
        Plus::SelectRing => {
            let seeds = pick.edges_in(m);
            if seeds.is_empty() {
                return Err(anyhow::anyhow!("Select an edge first"));
            }
            Pick::of_edges(edge_ring(m, &seeds))
        }
        Plus::SelectBoundary => Pick::of_edges(boundary_loops(m, &pick.edges_in(m))?),
        Plus::SelectSimilar => similar(m, pick, n(0).max(0) as usize, v(1))?,
        Plus::SelectNonManifold => {
            let odd: HashSet<Edge> = edge_map(m).into_iter().filter(|(_, f)| f.len() != 2).map(|(e, _)| e).chain(m.wire_edges()).collect();
            if odd.is_empty() {
                return Err(anyhow::anyhow!("The mesh is closed: nothing is non manifold"));
            }
            if pick.mode == Mode::Vertex { Pick::of_verts(verts_of_edges(&odd)) } else { Pick::of_edges(odd) }
        }
        Plus::SelectLoose => {
            if m.wires.is_empty() {
                return Err(anyhow::anyhow!("There are no loose vertices or edges"));
            }
            let vs: HashSet<u32> = m.wires.iter().flatten().copied().collect();
            if pick.mode == Mode::Edge { Pick::of_edges(m.wire_edges().collect()) } else { Pick::of_verts(vs) }
        }
        Plus::SelectSides => {
            let want = n(0).max(3) as usize;
            let rule = n(1);
            let f: HashSet<usize> = m
                .faces
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    let l = f.v.len();
                    match rule {
                        0 => l == want,
                        1 => l != want,
                        2 => l < want,
                        _ => l > want,
                    }
                })
                .map(|(i, _)| i)
                .collect();
            if f.is_empty() {
                return Err(anyhow::anyhow!("No face matches"));
            }
            Pick::of_faces(f)
        }
        Plus::SelectSharp => {
            let limit = v(0).to_radians().cos();
            let normals: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f)).collect();
            let e: HashSet<Edge> = edge_map(m)
                .into_iter()
                .filter(|(_, f)| f.len() == 2 && normals[f[0]].dot(normals[f[1]]) < limit - 1e-5)
                .map(|(e, _)| e)
                .collect();
            if e.is_empty() {
                return Err(anyhow::anyhow!("No edge is sharper than that"));
            }
            Pick::of_edges(e)
        }
        Plus::SelectInterior => {
            let ef = edge_map(m);
            let f: HashSet<usize> =
                m.faces.iter().enumerate().filter(|(_, f)| face_edges(f).all(|e| ef[&e].len() > 2)).map(|(i, _)| i).collect();
            if f.is_empty() {
                return Err(anyhow::anyhow!("No interior faces"));
            }
            Pick::of_faces(f)
        }
        Plus::SelectRandom => {
            let ratio = v(0).clamp(0.0, 1.0);
            let seed = n(1).max(0) as u32;
            let all = elements(m, if pick.mode == Mode::Object { Mode::Vertex } else { pick.mode });
            gather(pick.mode, all.into_iter().enumerate().filter(|(i, _)| noise(seed, *i as u32, 7) < ratio).map(|(_, e)| e))
        }
        Plus::CheckerDeselect => checker(m, pick, n(0).max(1) as usize, n(1).max(1) as usize, n(2).max(0) as usize, frame.active)?,
        Plus::SelectMirror => {
            let vs = pick.sel_verts(m);
            need_verts(&vs)?;
            let (k, _) = frame.stored(v(0));
            let list: Vec<u32> = vs.iter().copied().collect();
            let pairs = mirror_partners(m, &list, k);
            let mut found: HashSet<u32> = pairs.values().copied().collect();
            found.extend(list.iter().copied().filter(|&i| m.verts[i as usize][k].abs() < 1e-4));
            if pairs.is_empty() {
                return Err(anyhow::anyhow!("No mirrored partner on that axis"));
            }
            if on(1) {
                found.extend(vs);
            }
            pick.in_mode(m, found)
        }
        Plus::SelectMaterial => {
            let f = if pick.mode == Mode::Face { pick.faces.clone() } else { faces_of_verts(m, &pick.sel_verts(m), false) };
            need_faces(&f)?;
            let mats: HashSet<Option<u32>> = f.iter().filter_map(|i| m.faces.get(*i)).map(|f| f.m).collect();
            Pick::of_faces(m.faces.iter().enumerate().filter(|(_, f)| mats.contains(&f.m)).map(|(i, _)| i).collect())
        }
    };
    Ok(out)
}

fn poke(m: &mut EMesh, faces: &HashSet<usize>, offset: f32) -> Pick {
    let mut list: Vec<usize> = faces.iter().copied().filter(|&i| i < m.faces.len()).collect();
    list.sort_unstable();
    let mut made = HashSet::new();
    for fi in list {
        let f = m.faces[fi].clone();
        let l = f.v.len();
        let k = 1.0 / l as f32;
        let at = m.face_center(&f) + m.face_normal(&f) * offset;
        m.verts.push(at.to_array());
        let hub = newest(m);
        let uvc = f.uv.iter().fold([0.0f32; 2], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k]);
        let colc = f.c.as_ref().map(|c| c.iter().fold([0.0f32; 3], |a, u| [a[0] + u[0] * k, a[1] + u[1] * k, a[2] + u[2] * k]));
        for i in 0..l {
            let j = (i + 1) % l;
            let mut t = f.clone();
            t.v = vec![f.v[i], f.v[j], hub];
            t.uv = vec![f.uv[i], f.uv[j], uvc];
            t.c = f.c.as_ref().zip(colc).map(|(c, mid)| vec![c[i], c[j], mid]);
            if i == 0 {
                m.faces[fi] = t;
                made.insert(fi);
            } else {
                m.faces.push(t);
                made.insert(m.faces.len() - 1);
            }
        }
    }
    Pick::of_faces(made)
}

fn corner_angle(at: Vec3, a: Vec3, b: Vec3) -> f32 {
    (a - at).angle_between(b - at)
}

fn beautify(m: &mut EMesh, faces: &HashSet<usize>, max_angle: f32) -> usize {
    let mut flips = 0;
    for _ in 0..16 {
        let ef = edge_map(m);
        let mut keys: Vec<&Edge> = ef.keys().collect();
        keys.sort_unstable();
        let mut touched: HashSet<usize> = HashSet::new();
        let mut taken: HashSet<Edge> = HashSet::new();
        let mut did = 0;
        for e in keys {
            let pair = &ef[e];
            if pair.len() != 2 || !pair.iter().all(|f| faces.contains(f) && !touched.contains(f) && m.faces[*f].v.len() == 3) {
                continue;
            }
            let (one, two) = (m.faces[pair[0]].clone(), m.faces[pair[1]].clone());
            let Some(i) = (0..3).find(|&k| edge_key(one.v[k], one.v[(k + 1) % 3]) == *e) else { continue };
            let (a, b, c) = (one.v[i], one.v[(i + 1) % 3], one.v[(i + 2) % 3]);
            let Some(d) = two.v.iter().copied().find(|x| *x != a && *x != b) else { continue };
            let cd = edge_key(c, d);
            if c == d || ef.contains_key(&cd) || taken.contains(&cd) {
                continue;
            }
            let p = |i: u32| v3(m.verts[i as usize]);
            let (n1, n2) = (m.face_normal(&one), m.face_normal(&two));
            if n1.angle_between(n2).to_degrees() > max_angle.min(60.0) {
                continue;
            }
            if corner_angle(p(c), p(a), p(b)) + corner_angle(p(d), p(a), p(b)) <= std::f32::consts::PI + 1e-4 {
                continue;
            }
            let want = (n1 + n2).normalize_or_zero();
            let good = |x: u32, y: u32, z: u32| (p(y) - p(x)).cross(p(z) - p(x)).dot(want) > 1e-9;
            if !good(c, a, d) || !good(d, b, c) {
                continue;
            }
            let uv = |f: &Face, v: u32| f.v.iter().position(|x| *x == v).map(|k| f.uv[k]).unwrap_or([0.0; 2]);
            let col = |f: &Face, v: u32| f.c.as_ref().and_then(|c| f.v.iter().position(|x| *x == v).map(|k| c[k])).unwrap_or([1.0; 3]);
            let (ua, ub, uc, ud) = (uv(&one, a), uv(&one, b), uv(&one, c), uv(&two, d));
            let (ka, kb, kc, kd) = (col(&one, a), col(&one, b), col(&one, c), col(&two, d));
            let coloured = one.c.is_some() || two.c.is_some();
            let mut first = one.clone();
            first.v = vec![c, a, d];
            first.uv = vec![uc, ua, ud];
            first.c = coloured.then(|| vec![kc, ka, kd]);
            let mut second = two.clone();
            second.v = vec![d, b, c];
            second.uv = vec![ud, ub, uc];
            second.c = coloured.then(|| vec![kd, kb, kc]);
            m.faces[pair[0]] = first;
            m.faces[pair[1]] = second;
            touched.extend(pair.iter().copied());
            taken.insert(cd);
            did += 1;
        }
        flips += did;
        if did == 0 {
            break;
        }
    }
    flips
}

fn grid_fill(m: &mut EMesh, edges: &HashSet<Edge>, span: usize, offset: i32) -> anyhow::Result<Pick> {
    let chains = meshtools::chains(edges);
    if chains.len() != 1 || !chains[0].1 {
        return Err(anyhow::anyhow!("Grid Fill needs one closed loop of edges"));
    }
    let mut ring = chains[0].0.clone();
    let l = ring.len();
    if l < 4 || l % 2 != 0 {
        return Err(anyhow::anyhow!("Grid Fill needs an even number of edges, four or more"));
    }
    if m.faces.iter().any(|f| f.v.len() == l && f.v.iter().all(|x| ring.contains(x))) {
        return Err(anyhow::anyhow!("This loop already has a face. Delete it first"));
    }
    let corner = |ring: &[u32], i: usize| {
        let p = |k: usize| v3(m.verts[ring[k % l] as usize]);
        (p(i + l - 1) - p(i)).angle_between(p(i + 1) - p(i))
    };
    let half = l / 2;
    let span = if span == 0 { (half / 2).max(1) } else { span.clamp(1, half - 1) };
    let other = half - span;
    let sharpness =
        |s: usize| [s, s + span, s + half, s + half + span].iter().map(|&i| std::f32::consts::PI - corner(&ring, i % l)).sum::<f32>();
    let best = (0..l).max_by(|a, b| sharpness(*a).total_cmp(&sharpness(*b)).then(b.cmp(a))).unwrap_or(0);
    ring.rotate_left((best as i32 + offset).rem_euclid(l as i32) as usize);
    if directed(m, ring[0], ring[1]) {
        ring.reverse();
        ring.rotate_right(1);
    }
    let at = |i: usize| ring[i % l];
    let (w, h) = (span, other);
    let mut grid = vec![u32::MAX; (w + 1) * (h + 1)];
    let id = |x: usize, y: usize| y * (w + 1) + x;
    for x in 0..=w {
        grid[id(x, 0)] = at(x);
        grid[id(x, h)] = at(w + h + (w - x));
    }
    for y in 0..=h {
        grid[id(w, y)] = at(w + y);
        grid[id(0, y)] = at(2 * w + h + (h - y));
    }
    let p = |i: u32, m: &EMesh| v3(m.verts[i as usize]);
    let corners = [p(grid[id(0, 0)], m), p(grid[id(w, 0)], m), p(grid[id(0, h)], m), p(grid[id(w, h)], m)];
    for y in 1..h {
        for x in 1..w {
            let (u, t) = (x as f32 / w as f32, y as f32 / h as f32);
            let across = p(grid[id(x, 0)], m).lerp(p(grid[id(x, h)], m), t);
            let along = p(grid[id(0, y)], m).lerp(p(grid[id(w, y)], m), u);
            let flat = corners[0].lerp(corners[1], u).lerp(corners[2].lerp(corners[3], u), t);
            m.verts.push((across + along - flat).to_array());
            grid[id(x, y)] = newest(m);
        }
    }
    let material = m.faces.iter().find(|f| face_edges(f).any(|e| edges.contains(&e))).and_then(|f| f.m);
    let mut made = HashSet::new();
    for y in 0..h {
        for x in 0..w {
            let mut f = Face::new(vec![grid[id(x, y)], grid[id(x + 1, y)], grid[id(x + 1, y + 1)], grid[id(x, y + 1)]], material);
            f.tx.auto = true;
            m.faces.push(f);
            made.insert(m.faces.len() - 1);
        }
    }
    tidy_wires(m);
    Ok(Pick::of_faces(made))
}

fn fill_holes(m: &mut EMesh, pick: &Pick, max_sides: usize) -> anyhow::Result<Pick> {
    let open = meshtools::open_edges(m);
    let chosen = pick.sel_verts(m);
    let wanted: HashSet<Edge> =
        open.iter().copied().filter(|e| chosen.is_empty() || (chosen.contains(&e.0) && chosen.contains(&e.1))).collect();
    let mut made = HashSet::new();
    let mut chains = meshtools::chains(&wanted);
    chains.sort_by_key(|c| c.0.iter().copied().min());
    for (mut ring, closed) in chains {
        if !closed || ring.len() < 3 || (max_sides > 0 && ring.len() > max_sides) {
            continue;
        }
        if m.faces.iter().any(|f| f.v.len() == ring.len() && f.v.iter().all(|x| ring.contains(x))) {
            continue;
        }
        if directed(m, ring[0], ring[1]) {
            ring.reverse();
        }
        let material = m.faces.iter().find(|f| f.v.contains(&ring[0])).and_then(|f| f.m);
        let mut f = Face::new(ring, material);
        f.tx.auto = true;
        m.faces.push(f);
        made.insert(m.faces.len() - 1);
    }
    if made.is_empty() {
        return Err(anyhow::anyhow!("No hole to fill here"));
    }
    Ok(Pick::of_faces(made))
}

fn quad_labels(m: &EMesh, quads: &HashMap<Edge, Vec<usize>>, seed: usize, turn: usize, part: &mut [bool]) -> Option<HashMap<u32, u8>> {
    let cycle = [0u8, 1, 2, 1];
    let mut label: HashMap<u32, u8> = HashMap::new();
    for k in 0..4 {
        label.insert(m.faces[seed].v[(k + turn) % 4], cycle[k]);
    }
    let mut queue = VecDeque::from([seed]);
    part[seed] = true;
    while let Some(fi) = queue.pop_front() {
        let f = &m.faces[fi];
        for e in face_edges(f) {
            for &g in &quads[&e] {
                if part[g] {
                    continue;
                }
                let gv = &m.faces[g].v;
                if gv.len() != 4 {
                    return None;
                }
                let start = (0..4).find(|&k| label.get(&gv[k]) == Some(&0) || label.get(&gv[k]) == Some(&2))?;
                let first = label[&gv[start]];
                for k in 0..4 {
                    let want = match (first, k) {
                        (0, 0) | (2, 2) => 0,
                        (0, 2) | (2, 0) => 2,
                        _ => 1,
                    };
                    let v = gv[(start + k) % 4];
                    if *label.entry(v).or_insert(want) != want {
                        return None;
                    }
                }
                part[g] = true;
                queue.push_back(g);
            }
        }
    }
    Some(label)
}

pub fn unsubdivide(m: &mut EMesh) -> bool {
    let ef = edge_map(m);
    let mut done = vec![false; m.faces.len()];
    let mut replaced: Vec<(Vec<usize>, Face)> = vec![];
    for seed in 0..m.faces.len() {
        if done[seed] || m.faces[seed].v.len() != 4 {
            continue;
        }
        let mut best: Option<(usize, Vec<(Vec<usize>, Face)>, Vec<bool>)> = None;
        for turn in 0..4 {
            let mut part = done.clone();
            let Some(label) = quad_labels(m, &ef, seed, turn, &mut part) else { continue };
            let members: Vec<usize> = (0..m.faces.len()).filter(|&i| part[i] && !done[i]).collect();
            let mut around: HashMap<u32, Vec<usize>> = HashMap::new();
            for &i in &members {
                for &v in &m.faces[i].v {
                    if label.get(&v) == Some(&2) {
                        around.entry(v).or_default().push(i);
                    }
                }
            }
            let mut made = vec![];
            let mut covered = 0;
            let mut centres: Vec<u32> = around.keys().copied().collect();
            centres.sort_unstable();
            let mut complete = true;
            for c in centres {
                let group = &around[&c];
                if group.len() != 4 {
                    complete = false;
                    break;
                }
                let mut next: HashMap<u32, (u32, usize, usize)> = HashMap::new();
                for &i in group {
                    let f = &m.faces[i];
                    let k = f.v.iter().position(|x| *x == c).unwrap_or(0);
                    let (from, corner_at, to) = (f.v[(k + 1) % 4], (k + 2) % 4, f.v[(k + 3) % 4]);
                    next.insert(from, (to, i, corner_at));
                }
                let mut at = *next.keys().min().unwrap_or(&0);
                let mut ring = vec![];
                let mut uv = vec![];
                let mut col = vec![];
                let mut coloured = false;
                for _ in 0..4 {
                    let Some(&(to, i, k)) = next.get(&at) else {
                        complete = false;
                        break;
                    };
                    let f = &m.faces[i];
                    ring.push(f.v[k]);
                    uv.push(f.uv[k]);
                    col.push(f.c.as_ref().map_or([1.0; 3], |c| c[k]));
                    coloured |= f.c.is_some();
                    at = to;
                }
                if !complete || ring.len() != 4 {
                    complete = false;
                    break;
                }
                let mut f = m.faces[group[0]].clone();
                f.v = ring;
                f.uv = uv;
                f.c = coloured.then_some(col);
                covered += 4;
                made.push((group.clone(), f));
            }
            if complete && covered == members.len() && !made.is_empty() && best.as_ref().is_none_or(|b| made.len() < b.0) {
                best = Some((made.len(), made, part));
            }
        }
        match best {
            Some((_, made, part)) => {
                replaced.extend(made);
                done = part;
            }
            None => done[seed] = true,
        }
    }
    if replaced.is_empty() {
        return false;
    }
    let dead: HashSet<usize> = replaced.iter().flat_map(|r| r.0.iter().copied()).collect();
    let mut faces: Vec<Face> = m.faces.iter().enumerate().filter(|(i, _)| !dead.contains(i)).map(|(_, f)| f.clone()).collect();
    faces.extend(replaced.into_iter().map(|r| r.1));
    m.faces = faces;
    remove_degenerate(m);
    compact(m);
    true
}

fn offset_loops(m: &mut EMesh, edges: &HashSet<Edge>, offset: f32) -> anyhow::Result<Pick> {
    if edges.is_empty() {
        return Err(anyhow::anyhow!("Select an edge loop first"));
    }
    let on_loop = verts_of_edges(edges);
    let ef = edge_map(m);
    let mut sides: Vec<usize> = edges.iter().filter_map(|e| ef.get(e)).flatten().copied().collect();
    sides.sort_unstable();
    sides.dedup();
    let mut inserted: HashMap<(u32, u32), u32> = HashMap::new();
    let mut cuts: Vec<(usize, u32, u32)> = vec![];
    for fi in sides {
        let f = m.faces[fi].clone();
        let l = f.v.len();
        if l < 4 {
            continue;
        }
        for k in 0..l {
            let (a, b) = (f.v[k], f.v[(k + 1) % l]);
            if !edges.contains(&edge_key(a, b)) {
                continue;
            }
            let before = f.v[(k + l - 1) % l];
            let after = f.v[(k + 2) % l];
            if on_loop.contains(&before) || on_loop.contains(&after) {
                continue;
            }
            let mut put = |m: &mut EMesh, from: u32, to: u32| {
                *inserted.entry((from, to)).or_insert_with(|| meshtools::insert_on_edge(m, from, to, offset))
            };
            let near_a = put(m, a, before);
            let near_b = put(m, b, after);
            cuts.push((fi, near_a, near_b));
        }
    }
    if cuts.is_empty() {
        return Err(anyhow::anyhow!("Offset Edge Loops needs quads on both sides of the loop"));
    }
    let mut made = HashSet::new();
    for (fi, a, b) in cuts {
        if meshtools::split_face(m, fi, a, b) {
            made.insert(edge_key(a, b));
        }
    }
    Ok(Pick::of_edges(made))
}

fn bend(m: &mut EMesh, vs: &HashSet<u32>, angle: f32, around: Vec3, along: Vec3, centre: Vec3) -> anyhow::Result<()> {
    if around.dot(along).abs() > 0.5 {
        return Err(anyhow::anyhow!("The bend axis and the length axis must differ"));
    }
    let across = around.cross(along);
    let spans: Vec<f32> = vs.iter().map(|&i| (v3(m.verts[i as usize]) - centre).dot(along)).collect();
    let length = spans.iter().copied().fold(f32::MIN, f32::max) - spans.iter().copied().fold(f32::MAX, f32::min);
    if length < 1e-5 || angle.abs() < 1e-5 {
        return Ok(());
    }
    let radius = length / angle;
    for &i in vs {
        let d = v3(m.verts[i as usize]) - centre;
        let (t, h, keep) = (d.dot(along), d.dot(across), d.dot(around));
        let (s, c) = (t / radius).sin_cos();
        let reach = radius - h;
        m.verts[i as usize] = (centre + along * (reach * s) + across * (radius - reach * c) + around * keep).to_array();
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn spin(
    m: &mut EMesh,
    pick: &Pick,
    centre: Vec3,
    around: Vec3,
    turn: f32,
    steps: usize,
    rise: f32,
    copies: bool,
    full: bool,
) -> anyhow::Result<Pick> {
    let faces = pick.faces_in(m);
    let edges: HashSet<Edge> = if faces.is_empty() { pick.edges_in(m) } else { HashSet::new() };
    let loose: HashSet<u32> = if faces.is_empty() && edges.is_empty() { pick.sel_verts(m) } else { HashSet::new() };
    if faces.is_empty() && edges.is_empty() && loose.is_empty() {
        return Err(anyhow::anyhow!("Select the shape to spin first"));
    }
    if m.verts.len() + pick.sel_verts(m).len() * steps > 2_000_000 {
        return Err(anyhow::anyhow!("That would make more than two million vertices"));
    }
    let rot = Quat::from_axis_angle(around, turn);
    let place = |p: P3| (centre + rot * (v3(p) - centre) + around * rise).to_array();
    if copies {
        let mut part = if !faces.is_empty() {
            let mut whole = m.clone();
            extract_faces(&mut whole, &faces)
        } else {
            let vs = pick.sel_verts(m);
            let mut part = EMesh::default();
            let mut map = HashMap::new();
            let mut order: Vec<u32> = vs.into_iter().collect();
            order.sort_unstable();
            for v in order {
                map.insert(v, part.add_vert(m.verts[v as usize]));
            }
            for e in &edges {
                part.add_wire(map[&e.0], map[&e.1]);
            }
            tidy_wires(&mut part);
            part
        };
        let count = if full { steps - 1 } else { steps };
        for _ in 0..count {
            for p in part.verts.iter_mut() {
                *p = place(*p);
            }
            append_mesh(m, &part, &|p| p, false);
        }
        return Ok(Pick::new(pick.mode));
    }
    let start_verts = pick.sel_verts(m);
    let first_face = m.faces.len();
    let result = if !faces.is_empty() {
        for _ in 0..steps {
            extrude_faces(m, &faces, 0.0);
            for v in verts_of_faces(m, &faces) {
                m.verts[v as usize] = place(m.verts[v as usize]);
            }
        }
        let end = verts_of_faces(m, &faces);
        if full {
            delete_cap(m, &faces);
            let mut seam = start_verts.clone();
            seam.extend(end.iter().copied());
            merge_verts(m, 1e-4, Some(&seam));
            Pick::new(Mode::Face)
        } else {
            Pick::of_faces(faces.clone())
        }
    } else if !edges.is_empty() {
        let mut now = edges.clone();
        for _ in 0..steps {
            now = meshtools::extrude_edges(m, &now, Vec3::ZERO);
            for v in verts_of_edges(&now) {
                m.verts[v as usize] = place(m.verts[v as usize]);
            }
        }
        tidy_wires(m);
        if full {
            let mut seam = start_verts.clone();
            seam.extend(verts_of_edges(&now));
            merge_verts(m, 1e-4, Some(&seam));
            Pick::new(Mode::Edge)
        } else {
            Pick::of_edges(now)
        }
    } else {
        let mut now: Vec<u32> = loose.into_iter().collect();
        now.sort_unstable();
        let begin = now.clone();
        for _ in 0..steps {
            for v in now.iter_mut() {
                let p = place(m.verts[*v as usize]);
                m.verts.push(p);
                let new = newest(m);
                m.add_wire(*v, new);
                *v = new;
            }
        }
        tidy_wires(m);
        let end: HashSet<u32> = now.into_iter().collect();
        if full {
            let mut seam: HashSet<u32> = begin.into_iter().collect();
            seam.extend(end.iter().copied());
            merge_verts(m, 1e-4, Some(&seam));
            Pick::new(Mode::Vertex)
        } else {
            Pick::of_verts(end)
        }
    };
    face_outward(m, first_face.saturating_sub(if full { faces.len() } else { 0 }), centre, around);
    Ok(result)
}

fn delete_cap(m: &mut EMesh, faces: &HashSet<usize>) {
    let mut i = 0;
    m.faces.retain(|_| {
        let keep = !faces.contains(&i);
        i += 1;
        keep
    });
}

fn face_outward(m: &mut EMesh, from: usize, centre: Vec3, around: Vec3) {
    if from >= m.faces.len() {
        return;
    }
    let score: f32 = m.faces[from..]
        .iter()
        .map(|f| {
            let d = m.face_center(f) - centre;
            let out = (d - around * d.dot(around)).normalize_or_zero();
            newell_raw(&m.verts, f).dot(out)
        })
        .sum();
    if score < -1e-6 {
        let list: Vec<usize> = (from..m.faces.len()).collect();
        flip_faces(m, &list);
    }
}

fn bisect(m: &mut EMesh, pick: &Pick, at: Vec3, normal: Vec3, fill: bool, clear_below: bool, clear_above: bool) -> anyhow::Result<Pick> {
    let chosen = pick.sel_verts(m);
    let eps = {
        let b = m.bounds();
        ((b.max - b.min).length() * 1e-5).max(1e-6)
    };
    let side = |m: &EMesh, v: u32| (v3(m.verts[v as usize]) - at).dot(normal);
    let included = |e: &Edge| chosen.is_empty() || (chosen.contains(&e.0) && chosen.contains(&e.1));
    let mut crossing: Vec<Edge> = m
        .all_edges()
        .into_iter()
        .filter(|e| included(e))
        .filter(|e| {
            let (a, b) = (side(m, e.0), side(m, e.1));
            (a > eps && b < -eps) || (a < -eps && b > eps)
        })
        .collect();
    crossing.sort_unstable();
    let loose: HashSet<Edge> = m.wire_edges().collect();
    let mut cut: HashSet<u32> = HashSet::new();
    for e in &crossing {
        let (a, b) = (side(m, e.0), side(m, e.1));
        let t = a / (a - b);
        if loose.contains(e) {
            let p = v3(m.verts[e.0 as usize]).lerp(v3(m.verts[e.1 as usize]), t);
            m.verts.push(p.to_array());
            let mid = newest(m);
            m.wires.retain(|w| edge_key(w[0], w[1]) != *e);
            m.add_wire(e.0, mid);
            m.add_wire(mid, e.1);
            cut.insert(mid);
        } else {
            cut.insert(meshtools::insert_on_edge(m, e.0, e.1, t));
        }
    }
    let on_plane: HashSet<u32> = (0..m.verts.len() as u32)
        .filter(|&v| (cut.contains(&v) || chosen.is_empty() || chosen.contains(&v)) && side(m, v).abs() <= eps * 4.0)
        .collect();
    let mut split = 0;
    for fi in 0..m.faces.len() {
        let on: Vec<u32> = m.faces[fi].v.iter().copied().filter(|v| on_plane.contains(v)).collect();
        if on.len() == 2 && meshtools::split_face(m, fi, on[0], on[1]) {
            split += 1;
        }
    }
    if crossing.is_empty() && split == 0 && !(clear_above || clear_below) {
        return Err(anyhow::anyhow!("The plane does not cross the mesh here. Move the 3D cursor or change the offset"));
    }
    if clear_above || clear_below {
        let gone = |d: f32| (clear_above && d > eps) || (clear_below && d < -eps);
        let doomed: HashSet<usize> =
            m.faces.iter().enumerate().filter(|(_, f)| gone((m.face_center(f) - at).dot(normal))).map(|(i, _)| i).collect();
        let dead_wires: HashSet<Edge> = m.wire_edges().filter(|e| gone((side(m, e.0) + side(m, e.1)) * 0.5)).collect();
        m.wires.retain(|w| !dead_wires.contains(&edge_key(w[0], w[1])));
        let mut i = 0;
        m.faces.retain(|_| {
            let keep = !doomed.contains(&i);
            i += 1;
            keep
        });
    }
    let mut keep: Vec<P3> = on_plane.iter().map(|&v| m.verts[v as usize]).collect();
    keep.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut caps = HashSet::new();
    if fill {
        let rim: HashSet<Edge> =
            meshtools::open_edges(m).into_iter().filter(|e| on_plane.contains(&e.0) && on_plane.contains(&e.1)).collect();
        for (mut ring, closed) in meshtools::chains(&rim) {
            if !closed || ring.len() < 3 {
                continue;
            }
            if directed(m, ring[0], ring[1]) {
                ring.reverse();
            }
            let material = m.faces.iter().find(|f| f.v.contains(&ring[0])).and_then(|f| f.m);
            let mut f = Face::new(ring, material);
            f.tx.auto = true;
            m.faces.push(f);
            caps.insert(m.faces.len() - 1);
        }
    }
    tidy_wires(m);
    let map = compact(m);
    if !m.has_geometry() {
        return Err(anyhow::anyhow!("That would delete the whole mesh"));
    }
    if !caps.is_empty() {
        return Ok(Pick::of_faces(caps));
    }
    let verts: HashSet<u32> = on_plane.iter().filter_map(|&v| map.get(v as usize).copied().filter(|n| *n != u32::MAX)).collect();
    Ok(Pick::of_edges(edges_of_verts(m, &verts)))
}

pub fn along_normals(m: &mut EMesh, faces: &HashSet<usize>, distance: f32, even: bool) {
    let normals: HashMap<usize, Vec3> = faces.iter().filter(|&&i| i < m.faces.len()).map(|&i| (i, m.face_normal(&m.faces[i]))).collect();
    let old: HashMap<usize, Vec<u32>> = normals.keys().map(|&i| (i, m.faces[i].v.clone())).collect();
    extrude_faces(m, faces, 0.0);
    let mut sum: HashMap<u32, (Vec3, Vec<Vec3>)> = HashMap::new();
    let mut order: Vec<&usize> = old.keys().collect();
    order.sort_unstable();
    for &i in order {
        for &v in &m.faces[i].v {
            let e = sum.entry(v).or_insert((Vec3::ZERO, vec![]));
            e.0 += normals[&i];
            e.1.push(normals[&i]);
        }
    }
    for (v, (total, parts)) in sum {
        let Some(dir) = total.try_normalize() else { continue };
        let scale = if even {
            let facing = parts.iter().map(|n| n.dot(dir)).sum::<f32>() / parts.len() as f32;
            1.0 / facing.max(0.25)
        } else {
            1.0
        };
        m.verts[v as usize] = (v3(m.verts[v as usize]) + dir * distance * scale).to_array();
    }
}

pub fn edge_ring(m: &EMesh, seeds: &HashSet<Edge>) -> HashSet<Edge> {
    let ef = edge_map(m);
    let mut out = seeds.clone();
    let mut queue: Vec<Edge> = seeds.iter().copied().collect();
    while let Some(e) = queue.pop() {
        for &fi in ef.get(&e).map(|v| v.as_slice()).unwrap_or(&[]) {
            let f = &m.faces[fi];
            if f.v.len() != 4 {
                continue;
            }
            let Some(k) = (0..4).find(|&k| edge_key(f.v[k], f.v[(k + 1) % 4]) == e) else { continue };
            let across = edge_key(f.v[(k + 2) % 4], f.v[(k + 3) % 4]);
            if out.insert(across) {
                queue.push(across);
            }
        }
    }
    out
}

fn boundary_loops(m: &EMesh, seeds: &HashSet<Edge>) -> anyhow::Result<HashSet<Edge>> {
    let open = meshtools::open_edges(m);
    let mut at: HashMap<u32, Vec<Edge>> = HashMap::new();
    for e in &open {
        at.entry(e.0).or_default().push(*e);
        at.entry(e.1).or_default().push(*e);
    }
    let mut out: HashSet<Edge> = seeds.iter().copied().filter(|e| open.contains(e)).collect();
    if out.is_empty() {
        if seeds.is_empty() {
            out = open.clone();
        } else {
            return Err(anyhow::anyhow!("That edge is not on a border"));
        }
    }
    if out.is_empty() {
        return Err(anyhow::anyhow!("The mesh has no open border"));
    }
    let mut queue: Vec<Edge> = out.iter().copied().collect();
    while let Some(e) = queue.pop() {
        for v in [e.0, e.1] {
            for &n in &at[&v] {
                if out.insert(n) {
                    queue.push(n);
                }
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum Element {
    V(u32),
    E(Edge),
    F(usize),
}

fn elements(m: &EMesh, mode: Mode) -> Vec<Element> {
    match mode {
        Mode::Vertex | Mode::Object => (0..m.verts.len() as u32).map(Element::V).collect(),
        Mode::Edge => {
            let mut e = m.all_edges();
            e.sort_unstable();
            e.into_iter().map(Element::E).collect()
        }
        Mode::Face => (0..m.faces.len()).map(Element::F).collect(),
    }
}

fn gather(mode: Mode, list: impl Iterator<Item = Element>) -> Pick {
    let mut out = Pick::new(if mode == Mode::Object { Mode::Vertex } else { mode });
    for e in list {
        match e {
            Element::V(v) => {
                out.verts.insert(v);
            }
            Element::E(e) => {
                out.edges.insert(e);
            }
            Element::F(f) => {
                out.faces.insert(f);
            }
        }
    }
    out
}

fn face_area(m: &EMesh, f: &Face) -> f32 {
    newell_raw(&m.verts, f).length() * 0.5
}
fn face_round(m: &EMesh, f: &Face) -> f32 {
    face_edges(f).map(|e| v3(m.verts[e.0 as usize]).distance(v3(m.verts[e.1 as usize]))).sum()
}

fn similar(m: &EMesh, pick: &Pick, what: usize, threshold: f32) -> anyhow::Result<Pick> {
    if pick.is_empty() {
        return Err(anyhow::anyhow!("Select an example first"));
    }
    let close = |a: f32, b: f32| (a - b).abs() <= threshold * a.abs().max(b.abs()).max(1e-6) + 1e-6;
    let turn_limit = threshold * std::f32::consts::PI + 1e-3;
    match pick.mode {
        Mode::Face => {
            let normals: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f)).collect();
            let seeds: Vec<usize> = pick.faces.iter().copied().filter(|&i| i < m.faces.len()).collect();
            let size = {
                let b = m.bounds();
                (b.max - b.min).length().max(1e-6)
            };
            let test = |i: usize, s: usize| match what {
                1 => close(face_area(m, &m.faces[i]), face_area(m, &m.faces[s])),
                2 | 5 => close(face_round(m, &m.faces[i]), face_round(m, &m.faces[s])),
                3 => m.faces[i].v.len() == m.faces[s].v.len(),
                4 => m.faces[i].m == m.faces[s].m,
                6 => {
                    normals[i].angle_between(normals[s]) <= turn_limit
                        && (m.face_center(&m.faces[i]) - m.face_center(&m.faces[s])).dot(normals[s]).abs() <= threshold * size + 1e-5
                }
                _ => normals[i].angle_between(normals[s]) <= turn_limit,
            };
            Ok(Pick::of_faces((0..m.faces.len()).filter(|&i| seeds.iter().any(|&s| test(i, s))).collect()))
        }
        Mode::Edge => {
            let len = |e: &Edge| v3(m.verts[e.0 as usize]).distance(v3(m.verts[e.1 as usize]));
            let dir = |e: &Edge| (v3(m.verts[e.1 as usize]) - v3(m.verts[e.0 as usize])).normalize_or_zero();
            let ef = edge_map(m);
            let faces_on = |e: &Edge| ef.get(e).map_or(0, |f| f.len());
            let bend_at = |e: &Edge| match ef.get(e) {
                Some(f) if f.len() == 2 => m.face_normal(&m.faces[f[0]]).angle_between(m.face_normal(&m.faces[f[1]])),
                _ => 0.0,
            };
            let test = |e: &Edge, s: &Edge| match what {
                0 | 6 => dir(e).dot(dir(s)).abs() >= turn_limit.cos(),
                3 => faces_on(e) == faces_on(s),
                1 => (bend_at(e) - bend_at(s)).abs() <= turn_limit,
                _ => close(len(e), len(s)),
            };
            Ok(Pick::of_edges(m.all_edges().into_iter().filter(|e| pick.edges.iter().any(|s| test(e, s))).collect()))
        }
        _ => {
            let links = vert_links(m);
            let normals = vertex_normals(m);
            let faces_on: Vec<usize> = {
                let mut n = vec![0; m.verts.len()];
                for f in &m.faces {
                    for &v in &f.v {
                        n[v as usize] += 1;
                    }
                }
                n
            };
            let test = |i: usize, s: usize| match what {
                3 => links[i].len() == links[s].len(),
                1 | 2 => faces_on[i] == faces_on[s],
                _ => normals[i].angle_between(normals[s]) <= turn_limit,
            };
            let seeds: Vec<usize> = pick.verts.iter().map(|&v| v as usize).filter(|&v| v < m.verts.len()).collect();
            Ok(Pick::of_verts((0..m.verts.len()).filter(|&i| seeds.iter().any(|&s| test(i, s))).map(|i| i as u32).collect()))
        }
    }
}

fn checker(m: &EMesh, pick: &Pick, keep: usize, skip: usize, offset: usize, active: Option<Anchor>) -> anyhow::Result<Pick> {
    if pick.is_empty() {
        return Err(anyhow::anyhow!("Select something first"));
    }
    let all = elements(m, if pick.mode == Mode::Object { Mode::Vertex } else { pick.mode });
    let picked: Vec<usize> = all
        .iter()
        .enumerate()
        .filter(|(_, e)| match e {
            Element::V(v) => pick.verts.contains(v),
            Element::E(e) => pick.edges.contains(e),
            Element::F(f) => pick.faces.contains(f),
        })
        .map(|(i, _)| i)
        .collect();
    let corners = |e: &Element| -> Vec<u32> {
        match e {
            Element::V(v) => vec![*v],
            Element::E(e) => vec![e.0, e.1],
            Element::F(f) => m.faces[*f].v.clone(),
        }
    };
    let links = vert_links(m);
    let mut by_vert: HashMap<u32, Vec<usize>> = HashMap::new();
    for &i in &picked {
        for v in corners(&all[i]) {
            by_vert.entry(v).or_default().push(i);
        }
    }
    let faces_by_edge = edge_map(m);
    let slot: HashMap<usize, usize> = all
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Element::F(f) => Some((*f, i)),
            _ => None,
        })
        .collect();
    let chosen: HashSet<usize> = picked.iter().copied().collect();
    let near = |i: usize| -> Vec<usize> {
        let mut out: Vec<usize> = match &all[i] {
            Element::V(v) => links[*v as usize].iter().filter_map(|n| by_vert.get(n)).flatten().copied().collect(),
            Element::E(e) => [e.0, e.1].iter().filter_map(|v| by_vert.get(v)).flatten().copied().collect(),
            Element::F(f) => {
                face_edges(&m.faces[*f]).filter_map(|e| faces_by_edge.get(&e)).flatten().filter_map(|g| slot.get(g)).copied().collect()
            }
        };
        out.retain(|j| *j != i && chosen.contains(j));
        out.sort_unstable();
        out.dedup();
        out
    };
    let start = picked.iter().copied().find(|&i| match (active, &all[i]) {
        (Some(Anchor::Vert(a)), Element::V(v)) => a == *v,
        (Some(Anchor::Edge(a)), Element::E(e)) => a == *e,
        (Some(Anchor::Face(a)), Element::F(f)) => a == *f,
        _ => false,
    });
    let mut depth: HashMap<usize, usize> = HashMap::new();
    let mut seeds: Vec<usize> = start.into_iter().chain(picked.iter().copied()).collect();
    seeds.dedup();
    for seed in seeds {
        if depth.contains_key(&seed) {
            continue;
        }
        depth.insert(seed, 0);
        let mut queue = VecDeque::from([seed]);
        while let Some(i) = queue.pop_front() {
            for j in near(i) {
                if !depth.contains_key(&j) {
                    depth.insert(j, depth[&i] + 1);
                    queue.push_back(j);
                }
            }
        }
    }
    let every = keep + skip;
    Ok(gather(pick.mode, picked.into_iter().filter(|i| (depth.get(i).copied().unwrap_or(0) + offset) % every < keep).map(|i| all[i])))
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/meshplus/tests.rs"]
mod tests;
