//! The mesh: points, edges and faces that know their neighbours, with any number of layers on them (UVs, colours,
//! weights, seams...). Everything large is shared until it changes, so a copy for undo costs next to nothing.
//!
//! - `layers`: what is stored on points, edges, corners and faces.
//! - `topology`: who touches whom, worked out once per shape; loops, rings and connected parts.
//! - `draft`: the one way to add and remove points and faces. A draft says where each new piece comes from, and every
//!   layer follows by itself.
//! - `surface`: normals and triangles.
//! - `edit`: tools made from drafts.
//! - `modify`: steps that change a mesh while the mesh itself stays as it was.
//! - `levels`: detail levels and sculpt layers over a simple mesh.
//! - `remesh`: even faces for a form, and its detail on finer levels of a simpler mesh.
//! - `sculpt`: brushes that move the points of a mesh like clay.
//! - `join`: several meshes as one.
//! - `choice`: the points, edges or faces that are chosen.
//! - `shapes`: ready shapes to start from.
//! - `within`: where a place lies in a face.
//! - `bytes`: how a mesh is saved.
//!
//! A corner is a face's own hold on one of its points. The corners of a face stand together, in the order that turns
//! left when the face looks at you, and corner `c`'s edge runs to the next corner of the same face.
use glam::Vec3;
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, OnceLock},
};

mod bytes;
pub mod choice;
pub mod draft;
pub mod edit;
pub mod hide;
pub mod join;
pub mod layers;
pub mod levels;
pub mod modify;
pub mod path;
pub mod remesh;
pub mod sculpt;
pub mod shapes;
pub mod surface;
pub mod topology;
pub mod uv;
pub mod within;

use layers::{Kind, Layer, Value};
use topology::Topology;

/// The two points of an edge, the lower number first.
pub type Edge = (u32, u32);
pub fn edge(a: u32, b: u32) -> Edge {
    if a < b { (a, b) } else { (b, a) }
}

#[derive(Clone, Debug)]
pub struct Mesh {
    points: Arc<Vec<Vec3>>,
    edges: Arc<Vec<Edge>>,
    /// Where each face's corners begin, and at the end where the last one's stop.
    face_start: Arc<Vec<u32>>,
    corner_point: Arc<Vec<u32>>,
    corner_edge: Arc<Vec<u32>>,
    layers: Vec<Layer>,
    /// Copies share this too, so undo does not work it out again.
    topology: Arc<OnceLock<Topology>>,
}
impl Default for Mesh {
    fn default() -> Self {
        Mesh::assemble(vec![], &[], vec![0], vec![])
    }
}

impl Mesh {
    /// A mesh without layers from points, edges that belong to no face, and faces. Also returns which of the faces are
    /// in it: one with fewer than three corners, a point twice or a point that does not exist is left out.
    pub fn new<F: AsRef<[u32]>>(points: Vec<Vec3>, loose: &[Edge], faces: impl IntoIterator<Item = F>) -> (Mesh, Vec<u32>) {
        let (mut start, mut corners, mut taken) = (vec![0], vec![], vec![]);
        for (i, face) in (0u32..).zip(faces) {
            let face = face.as_ref();
            if is_face(face, points.len()) {
                corners.extend_from_slice(face);
                start.push(corners.len() as u32);
                taken.push(i);
            }
        }
        let count = points.len() as u32;
        let loose: Vec<Edge> = loose.iter().filter(|e| e.0 != e.1 && e.0.max(e.1) < count).map(|e| edge(e.0, e.1)).collect();
        (Mesh::assemble(points, &loose, start, corners), taken)
    }
    /// From parts that are known to be right. The edges get `first`'s order, then the order in which the faces bring them.
    fn assemble(points: Vec<Vec3>, first: &[Edge], face_start: Vec<u32>, corner_point: Vec<u32>) -> Mesh {
        let mut edges: Vec<Edge> = Vec::with_capacity(first.len() + corner_point.len() / 2);
        let mut number: HashMap<Edge, u32> = HashMap::with_capacity(first.len() + corner_point.len() / 2);
        let mut place = |e: Edge| {
            *number.entry(e).or_insert_with(|| {
                edges.push(e);
                edges.len() as u32 - 1
            })
        };
        for &e in first {
            place(e);
        }
        let mut corner_edge = Vec::with_capacity(corner_point.len());
        for w in face_start.windows(2) {
            let face = &corner_point[w[0] as usize..w[1] as usize];
            corner_edge.extend((0..face.len()).map(|k| place(edge(face[k], face[(k + 1) % face.len()]))));
        }
        Mesh {
            points: Arc::new(points),
            edges: Arc::new(edges),
            face_start: Arc::new(face_start),
            corner_point: Arc::new(corner_point),
            corner_edge: Arc::new(corner_edge),
            layers: vec![],
            topology: Default::default(),
        }
    }

    pub fn points(&self) -> &[Vec3] {
        &self.points
    }
    /// To move points. Adding and removing them goes through a `draft::Draft`.
    pub fn points_mut(&mut self) -> &mut [Vec3] {
        Arc::make_mut(&mut self.points).as_mut_slice()
    }
    pub fn point(&self, p: u32) -> Vec3 {
        self.points[p as usize]
    }
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }
    pub fn face_count(&self) -> usize {
        self.face_start.len() - 1
    }
    pub fn corner_count(&self) -> usize {
        self.corner_point.len()
    }
    /// The corners of a face, as numbers for corner layers.
    pub fn corners(&self, face: u32) -> Range<usize> {
        self.face_start[face as usize] as usize..self.face_start[face as usize + 1] as usize
    }
    /// The points of a face, corner by corner.
    pub fn face(&self, face: u32) -> &[u32] {
        &self.corner_point[self.corners(face)]
    }
    /// The edges of a face: each runs from the corner at the same place to the next.
    pub fn face_edges(&self, face: u32) -> &[u32] {
        &self.corner_edge[self.corners(face)]
    }
    pub fn corner_point(&self, corner: u32) -> u32 {
        self.corner_point[corner as usize]
    }
    pub fn corner_edge(&self, corner: u32) -> u32 {
        self.corner_edge[corner as usize]
    }
    pub fn topology(&self) -> &Topology {
        self.topology.get_or_init(|| Topology::of(self))
    }
    /// The box around the points; None without any.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let first = *self.points.first()?;
        Some(self.points.iter().fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))))
    }

    /// How many values a layer on this part of the mesh has.
    pub fn size_of(&self, domain: layers::Domain) -> usize {
        match domain {
            layers::Domain::Point => self.points.len(),
            layers::Domain::Edge => self.edges.len(),
            layers::Domain::Corner => self.corner_count(),
            layers::Domain::Face => self.face_count(),
        }
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }
    /// The values of a layer. Layers there is one of have the empty name.
    pub fn layer<T: Value>(&self, kind: Kind<T>, name: &str) -> Option<&[T]> {
        self.layers.iter().find(|l| l.is(kind.role, name)).and_then(|l| T::read(&l.values))
    }
    /// The values of a layer to change, made with the kind's plain value when the mesh does not have it yet.
    pub fn layer_mut<T: Value>(&mut self, kind: Kind<T>, name: &str) -> &mut [T] {
        let at = self.layers.iter().position(|l| l.is(kind.role, name)).unwrap_or_else(|| {
            let values = T::store(vec![kind.plain; self.size_of(kind.role.domain())]);
            self.layers.push(Layer { role: kind.role, name: name.to_string(), values });
            self.layers.len() - 1
        });
        T::write(&mut self.layers[at].values).expect("a role always stores the one type its Kind names")
    }
    pub fn rename_layer(&mut self, role: layers::Role, from: &str, to: &str) {
        if let Some(layer) = self.layers.iter_mut().find(|l| l.is(role, from)) {
            layer.name = to.to_string();
        }
    }
    /// Puts a layer before the others of its kind: the first one shows.
    pub fn put_layer_first(&mut self, role: layers::Role, name: &str) {
        if let Some(at) = self.layers.iter().position(|l| l.is(role, name)) {
            let layer = self.layers.remove(at);
            self.layers.insert(0, layer);
        }
    }
    pub fn remove_layer(&mut self, role: layers::Role, name: &str) {
        self.layers.retain(|l| !l.is(role, name));
    }

    /// What is wrong with the mesh, for tests: every tool must leave this empty.
    pub fn faults(&self) -> Vec<String> {
        let mut out = vec![];
        for f in 0..self.face_count() as u32 {
            let face = self.face(f);
            if !is_face(face, self.points.len()) {
                out.push(format!("face {f} is {face:?}"));
                continue;
            }
            for (k, &e) in self.face_edges(f).iter().enumerate() {
                if self.edges.get(e as usize) != Some(&edge(face[k], face[(k + 1) % face.len()])) {
                    out.push(format!("face {f} has edge {e} at corner {k}"));
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for (i, e) in self.edges.iter().enumerate() {
            if e.0 >= e.1 || e.1 as usize >= self.points.len() || !seen.insert(e) {
                out.push(format!("edge {i} is {e:?}"));
            }
        }
        for l in &self.layers {
            if l.values.len() != self.size_of(l.role.domain()) {
                out.push(format!("layer {:?} {} has {} values", l.role, l.name, l.values.len()));
            }
        }
        out
    }
}

/// Whether these points can be a face of a mesh with `count` points.
fn is_face(face: &[u32], count: usize) -> bool {
    face.len() >= 3 && face.iter().enumerate().all(|(k, p)| (*p as usize) < count && !face[..k].contains(p))
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/mesh/tests.rs"]
mod tests;
