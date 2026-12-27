use super::{emesh::*, meshtools, model::*};
use anyhow::Context as _;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

fn yes() -> bool {
    true
}
fn d_merge() -> f32 {
    0.001
}
fn d_angle() -> f32 {
    5.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Modifier {
    pub kind: ModKind,
    #[serde(default = "yes")]
    pub viewport: bool,
    #[serde(default = "yes")]
    pub render: bool,
    #[serde(default = "yes")]
    pub edit: bool,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(default)]
    pub invert_group: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<ObjId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target2: Option<ObjId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<super::graph::Graph>,
    #[serde(skip)]
    pub link: super::modmore::Link,
    #[serde(skip)]
    pub link2: super::modmore::Link,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ModKind {
    Mirror {
        #[serde(default)]
        axis: [bool; 3],
        #[serde(default)]
        clip: bool,
        #[serde(default = "yes")]
        merge: bool,
        #[serde(default = "d_merge")]
        merge_dist: f32,
    },
    Subsurf {
        levels: u8,
        render_levels: u8,
        #[serde(default)]
        simple: bool,
    },
    Solidify {
        thickness: f32,
        offset: f32,
        #[serde(default)]
        even: bool,
        #[serde(default = "yes")]
        rim: bool,
    },
    Bevel {
        width: f32,
        angle: f32,
        #[serde(default)]
        by_weight: bool,
        #[serde(default)]
        arc: bool,
    },
    Array {
        count: u32,
        rel: [f32; 3],
        #[serde(default)]
        constant: [f32; 3],
        #[serde(default = "yes")]
        merge: bool,
    },
    Decimate {
        ratio: f32,
        #[serde(default)]
        planar: bool,
        #[serde(default = "d_angle")]
        angle: f32,
    },
    Triangulate {},
    Weld {
        dist: f32,
    },
    Smooth {
        factor: f32,
        repeat: u32,
    },
    SmoothByAngle {
        angle: f32,
    },
    SimpleDeform {
        mode: Deform,
        angle: f32,
        factor: f32,
        axis: u8,
    },
    Cast {
        shape: CastShape,
        factor: f32,
        #[serde(default)]
        radius: f32,
    },
    Displace {
        strength: f32,
        midlevel: f32,
        size: f32,
        #[serde(default)]
        seed: u32,
    },
    Wireframe {
        thickness: f32,
    },
    Boolean {
        op: u8,
    },
    Screw {
        angle: f32,
        screw: f32,
        steps: u32,
        iterations: u32,
        axis: u8,
    },
    Shrinkwrap {
        #[serde(default)]
        project: bool,
        offset: f32,
        axis: u8,
    },
    Lattice {
        strength: f32,
    },
    Curve {
        axis: u8,
    },
    Remesh {
        voxel: f32,
        smooth: u32,
    },
    Skin {
        radius: f32,
        smooth: u32,
    },
    Mask {
        threshold: f32,
    },
    Build {
        factor: f32,
        random: bool,
        seed: u32,
    },
    Wave {
        height: f32,
        width: f32,
        time: f32,
        speed: f32,
        axis: u8,
        radial: bool,
    },
    Warp {
        strength: f32,
        radius: f32,
    },
    EdgeSplit {
        angle: f32,
        use_sharp: bool,
    },
    WeightedNormal {
        weighting: u8,
        keep_sharp: bool,
        angle: f32,
    },
    LaplacianSmooth {
        factor: f32,
        repeat: u32,
        keep_volume: bool,
    },
    CorrectiveSmooth {
        factor: f32,
        repeat: u32,
    },
    UvProject {
        scale: f32,
    },
    UvWarp {
        offset: [f32; 2],
        scale: [f32; 2],
        rotation: f32,
    },
    Nodes {},
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deform {
    Twist,
    Bend,
    Taper,
    Stretch,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastShape {
    Sphere,
    Cylinder,
    Cuboid,
}
pub const KINDS: [(&str, &str, &str, &str); 32] = [
    ("nodes", "Geometry Nodes", "Generate", "Build or change the mesh with a graph of nodes: scatter, extrude, instance, shape fields"),
    ("boolean", "Boolean", "Generate", "Cuts, joins or intersects with another object, and follows it when it moves"),
    ("screw", "Screw", "Generate", "Spins a profile of edges round an axis: bowls, pillars, springs, stairs"),
    ("remesh", "Remesh", "Generate", "Rebuilds the surface from small blocks into even quads: good before sculpting"),
    ("skin", "Skin", "Generate", "Wraps a tube round every edge: trees, tentacles, wire creatures"),
    ("mask", "Mask", "Generate", "Shows only the vertices in a vertex group"),
    ("build", "Build", "Generate", "Faces appear one by one"),
    ("edgesplit", "Edge Split", "Generate", "Cuts the mesh apart at hard edges, so engines shade them hard"),
    ("shrinkwrap", "Shrinkwrap", "Deform", "Presses the mesh onto another object: clothes, decals, retopology"),
    ("lattice", "Lattice", "Deform", "Bends the mesh with a cage of control points (Add > Lattice)"),
    ("curve", "Curve", "Deform", "Bends the mesh along a path made of edges"),
    ("wave", "Wave", "Deform", "Ripples across the surface: water, flags"),
    ("warp", "Warp", "Deform", "Drags part of the mesh from one object's place to another's"),
    ("laplacian", "Laplacian Smooth", "Deform", "Smooths noise away without shrinking the shape"),
    ("corrective", "Corrective Smooth", "Deform", "Smooths what the modifiers above creased, and keeps the fine detail"),
    ("weightednormal", "Weighted Normal", "Normals", "Changes how smooth shading averages: flat panels stay flat"),
    ("uvproject", "UV Project", "UV", "Paints UVs from the direction another object faces: decals, backdrops"),
    ("uvwarp", "UV Warp", "UV", "Moves, scales and turns the UVs"),
    ("simpledeform", "Simple Deform", "Deform", "Twist, bend, taper or stretch the whole mesh along one axis"),
    ("cast", "Cast", "Deform", "Pulls the shape towards a ball, a tube or a box"),
    ("displace", "Displace", "Deform", "Pushes points in and out with soft noise: rocks, ground, cloth"),
    ("wireframe", "Wireframe", "Generate", "Turns every edge into a solid bar: cages, grates, lattices"),
    (
        "mirror",
        "Mirror",
        "Generate",
        "Model one half: the other half is drawn and exported mirrored. Clipping keeps the middle vertices on the mirror plane",
    ),
    (
        "subsurf",
        "Subdivision Surface",
        "Generate",
        "Rounds the mesh by splitting every face (Catmull-Clark). Separate levels for the view and the export",
    ),
    ("solidify", "Solidify", "Generate", "Gives a surface thickness: capes, clothes, hair cards, walls"),
    ("bevel", "Bevel", "Generate", "Rounds off every edge sharper than the angle"),
    ("array", "Array", "Generate", "Repeats the mesh in a row: fences, stairs, chains"),
    ("decimate", "Decimate", "Generate", "Fewer faces: collapse to a ratio, or merge flat areas (planar)"),
    ("triangulate", "Triangulate", "Generate", "Every face becomes triangles, as the game engine will see it"),
    ("weld", "Weld", "Generate", "Merges vertices closer than a distance"),
    ("smooth", "Smooth", "Deform", "Relaxes the shape towards its neighbours"),
    ("smoothangle", "Smooth by Angle", "Normals", "Smooth shading, with edges sharper than the angle kept hard"),
];
impl ModKind {
    pub fn new(key: &str) -> Option<ModKind> {
        Some(match key {
            "mirror" => ModKind::Mirror { axis: [true, false, false], clip: true, merge: true, merge_dist: 0.001 },
            "subsurf" => ModKind::Subsurf { levels: 1, render_levels: 2, simple: false },
            "solidify" => ModKind::Solidify { thickness: 0.05, offset: -1.0, even: false, rim: true },
            "bevel" => ModKind::Bevel { width: 0.05, angle: 30.0, by_weight: false, arc: false },
            "array" => ModKind::Array { count: 2, rel: [1.0, 0.0, 0.0], constant: [0.0; 3], merge: true },
            "decimate" => ModKind::Decimate { ratio: 0.5, planar: false, angle: 5.0 },
            "triangulate" => ModKind::Triangulate {},
            "weld" => ModKind::Weld { dist: 0.001 },
            "smooth" => ModKind::Smooth { factor: 0.5, repeat: 1 },
            "smoothangle" => ModKind::SmoothByAngle { angle: 30.0 },
            "simpledeform" => ModKind::SimpleDeform { mode: Deform::Twist, angle: 45.0, factor: 0.5, axis: 1 },
            "cast" => ModKind::Cast { shape: CastShape::Sphere, factor: 0.5, radius: 0.0 },
            "displace" => ModKind::Displace { strength: 0.1, midlevel: 0.5, size: 0.5, seed: 0 },
            "wireframe" => ModKind::Wireframe { thickness: 0.04 },
            "boolean" => ModKind::Boolean { op: 0 },
            "screw" => ModKind::Screw { angle: 360.0, screw: 0.0, steps: 24, iterations: 1, axis: 1 },
            "shrinkwrap" => ModKind::Shrinkwrap { project: false, offset: 0.0, axis: 1 },
            "lattice" => ModKind::Lattice { strength: 1.0 },
            "curve" => ModKind::Curve { axis: 0 },
            "remesh" => ModKind::Remesh { voxel: 0.1, smooth: 1 },
            "skin" => ModKind::Skin { radius: 0.15, smooth: 2 },
            "mask" => ModKind::Mask { threshold: 0.5 },
            "build" => ModKind::Build { factor: 1.0, random: false, seed: 0 },
            "wave" => ModKind::Wave { height: 0.1, width: 1.0, time: 0.0, speed: 1.0, axis: 1, radial: true },
            "warp" => ModKind::Warp { strength: 1.0, radius: 1.0 },
            "edgesplit" => ModKind::EdgeSplit { angle: 30.0, use_sharp: true },
            "weightednormal" => ModKind::WeightedNormal { weighting: 1, keep_sharp: true, angle: 30.0 },
            "laplacian" => ModKind::LaplacianSmooth { factor: 0.5, repeat: 5, keep_volume: true },
            "corrective" => ModKind::CorrectiveSmooth { factor: 1.0, repeat: 5 },
            "uvproject" => ModKind::UvProject { scale: 2.0 },
            "uvwarp" => ModKind::UvWarp { offset: [0.0; 2], scale: [1.0; 2], rotation: 0.0 },
            "nodes" => ModKind::Nodes {},
            _ => return None,
        })
    }
    pub fn key(&self) -> &'static str {
        match self {
            ModKind::Mirror { .. } => "mirror",
            ModKind::Subsurf { .. } => "subsurf",
            ModKind::Solidify { .. } => "solidify",
            ModKind::Bevel { .. } => "bevel",
            ModKind::Array { .. } => "array",
            ModKind::Decimate { .. } => "decimate",
            ModKind::Triangulate {} => "triangulate",
            ModKind::Weld { .. } => "weld",
            ModKind::Smooth { .. } => "smooth",
            ModKind::SmoothByAngle { .. } => "smoothangle",
            ModKind::SimpleDeform { .. } => "simpledeform",
            ModKind::Cast { .. } => "cast",
            ModKind::Displace { .. } => "displace",
            ModKind::Wireframe { .. } => "wireframe",
            ModKind::Boolean { .. } => "boolean",
            ModKind::Screw { .. } => "screw",
            ModKind::Shrinkwrap { .. } => "shrinkwrap",
            ModKind::Lattice { .. } => "lattice",
            ModKind::Curve { .. } => "curve",
            ModKind::Remesh { .. } => "remesh",
            ModKind::Skin { .. } => "skin",
            ModKind::Mask { .. } => "mask",
            ModKind::Build { .. } => "build",
            ModKind::Wave { .. } => "wave",
            ModKind::Warp { .. } => "warp",
            ModKind::EdgeSplit { .. } => "edgesplit",
            ModKind::WeightedNormal { .. } => "weightednormal",
            ModKind::LaplacianSmooth { .. } => "laplacian",
            ModKind::CorrectiveSmooth { .. } => "corrective",
            ModKind::UvProject { .. } => "uvproject",
            ModKind::UvWarp { .. } => "uvwarp",
            ModKind::Nodes { .. } => "nodes",
        }
    }
    pub fn label(&self) -> &'static str {
        let k = self.key();
        KINDS.iter().find(|x| x.0 == k).map_or("Modifier", |x| x.1)
    }
}
impl Modifier {
    pub fn new(kind: ModKind) -> Modifier {
        Modifier {
            kind,
            viewport: true,
            render: true,
            edit: true,
            collapsed: false,
            group: String::new(),
            invert_group: false,
            target: None,
            target2: None,
            graph: None,
            link: Default::default(),
            link2: Default::default(),
        }
    }
}

pub fn active(o: &Object, render: bool, edit: bool) -> Vec<&Modifier> {
    o.mods.iter().filter(|m| if render { m.render } else { m.viewport && (!edit || m.edit) }).collect()
}
pub fn sig(o: &Object, render: bool, edit: bool) -> u64 {
    if o.mods.is_empty() || !o.is_mesh() {
        return 0;
    }
    let act = active(o, render, edit);
    if act.is_empty() {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{act:?}").hash(&mut h);
    render.hash(&mut h);
    h.finish() | 1
}
pub fn clip_axes(o: &Object) -> [bool; 3] {
    let mut c = [false; 3];
    for m in o.mods.iter().filter(|m| m.viewport) {
        if let ModKind::Mirror { axis, clip: true, .. } = m.kind {
            for k in 0..3 {
                c[k] |= axis[k];
            }
        }
    }
    c
}

pub fn apply_kind(m: &mut EMesh, k: &ModKind, render: bool, smooth: &mut Option<f32>) {
    if !m.has_geometry()
        || (m.faces.is_empty()
            && matches!(
                k,
                ModKind::Subsurf { .. }
                    | ModKind::Solidify { .. }
                    | ModKind::Bevel { .. }
                    | ModKind::Decimate { .. }
                    | ModKind::Triangulate {}
                    | ModKind::Wireframe { .. }
            ))
    {
        return;
    }
    match *k {
        ModKind::Mirror { axis, merge, merge_dist, .. } => {
            for ax in 0..3 {
                if !axis[ax] {
                    continue;
                }
                let src = EMesh {
                    verts: m.verts.clone(),
                    faces: m.faces.iter().filter(|f| !f.v.iter().all(|&i| m.verts[i as usize][ax].abs() < 1e-5)).cloned().collect(),
                    seams: m.seams.clone(),
                    wires: m.wires.clone(),
                    marks: m.marks.clone(),
                    groups: m.groups.clone(),
                    normal_mode: m.normal_mode,
                };
                append_mesh(
                    m,
                    &src,
                    &|p| {
                        let mut q = p;
                        q[ax] = -q[ax];
                        q
                    },
                    true,
                );
                if merge {
                    let d = merge_dist.max(1e-6);
                    let only: HashSet<u32> = (0..m.verts.len() as u32).filter(|&i| m.verts[i as usize][ax].abs() <= d).collect();
                    if !only.is_empty() {
                        merge_verts(m, d, Some(&only));
                    }
                }
            }
        }
        ModKind::Subsurf { levels, render_levels, simple } => {
            let n = if render { render_levels } else { levels }.min(5);
            for _ in 0..n {
                if m.faces.len() > 1_500_000 {
                    break;
                }
                if simple {
                    let all: HashSet<usize> = (0..m.faces.len()).collect();
                    subdivide_faces(m, &all);
                } else {
                    *m = meshtools::catmull_clark(m);
                }
            }
        }
        ModKind::Solidify { thickness, offset, even, rim } => solidify(m, thickness, offset.clamp(-1.0, 1.0), even, rim),
        ModKind::Bevel { width, angle, by_weight, arc } => {
            if width <= 0.0 {
                return;
            }
            let et = EdgeTable::build(m);
            let c = angle.clamp(0.0, 180.0).to_radians().cos();
            let fnr: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f).normalize_or_zero()).collect();
            let marks = m.mark_map();
            let weight = |e: Edge| marks.get(&e).map_or(0.0, |k| k.weight.clamp(0.0, 1.0));
            let edges: HashSet<Edge> = et
                .edges
                .iter()
                .zip(&et.faces)
                .filter(|(e, f)| {
                    f[1] != u32::MAX && if by_weight { weight(**e) > 0.0 } else { fnr[f[0] as usize].dot(fnr[f[1] as usize]) < c }
                })
                .map(|(e, _)| *e)
                .collect();
            if edges.is_empty() {
                return;
            }
            let mut t = m.clone();
            if super::bevel::bevel_mitred(
                &mut t,
                &edges,
                width,
                1,
                0.5,
                true,
                &|e| if by_weight { weight(e) } else { 1.0 },
                if arc { 1.0 } else { 0.0 },
            )
            .is_ok()
            {
                *m = t;
            }
        }
        ModKind::Array { count, rel, constant, merge } => {
            let n = count.clamp(1, 512);
            let b = m.bounds();
            let step = Vec3::from(rel) * (b.max - b.min) + Vec3::from(constant);
            let src = m.clone();
            for k in 1..n {
                if m.verts.len() > 4_000_000 {
                    break;
                }
                let o = step * k as f32;
                append_mesh(m, &src, &|p| (v3(p) + o).to_array(), false);
            }
            if merge && n > 1 {
                merge_verts(m, 0.001, None);
            }
        }
        ModKind::Decimate { ratio, planar, angle } => {
            if planar {
                planar_dissolve(m, angle)
            } else {
                decimate(m, ratio)
            }
        }
        ModKind::Triangulate {} => {
            meshtools::triangulate(m, &HashSet::new());
        }
        ModKind::Weld { dist } => merge_verts(m, dist.max(1e-6), None),
        ModKind::Smooth { factor, repeat } => {
            for _ in 0..repeat.min(64) {
                meshtools::smooth(m, None, factor.clamp(-2.0, 2.0));
            }
        }
        ModKind::SmoothByAngle { angle } => *smooth = Some(angle),
        ModKind::SimpleDeform { mode, angle, factor, axis } => simple_deform(m, mode, angle.to_radians(), factor, (axis as usize).min(2)),
        ModKind::Cast { shape, factor, radius } => cast(m, shape, factor, radius),
        ModKind::Displace { strength, midlevel, size, seed } => displace(m, strength, midlevel, size, seed),
        ModKind::Wireframe { thickness } => wireframe(m, thickness),
        _ => {}
    }
}
fn simple_deform(m: &mut EMesh, mode: Deform, angle: f32, factor: f32, axis: usize) {
    if m.verts.is_empty() {
        return;
    }
    let b = m.bounds();
    let centre = (b.min + b.max) * 0.5;
    let long = (b.max - b.min)[axis];
    if long < 1e-6 {
        return;
    }
    let (side, other) = ((axis + 1) % 3, (axis + 2) % 3);
    for p in m.verts.iter_mut() {
        let d = Vec3::from(*p) - centre;
        let t = d[axis] / long;
        let mut q = d;
        match mode {
            Deform::Twist => {
                let (s, c) = (angle * t).sin_cos();
                q[side] = d[side] * c - d[other] * s;
                q[other] = d[side] * s + d[other] * c;
            }
            Deform::Bend => {
                if angle.abs() > 1e-5 {
                    let radius = long / angle;
                    let turn = d[axis] / radius;
                    let (s, c) = turn.sin_cos();
                    q[axis] = (radius - d[other]) * s;
                    q[other] = radius - (radius - d[other]) * c;
                }
            }
            Deform::Taper => {
                let k = 1.0 + factor * t * 2.0;
                q[side] = d[side] * k;
                q[other] = d[other] * k;
            }
            Deform::Stretch => {
                let narrow = (1.0 / (1.0 + factor).max(0.05)).sqrt();
                let k = 1.0 + (narrow - 1.0) * (1.0 - 4.0 * t * t).max(0.0);
                q[axis] = d[axis] * (1.0 + factor);
                q[side] = d[side] * k;
                q[other] = d[other] * k;
            }
        }
        *p = (centre + q).to_array();
    }
}
fn cast(m: &mut EMesh, shape: CastShape, factor: f32, radius: f32) {
    if m.verts.is_empty() {
        return;
    }
    let b = m.bounds();
    let centre = (b.min + b.max) * 0.5;
    let n = m.verts.len() as f32;
    let flat = |d: Vec3| match shape {
        CastShape::Cylinder => Vec3::new(d.x, 0.0, d.z),
        _ => d,
    };
    let mean = if radius > 0.0 { radius } else { m.verts.iter().map(|p| flat(Vec3::from(*p) - centre).length()).sum::<f32>() / n };
    let half = if radius > 0.0 { Vec3::splat(radius) } else { m.verts.iter().map(|p| (Vec3::from(*p) - centre).abs()).sum::<Vec3>() / n };
    for p in m.verts.iter_mut() {
        let d = Vec3::from(*p) - centre;
        let goal = match shape {
            CastShape::Sphere => match d.try_normalize() {
                Some(u) => u * mean,
                None => d,
            },
            CastShape::Cylinder => match flat(d).try_normalize() {
                Some(u) => u * mean + Vec3::Y * d.y,
                None => d,
            },
            CastShape::Cuboid => {
                let reach = (0..3).filter(|k| d[*k].abs() > 1e-6).map(|k| half[k] / d[k].abs()).fold(f32::MAX, f32::min);
                if reach < f32::MAX { d * reach } else { d }
            }
        };
        *p = (centre + d.lerp(goal, factor)).to_array();
    }
}
fn noise(p: Vec3, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec3::splat(3.0) - f * 2.0);
    let at = |x: i32, y: i32, z: i32| {
        let mut h = seed.wrapping_mul(0x9e37_79b9)
            ^ (x as u32).wrapping_mul(0x8da6_b343)
            ^ (y as u32).wrapping_mul(0xd816_3841)
            ^ (z as u32).wrapping_mul(0xcb1a_b31f);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        ((h ^ (h >> 15)) >> 8) as f32 / 16_777_215.0
    };
    let (x, y, z) = (cell.x as i32, cell.y as i32, cell.z as i32);
    let line = |y: i32, z: i32| at(x, y, z) + (at(x + 1, y, z) - at(x, y, z)) * f.x;
    let plane = |z: i32| line(y, z) + (line(y + 1, z) - line(y, z)) * f.y;
    plane(z) + (plane(z + 1) - plane(z)) * f.z
}
fn displace(m: &mut EMesh, strength: f32, midlevel: f32, size: f32, seed: u32) {
    let n = m.verts.len();
    let mut out = vec![Vec3::ZERO; n];
    for f in &m.faces {
        let r = newell_raw(&m.verts, f);
        for &v in &f.v {
            out[v as usize] += r;
        }
    }
    let scale = 1.0 / size.abs().max(1e-3);
    for (p, normal) in m.verts.iter_mut().zip(out) {
        let here = Vec3::from(*p);
        let push = (noise(here * scale, seed) - midlevel) * strength;
        *p = (here + normal.normalize_or_zero() * push).to_array();
    }
}
fn wireframe(m: &mut EMesh, thickness: f32) {
    let width = thickness.abs();
    if width < 1e-6 {
        return;
    }
    let faces = std::mem::take(&mut m.faces);
    for f in &faces {
        let centre = m.face_center(f);
        let inner: Vec<u32> =
            f.v.iter()
                .map(|&v| {
                    let p = v3(m.verts[v as usize]);
                    let away = centre - p;
                    let q = p + away.normalize_or_zero() * width.min(away.length() * 0.9);
                    m.verts.push(q.to_array());
                    m.verts.len() as u32 - 1
                })
                .collect();
        let n = f.v.len();
        for k in 0..n {
            let mut bar = Face::new(vec![f.v[k], f.v[(k + 1) % n], inner[(k + 1) % n], inner[k]], f.m);
            bar.tag = f.tag;
            m.faces.push(bar);
        }
    }
    solidify(m, width, 0.0, true, true);
}
fn solidify(m: &mut EMesh, t: f32, off: f32, even: bool, rim: bool) {
    if t.abs() < 1e-7 {
        return;
    }
    let n = m.verts.len();
    let fns: Vec<Vec3> = m.faces.iter().map(|f| newell_raw(&m.verts, f)).collect();
    let mut vn = vec![Vec3::ZERO; n];
    for (f, fr) in m.faces.iter().zip(&fns) {
        for &v in &f.v {
            vn[v as usize] += *fr;
        }
    }
    let vn: Vec<Vec3> = vn.iter().map(|x| x.normalize_or_zero()).collect();
    let mut sc = vec![1.0f32; n];
    if even {
        let mut acc = vec![(0.0f32, 0u32); n];
        for (f, fr) in m.faces.iter().zip(&fns) {
            let u = fr.normalize_or_zero();
            for &v in &f.v {
                let a = &mut acc[v as usize];
                a.0 += vn[v as usize].dot(u);
                a.1 += 1;
            }
        }
        for (i, a) in acc.iter().enumerate() {
            if a.1 > 0 {
                sc[i] = 1.0 / (a.0 / a.1 as f32).max(0.3);
            }
        }
    }
    let (ko, ki) = (t * (off + 1.0) * 0.5, t * (off - 1.0) * 0.5);
    let orig = m.verts.clone();
    for i in 0..n {
        m.verts[i] = (v3(orig[i]) + vn[i] * ko * sc[i]).to_array();
    }
    for i in 0..n {
        m.verts.push((v3(orig[i]) + vn[i] * ki * sc[i]).to_array());
    }
    let nf = m.faces.len();
    let mut cnt: HashMap<Edge, u32> = HashMap::new();
    for f in &m.faces {
        let l = f.v.len();
        for i in 0..l {
            *cnt.entry(edge_key(f.v[i], f.v[(i + 1) % l])).or_default() += 1;
        }
    }
    let mut border = vec![];
    for (fi, f) in m.faces.iter().enumerate() {
        let l = f.v.len();
        for i in 0..l {
            let (a, b) = (f.v[i], f.v[(i + 1) % l]);
            if cnt[&edge_key(a, b)] == 1 {
                border.push((a, b, fi));
            }
        }
    }
    let nn = n as u32;
    for fi in 0..nf {
        let mut f = m.faces[fi].clone();
        for v in f.v.iter_mut() {
            *v += nn;
        }
        f.v.reverse();
        f.uv.reverse();
        if let Some(c) = &mut f.c {
            c.reverse();
        }
        m.faces.push(f);
    }
    if rim {
        for (a, b, fi) in border {
            let s = &m.faces[fi];
            let mut q = Face::new(vec![b, a, a + nn, b + nn], s.m);
            q.tag = s.tag;
            m.faces.push(q);
        }
    }
}
pub fn planar_dissolve(m: &mut EMesh, angle: f32) {
    let et = EdgeTable::build(m);
    let c = angle.clamp(0.0, 90.0).to_radians().cos();
    let fnr: Vec<Vec3> = m.faces.iter().map(|f| m.face_normal(f).normalize_or_zero()).collect();
    let edges: Vec<Edge> = et
        .edges
        .iter()
        .zip(&et.faces)
        .filter(|(_, f)| {
            f[1] != u32::MAX && fnr[f[0] as usize].dot(fnr[f[1] as usize]) >= c && m.faces[f[0] as usize].m == m.faces[f[1] as usize].m
        })
        .map(|(e, _)| *e)
        .collect();
    meshtools::dissolve(m, &edges, &[]);
}
pub fn decimate(m: &mut EMesh, ratio: f32) {
    let ratio = ratio.clamp(0.01, 1.0);
    if ratio >= 0.999 || m.faces.len() < 4 {
        return;
    }
    meshtools::triangulate(m, &HashSet::new());
    let nv = m.verts.len();
    let nf = m.faces.len();
    let target = ((nf as f32) * ratio).ceil().max(2.0) as usize;
    type Q = [f64; 10];
    fn plane_q(n: Vec3, p: Vec3, w: f64) -> Q {
        let (a, b, c) = (n.x as f64, n.y as f64, n.z as f64);
        let d = -(n.dot(p)) as f64;
        [a * a * w, a * b * w, a * c * w, a * d * w, b * b * w, b * c * w, b * d * w, c * c * w, c * d * w, d * d * w]
    }
    fn err(q: &Q, p: Vec3) -> f64 {
        let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
        (q[0] * x * x
            + 2.0 * q[1] * x * y
            + 2.0 * q[2] * x * z
            + 2.0 * q[3] * x
            + q[4] * y * y
            + 2.0 * q[5] * y * z
            + 2.0 * q[6] * y
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9])
            .max(0.0)
    }
    let add = |a: &mut Q, b: &Q| {
        for k in 0..10 {
            a[k] += b[k];
        }
    };
    let mut q = vec![[0f64; 10]; nv];
    let mut vf: Vec<Vec<usize>> = vec![vec![]; nv];
    for (fi, f) in m.faces.iter().enumerate() {
        let (a, b, c) = (v3(m.verts[f.v[0] as usize]), v3(m.verts[f.v[1] as usize]), v3(m.verts[f.v[2] as usize]));
        let cr = (b - a).cross(c - a);
        let area = cr.length() as f64 * 0.5;
        let n = cr.normalize_or_zero();
        let pq = plane_q(n, a, area.max(1e-9));
        for &v in &f.v {
            add(&mut q[v as usize], &pq);
            vf[v as usize].push(fi);
        }
    }
    let et = EdgeTable::build(m);
    for (e, f) in et.edges.iter().zip(&et.faces) {
        if f[1] != u32::MAX {
            continue;
        }
        let fa = &m.faces[f[0] as usize];
        let (a, b) = (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize]));
        let fnr = m.face_normal(fa).normalize_or_zero();
        let n = (b - a).cross(fnr).normalize_or_zero();
        let pq = plane_q(n, a, ((b - a).length_squared() as f64) * 100.0);
        add(&mut q[e.0 as usize], &pq);
        add(&mut q[e.1 as usize], &pq);
    }
    let mut ver = vec![0u32; nv];
    let mut dead_v = vec![false; nv];
    let mut alive = vec![true; nf];
    let mut live = nf;
    let mut heap: BinaryHeap<Reverse<(u64, u32, u32, u32, u32, [u32; 3])>> = BinaryHeap::new();
    let best = |q: &[Q], verts: &[P3], a: u32, b: u32| -> (f64, Vec3) {
        let mut qq = q[a as usize];
        add(&mut qq, &q[b as usize]);
        let (pa, pb) = (v3(verts[a as usize]), v3(verts[b as usize]));
        [pa, pb, (pa + pb) * 0.5].into_iter().map(|p| (err(&qq, p), p)).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap()
    };
    let push = |heap: &mut BinaryHeap<_>, q: &[Q], verts: &[P3], ver: &[u32], a: u32, b: u32| {
        let (e, p) = best(q, verts, a, b);
        heap.push(Reverse((e.to_bits(), a, b, ver[a as usize], ver[b as usize], p.to_array().map(f32::to_bits))));
    };
    for e in &et.edges {
        push(&mut heap, &q, &m.verts, &ver, e.0, e.1);
    }
    while live > target {
        let Some(Reverse((_, a, b, va, vb, p))) = heap.pop() else { break };
        if dead_v[a as usize] || dead_v[b as usize] || ver[a as usize] != va || ver[b as usize] != vb {
            continue;
        }
        let p = Vec3::from(p.map(f32::from_bits));
        let flips = [a, b].iter().any(|&v| {
            vf[v as usize].iter().filter(|&&fi| alive[fi] && !(m.faces[fi].v.contains(&a) && m.faces[fi].v.contains(&b))).any(|&fi| {
                let f = &m.faces[fi];
                let pt = |i: u32| if i == a || i == b { p } else { v3(m.verts[i as usize]) };
                let (x, y, z) = (v3(m.verts[f.v[0] as usize]), v3(m.verts[f.v[1] as usize]), v3(m.verts[f.v[2] as usize]));
                let n0 = (y - x).cross(z - x);
                let n1 = (pt(f.v[1]) - pt(f.v[0])).cross(pt(f.v[2]) - pt(f.v[0]));
                n0.dot(n1) <= n0.length() * n1.length() * 0.2
            })
        });
        // Only this edge is left out: it is queued again when a collapse beside it changes one of its ends.
        if flips {
            continue;
        }
        m.verts[a as usize] = p.to_array();
        let qb = q[b as usize];
        add(&mut q[a as usize], &qb);
        dead_v[b as usize] = true;
        ver[a as usize] += 1;
        let fb = std::mem::take(&mut vf[b as usize]);
        for fi in fb {
            if !alive[fi] {
                continue;
            }
            let f = &mut m.faces[fi];
            if f.v.contains(&a) {
                alive[fi] = false;
                live -= 1;
                continue;
            }
            for v in f.v.iter_mut() {
                if *v == b {
                    *v = a;
                }
            }
            vf[a as usize].push(fi);
        }
        vf[a as usize].retain(|&fi| alive[fi]);
        let nb: HashSet<u32> = vf[a as usize].iter().flat_map(|&fi| m.faces[fi].v.clone()).filter(|&v| v != a).collect();
        for v in nb {
            push(&mut heap, &q, &m.verts, &ver, a, v);
        }
    }
    let mut i = 0;
    m.faces.retain(|_| {
        let k = alive[i];
        i += 1;
        k
    });
    remove_degenerate(m);
    compact(m);
}

pub fn evaluate(base: &EMesh, mods: &[&Modifier], render: bool) -> (EMesh, Option<f32>) {
    let mut m = base.clone();
    let mut sm = None;
    for md in mods {
        super::modmore::apply(&mut m, md, base, render, &mut sm);
    }
    (m, sm)
}

pub struct Eval {
    pub mesh: Arc<EMesh>,
    pub smooth: Option<f32>,
    pub skin: Option<Skin>,
}
static CACHE: Mutex<Option<(u64, HashMap<u64, (u64, Arc<Eval>)>)>> = Mutex::new(None);
fn key_of(o: &Object, render: bool, edit: bool) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (o.rev, o.mesh.verts.len(), o.mesh.faces.len(), sig(o, render, edit), edit, o.skin.is_some()).hash(&mut h);
    for (i, k) in o.active_morphs().enumerate() {
        (i, k.weight.to_bits()).hash(&mut h);
    }
    h.finish()
}
pub fn eval(o: &Object, render: bool, edit: bool) -> Option<Arc<Eval>> {
    if sig(o, render, edit) == 0 {
        return None;
    }
    let key = key_of(o, render, edit);
    {
        let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let c = g.get_or_insert_with(|| (0, HashMap::new()));
        c.0 += 1;
        let t = c.0;
        if let Some(e) = c.1.get_mut(&key) {
            e.0 = t;
            return Some(e.1.clone());
        }
    }
    let mut base = (*o.mesh).clone();
    if let Some(v) = deformed_verts(o, None) {
        base.verts = v;
    }
    let mods = active(o, render, edit);
    let (m, smooth) = evaluate(&base, &mods, render);
    let skin = if edit { None } else { skin_after(o, &base.verts, &mods, &m.verts) };
    let e = Arc::new(Eval { mesh: Arc::new(m), smooth, skin });
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let c = g.get_or_insert_with(|| (0, HashMap::new()));
    c.0 += 1;
    let t = c.0;
    c.1.insert(key, (t, e.clone()));
    if c.1.len() > 48 {
        let mut ages: Vec<u64> = c.1.values().map(|v| v.0).collect();
        ages.sort_unstable();
        let cut = ages[ages.len() - 24];
        c.1.retain(|_, v| v.0 >= cut);
    }
    Some(e)
}
pub fn shown(o: &Object, render: bool, edit: bool) -> Cow<'_, Object> {
    let Some(e) = eval(o, render, edit) else { return Cow::Borrowed(o) };
    let mut d = o.clone_light();
    d.mesh = e.mesh.clone();
    d.skin = e.skin.clone();
    d.mods.clear();
    if let Some(a) = e.smooth {
        d.smooth = true;
        d.smooth_cos = Some(a.clamp(0.0, 180.0).to_radians().cos());
    }
    Cow::Owned(d)
}
impl BuildScene {
    pub fn with_modifiers(&self, render: bool) -> Option<BuildScene> {
        if !self.objects.iter().any(|o| sig(o, render, false) != 0) {
            return None;
        }
        let mut s = self.clone();
        s.link_modifiers();
        for o in s.objects.iter_mut() {
            if sig(o, render, false) != 0 {
                let d = with_morphs(o, render).0;
                *o = d;
            }
        }
        Some(s)
    }
    pub fn morphs_lost(&self, render: bool) -> Vec<String> {
        self.objects
            .iter()
            .filter(|o| sig(o, render, false) != 0 && o.fitting_morphs().next().is_some())
            .filter(|o| !with_morphs(o, render).1)
            .map(|o| o.name.clone())
            .collect()
    }
}
pub fn with_morphs(o: &Object, render: bool) -> (Object, bool) {
    if o.fitting_morphs().next().is_none() {
        return (shown(o, render, false).into_owned(), true);
    }
    let mods = active(o, render, false);
    let (m, smooth) = evaluate(&o.mesh, &mods, render);
    let Some(morphs) = morphs_after(o, &mods, render, &m) else {
        return (shown(o, render, false).into_owned(), false);
    };
    let mut d = o.clone_light();
    d.skin = skin_after(o, &o.mesh.verts, &mods, &m.verts);
    d.mesh = Arc::new(m);
    d.morphs = morphs;
    d.mods.clear();
    if let Some(a) = smooth {
        d.smooth = true;
        d.smooth_cos = Some(a.clamp(0.0, 180.0).to_radians().cos());
    }
    (d, true)
}

/// The shape keys once the modifiers that made `made` of the mesh have changed them too. None when a key comes out built
/// differently from the mesh, so it cannot stay a key of it.
fn morphs_after(o: &Object, mods: &[&Modifier], render: bool, made: &EMesh) -> Option<Vec<Morph>> {
    let after = |key: &Morph| {
        let mut b = (*o.mesh).clone();
        b.verts = key.verts.clone();
        let (m, _) = evaluate(&b, mods, render);
        let same = m.verts.len() == made.verts.len()
            && m.faces.len() == made.faces.len()
            && m.faces.iter().zip(&made.faces).all(|(a, b)| a.v == b.v);
        same.then(|| Morph { name: key.name.clone(), weight: key.weight, verts: m.verts })
    };
    o.fitting_morphs().map(after).collect()
}

/// For each joint the one at its mirrored place across `axis`, in the pose the mesh was bound in. A bone in the middle, and
/// one without a partner, is its own.
fn mirrored_joints(skin: &Skin, axis: usize) -> Vec<u16> {
    let flip = |mut p: Vec3| {
        p[axis] = -p[axis];
        p
    };
    // Where a joint starts and which way it points, in the space of the mesh.
    let rest: Vec<(Vec3, Vec3)> = (0..skin.joints.len())
        .map(|k| skin.ibm.get(k).map_or(Mat4::IDENTITY, Mat4::from_cols_array).inverse())
        .map(|m| (m.transform_point3(Vec3::ZERO), m.transform_vector3(Vec3::Y).normalize_or_zero()))
        .collect();
    let (low, high) = rest.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), (at, _)| (a.min(*at), b.max(*at)));
    let reach = ((high - low).length() * 0.1).max(1e-4);
    let off = |i: usize, k: usize| rest[i].0.distance(flip(rest[k].0)) + rest[i].1.distance(flip(rest[k].1)) * reach;
    (0..rest.len())
        .map(|k| {
            let near = (0..rest.len()).min_by(|a, b| off(*a, k).total_cmp(&off(*b, k))).unwrap_or(k);
            // A partner stands far nearer to the mirrored place than the bone itself does.
            if off(near, k) < off(k, k) * 0.25 { near as u16 } else { k as u16 }
        })
        .collect()
}

/// The skin for the points the modifiers made of the mesh at `rest`: each takes the weights found at its place. The half a
/// Mirror adds takes those of the half it copies, with the bones of the two sides swapped.
fn skin_after(o: &Object, rest: &[P3], mods: &[&Modifier], made: &[P3]) -> Option<Skin> {
    let s = o.valid_skin()?;
    let (mut at, mut j, mut w) = (rest.to_vec(), s.j.clone(), s.w.clone());
    for m in mods {
        let ModKind::Mirror { axis, .. } = m.kind else { continue };
        for ax in (0..3).filter(|ax| axis[*ax]) {
            let partner = mirrored_joints(s, ax);
            for i in 0..at.len() {
                if at[i][ax].abs() < 1e-5 {
                    continue;
                }
                let mut p = at[i];
                p[ax] = -p[ax];
                at.push(p);
                j.push(j[i].map(|joint| partner.get(joint as usize).copied().unwrap_or(joint)));
                w.push(w[i]);
            }
        }
    }
    let (j, w) = transfer_weights_ex(&at, &j, &w, made, false);
    Some(Skin { joints: s.joints.clone(), ibm: s.ibm.clone(), j, w })
}

/// Makes modifier `idx`, or every one that is switched on, part of the mesh. True when the shape keys had to become part of it
/// too, because a modifier builds them differently.
pub fn apply(o: &mut Object, idx: Option<usize>) -> anyhow::Result<bool> {
    let mods: Vec<Modifier> = match idx {
        Some(i) => vec![o.mods.get(i).cloned().context("No such modifier")?],
        None => o.mods.iter().filter(|m| m.viewport).cloned().collect(),
    };
    let refs: Vec<&Modifier> = mods.iter().collect();
    let mut base = (*o.mesh).clone();
    let (mut m, mut smooth) = evaluate(&base, &refs, false);
    let morphs = morphs_after(o, &refs, false, &m);
    let lost = morphs.is_none();
    if lost && let Some(v) = deformed_verts(o, None) {
        base.verts = v;
        (m, smooth) = evaluate(&base, &refs, false);
    }
    if let Some(skin) = skin_after(o, &base.verts, &refs, &m.verts) {
        o.skin = Some(skin);
    }
    *o.mesh_mut() = m;
    o.morphs = morphs.unwrap_or_default();
    if let Some(a) = smooth {
        o.smooth = true;
        o.smooth_cos = Some(a.to_radians().cos());
    }
    match idx {
        Some(i) => {
            o.mods.remove(i);
        }
        None => o.mods.retain(|m| !m.viewport),
    }
    Ok(lost)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/modifiers/tests.rs"]
mod tests;
