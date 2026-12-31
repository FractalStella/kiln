//! What the renderer has to know about a scene. It asks for something large only when its key has changed.
use super::{Material, Vertex};
pub use crate::gfx::gfx3d::mesh::choice::Element;
use crate::{
    gfx::gfx3d::{camera::Cam, environment::Env, lines::HelperGeo, mesh::Edge, view::ViewOpts},
    modules::SharedTex,
};
use glam::{Mat4, Vec3};
use std::collections::HashSet;

/// The last change of a picture: from its revision `since` to the one it has now, only `area` (x, y, width, height)
/// became another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touched {
    pub since: u32,
    pub area: [u32; 4],
}

/// Points, edges and faces of a mesh as they are shown and picked while it is edited.
pub trait Cages {
    fn cage_id(&self, i: usize) -> u32;
    /// Changes with anything about the mesh.
    fn cage_key(&self, i: usize) -> u64;
    /// Changes when edges or faces come, go or hide, but not when points only move.
    fn cage_shape(&self, i: usize) -> u64;
    /// The points; a hidden one lies infinitely far away.
    fn cage_points(&self, i: usize) -> Vec<[f32; 4]>;
    fn cage_point(&self, i: usize, point: u32) -> Option<Vec3>;
    fn cage(&self, i: usize) -> Cage;
}
pub struct Cage {
    pub edges: Vec<Edge>,
    /// Of each edge whether it is hidden.
    pub hidden: Vec<bool>,
    /// Three points and the face.
    pub triangles: Vec<[u32; 4]>,
    pub faces: usize,
}
/// What is selected of the edited mesh.
#[derive(Default)]
pub struct Marks {
    pub points: HashSet<u32>,
    pub edges: HashSet<Edge>,
    pub faces: HashSet<usize>,
}

/// The triangles of a thing, those of one material together.
pub struct Surface {
    pub vertices: Vec<Vertex>,
    pub groups: Vec<Group>,
    pub skin: Option<Skin>,
}
#[derive(Clone, PartialEq)]
pub struct Group {
    pub material: Option<u32>,
    pub start: u32,
    pub count: u32,
}
/// The joints that hold each vertex and by how much, and how many joints there are.
pub struct Skin {
    pub joints: usize,
    pub vertices: Vec<SkinVertex>,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkinVertex {
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}
pub struct Lamp {
    pub at: Vec3,
    pub facing: Vec3,
    pub color: [f32; 3],
    pub energy: f32,
    pub range: f32,
    /// Half the opening of a spot, in degrees.
    pub angle: f32,
    pub spot: bool,
}
pub struct FogBox {
    /// From a box of one metre around the origin to the fog's place.
    pub place: Mat4,
    pub color: [f32; 3],
    pub density: f32,
    pub emission: [f32; 3],
    pub kind: u8,
    pub height_falloff: f32,
    pub edge: f32,
    pub height: f32,
}

/// Things go by their place in the scene; their id stays the same when that changes.
pub trait Scene: Cages + Sync {
    fn count(&self) -> usize;
    fn id(&self, i: usize) -> u32;
    fn name(&self, i: usize) -> &str;
    /// The first changes with everything but a move, the second with a move too.
    fn revision(&self) -> (u64, u64);
    fn worlds(&self) -> &[Mat4];
    fn shown(&self) -> Vec<bool>;
    /// Changes when the view leaves out other things than before, while the scene stays the same.
    fn shown_key(&self) -> u64;
    /// None for a thing without a surface.
    fn surface_key(&self, i: usize) -> Option<u64>;
    fn surface(&self, i: usize) -> Surface;
    /// Whether the surface is drawn as such, and not only as lines (colliders) or fog.
    fn solid(&self, i: usize) -> bool;
    /// Where the joints of a skin have moved the surface, one matrix each.
    fn pose(&self, i: usize, worlds: &[Mat4]) -> Option<Vec<Mat4>>;
    fn materials(&self) -> &[Material];
    fn texture(&self, id: u32) -> Option<&SharedTex>;
    /// Where a picture that is painted on changed last, so that a stroke need not send all of it again.
    fn touched(&self, _texture: u32) -> Option<Touched> {
        None
    }
    fn environment(&self) -> &Env;
    fn grid(&self) -> f32;
    fn lamps(&self, worlds: &[Mat4], shown: &[bool], most: usize) -> Vec<Lamp>;
    fn fog_boxes(&self, worlds: &[Mat4], shown: &[bool], most: usize) -> Vec<FogBox>;
    /// Changes with the selection and what kind of thing is selected.
    fn selection_key(&self) -> u64;
    /// The lines around the selected things, by thing.
    fn outlines(&self, shown: &[bool]) -> Vec<(usize, Vec<[[f32; 3]; 2]>)>;
    /// The thing among them that the panels show.
    fn active(&self) -> Option<usize>;
    /// Bones, lights, cameras, colliders...
    fn helpers(&self, worlds: &[Mat4], shown: &[bool], colliders: bool) -> HelperGeo;
    /// The mesh that is edited, and by what.
    fn edited(&self) -> Option<(usize, Element)>;
    fn marks(&self) -> Marks;
}

/// One picture of a scene.
pub struct Frame<'a> {
    pub scene: &'a dyn Scene,
    pub cam: &'a Cam,
    pub px: (u32, u32),
    pub view: &'a ViewOpts,
    /// The height of the grid.
    pub work_y: f32,
    pub hover: super::Hover,
    /// What a tool in use draws.
    pub transient: &'a HelperGeo,
}
