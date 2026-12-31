//! What a mesh stores on its points, edges, corners and faces. A layer has a role, which says where it sits and what
//! its values are, and a name when there can be several (UV maps, weights of a bone, shape keys).
use super::draft::Origin;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Domain {
    Point,
    Edge,
    Corner,
    Face,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Role {
    Weight,
    Shape,
    Mask,
    Seam,
    Sharp,
    Crease,
    Bevel,
    Uv,
    Pinned,
    Colour,
    Material,
    Smooth,
    FaceSet,
    Hidden,
    Weighted,
}
impl Role {
    pub fn domain(self) -> Domain {
        match self {
            Role::Weight | Role::Shape | Role::Mask => Domain::Point,
            Role::Seam | Role::Sharp | Role::Crease | Role::Bevel => Domain::Edge,
            Role::Uv | Role::Pinned | Role::Colour => Domain::Corner,
            Role::Material | Role::Smooth | Role::FaceSet | Role::Hidden | Role::Weighted => Domain::Face,
        }
    }
}

/// A role with the type of its values and the value of a piece that nobody gave one.
#[derive(Clone, Copy)]
pub struct Kind<T> {
    pub role: Role,
    pub plain: T,
}
/// How much a bone, by name, holds a point.
pub const WEIGHT: Kind<f32> = Kind { role: Role::Weight, plain: 0.0 };
/// How far a shape key moves a point.
pub const SHAPE: Kind<[f32; 3]> = Kind { role: Role::Shape, plain: [0.0; 3] };
/// How much a point is kept from sculpting.
pub const MASK: Kind<f32> = Kind { role: Role::Mask, plain: 0.0 };
/// Where the UV map is cut.
pub const SEAM: Kind<bool> = Kind { role: Role::Seam, plain: false };
/// Where smooth shading breaks.
pub const SHARP: Kind<bool> = Kind { role: Role::Sharp, plain: false };
/// How much subdividing keeps an edge hard.
pub const CREASE: Kind<f32> = Kind { role: Role::Crease, plain: 0.0 };
/// How much of the Bevel modifier's width an edge gets.
pub const BEVEL: Kind<f32> = Kind { role: Role::Bevel, plain: 0.0 };
pub const UV: Kind<[f32; 2]> = Kind { role: Role::Uv, plain: [0.0; 2] };
/// Corners that unwrapping leaves where they are.
pub const PINNED: Kind<bool> = Kind { role: Role::Pinned, plain: false };
pub const COLOUR: Kind<[f32; 4]> = Kind { role: Role::Colour, plain: [1.0; 4] };
/// The place in the object's list of materials.
pub const MATERIAL: Kind<i32> = Kind { role: Role::Material, plain: 0 };
pub const SMOOTH: Kind<bool> = Kind { role: Role::Smooth, plain: false };
/// The face set that sculpting works by.
pub const FACE_SET: Kind<i32> = Kind { role: Role::FaceSet, plain: 0 };
/// Faces put aside while the mesh is edited.
pub const HIDDEN: Kind<bool> = Kind { role: Role::Hidden, plain: false };

/// Faces whose size counts where smooth shading runs over them.
pub const WEIGHTED: Kind<bool> = Kind { role: Role::Weighted, plain: false };

/// Does something with the kind of a role, whatever type its values have.
macro_rules! of_kind {
    ($role:expr, $kind:ident => $do:expr) => {
        match $role {
            Role::Weight => {
                let $kind = WEIGHT;
                $do
            }
            Role::Shape => {
                let $kind = SHAPE;
                $do
            }
            Role::Mask => {
                let $kind = MASK;
                $do
            }
            Role::Seam => {
                let $kind = SEAM;
                $do
            }
            Role::Sharp => {
                let $kind = SHARP;
                $do
            }
            Role::Crease => {
                let $kind = CREASE;
                $do
            }
            Role::Bevel => {
                let $kind = BEVEL;
                $do
            }
            Role::Uv => {
                let $kind = UV;
                $do
            }
            Role::Pinned => {
                let $kind = PINNED;
                $do
            }
            Role::Colour => {
                let $kind = COLOUR;
                $do
            }
            Role::Material => {
                let $kind = MATERIAL;
                $do
            }
            Role::Smooth => {
                let $kind = SMOOTH;
                $do
            }
            Role::FaceSet => {
                let $kind = FACE_SET;
                $do
            }
            Role::Hidden => {
                let $kind = HIDDEN;
                $do
            }
            Role::Weighted => {
                let $kind = WEIGHTED;
                $do
            }
        }
    };
}

#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Flag(Arc<Vec<bool>>),
    Whole(Arc<Vec<i32>>),
    Real(Arc<Vec<f32>>),
    Two(Arc<Vec<[f32; 2]>>),
    Three(Arc<Vec<[f32; 3]>>),
    Four(Arc<Vec<[f32; 4]>>),
}
impl Values {
    pub fn len(&self) -> usize {
        match self {
            Values::Flag(v) => v.len(),
            Values::Whole(v) => v.len(),
            Values::Real(v) => v.len(),
            Values::Two(v) => v.len(),
            Values::Three(v) => v.len(),
            Values::Four(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub role: Role,
    pub name: String,
    pub values: Values,
}
impl Layer {
    pub fn is(&self, role: Role, name: &str) -> bool {
        self.role == role && self.name == name
    }
    /// The same layer for a changed mesh, whose pieces come from these pieces of the old one.
    pub(super) fn follow(&self, origins: &[Origin]) -> Layer {
        let values = of_kind!(self.role, kind => gather(kind, &self.values, origins));
        Layer { role: self.role, name: self.name.clone(), values }
    }
}
impl Role {
    /// The layers of several meshes behind one another. Each says how many values it has, and those if it has the layer.
    pub(super) fn line_up(self, parts: &[(usize, Option<&Values>)]) -> Values {
        fn all<T: Value>(kind: Kind<T>, parts: &[(usize, Option<&Values>)]) -> Values {
            let mut out = Vec::with_capacity(parts.iter().map(|p| p.0).sum());
            for (count, values) in parts {
                match values.and_then(T::read) {
                    Some(v) => out.extend_from_slice(v),
                    None => out.extend(std::iter::repeat_n(kind.plain, *count)),
                }
            }
            T::store(out)
        }
        of_kind!(self, kind => all(kind, parts))
    }
}
fn gather<T: Value>(kind: Kind<T>, old: &Values, origins: &[Origin]) -> Values {
    let old = T::read(old).unwrap_or_default();
    let at = |i: u32| old.get(i as usize).copied().unwrap_or(kind.plain);
    T::store(
        origins
            .iter()
            .map(|from| match from {
                Origin::New => kind.plain,
                Origin::Same(i) => at(*i),
                Origin::Mix(parts) => T::mix(&mut parts.iter().map(|(i, share)| (at(*i), *share))).unwrap_or(kind.plain),
            })
            .collect(),
    )
}

/// A type that layers can hold.
pub trait Value: Copy + PartialEq + Send + Sync + 'static {
    fn read(values: &Values) -> Option<&[Self]>;
    fn write(values: &mut Values) -> Option<&mut [Self]>;
    fn store(values: Vec<Self>) -> Values;
    /// One value from several, each with its share. The shares add up to 1.
    fn mix(parts: &mut dyn Iterator<Item = (Self, f32)>) -> Option<Self>;
}
/// Things that have no middle take the value with the largest share, the first of equals.
fn largest<T>(parts: &mut dyn Iterator<Item = (T, f32)>) -> Option<T> {
    parts.reduce(|best, next| if next.1 > best.1 { next } else { best }).map(|p| p.0)
}
macro_rules! value {
    ($type:ty, $slot:ident, $mix:expr) => {
        impl Value for $type {
            fn read(values: &Values) -> Option<&[Self]> {
                if let Values::$slot(v) = values { Some(v) } else { None }
            }
            fn write(values: &mut Values) -> Option<&mut [Self]> {
                if let Values::$slot(v) = values { Some(Arc::make_mut(v).as_mut_slice()) } else { None }
            }
            fn store(values: Vec<Self>) -> Values {
                Values::$slot(Arc::new(values))
            }
            fn mix(parts: &mut dyn Iterator<Item = (Self, f32)>) -> Option<Self> {
                $mix(parts)
            }
        }
    };
}
fn add<const N: usize>(parts: &mut dyn Iterator<Item = ([f32; N], f32)>) -> Option<[f32; N]> {
    parts.map(|(v, share)| v.map(|x| x * share)).reduce(|a, b| std::array::from_fn(|i| a[i] + b[i]))
}
value!(bool, Flag, largest);
value!(i32, Whole, largest);
value!(f32, Real, |parts: &mut dyn Iterator<Item = (f32, f32)>| parts.map(|(v, share)| v * share).reduce(|a, b| a + b));
value!([f32; 2], Two, add);
value!([f32; 3], Three, add);
value!([f32; 4], Four, add);
