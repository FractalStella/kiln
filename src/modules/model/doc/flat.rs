//! What the UV view works on: one UV map of each mesh, and what is chosen of it.
use super::{Doc, Id, work::State};
use crate::gfx::gfx3d::mesh::{
    Mesh,
    choice::{Choice, Element},
    layers::Role,
    shapes::FIRST_UV,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Flat {
    /// Whether the UV view has a selection of its own, or shows that of the 3D view.
    pub is_apart: bool,
    /// The corners of faces chosen by themselves, with how many the mesh had: after a tool the numbers mean others.
    corners: BTreeMap<Id, (usize, Arc<BTreeSet<u32>>)>,
    /// The map worked on, where that is not the first.
    maps: BTreeMap<Id, String>,
}
impl Flat {
    /// Lets go of what the meshes no longer have.
    pub(super) fn settle(&mut self, doc: &Doc) {
        let mesh = |id: &Id| doc.body(*id).map(|b| &b.mesh);
        self.corners.retain(|id, (count, _)| mesh(id).is_some_and(|m| m.corner_count() == *count));
        self.maps.retain(|id, name| mesh(id).is_some_and(|m| uv_maps(m).contains(&name.as_str())));
    }
}

impl State {
    /// The name of the UV map that is worked on.
    pub fn uv_map(&self, mesh: Id) -> String {
        let first = || uv_maps(&self.doc.body(mesh)?.mesh).first().map(|name| (*name).to_owned());
        self.selection.flat.maps.get(&mesh).cloned().or_else(first).unwrap_or_else(|| FIRST_UV.to_owned())
    }
    pub fn set_uv_map(&mut self, mesh: Id, name: &str) {
        self.selection.flat.maps.insert(mesh, name.to_owned());
    }
    /// The chosen corners in the UV view, those of hidden faces left out.
    pub fn uv_corners(&self, mesh: Id) -> BTreeSet<u32> {
        let Some(body) = self.doc.body(mesh) else { return BTreeSet::new() };
        let is_shown = |c: &u32| !body.mesh.is_hidden(Element::Face, body.mesh.topology().corner_face[*c as usize]);
        let own = || self.selection.flat.corners.get(&mesh).map(|(_, corners)| corners.iter().copied().filter(is_shown).collect());
        let shared = || self.choice(mesh).map(|c| corners_of(c, &body.mesh).into_iter().filter(is_shown).collect());
        if self.selection.flat.is_apart { own() } else { shared() }.unwrap_or_default()
    }
    /// Chooses corners in the UV view alone.
    pub fn set_uv_corners(&mut self, mesh: Id, corners: BTreeSet<u32>) {
        if let Some(body) = self.doc.body(mesh) {
            self.selection.flat.corners.insert(mesh, (body.mesh.corner_count(), Arc::new(corners)));
        }
    }
    /// Gives the UV view a selection of its own, which starts as what is chosen now, or takes it away.
    pub fn set_uv_apart(&mut self, is_apart: bool) {
        if let Some((_, mesh)) = self.edited().filter(|_| is_apart) {
            let corners = self.uv_corners(mesh);
            self.set_uv_corners(mesh, corners);
        }
        self.selection.flat.is_apart = is_apart;
    }
}

/// The names of a mesh's UV maps, the one that the picture shows first.
pub fn uv_maps(mesh: &Mesh) -> Vec<&str> {
    mesh.layers().iter().filter(|l| l.role == Role::Uv).map(|l| l.name.as_str()).collect()
}
/// The corners of what is chosen in the 3D view: all of each chosen face, and of points and edges those in every face
/// there.
fn corners_of(choice: &Choice, mesh: &Mesh) -> BTreeSet<u32> {
    match choice.kind() {
        Element::Face => mesh.corners_of(choice.pieces()),
        Element::Point => choice.pieces().iter().flat_map(|p| mesh.topology().point_corners.row(*p)).copied().collect(),
        Element::Edge => {
            let along = |e: &u32| mesh.topology().edge_corners.row(*e).iter().flat_map(|c| [*c, mesh.next_corner(*c)]);
            choice.pieces().iter().flat_map(along).collect()
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/flat/tests.rs"]
mod tests;
