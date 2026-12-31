//! The modifiers of an object, and the finished meshes that they make.
use super::{Body, Doc, Id, Kind, collision::Collision};
use crate::gfx::gfx3d::{
    mesh::{
        Mesh,
        modify::{self, Others, Trouble},
    },
    render::hash64,
};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
};

pub type Modifier = modify::Modifier<Id>;

/// One modifier in an object's list, which works from the top down.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Step {
    pub what: Modifier,
    /// Whether it works in the view, while the mesh is edited, and in the game.
    pub on_screen: bool,
    pub in_edit: bool,
    pub in_game: bool,
}
impl Step {
    pub fn new(what: Modifier) -> Step {
        Step { what, on_screen: true, in_edit: true, in_game: true }
    }
    fn works(&self, on: Stage) -> bool {
        match on {
            Stage::Screen => self.on_screen,
            Stage::Edit => self.on_screen && self.in_edit,
            Stage::Game => self.in_game,
        }
    }
}

/// What a finished mesh is for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stage {
    Screen,
    Edit,
    Game,
}

/// A mesh with all modifiers done. One that could not work is left out, and named by its place in the list.
#[derive(Clone, Debug)]
pub struct Finished {
    pub body: Body,
    pub troubles: Vec<(usize, Trouble)>,
}

/// The rest of the scene, seen from one object.
struct Around<'a> {
    doc: &'a Doc,
    on: Stage,
    /// The objects that wait for this one to be finished: none of them can be asked for.
    waiting: &'a [Id],
    back: Mat4,
    slots: RefCell<Vec<Id>>,
}
impl Others<Id> for Around<'_> {
    fn place(&self, id: Id) -> Option<Mat4> {
        self.doc.object(id)?;
        Some(self.back * self.doc.world(id))
    }
    fn body(&self, id: Id) -> Option<(Mesh, Vec<i32>)> {
        if self.waiting.contains(&id) {
            return None;
        }
        // An object that is being edited does not change what others take from it.
        let stage = if self.on == Stage::Edit { Stage::Screen } else { self.on };
        let body = self.doc.finish(id, stage, self.waiting)?.body;
        let slots = body.slots_in(&mut self.slots.borrow_mut());
        Some((body.mesh, slots))
    }
}

impl Doc {
    /// The mesh of an object with its modifiers done. None for one that has no mesh.
    pub fn finished(&self, id: Id, on: Stage) -> Option<Finished> {
        self.finish(id, on, &[])
    }
    fn finish(&self, id: Id, on: Stage, waiting: &[Id]) -> Option<Finished> {
        let object = self.object(id)?;
        let body = self.body(self.mesh_of(id)?)?;
        let steps = object.steps.iter().enumerate().filter(|(_, s)| s.works(on));
        let waiting: Vec<Id> = waiting.iter().copied().chain([id]).collect();
        let around = Around { doc: self, on, waiting: &waiting, back: self.world(id).inverse(), slots: RefCell::new(body.slots.clone()) };
        let (mut mesh, mut troubles) = (body.mesh.clone(), vec![]);
        for (i, step) in steps {
            match step.what.apply(&mesh, &around) {
                Ok(done) => mesh = done,
                Err(trouble) => troubles.push((i, trouble)),
            }
        }
        Some(Finished { body: Body::new(mesh, around.slots.into_inner()), troubles })
    }
    /// Changes whenever the finished mesh of an object may.
    fn finished_key(&self, id: Id, on: Stage, waiting: &[Id]) -> u64 {
        let mut key = 0;
        let Some(object) = self.object(id).filter(|_| !waiting.contains(&id)) else { return key };
        hash64(&mut key, self.mesh_of(id).and_then(|m| self.body(m)).map_or(0, Body::key));
        let waiting: Vec<Id> = waiting.iter().copied().chain([id]).collect();
        for (i, step) in object.steps.iter().enumerate().filter(|(_, s)| s.works(on)) {
            // Its place in the list goes with its trouble.
            hash64(&mut key, i as u64);
            let mut settings = DefaultHasher::new();
            format!("{:?}", step.what).hash(&mut settings);
            hash64(&mut key, settings.finish());
            let Some(other) = step.what.other() else { continue };
            let place = self.object(other).map(|_| self.world(id).inverse() * self.world(other));
            place.unwrap_or(Mat4::ZERO).to_cols_array().iter().for_each(|x| hash64(&mut key, u64::from(x.to_bits())));
            if matches!(step.what, Modifier::Boolean { .. }) {
                hash64(&mut key, self.finished_key(other, if on == Stage::Edit { Stage::Screen } else { on }, &waiting));
            }
        }
        key
    }

    /// Puts one modifier into the mesh for good and takes it off the list. Linked copies keep the old mesh.
    pub fn apply_step(&mut self, id: Id, at: usize) -> Result<(), Trouble> {
        let mut alone = self.clone();
        let Some(o) = alone.object_mut(id).filter(|o| at < o.steps.len()) else { return Ok(()) };
        let step = o.steps.swap_remove(at);
        o.steps = vec![Step::new(step.what)];
        let Some(done) = alone.finished(id, Stage::Screen) else { return Ok(()) };
        if let Some((_, trouble)) = done.troubles.first() {
            return Err(*trouble);
        }
        self.unlink(id);
        if let Some(body) = self.mesh_of(id).and_then(|mesh| self.body_mut(mesh)) {
            *body = done.body;
        }
        if let Some(o) = self.object_mut(id) {
            o.steps.remove(at);
        }
        Ok(())
    }
    /// The objects that one could take something from without going round in a circle.
    pub fn can_lend_to(&self, id: Id) -> impl Iterator<Item = &super::Object> {
        self.objects().iter().filter(move |o| o.id != id && matches!(o.kind, Kind::Mesh(_)) && !self.needs(o.id, id, 0))
    }
    fn needs(&self, id: Id, other: Id, depth: usize) -> bool {
        let steps = self.object(id).map_or(&[][..], |o| &o.steps);
        // Deeper than there are objects is a circle that a file brought along.
        depth <= self.objects().len()
            && steps
                .iter()
                .filter(|s| matches!(s.what, Modifier::Boolean { .. }))
                .filter_map(|s| s.what.other())
                .any(|o| o == other || self.needs(o, other, depth + 1))
    }
}

/// The finished meshes that are on the screen, made again only when something about them changes.
#[derive(Default)]
pub struct Results {
    /// The object that is sculpted now, and its mesh as the brushes have it, without modifiers.
    pub sculpted: Option<(Id, Body)>,
    done: BTreeMap<Id, (u64, Finished)>,
    /// The lines of the collisions, by the mesh, the shape and the scale that they were made for.
    collisions: BTreeMap<Id, ((u64, Collision, [u32; 3]), Vec<[Vec3; 2]>)>,
}
impl Results {
    /// `edited`: the object whose mesh is edited.
    pub fn update(&mut self, doc: &Doc, edited: Option<Id>) {
        self.done.retain(|id, _| doc.object(*id).is_some_and(|o| !o.steps.is_empty()));
        for o in doc.objects().iter().filter(|o| !o.steps.is_empty()) {
            let stage = if edited == Some(o.id) { Stage::Edit } else { Stage::Screen };
            let mut key = doc.finished_key(o.id, stage, &[]);
            hash64(&mut key, u64::from(stage == Stage::Edit));
            if self.done.get(&o.id).is_some_and(|(was, _)| *was == key) {
                continue;
            }
            if let Some(done) = doc.finished(o.id, stage) {
                self.done.insert(o.id, (key, done));
            }
        }
        self.collisions.retain(|id, _| doc.object(*id).is_some_and(|o| o.collision != Collision::None));
        for o in doc.objects().iter().filter(|o| o.collision != Collision::None) {
            let Some(body) = self.body_of(doc, o.id) else { continue };
            let (scale, ..) = doc.world(o.id).to_scale_rotation_translation();
            let seen = if o.collision.is_round() { scale } else { Vec3::ONE };
            let key = (body.key(), o.collision, seen.to_array().map(f32::to_bits));
            if self.collisions.get(&o.id).is_none_or(|(was, _)| *was != key) {
                let lines = o.collision.lines(body, seen);
                self.collisions.insert(o.id, (key, lines));
            }
        }
    }
    /// None for an object without modifiers.
    pub fn of(&self, id: Id) -> Option<&Finished> {
        self.done.get(&id).map(|(_, done)| done)
    }
    /// The lines of what the game bumps into at an object, in its own space.
    pub fn collision_of(&self, id: Id) -> &[[Vec3; 2]] {
        self.collisions.get(&id).map_or(&[], |(_, lines)| lines)
    }
    /// The mesh of an object as it is seen.
    pub fn body_of<'a>(&'a self, doc: &'a Doc, id: Id) -> Option<&'a Body> {
        if let Some((_, body)) = self.sculpted.as_ref().filter(|(object, _)| *object == id) {
            return Some(body);
        }
        self.of(id).map(|done| &done.body).or_else(|| match doc.object(id)?.kind {
            Kind::Mesh(mesh) => doc.body(mesh),
            Kind::Picture(picture) => doc.picture(picture).map(|p| &p.body),
            Kind::Folder | Kind::Empty => None,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/steps/tests.rs"]
mod tests;
