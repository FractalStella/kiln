//! The materials of a scene, and which of them a mesh has. A face knows its material by the place in its mesh's list.
use super::{Body, Doc, Id, Material};
use crate::gfx::gfx3d::mesh::layers::MATERIAL;

impl Doc {
    pub fn material(&self, id: Id) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }
    pub fn material_mut(&mut self, id: Id) -> Option<&mut Material> {
        self.materials.iter_mut().find(|m| m.id == id)
    }
    /// How many meshes have a material.
    pub fn meshes_with(&self, material: Id) -> usize {
        self.bodies.values().filter(|b| b.slots.contains(&material)).count()
    }
    /// Takes a material off a mesh. Its faces go to the one before it, or to the new first one.
    pub fn remove_slot(&mut self, mesh: Id, at: usize) {
        if self.body(mesh).is_some_and(|b| at < b.slots.len())
            && let Some(body) = self.body_mut(mesh)
        {
            body.remove_slot(at);
        }
    }
    /// Takes a material out of the scene, and off every mesh.
    pub fn delete_material(&mut self, id: Id) {
        self.materials.retain(|m| m.id != id);
        self.drop_unused_sheets();
        let with: Vec<Id> = self.bodies.iter().filter(|(_, b)| b.slots.contains(&id)).map(|(mesh, _)| *mesh).collect();
        for body in with {
            while let Some(at) = self.body(body).and_then(|b| b.slots.iter().position(|s| *s == id)) {
                self.remove_slot(body, at);
            }
        }
    }
}
impl Body {
    fn remove_slot(&mut self, at: usize) {
        self.slots.remove(at);
        if self.mesh.layer(MATERIAL, "").is_none() {
            return;
        }
        let at = at as i32;
        for slot in self.mesh.layer_mut(MATERIAL, "") {
            if *slot > 0 && *slot >= at {
                *slot -= 1;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/materials/tests.rs"]
mod tests;
