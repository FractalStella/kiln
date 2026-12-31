//! A mesh as bytes, for saved files: a header that says how many of everything there are, then the values one after the
//! other. Numbers are little-endian.
use super::{
    Edge, Mesh, is_face,
    layers::{Layer, Role, Values},
};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, Deserialize)]
struct Header {
    points: usize,
    edges: usize,
    faces: usize,
    corners: usize,
    layers: Vec<(Role, String)>,
}

/// Reads what `Writer` wrote. None once the bytes run out.
pub(super) struct Reader<'a>(pub &'a [u8]);
impl<'a> Reader<'a> {
    /// What `put_header` wrote.
    pub fn header<T: serde::de::DeserializeOwned>(&mut self) -> Option<T> {
        let size = *self.whole(1)?.first()?;
        serde_json::from_slice(self.take(size as usize)?).ok()
    }
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(now)
    }
    pub fn many<const N: usize, T>(&mut self, count: usize, of: impl Fn([[u8; 4]; N]) -> T) -> Option<Vec<T>> {
        let (bytes, _) = self.take(count.checked_mul(4 * N)?)?.as_chunks::<4>();
        Some(bytes.as_chunks::<N>().0.iter().map(|b| of(*b)).collect())
    }
    pub fn whole(&mut self, count: usize) -> Option<Vec<u32>> {
        self.many(count, |[b]| u32::from_le_bytes(b))
    }
    pub fn real<const N: usize>(&mut self, count: usize) -> Option<Vec<[f32; N]>> {
        self.many(count, |b| b.map(f32::from_le_bytes))
    }
}
/// The start of the bytes: how much of everything there is.
pub(super) fn put_header(out: &mut Vec<u8>, header: &impl Serialize) {
    let header = serde_json::to_vec(header).expect("numbers and names always make JSON");
    put_whole(out, [header.len() as u32]);
    out.extend(header);
}
fn put_real<const N: usize>(out: &mut Vec<u8>, values: &[[f32; N]]) {
    out.extend(values.iter().flatten().flat_map(|v| v.to_le_bytes()));
}
pub(super) fn put_places(out: &mut Vec<u8>, places: &[Vec3]) {
    out.extend(places.iter().flat_map(|p| p.to_array()).flat_map(|v| v.to_le_bytes()));
}
fn put_whole(out: &mut Vec<u8>, values: impl IntoIterator<Item = u32>) {
    out.extend(values.into_iter().flat_map(|v| v.to_le_bytes()));
}

impl Mesh {
    pub fn to_bytes(&self) -> Vec<u8> {
        let header = Header {
            points: self.points.len(),
            edges: self.edges.len(),
            faces: self.face_count(),
            corners: self.corner_count(),
            layers: self.layers.iter().map(|l| (l.role, l.name.clone())).collect(),
        };
        let mut out = vec![];
        put_header(&mut out, &header);
        put_places(&mut out, &self.points);
        put_whole(&mut out, self.edges.iter().flat_map(|e| [e.0, e.1]));
        put_whole(&mut out, self.face_start.windows(2).map(|w| w[1] - w[0]));
        put_whole(&mut out, self.corner_point.iter().copied());
        for l in &self.layers {
            match &l.values {
                Values::Flag(v) => out.extend(v.iter().map(|f| u8::from(*f))),
                Values::Whole(v) => out.extend(v.iter().flat_map(|v| v.to_le_bytes())),
                Values::Real(v) => out.extend(v.iter().flat_map(|v| v.to_le_bytes())),
                Values::Two(v) => put_real(&mut out, v),
                Values::Three(v) => put_real(&mut out, v),
                Values::Four(v) => put_real(&mut out, v),
            }
        }
        out
    }

    /// None when these are not the bytes of a sound mesh.
    pub fn from_bytes(bytes: &[u8]) -> Option<Mesh> {
        let mut from = Reader(bytes);
        let header: Header = from.header()?;
        let points: Vec<Vec3> = from.real(header.points)?.into_iter().map(Vec3::from_array).collect();
        let edges: Vec<Edge> = from.many(header.edges, |[a, b]| (u32::from_le_bytes(a), u32::from_le_bytes(b)))?;
        let sizes = from.whole(header.faces)?;
        let corner_point = from.whole(header.corners)?;
        let mut face_start = Vec::with_capacity(sizes.len() + 1);
        face_start.push(0u32);
        let mut end = 0u32;
        for size in sizes {
            let start = end;
            end = end.checked_add(size)?;
            if !is_face(corner_point.get(start as usize..end as usize)?, points.len()) {
                return None;
            }
            face_start.push(end);
        }
        if end as usize != corner_point.len() || edges.iter().any(|e| e.0 >= e.1 || e.1 as usize >= points.len()) {
            return None;
        }
        // The layers go by the numbers of the edges, so all of them come first and in their order.
        let mut mesh = Mesh::assemble(points, &edges, face_start, corner_point);
        if *mesh.edges != edges {
            return None;
        }
        for (role, name) in header.layers {
            let count = mesh.size_of(role.domain());
            let values = match role {
                Role::Seam | Role::Sharp | Role::Pinned | Role::Smooth | Role::Hidden | Role::Weighted => {
                    Values::Flag(Arc::new(from.take(count)?.iter().map(|b| *b != 0).collect()))
                }
                Role::Material | Role::FaceSet => Values::Whole(Arc::new(from.many(count, |[b]| i32::from_le_bytes(b))?)),
                Role::Weight | Role::Mask | Role::Crease | Role::Bevel => {
                    Values::Real(Arc::new(from.many(count, |[b]| f32::from_le_bytes(b))?))
                }
                Role::Uv => Values::Two(Arc::new(from.real(count)?)),
                Role::Shape => Values::Three(Arc::new(from.real(count)?)),
                Role::Colour => Values::Four(Arc::new(from.real(count)?)),
            };
            if mesh.layers.iter().any(|l| l.is(role, &name)) {
                return None;
            }
            mesh.layers.push(Layer { role, name, values });
        }
        from.0.is_empty().then_some(mesh)
    }

    /// Whether two meshes have the same edges and faces on the same points, wherever those are.
    pub fn is_shaped_as(&self, other: &Mesh) -> bool {
        self.points.len() == other.points.len()
            && self.edges == other.edges
            && self.face_start == other.face_start
            && self.corner_point == other.corner_point
    }
    /// Whether two meshes have the same points, faces and layers.
    pub fn is_same(&self, other: &Mesh) -> bool {
        let layers = |m: &Mesh| m.layers.len();
        self.bytes_beside(other) == 0 && layers(self) == layers(other)
            || self.points == other.points
                && self.edges == other.edges
                && self.face_start == other.face_start
                && self.corner_point == other.corner_point
                && layers(self) == layers(other)
                && self.layers.iter().all(|l| other.layers.iter().any(|o| o.is(l.role, &l.name) && o.values == l.values))
    }
    /// The memory of the parts that this mesh does not share with the other, for undo.
    pub fn bytes_beside(&self, other: &Mesh) -> usize {
        fn list<T>(mine: &Arc<Vec<T>>, other: Option<&Arc<Vec<T>>>) -> usize {
            if other.is_some_and(|o| Arc::ptr_eq(mine, o)) { 0 } else { size_of_val(mine.as_slice()) }
        }
        let layers = self.layers.iter().map(|l| {
            let twin = other.layers.iter().find(|o| o.is(l.role, &l.name)).map(|o| &o.values);
            macro_rules! part {
                ($slot:ident, $v:expr) => {
                    list($v, if let Some(Values::$slot(o)) = twin { Some(o) } else { None })
                };
            }
            match &l.values {
                Values::Flag(v) => part!(Flag, v),
                Values::Whole(v) => part!(Whole, v),
                Values::Real(v) => part!(Real, v),
                Values::Two(v) => part!(Two, v),
                Values::Three(v) => part!(Three, v),
                Values::Four(v) => part!(Four, v),
            }
        });
        list(&self.points, Some(&other.points))
            + list(&self.edges, Some(&other.edges))
            + list(&self.face_start, Some(&other.face_start))
            + list(&self.corner_point, Some(&other.corner_point))
            + list(&self.corner_edge, Some(&other.corner_edge))
            + layers.sum::<usize>()
            + if Arc::ptr_eq(&self.topology, &other.topology) { 0 } else { self.topology.get().map_or(0, |t| t.bytes()) }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/bytes/tests.rs"]
mod tests;
