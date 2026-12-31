//! What a move catches on in the scene: the vertices, edges and faces of what does not move along.
use crate::gfx::gfx3d::{
    grab::Eye,
    mesh::{Mesh, choice::Element},
    pick::MeshBvh,
};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use std::collections::BTreeSet;

/// How near the mouse has to be to a vertex or an edge to snap to it, in points of the view.
const NEAR: f32 = 16.0;
/// The share of the way to a place on a surface that has to be free for it to be seen.
const ON_SURFACE: f32 = 0.999;

/// What moving catches on.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Snap {
    #[default]
    Steps,
    Points,
    Edges,
    Faces,
}
impl Snap {
    pub const ALL: [(Snap, &'static str); 4] =
        [(Snap::Steps, "In steps: 0.1 m, 5°, 0.1"), (Snap::Points, "To vertices"), (Snap::Edges, "To edges"), (Snap::Faces, "To faces")];
}

/// A mesh in the scene, and the points of it that move along.
pub struct Target<'a> {
    pub mesh: &'a Mesh,
    pub world: Mat4,
    pub moving: Option<&'a BTreeSet<u32>>,
}
impl Target<'_> {
    fn stays(&self, p: &u32) -> bool {
        self.moving.is_none_or(|moving| !moving.contains(p)) && !self.mesh.is_hidden(Element::Point, *p)
    }
    fn place(&self, p: u32) -> Vec3 {
        self.world.transform_point3(self.mesh.point(p))
    }
    fn points(&self) -> Vec<Vec3> {
        (0..self.mesh.points().len() as u32).filter(|p| self.stays(p)).map(|p| self.place(p)).collect()
    }
    fn edges(&self) -> Vec<[Vec3; 2]> {
        let staying = self.mesh.edges().iter().filter(|(a, b)| self.stays(a) && self.stays(b));
        staying.map(|(a, b)| [*a, *b].map(|p| self.place(p))).collect()
    }
    fn faces(&self) -> Vec<[Vec3; 3]> {
        let staying = self.mesh.open_triangles().into_iter().map(|t| [t[0], t[1], t[2]]).filter(|t| t.iter().all(|p| self.stays(p)));
        staying.map(|t| t.map(|p| self.place(p))).collect()
    }
}

/// All there is to catch on, in the scene.
pub enum Targets {
    Nothing,
    /// `cover`: the surfaces that hide what is behind them; None with X-ray.
    Points {
        all: Vec<Vec3>,
        cover: Option<MeshBvh>,
    },
    Edges {
        all: Vec<[Vec3; 2]>,
        cover: Option<MeshBvh>,
    },
    Faces(MeshBvh),
}
impl Targets {
    /// `through`: also what is behind a surface.
    pub fn new(snap: Snap, all: &[Target], through: bool) -> Targets {
        let surface = || {
            let triangles: Vec<[Vec3; 3]> = all.iter().flat_map(Target::faces).collect();
            // Which face it is makes no difference here.
            let faces = vec![0; triangles.len()];
            MeshBvh::new(triangles, faces)
        };
        let cover = || (!through).then(surface);
        match snap {
            Snap::Steps => Targets::Nothing,
            Snap::Points => Targets::Points { all: all.iter().flat_map(Target::points).collect(), cover: cover() },
            Snap::Edges => Targets::Edges { all: all.iter().flat_map(Target::edges).collect(), cover: cover() },
            Snap::Faces => Targets::Faces(surface()),
        }
    }
    /// The place to catch on under the mouse.
    pub fn under(&self, eye: Eye, mouse: Vec2) -> Option<Vec3> {
        let (from, way) = eye.ray(mouse);
        let near = |p: Vec3| eye.place_of(p).map(|at| (at.distance(mouse), p)).filter(|(far, _)| *far < NEAR);
        let (mut found, cover): (Vec<(f32, Vec3)>, _) = match self {
            Targets::Nothing => return None,
            Targets::Faces(faces) => return faces.raycast(from, way, f32::INFINITY).map(|hit| from + way * hit.t),
            Targets::Points { all, cover } => (all.par_iter().filter_map(|p| near(*p)).collect(), cover),
            Targets::Edges { all, cover } => (all.par_iter().filter_map(|e| near(nearest_on(*e, from, way))).collect(), cover),
        };
        let open = |p: Vec3| {
            let Some((cover, at)) = cover.as_ref().zip(eye.place_of(p)) else { return true };
            let (from, way) = eye.ray(at);
            cover.raycast(from, way, (p - from).dot(way) * ON_SURFACE).is_none()
        };
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, p)| p).find(|p| open(*p))
    }
}

/// The place on an edge that a ray passes nearest.
fn nearest_on([a, b]: [Vec3; 2], from: Vec3, way: Vec3) -> Vec3 {
    // Seen along the ray, where it is a single place.
    let (edge, start) = ((b - a).reject_from(way), (a - from).reject_from(way));
    let share = if edge.length_squared() > 0.0 { -start.dot(edge) / edge.length_squared() } else { 0.0 };
    a.lerp(b, share.clamp(0.0, 1.0))
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/snap/tests.rs"]
mod tests;
