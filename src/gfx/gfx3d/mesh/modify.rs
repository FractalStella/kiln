//! Modifiers: each takes a mesh and gives a changed one, so that the mesh under them stays easy to edit.
//!
//! - `repeat`: mirror and array.
//! - `round`: subdivision.
//! - `solid`: add another object, cut it away, or keep the overlap.
//! - `pieces`: cuts two solids where they meet.
//! - `holes`: cuts a side with holes into plain faces.
//! - `thick`: solidify.
//! - `deform`: twist, taper, bend and bumps.
//! - `spin`: around an axis, as on a lathe.
//! - `fewer`: decimate.
//! - `shade`: smooth by angle, weighted normals.
use super::{Mesh, draft::Made, edit::bevel, layers::BEVEL};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod deform;
mod fewer;
mod holes;
mod pieces;
mod repeat;
pub(super) mod round;
mod shade;
mod solid;
mod spin;
mod thick;

/// Corners that the result of a modifier may have. More would fill the memory by one slip on a slider.
const MOST_CORNERS: usize = 8_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Axis {
    #[default]
    X,
    Y,
    Z,
}
impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];
    pub fn unit(self) -> Vec3 {
        Vec3::AXES[self as usize]
    }
    /// The one after it: X, Y, Z, X.
    fn next(self) -> Axis {
        Axis::ALL[(self as usize + 1) % 3]
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Row {
    /// Each copy is moved by a share of the mesh's size, and by a distance.
    Line { sizes: [f32; 3], distance: [f32; 3] },
    /// Spread over a turn about an axis, in radians.
    Around { axis: Axis, turn: f32 },
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum BevelOn {
    /// Edges that fold by more than this angle, in radians.
    Angle(f32),
    /// Edges by the bevel weight they were given.
    Weight,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Bend {
    Twist,
    Taper,
    Bend,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BoolOp {
    Subtract,
    Union,
    Intersect,
}

/// Another object is named by its number in the scene, `O`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Modifier<O> {
    /// The other half, over the mesh's own middle or another object's. Points this near the mirror join.
    Mirror {
        axes: [bool; 3],
        about: Option<O>,
        merge: Option<f32>,
    },
    /// `about`: the object whose middle the copies stand around.
    Array {
        count: u32,
        row: Row,
        about: Option<O>,
        merge: Option<f32>,
    },
    Boolean {
        op: BoolOp,
        with: Option<O>,
    },
    Bevel {
        width: f32,
        segments: u32,
        shape: f32,
        clamp: bool,
        on: BevelOn,
    },
    /// Every level makes four faces of one.
    Subdivision {
        levels: u32,
    },
    /// Gives a sheet a thickness. `side`: -1 is inward, 1 outward and 0 both ways.
    Solidify {
        thickness: f32,
        side: f32,
        even: bool,
        rim: bool,
    },
    Triangulate,
    Weld {
        distance: f32,
    },
    Smooth {
        share: f32,
        times: u32,
    },
    /// `amount` is an angle in radians, for Taper how much wider the far end gets. `from` and `to` are the part of the
    /// length it works on, 0 to 1.
    Deform {
        how: Bend,
        axis: Axis,
        amount: f32,
        from: f32,
        to: f32,
    },
    /// The outline drawn around an axis, or up along it as a screw.
    Spin {
        axis: Axis,
        about: Option<O>,
        turn: f32,
        steps: u32,
        rise: f32,
    },
    /// `keep`: the share of the triangles that stays.
    Decimate {
        keep: f32,
    },
    /// Random bumps, `size` metres wide.
    Displace {
        strength: f32,
        size: f32,
        detail: u32,
        seed: u32,
    },
    /// Smooth, but sharp over edges that fold by more than this angle, in radians.
    SmoothByAngle {
        least: f32,
    },
    WeightedNormals,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// The object it needs is gone, or has not been picked.
    NoObject,
    TooBig,
    /// A Boolean needs closed meshes that look out: the other object, or this one, is not.
    OpenOther,
    Open,
}

/// Where a modifier finds the other objects of the scene.
pub trait Others<O> {
    /// Where one stands, seen from the changed object.
    fn place(&self, id: O) -> Option<Mat4>;
    /// Its finished mesh, and for each of its material slots the slot of the changed object.
    fn body(&self, id: O) -> Option<(Mesh, Vec<i32>)>;
}

impl<O: Copy> Modifier<O> {
    /// The object it takes something from.
    pub fn other(&self) -> Option<O> {
        self.clone().other_mut().copied()
    }
    pub fn other_mut(&mut self) -> Option<&mut O> {
        match self {
            Modifier::Mirror { about, .. } | Modifier::Array { about, .. } | Modifier::Spin { about, .. } => about.as_mut(),
            Modifier::Boolean { with, .. } => with.as_mut(),
            _ => None,
        }
    }
    /// The changed mesh.
    pub fn apply(&self, mesh: &Mesh, others: &impl Others<O>) -> Result<Mesh, Trouble> {
        let made = |made: Option<Made>| made.map_or_else(|| mesh.clone(), |m| m.done.mesh);
        let all_points = || (0..mesh.points().len() as u32).collect::<BTreeSet<u32>>();
        let middle = |about: &Option<O>| about.map_or(Some(Mat4::IDENTITY), |id| others.place(id)).ok_or(Trouble::NoObject);
        let room = |times: usize| if mesh.corner_count().saturating_mul(times) > MOST_CORNERS { Err(Trouble::TooBig) } else { Ok(()) };
        Ok(match self {
            Modifier::Mirror { axes, about, merge } => {
                room(1 << axes.iter().filter(|a| **a).count())?;
                let about = middle(about)?;
                Axis::ALL.iter().filter(|a| axes[**a as usize]).fold(mesh.clone(), |m, axis| repeat::mirror(&m, *axis, about, *merge))
            }
            Modifier::Array { count, row, about, merge } => {
                room(*count as usize)?;
                repeat::array(mesh, *count, *row, middle(about)?, *merge)
            }
            Modifier::Boolean { op, with } => {
                let other = with.and_then(|id| Some((others.body(id)?, others.place(id)?)));
                let ((other, slots), place) = other.ok_or(Trouble::NoObject)?;
                solid::boolean(mesh, &other, place, &slots, *op)?
            }
            Modifier::Bevel { width, segments, shape, clamp, on } => {
                let edges = 0..mesh.edges().len() as u32;
                let weight = mesh.layer(BEVEL, "");
                let share = |e: u32| match on {
                    BevelOn::Angle(_) => 1.0,
                    BevelOn::Weight => weight.map_or(0.0, |w| w[e as usize]),
                };
                let chosen: BTreeSet<u32> = match on {
                    BevelOn::Angle(least) => edges.filter(|e| mesh.fold(*e).is_some_and(|fold| fold > *least)).collect(),
                    BevelOn::Weight => edges.filter(|e| share(*e) > 0.0).collect(),
                };
                room((*segments as usize).saturating_mul(4))?;
                let how = bevel::Bevel { width: *width, segments: *segments, shape: *shape, clamp: *clamp };
                made(mesh.bevel(bevel::What::Edges, &chosen, how, share))
            }
            Modifier::Subdivision { levels } => {
                room(4usize.saturating_pow(*levels))?;
                (0..*levels).fold(mesh.clone(), |m, _| round::subdivision(&m))
            }
            Modifier::Solidify { thickness, side, even, rim } => {
                room(6)?;
                thick::solidify(mesh, *thickness, *side, *even, *rim)
            }
            Modifier::Spin { axis, about, turn, steps, rise } => {
                // An outline edge has two ends, and makes a face of four corners.
                let made = (*steps as usize).saturating_mul(4 * mesh.edges().len());
                if made > MOST_CORNERS {
                    return Err(Trouble::TooBig);
                }
                spin::spin(mesh, spin::Spin { axis: *axis, turn: *turn, steps: *steps, rise: *rise }, middle(about)?)
            }
            Modifier::Decimate { keep } => fewer::decimate(mesh, *keep),
            Modifier::Displace { strength, size, detail, seed } => moved(mesh, deform::bumps(mesh, *strength, *size, *detail, *seed)),
            Modifier::SmoothByAngle { least } => shade::by_angle(mesh, *least),
            Modifier::WeightedNormals => shade::weighted(mesh),
            Modifier::Triangulate => mesh.triangulate(&(0..mesh.face_count() as u32).collect()).done.mesh,
            Modifier::Weld { distance } => made(mesh.merge_near(&all_points(), *distance)),
            Modifier::Smooth { share, times } => moved(mesh, mesh.smooth(&all_points(), *share, *times)),
            Modifier::Deform { how, axis, amount, from, to } => moved(mesh, deform::deform(mesh, *how, *axis, *amount, *from..*to)),
        })
    }
}

fn moved(mesh: &Mesh, points: Vec<Vec3>) -> Mesh {
    let mut out = mesh.clone();
    out.points_mut().copy_from_slice(&points);
    out
}

impl Mesh {
    /// The angle between the two faces on an edge, 0 where they lie flat. None without exactly two.
    pub fn fold(&self, edge: u32) -> Option<f32> {
        let [a, b] = self.edge_faces(edge).collect::<Vec<u32>>()[..] else { return None };
        Some(self.face_normal(a).dot(self.face_normal(b)).clamp(-1.0, 1.0).acos())
    }
}

/// The mesh without the part that lies in a closed body.
pub(super) fn cut_away(mesh: &Mesh, body: &Mesh) -> Result<Mesh, Trouble> {
    solid::boolean(mesh, body, Mat4::IDENTITY, &[], BoolOp::Subtract)
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/modify/tests.rs"]
mod tests;
