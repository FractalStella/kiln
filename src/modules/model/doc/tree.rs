//! Who is under whom, and what follows from that: places, and what is hidden and locked.
use super::{Doc, Id, Kind, Object, Place};
use glam::Mat4;
use std::collections::BTreeSet;
use std::collections::HashMap;

impl Doc {
    /// What is right under a parent, or at the top, in order.
    pub fn children(&self, parent: Option<Id>) -> impl Iterator<Item = &Object> {
        self.objects.iter().filter(move |o| o.parent == parent)
    }
    /// The parent of a thing, the parent of that, and so on up to the top.
    pub fn above(&self, id: Id) -> impl Iterator<Item = &Object> {
        std::iter::successors(self.object(id), |o| self.object(o.parent?)).skip(1)
    }
    /// A thing and everything under it.
    pub fn branch(&self, id: Id) -> Vec<Id> {
        let mut out = vec![id];
        let mut next = 0;
        while let Some(&at) = out.get(next) {
            out.extend(self.children(Some(at)).map(|o| o.id));
            next += 1;
        }
        out
    }

    fn own_matrix(o: &Object) -> Mat4 {
        if o.kind == Kind::Folder { Mat4::IDENTITY } else { o.place.matrix() }
    }
    /// From the thing's own space to the scene's.
    pub fn world(&self, id: Id) -> Mat4 {
        let own = self.object(id).map_or(Mat4::IDENTITY, Self::own_matrix);
        self.above(id).fold(own, |m, o| Self::own_matrix(o) * m)
    }
    /// The same for every object, in the order of `objects`.
    pub fn worlds(&self) -> Vec<Mat4> {
        let index: HashMap<Id, usize> = self.objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
        let mut known: Vec<Option<Mat4>> = vec![None; self.objects.len()];
        for start in 0..self.objects.len() {
            // Up to the first one that is known, and back down.
            let up = |i: &usize| self.objects[*i].parent.and_then(|p| index.get(&p).copied());
            let mut path: Vec<usize> = vec![start];
            while let Some(i) = path.last().filter(|i| known[**i].is_none()).and_then(up) {
                path.push(i);
            }
            let mut world = Mat4::IDENTITY;
            for i in path.into_iter().rev() {
                world = *known[i].get_or_insert(world * Self::own_matrix(&self.objects[i]));
            }
        }
        known.into_iter().map(Option::unwrap_or_default).collect()
    }
    /// Puts a thing somewhere in the scene, whatever it is under.
    pub fn set_world(&mut self, id: Id, world: Mat4) {
        let parent = self.above(id).next().map_or(Mat4::IDENTITY, |p| self.world(p.id));
        let own = parent.inverse() * world;
        // A parent that is squashed flat has no way back: the thing keeps its place then.
        let Some(o) = self.object_mut(id).filter(|o| o.kind != Kind::Folder) else { return };
        let place = Place::from_matrix(own, o.place.turn);
        if place.is_finite() {
            o.place = place;
        }
    }
    /// The thing with its place in the scene, or for a folder, which has none, the first things in it that do.
    pub(super) fn standing(&self, id: Id) -> Vec<(Id, Mat4)> {
        match self.object(id) {
            Some(o) if o.kind == Kind::Folder => self.children(Some(id)).flat_map(|o| self.standing(o.id)).collect(),
            _ => vec![(id, self.world(id))],
        }
    }

    /// These things with all that they are under and all that is under them.
    pub fn with_kin(&self, ids: &BTreeSet<Id>) -> BTreeSet<Id> {
        ids.iter().flat_map(|id| self.above(*id).map(|o| o.id).chain(self.branch(*id))).collect()
    }
    /// Whether the thing shows: neither it nor anything it is under is hidden.
    pub fn is_shown(&self, id: Id) -> bool {
        self.object(id).is_some_and(|o| !o.hidden) && self.above(id).all(|o| !o.hidden)
    }
    pub fn is_locked(&self, id: Id) -> bool {
        self.object(id).is_some_and(|o| o.locked) || self.above(id).any(|o| o.locked)
    }

    /// Moves things under a parent, before one of its children or behind the last, and leaves them where they stand in
    /// the scene. What is moved along with its own parent stays under that. False, and nothing happens, when the parent
    /// is one of the things or under one.
    pub fn put_under(&mut self, ids: &[Id], parent: Option<Id>, before: Option<Id>) -> bool {
        if parent.is_some_and(|p| ids.contains(&p) || self.above(p).any(|o| ids.contains(&o.id))) {
            return false;
        }
        let roots: Vec<Id> =
            self.objects.iter().filter(|o| ids.contains(&o.id) && !self.above(o.id).any(|a| ids.contains(&a.id))).map(|o| o.id).collect();
        let stood: Vec<(Id, Mat4)> =
            roots.iter().filter(|r| self.object(**r).is_some_and(|o| o.parent != parent)).flat_map(|r| self.standing(*r)).collect();
        let is_root = |id: Id| roots.contains(&id);
        // Before one that moves as well means before the next one that does not.
        let later = self.objects.iter().skip_while(|o| Some(o.id) != before);
        let before = later.filter(|o| o.parent == parent).map(|o| o.id).find(|id| !is_root(*id));
        let (moved, rest): (Vec<Object>, Vec<Object>) = std::mem::take(&mut self.objects).into_iter().partition(|o| is_root(o.id));
        let at = before.and_then(|b| rest.iter().position(|o| o.id == b)).unwrap_or(rest.len());
        self.objects = rest;
        self.objects.splice(at..at, moved);
        for o in self.objects.iter_mut().filter(|o| roots.contains(&o.id)) {
            o.parent = parent;
        }
        for (id, world) in stood {
            self.set_world(id, world);
        }
        true
    }

    /// Puts right what only a damaged file can hold: a parent that is not there, and things that are under themselves.
    pub(super) fn mend_tree(&mut self) {
        for i in 0..self.objects.len() {
            let mut at = self.objects[i].parent;
            let mut steps = 0;
            while let Some(o) = at.and_then(|p| self.object(p)).filter(|_| steps <= self.objects.len()) {
                at = o.parent;
                steps += 1;
            }
            if at.is_some() {
                self.objects[i].parent = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/tree/tests.rs"]
mod tests;
