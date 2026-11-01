//! Selection state (not part of the undoable scene).
use super::{emesh::*, model::*};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Object, Vertex, Edge, Face }
impl Mode { pub fn label(self) -> &'static str { match self { Mode::Object => "OBJECT", Mode::Vertex => "VERTEX", Mode::Edge => "EDGE", Mode::Face => "FACE" } } }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { Select, Block, Room, Bone, Pose, Light, Camera, TexPaint, VPaint, ModelPaint, Knife, Hole, Extrude, Inset, Bevel, LoopCut, Subdivide, Collider, Fog, Merge, Separate, Mirror, Linked }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GizmoMode { Translate, Rotate, Scale }

#[derive(Clone)]
pub struct Sel {
    pub mode: Mode,
    /// Selected objects; the last one is the *active* object.
    pub objs: Vec<ObjId>,
    pub verts: HashSet<u32>, pub edges: HashSet<Edge>, pub faces: HashSet<usize>,
    /// Bumped on every change so renderers can refresh flag buffers.
    pub rev: u64,
}
impl Default for Sel { fn default() -> Self { Sel { mode: Mode::Object, objs: vec![], verts: HashSet::new(), edges: HashSet::new(), faces: HashSet::new(), rev: next_gen() } } }
impl Sel {
    pub fn touch(&mut self) { self.rev = next_gen(); }
    pub fn active(&self) -> Option<ObjId> { self.objs.last().copied() }
    pub fn clear_sub(&mut self) { self.verts.clear(); self.edges.clear(); self.faces.clear(); }
    pub fn sub_count(&self) -> usize { match self.mode { Mode::Vertex => self.verts.len(), Mode::Edge => self.edges.len(), Mode::Face => self.faces.len(), Mode::Object => 0 } }
    /// The vertices implied by the current sub-selection.
    pub fn sel_verts(&self, m: &EMesh) -> HashSet<u32> {
        match self.mode { Mode::Vertex => self.verts.clone(), Mode::Edge => verts_of_edges(&self.edges), Mode::Face => verts_of_faces(m, &self.faces), Mode::Object => HashSet::new() }
    }
    pub fn set_objs(&mut self, ids: Vec<ObjId>, scene: &BuildScene) {
        self.objs = ids; self.clear_sub();
        let o = self.active().and_then(|i| scene.obj(i));
        if self.mode != Mode::Object && !o.is_some_and(|o| o.is_mesh()) { self.mode = Mode::Object; }
        self.touch();
    }
    /// Drop references to objects / elements that no longer exist (after undo, delete...).
    pub fn validate(&mut self, scene: &BuildScene) {
        self.objs.retain(|i| scene.obj(*i).is_some());
        match self.active().and_then(|i| scene.obj(i)) {
            Some(o) if o.is_mesh() => { let (nv, nf) = (o.mesh.verts.len() as u32, o.mesh.faces.len()); self.verts.retain(|v| *v < nv); self.edges.retain(|e| e.0 < nv && e.1 < nv); self.faces.retain(|f| *f < nf); }
            _ => { self.clear_sub(); if self.mode != Mode::Object { self.mode = Mode::Object; } }
        }
        self.touch();
    }
}
