//! A scene as entries of a saved file: the objects and materials as one JSON, each mesh as bytes of its own.
use super::{Body, Doc, Id, Kind, Material, Object};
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
fn mesh_entry(id: Id) -> String {
    format!("shape/{id}.bin")
}

#[derive(Serialize)]
struct Written<'a> {
    objects: &'a [Object],
    materials: &'a [Material],
    meshes: Vec<(Id, &'a [Id])>,
    last: Id,
}
#[derive(Deserialize)]
struct Read {
    objects: Vec<Object>,
    #[serde(default)]
    materials: Vec<Material>,
    /// The numbers of the meshes, with the materials that each has.
    #[serde(default)]
    meshes: Vec<(Id, Vec<Id>)>,
    #[serde(default)]
    last: Id,
}

impl Doc {
    pub fn save(&self, out: &mut Entries) {
        let meshes = self.bodies.iter().map(|(id, b)| (*id, b.slots.as_slice())).collect();
        out.json(SCENE, &Written { objects: &self.objects, materials: &self.materials, meshes, last: self.last });
        let bytes: Vec<(Id, Vec<u8>)> = self.bodies.par_iter().map(|(id, b)| (*id, b.mesh.to_bytes())).collect();
        for (id, bytes) in bytes {
            out.bytes(&mesh_entry(id), bytes);
        }
    }
    /// None when the file holds no scene of this Model. A mesh that cannot be read is reported and comes back empty.
    pub fn load(from: &Loaded) -> Option<Doc> {
        let read: Read = from.json(SCENE)?;
        let load = |(id, slots): (Id, Vec<Id>)| {
            let name = mesh_entry(id);
            let mesh = from.bytes(&name).and_then(Mesh::from_bytes).unwrap_or_else(|| {
                note_damage(name);
                Mesh::default()
            });
            (id, Arc::new(Body::new(mesh, slots)))
        };
        let bodies = read.meshes.into_par_iter().map(load).collect();
        let mut doc = Doc { objects: read.objects, bodies, materials: read.materials, last: read.last };
        doc.mend();
        Some(doc)
    }
    fn mend(&mut self) {
        let mut seen = BTreeSet::new();
        let bodies = &self.bodies;
        self.objects.retain(|o| seen.insert(o.id) && if let Kind::Mesh(m) = o.kind { bodies.contains_key(&m) } else { true });
        self.mend_tree();
        self.drop_unused();
        let numbers = seen.into_iter().chain(self.bodies.keys().copied()).chain(self.materials.iter().map(|m| m.id));
        self.last = numbers.fold(self.last, Id::max);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/file/tests.rs"]
mod tests;
