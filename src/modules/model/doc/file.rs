//! A scene as entries of a saved file: the objects and materials as one JSON, each mesh as bytes of its own.
use super::{Body, Doc, Id, Kind, Material, Object, pictures::Picture, sheets::Sheet};
use crate::{
    gfx::gfx3d::mesh::Mesh,
    project::{
        entries::{Entries, Loaded},
        note_damage,
    },
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::Arc};

/// Not "scene.json": that is the scene of the old Model, which lives in the same kind of file until step 8 of the new one.
const SCENE: &str = "model.json";
/// The file of a picture as it was brought in, whatever its format.
fn picture_entry(id: Id) -> String {
    format!("reference/{id}")
}
fn mesh_entry(id: Id) -> String {
    format!("shape/{id}.bin")
}
/// The levels and layers sculpted on a mesh.
fn detail_entry(id: Id) -> String {
    format!("sculpt/{id}.bin")
}
/// The mesh of the level that shows, with its mask and its face sets.
fn marked_entry(id: Id) -> String {
    format!("sculpt/{id}-marked.bin")
}

#[derive(Serialize)]
struct Written<'a> {
    objects: &'a [Object],
    materials: &'a [Material],
    sheets: &'a [Sheet],
    meshes: Vec<(Id, &'a [Id])>,
    pictures: Vec<(Id, f32)>,
    last: Id,
}
#[derive(Deserialize)]
struct Read {
    objects: Vec<Object>,
    #[serde(default)]
    materials: Vec<Material>,
    #[serde(default)]
    sheets: Vec<Sheet>,
    /// The numbers of the meshes, with the materials that each has.
    #[serde(default)]
    meshes: Vec<(Id, Vec<Id>)>,
    /// The numbers of the reference pictures, and how strong each shows.
    #[serde(default)]
    pictures: Vec<(Id, f32)>,
    #[serde(default)]
    last: Id,
}

impl Doc {
    pub fn save(&self, out: &mut Entries) {
        let meshes = self.bodies.iter().map(|(id, b)| (*id, b.slots.as_slice())).collect();
        let pictures = self.pictures().map(|(id, p)| (id, p.strength())).collect();
        let Doc { objects, materials, sheets, last, .. } = self;
        out.json(SCENE, &Written { objects, materials, sheets, meshes, pictures, last: *last });
        let bytes: Vec<_> = self.bodies.par_iter().map(|(id, b)| (*id, b.mesh.to_bytes(), b.detail_bytes())).collect();
        for (id, mesh, detail) in bytes {
            out.bytes(&mesh_entry(id), mesh);
            if let Some((levels, marked)) = detail {
                out.bytes(&detail_entry(id), levels);
                marked.map(|marked| out.bytes(&marked_entry(id), marked));
            }
        }
        for (id, picture) in self.pictures() {
            out.bytes(&picture_entry(id), (*picture.file).clone());
        }
    }
    /// None when the file holds no scene of this Model. A mesh that cannot be read is reported and comes back empty, and
    /// one whose detail cannot be read comes back without.
    pub fn load(from: &Loaded) -> Option<Doc> {
        let read: Read = from.json(SCENE)?;
        let load = |(id, slots): (Id, Vec<Id>)| {
            let name = mesh_entry(id);
            let mesh = from.bytes(&name).and_then(Mesh::from_bytes).unwrap_or_else(|| {
                note_damage(name);
                Mesh::default()
            });
            let mut body = Body::new(mesh, slots);
            let name = detail_entry(id);
            if from.bytes(&name).is_some_and(|levels| !body.read_detail(levels, from.bytes(&marked_entry(id)))) {
                note_damage(name);
            }
            (id, Arc::new(body))
        };
        let bodies = read.meshes.into_par_iter().map(load).collect();
        let look = |(id, strength): (Id, f32)| {
            let name = picture_entry(id);
            let file = from.bytes(&name).map(|file| file.to_vec());
            let picture = file.clone().and_then(|file| Picture::read(id, file, strength));
            if picture.is_none() {
                note_damage(name);
            }
            Some((id, Arc::new(picture.or_else(|| Some(Picture::unread(id, file?, strength)))?)))
        };
        let pictures = read.pictures.into_par_iter().filter_map(look).collect();
        let mut doc = Doc { objects: read.objects, bodies, materials: read.materials, sheets: read.sheets, pictures, last: read.last };
        doc.mend();
        Some(doc)
    }
    fn mend(&mut self) {
        let mut seen = BTreeSet::new();
        let bodies = &self.bodies;
        let pictures = &self.pictures;
        let has_all = |o: &Object| match o.kind {
            Kind::Mesh(m) => bodies.contains_key(&m),
            Kind::Picture(p) => pictures.contains_key(&p),
            Kind::Folder | Kind::Empty => true,
        };
        self.objects.retain(|o| seen.insert(o.id) && has_all(o));
        self.mend_tree();
        self.mend_sheets();
        self.drop_unused();
        let numbers = seen
            .into_iter()
            .chain(self.bodies.keys().chain(self.pictures.keys()).copied())
            .chain(self.materials.iter().map(|m| m.id))
            .chain(self.sheets.iter().map(|s| s.id));
        self.last = numbers.fold(self.last, Id::max);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/file/tests.rs"]
mod tests;
