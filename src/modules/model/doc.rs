//! What the new Model (docs/status/tasks.md) works on: the scene with its objects, meshes and materials.
//!
//! - `tree`: folders, parents, and where objects stand.
//! - `work`: the scene with what is selected in it, and undo.
//! - `steps`: the modifiers of an object, and the finished meshes.
//! - `materials`: the materials of the scene and of a mesh.
//! - `collision`: what a game bumps into at an object.
//! - `pictures`: drawings and photos to model after.
//! - `file`: how a scene is saved.
//! - `game`: the scene as a glTF file.
//! - `import`: models from files.
//!
//! Objects are parts of one list, in the order in which the scene list shows those under the same parent. A mesh stands
//! on its own, so that linked copies of an object share it.
use crate::{
    gfx::gfx3d::{
        mesh::{Mesh, layers::MATERIAL},
        render::material::AlphaMode,
    },
    util::names::Names,
};
use glam::{EulerRot, Mat4, Quat};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

pub mod collision;
pub mod detail;
mod file;
pub mod flat;
mod game;
pub mod import;
mod materials;
pub mod pictures;
pub mod sheets;
pub mod steps;
mod tree;
pub mod work;

/// The number of an object, a mesh or a material. No two things in a scene ever have the same.
pub type Id = u32;
/// What a face without a material has instead: things are numbered from 1.
pub const NO_MATERIAL: Id = 0;

/// A number that was never given before in this run.
pub(super) fn stamp() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Kind {
    /// Holds other things, and has no place of its own.
    Folder,
    /// Shows the mesh with this number.
    Mesh(Id),
    /// A point to hang things on.
    Empty,
    /// Shows the reference picture with this number.
    Picture(Id),
}

/// Where a thing stands, seen from its parent.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Place {
    pub at: [f32; 3],
    /// In degrees around X, Y and Z, applied in the order that Godot uses: Y, X, Z.
    pub turn: [f32; 3],
    pub scale: [f32; 3],
}
impl Default for Place {
    fn default() -> Self {
        Place { at: [0.0; 3], turn: [0.0; 3], scale: [1.0; 3] }
    }
}
impl Place {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale.into(), self.rotation(), self.at.into())
    }
    pub fn rotation(&self) -> Quat {
        let [x, y, z] = self.turn.map(f32::to_radians);
        Quat::from_euler(EulerRot::YXZ, y, x, z)
    }
    /// The nearest place to a matrix. A skew, which turning a child of a stretched parent makes, is lost. Something
    /// squashed flat does not show how it is turned: it gets `flat_turn`.
    pub fn from_matrix(m: Mat4, flat_turn: [f32; 3]) -> Place {
        let (scale, turn, at) = m.to_scale_rotation_translation();
        let (y, x, z) = turn.to_euler(EulerRot::YXZ);
        let turn = [x, y, z].map(f32::to_degrees);
        let turn = if turn.iter().all(|t| t.is_finite()) { turn } else { flat_turn };
        Place { at: at.to_array(), turn, scale: scale.to_array() }
    }
    pub fn is_finite(&self) -> bool {
        [self.at, self.turn, self.scale].iter().flatten().all(|v| v.is_finite())
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Object {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    /// The folder or object it is under.
    pub parent: Option<Id>,
    #[serde(default)]
    pub place: Place,
    #[serde(default)]
    pub hidden: bool,
    /// Cannot be picked in the view.
    #[serde(default)]
    pub locked: bool,
    /// The modifiers, the first to work on top.
    #[serde(default)]
    pub steps: Vec<steps::Step>,
    #[serde(default)]
    pub collision: collision::Collision,
    /// The game only bumps into it, and never shows it.
    #[serde(default)]
    pub is_unseen: bool,
}

/// A mesh in the scene.
#[derive(Clone, Debug)]
pub struct Body {
    pub mesh: Mesh,
    /// The materials that the mesh's `MATERIAL` layer counts from.
    pub slots: Vec<Id>,
    /// The finer levels and the sculpt layers, where it has any.
    detail: Option<Arc<detail::Detail>>,
    /// Another one for every change, so that the picture is made again only then.
    key: u64,
}
impl Body {
    pub fn new(mesh: Mesh, slots: Vec<Id>) -> Body {
        Body { mesh, slots, detail: None, key: stamp() }
    }
    pub fn key(&self) -> u64 {
        self.key
    }
    /// For a mesh that takes this one in: which of its materials, `own`, each slot of this one becomes. New ones are
    /// added to `own`.
    pub fn slots_in(&self, own: &mut Vec<Id>) -> Vec<i32> {
        let used = self.mesh.layer(MATERIAL, "").into_iter().flatten().copied().max().unwrap_or(0).max(0) as usize + 1;
        let material = |slot: usize| self.slots.get(slot).copied().unwrap_or(NO_MATERIAL);
        let theirs: Vec<Id> = (0..used.max(self.slots.len())).map(material).collect();
        if own.is_empty() {
            if theirs.iter().all(|m| *m == NO_MATERIAL) {
                return vec![0; theirs.len()];
            }
            // Faces without a material must not get the first of the other mesh.
            own.push(NO_MATERIAL);
        }
        let mut slot = |m: Id| {
            own.iter().position(|o| *o == m).unwrap_or_else(|| {
                own.push(m);
                own.len() - 1
            }) as i32
        };
        theirs.into_iter().map(&mut slot).collect()
    }
}
impl PartialEq for Body {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    pub id: Id,
    pub name: String,
    pub colour: [f32; 3],
    pub roughness: f32,
    pub metal: f32,
    pub glow: [f32; 3],
    pub glow_strength: f32,
    pub alpha: AlphaMode,
    /// How solid a point of a cut-out picture has to be to show.
    pub cutoff: f32,
    pub double_sided: bool,
    /// The sheet that it is painted on.
    pub sheet: Option<Id>,
}
impl Default for Material {
    fn default() -> Self {
        Material {
            id: 0,
            name: String::new(),
            colour: [0.8; 3],
            roughness: 0.5,
            metal: 0.0,
            glow: [0.0; 3],
            glow_strength: 1.0,
            alpha: AlphaMode::Opaque,
            cutoff: 0.5,
            double_sided: false,
            sheet: None,
        }
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Doc {
    objects: Vec<Object>,
    bodies: BTreeMap<Id, Arc<Body>>,
    pub materials: Vec<Material>,
    sheets: Vec<sheets::Sheet>,
    pictures: BTreeMap<Id, Arc<pictures::Picture>>,
    last: Id,
}

impl Doc {
    /// A number that nothing in the scene has.
    fn next(&mut self) -> Id {
        // A damaged file can hold the highest number there is: then it goes on with the lowest free one.
        loop {
            self.last = self.last.wrapping_add(1);
            let id = self.last;
            let taken = self.bodies.contains_key(&id)
                || self.pictures.contains_key(&id)
                || self.object(id).is_some()
                || self.materials.iter().any(|m| m.id == id)
                || self.sheet(id).is_some();
            if !taken {
                return id;
            }
        }
    }
    pub fn objects(&self) -> &[Object] {
        &self.objects
    }
    pub fn object(&self, id: Id) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    /// To change an object's name, place and such. Its parent changes with `put_under`.
    pub fn object_mut(&mut self, id: Id) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }
    /// The number of the mesh that an object shows.
    pub fn mesh_of(&self, object: Id) -> Option<Id> {
        match self.object(object)?.kind {
            Kind::Mesh(mesh) => Some(mesh),
            Kind::Folder | Kind::Empty | Kind::Picture(_) => None,
        }
    }
    pub fn body(&self, mesh: Id) -> Option<&Body> {
        self.bodies.get(&mesh).map(|b| &**b)
    }
    pub fn other_bodies(&self, mesh: Id) -> impl Iterator<Item = &Body> {
        self.bodies.iter().filter(move |(id, _)| **id != mesh).map(|(_, b)| &**b)
    }
    /// To change a mesh or its slots. Everything that shows it changes along.
    pub fn body_mut(&mut self, mesh: Id) -> Option<&mut Body> {
        let body = Arc::make_mut(self.bodies.get_mut(&mesh)?);
        body.key = stamp();
        Some(body)
    }
    /// The objects that show this mesh: more than one are linked copies.
    pub fn users(&self, mesh: Id) -> impl Iterator<Item = &Object> {
        self.objects.iter().filter(move |o| o.kind == Kind::Mesh(mesh))
    }
    fn add_body(&mut self, body: Body) -> Id {
        let id = self.next();
        self.bodies.insert(id, Arc::new(body));
        id
    }

    /// A name for a new thing: this one, or with the next free number behind it.
    fn free_name(&self, name: &str) -> String {
        self.names().free(name)
    }
    fn names(&self) -> Names {
        Names::new(self.objects.iter().map(|o| o.name.as_str()))
    }
    /// Adds a thing as the last one under its parent.
    pub fn add(&mut self, name: &str, kind: Kind, parent: Option<Id>, place: Place) -> Id {
        let name = self.free_name(name);
        self.push(name, kind, parent, place)
    }
    /// `name` must be free.
    fn push(&mut self, name: String, kind: Kind, parent: Option<Id>, place: Place) -> Id {
        let id = self.next();
        self.objects.push(Object {
            id,
            name,
            kind,
            parent,
            place,
            hidden: false,
            locked: false,
            steps: vec![],
            collision: Default::default(),
            is_unseen: false,
        });
        id
    }
    pub fn add_mesh(&mut self, name: &str, mesh: Mesh, slots: Vec<Id>, parent: Option<Id>, place: Place) -> Id {
        let body = self.add_body(Body::new(mesh, slots));
        self.add(name, Kind::Mesh(body), parent, place)
    }
    pub fn add_material(&mut self, name: &str) -> Id {
        let id = self.next();
        let name = crate::util::text::numbered_name(name, " ", |n| self.materials.iter().any(|m| m.name == n));
        self.materials.push(Material { id, name, ..Default::default() });
        id
    }

    /// Takes things out. What was under them moves up to where they were, and stays where it stands.
    pub fn remove(&mut self, ids: &[Id]) {
        let gone = |parent: Option<Id>| parent.filter(|p| ids.contains(p));
        let orphans: Vec<Id> = self.objects.iter().filter(|o| !ids.contains(&o.id) && gone(o.parent).is_some()).map(|o| o.id).collect();
        let stood: Vec<(Id, Mat4)> = orphans.iter().flat_map(|id| self.standing(*id)).collect();
        for id in orphans {
            let parent = self.above(id).find(|o| !ids.contains(&o.id)).map(|o| o.id);
            if let Some(o) = self.object_mut(id) {
                o.parent = parent;
            }
        }
        for (id, world) in stood {
            self.set_world(id, world);
        }
        self.objects.retain(|o| !ids.contains(&o.id));
        self.drop_unused();
    }
    fn drop_unused(&mut self) {
        let objects = &self.objects;
        self.bodies.retain(|id, _| objects.iter().any(|o| o.kind == Kind::Mesh(*id)));
        self.pictures.retain(|id, _| objects.iter().any(|o| o.kind == Kind::Picture(*id)));
    }
    /// Copies things to the same place, each right behind its original. A copy whose parent is copied too goes under
    /// that copy. Returns each original with its copy.
    pub fn duplicate(&mut self, ids: &[Id], linked: bool) -> Vec<(Id, Id)> {
        let mut made: Vec<(Id, Id)> = vec![];
        let mut meshes: Vec<(Id, Id)> = vec![];
        let originals: Vec<Object> = self.objects.iter().filter(|o| ids.contains(&o.id)).cloned().collect();
        for original in originals {
            let kind = match original.kind {
                // Copies of linked copies stay linked to each other.
                Kind::Mesh(mesh) if !linked => match meshes.iter().find(|m| m.0 == mesh) {
                    Some((_, copy)) => Kind::Mesh(*copy),
                    None => {
                        let copy = self.copy_body(mesh).unwrap_or(mesh);
                        meshes.push((mesh, copy));
                        Kind::Mesh(copy)
                    }
                },
                kind => kind,
            };
            let from = original.id;
            let copy = Object { id: self.next(), name: self.free_name(&original.name), kind, ..original };
            made.push((from, copy.id));
            let after = self.objects.iter().position(|o| o.id == from).map_or(self.objects.len(), |i| i + 1);
            self.objects.insert(after, copy);
        }
        for &(_, copy) in &made {
            if let Some(o) = self.object_mut(copy) {
                let there = |id: Id| made.iter().find(|m| m.0 == id).map_or(id, |m| m.1);
                o.parent = o.parent.map(there);
                // A cutter that is copied too cuts the copy.
                o.steps.iter_mut().filter_map(|s| s.what.other_mut()).for_each(|id| *id = there(*id));
            }
        }
        made
    }
    fn copy_body(&mut self, mesh: Id) -> Option<Id> {
        let body = Body { key: stamp(), ..self.body(mesh)?.clone() };
        Some(self.add_body(body))
    }
    /// Gives an object a mesh of its own, so that its linked copies no longer change with it.
    pub fn unlink(&mut self, object: Id) {
        let Some(mesh) = self.mesh_of(object).filter(|m| self.users(*m).count() > 1) else { return };
        let Some(own) = self.copy_body(mesh) else { return };
        if let Some(o) = self.object_mut(object) {
            o.kind = Kind::Mesh(own);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/model/doc/tests.rs"]
mod tests;
