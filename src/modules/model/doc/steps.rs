//! The modifiers of an object, and the finished meshes that they make.
use super::{Body, Doc, Id, Kind};
use crate::gfx::gfx3d::{
    mesh::{
        Mesh,
        modify::{self, Others, Trouble},
    },
    render::hash64,
};
use glam::Mat4;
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
        let Body { mesh, slots: theirs, .. } = self.doc.finish(id, stage, self.waiting)?.body;
        let mut own = self.slots.borrow_mut();
        if own.is_empty() && !theirs.is_empty() {
            // Faces without a material must not get the first of the other object.
            own.push(super::NO_MATERIAL);
        }
        let slot = |m: Id| {
            own.iter().position(|o| *o == m).unwrap_or_else(|| {
                own.push(m);
                own.len() - 1
            }) as i32
        };
        Some((mesh, theirs.into_iter().map(slot).collect()))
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
        for step in object.steps.iter().filter(|s| s.works(on)) {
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
        let Some(done) = alone.finished(id, Stage::Game) else { return Ok(()) };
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
pub struct Results(BTreeMap<Id, (u64, Finished)>);
impl Results {
    /// `edited`: the object whose mesh is edited.
    pub fn update(&mut self, doc: &Doc, edited: Option<Id>) {
        self.0.retain(|id, _| doc.object(*id).is_some_and(|o| !o.steps.is_empty()));
        for o in doc.objects().iter().filter(|o| !o.steps.is_empty()) {
            let stage = if edited == Some(o.id) { Stage::Edit } else { Stage::Screen };
            let mut key = doc.finished_key(o.id, stage, &[]);
            hash64(&mut key, u64::from(stage == Stage::Edit));
            if self.0.get(&o.id).is_some_and(|(was, _)| *was == key) {
                continue;
            }
            if let Some(done) = doc.finished(o.id, stage) {
                self.0.insert(o.id, (key, done));
            }
        }
    }
    /// None for an object without modifiers.
    pub fn of(&self, id: Id) -> Option<&Finished> {
        self.0.get(&id).map(|(_, done)| done)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/steps/tests.rs"]
mod tests;
