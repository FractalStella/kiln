//! Files with plain meshes in them: no bones, no animation. Each comes in as `Part`s, which every module turns into
//! meshes of its own.
pub mod obj;
pub mod ply;
pub mod stl;

/// A mesh as a file has it, in metres and with Y up.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub points: Vec<[f32; 3]>,
    /// As light, not as sRGB: one for every point, or none.
    pub colours: Vec<[f32; 3]>,
    /// Edges that are drawn without a face.
    pub edges: Vec<[u32; 2]>,
    pub faces: Vec<Face>,
    /// The names that the faces count from; "" for faces without one.
    pub materials: Vec<String>,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Face {
    pub points: Vec<u32>,
    /// One for each corner, or none. They count from the bottom of the picture.
    pub uvs: Vec<[f32; 2]>,
    /// One for each corner, or none.
    pub normals: Vec<[f32; 3]>,
    pub material: usize,
}

/// From Z up, which STL and PLY have, and back.
fn up_z(p: [f32; 3]) -> [f32; 3] {
    [p[0], -p[2], p[1]]
}
fn up_y(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[2], -p[1]]
}
