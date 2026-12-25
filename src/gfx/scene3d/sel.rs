use super::{emesh::*, model::*};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Object,
    Vertex,
    Edge,
    Face,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Object => "OBJECT",
            Mode::Vertex => "VERTEX",
            Mode::Edge => "EDGE",
            Mode::Face => "FACE",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Annotate,
    Curve,
    Select,
    Block,
    Room,
    Bone,
    Pose,
    Light,
    Camera,
    TexPaint,
    VPaint,
    ModelPaint,
    Knife,
    Hole,
    Extrude,
    Inset,
    Bevel,
    LoopCut,
    Subdivide,
    Collider,
    Fog,
    Merge,
    Separate,
    Mirror,
    Linked,
    Opening,
    Path,
    Clip,
    Measure,
    Poly,
    Sculpt,
    Scatter,
    Brush,
    Weights,
}
pub const TOOLS: [Tool; 34] = [
    Tool::Annotate,
    Tool::Curve,
    Tool::Weights,
    Tool::Brush,
    Tool::Clip,
    Tool::Measure,
    Tool::Poly,
    Tool::Sculpt,
    Tool::Scatter,
    Tool::Path,
    Tool::Opening,
    Tool::Select,
    Tool::Block,
    Tool::Room,
    Tool::Bone,
    Tool::Pose,
    Tool::Light,
    Tool::Camera,
    Tool::TexPaint,
    Tool::VPaint,
    Tool::ModelPaint,
    Tool::Knife,
    Tool::Hole,
    Tool::Extrude,
    Tool::Inset,
    Tool::Bevel,
    Tool::LoopCut,
    Tool::Subdivide,
    Tool::Collider,
    Tool::Fog,
    Tool::Merge,
    Tool::Separate,
    Tool::Mirror,
    Tool::Linked,
];
impl Tool {
    pub fn modes(self) -> &'static [Mode] {
        match self {
            Tool::Select => &[Mode::Object, Mode::Face, Mode::Edge, Mode::Vertex],
            Tool::Extrude => &[Mode::Face, Mode::Edge],
            Tool::Inset | Tool::Subdivide | Tool::Separate => &[Mode::Face],
            Tool::Bevel | Tool::LoopCut => &[Mode::Edge],
            Tool::Merge => &[Mode::Vertex],
            Tool::Knife | Tool::Linked => &[Mode::Face, Mode::Edge, Mode::Vertex],
            _ => &[Mode::Object],
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Tool::Annotate => "Annotate",
            Tool::Curve => "Edit curve",
            Tool::Brush => "Sculpt mesh",
            Tool::Select => "Select",
            Tool::Block => "Block",
            Tool::Room => "Room",
            Tool::Bone => "Bone",
            Tool::Pose => "Pose",
            Tool::Light => "Light",
            Tool::Camera => "Camera",
            Tool::TexPaint => "Texture",
            Tool::VPaint => "Vertex colour",
            Tool::ModelPaint => "Paint 3D",
            Tool::Knife => "Knife",
            Tool::Hole => "Hole",
            Tool::Opening => "Door / window",
            Tool::Path => "Corridor / wall / stairs",
            Tool::Extrude => "Extrude",
            Tool::Inset => "Inset",
            Tool::Bevel => "Bevel",
            Tool::LoopCut => "Loop cut",
            Tool::Subdivide => "Subdivide",
            Tool::Collider => "Collider",
            Tool::Fog => "Fog wall",
            Tool::Merge => "Merge",
            Tool::Separate => "Separate",
            Tool::Mirror => "Mirror",
            Tool::Linked => "Linked",
            Tool::Clip => "Clip",
            Tool::Measure => "Measure",
            Tool::Poly => "Poly shape",
            Tool::Sculpt => "Terrain",
            Tool::Scatter => "Scatter",
            Tool::Weights => "Weight paint",
        }
    }
    pub fn mode_note(self) -> String {
        let l: Vec<&str> = self
            .modes()
            .iter()
            .map(|m| match m {
                Mode::Object => "whole objects",
                Mode::Face => "faces",
                Mode::Edge => "edges",
                Mode::Vertex => "vertices",
            })
            .collect();
        format!("{} works on {}. Switch to Select to change this", self.name(), l.join(" and "))
    }
}
pub use crate::gfx::gfx3d::GizmoMode;

#[derive(Clone)]
pub struct Sel {
    pub mode: Mode,
    pub objs: Vec<ObjId>,
    pub verts: HashSet<u32>,
    pub edges: HashSet<Edge>,
    pub faces: HashSet<usize>,
    pub rev: u64,
}
impl Default for Sel {
    fn default() -> Self {
        Sel { mode: Mode::Object, objs: vec![], verts: HashSet::new(), edges: HashSet::new(), faces: HashSet::new(), rev: next_gen() }
    }
}
impl Sel {
    pub fn touch(&mut self) {
        self.rev = next_gen();
    }
    pub fn active(&self) -> Option<ObjId> {
        self.objs.last().copied()
    }
    pub fn clear_sub(&mut self) {
        self.verts.clear();
        self.edges.clear();
        self.faces.clear();
    }
    pub fn sub_count(&self) -> usize {
        match self.mode {
            Mode::Vertex => self.verts.len(),
            Mode::Edge => self.edges.len(),
            Mode::Face => self.faces.len(),
            Mode::Object => 0,
        }
    }
    pub fn sel_verts(&self, m: &EMesh) -> HashSet<u32> {
        match self.mode {
            Mode::Vertex => self.verts.clone(),
            Mode::Edge => verts_of_edges(&self.edges),
            Mode::Face => verts_of_faces(m, &self.faces),
            Mode::Object => HashSet::new(),
        }
    }
    /// The picked faces, or the faces with all their points picked.
    pub fn sel_faces(&self, m: &EMesh) -> HashSet<usize> {
        if self.mode == Mode::Face { self.faces.clone() } else { faces_of_verts(m, &self.sel_verts(m), true) }
    }
    /// The picked edges, the edges of the picked faces, or the edges with both points picked.
    pub fn sel_edges(&self, m: &EMesh) -> HashSet<Edge> {
        match self.mode {
            Mode::Edge => self.edges.clone(),
            Mode::Face => edges_of_faces(m, &self.faces),
            _ => edges_of_verts(m, &self.verts),
        }
    }
    pub fn set_objs(&mut self, ids: Vec<ObjId>, scene: &BuildScene) {
        self.objs = ids;
        self.clear_sub();
        let o = self.active().and_then(|i| scene.obj(i));
        if self.mode != Mode::Object && !o.is_some_and(|o| o.is_mesh()) {
            self.mode = Mode::Object;
        }
        self.touch();
    }
    pub fn validate(&mut self, scene: &BuildScene) {
        self.objs.retain(|i| scene.obj(*i).is_some());
        match self.active().and_then(|i| scene.obj(i)) {
            Some(o) if o.is_mesh() => {
                let (nv, nf) = (o.mesh.verts.len() as u32, o.mesh.faces.len());
                self.verts.retain(|v| *v < nv);
                self.edges.retain(|e| e.0 < nv && e.1 < nv);
                self.faces.retain(|f| *f < nf);
            }
            _ => {
                self.clear_sub();
                if self.mode != Mode::Object {
                    self.mode = Mode::Object;
                }
            }
        }
        self.touch();
    }
}
