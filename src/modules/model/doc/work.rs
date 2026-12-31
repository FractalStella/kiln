//! The scene as it is worked on: with what is selected, the mode, and undo. Like in Blender, selecting is a step too.
use super::{Doc, Id, flat::Flat, stamp};
use crate::{
    gfx::gfx3d::mesh::choice::{Choice, Element},
    ui::history::{Snapshot, Steps},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const MOST_STEPS: usize = 200;
const MOST_BYTES: usize = 512 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mode {
    #[default]
    Object,
    /// Points, edges and faces of the active object's mesh.
    Edit,
}

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Selection {
    objects: BTreeSet<Id>,
    /// The one selected last, which the panels show. It can stay so when it is no longer selected.
    active: Option<Id>,
    mode: Mode,
    element: Element,
    /// What is chosen of each mesh, kept while another one is edited.
    choices: BTreeMap<Id, Arc<Choice>>,
    /// What the view leaves out while the rest is worked on by itself. A new thing is not among it, so it shows.
    aside: BTreeSet<Id>,
    pub flat: Flat,
}
impl Selection {
    /// Whether only a part of the scene is on view.
    pub fn is_isolated(&self) -> bool {
        !self.aside.is_empty()
    }
    pub fn objects(&self) -> &BTreeSet<Id> {
        &self.objects
    }
    pub fn active(&self) -> Option<Id> {
        self.active
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn element(&self) -> Element {
        self.element
    }
    /// A click on an object. With `add`, a second click on the active one takes it out again.
    pub fn click(&mut self, id: Id, add: bool) {
        if add && self.active == Some(id) && self.objects.remove(&id) {
            return;
        }
        if !add {
            self.objects.clear();
        }
        self.objects.insert(id);
        self.active = Some(id);
    }
    /// Selects exactly these. The active one stays when it is among them, else the last one is.
    pub fn set(&mut self, ids: impl IntoIterator<Item = Id>) {
        let ids: Vec<Id> = ids.into_iter().collect();
        self.active = self.active.filter(|a| ids.is_empty() || ids.contains(a)).or(ids.last().copied());
        self.objects = ids.into_iter().collect();
    }
}

/// What one step of undo brings back.
#[derive(Clone, Default, Debug)]
pub struct State {
    pub doc: Doc,
    pub selection: Selection,
    /// Another one for every scene that differs from the last, and the old one again after undo.
    revision: u64,
}
impl State {
    /// The object whose mesh is edited, and the mesh.
    pub fn edited(&self) -> Option<(Id, Id)> {
        let active = self.selection.active.filter(|_| self.selection.mode == Mode::Edit)?;
        Some((active, self.doc.mesh_of(active)?))
    }
    /// The number `Work::revision` answers.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// What is chosen of a mesh.
    pub fn choice(&self, mesh: Id) -> Option<&Choice> {
        self.selection.choices.get(&mesh).map(|c| &**c)
    }
    pub fn set_choice(&mut self, mesh: Id, choice: Choice) {
        self.selection.choices.insert(mesh, Arc::new(choice));
    }
    /// Goes into Edit mode or back. False when the active object has no mesh to edit.
    pub fn set_mode(&mut self, mode: Mode) -> bool {
        let mesh = self.selection.active.and_then(|a| self.doc.mesh_of(a));
        if mode == Mode::Edit && mesh.is_none() {
            return false;
        }
        self.selection.mode = mode;
        true
    }
    /// Works by points, edges or faces from now on, and keeps what is chosen as well as those can say it.
    pub fn set_element(&mut self, element: Element) {
        self.selection.element = element;
    }
    /// Whether the view shows a thing.
    pub fn is_shown(&self, id: Id) -> bool {
        self.doc.is_shown(id) && !self.selection.aside.contains(&id)
    }
    /// Shows nothing but what is selected, or everything again. False when nothing is selected.
    pub fn turn_isolated(&mut self) -> bool {
        if self.selection.is_isolated() {
            self.selection.aside.clear();
            return true;
        }
        let kept = self.doc.with_kin(&self.selection.objects);
        if kept.is_empty() {
            return false;
        }
        self.selection.aside = self.doc.objects().iter().map(|o| o.id).filter(|id| !kept.contains(id)).collect();
        true
    }
    /// Makes the selection fit the scene after any change: what is gone is not selected, and the mesh that is edited has
    /// a choice of the right kind.
    fn settle(&mut self) {
        let Selection { objects, active, choices, aside, flat, .. } = &mut self.selection;
        // With nothing left on view, everything is.
        if self.doc.objects().iter().all(|o| aside.contains(&o.id)) {
            aside.clear();
        }
        flat.settle(&self.doc);
        aside.retain(|id| self.doc.object(*id).is_some());
        objects.retain(|id| self.doc.object(*id).is_some());
        *active = active.filter(|id| self.doc.object(*id).is_some());
        choices.retain(|mesh, _| self.doc.body(*mesh).is_some());
        for (mesh, choice) in choices {
            if let Some(body) = self.doc.body(*mesh).filter(|b| !choice.fits(&b.mesh)) {
                Arc::make_mut(choice).fit(&body.mesh);
            }
        }
        let Some((_, mesh)) = self.edited() else {
            self.selection.mode = Mode::Object;
            return;
        };
        let element = self.selection.element;
        let Some(body) = self.doc.body(mesh) else { return };
        let mut choice = self.choice(mesh).cloned().unwrap_or_else(|| Choice::new(element, []));
        choice.become_kind(element, &body.mesh);
        if self.choice(mesh) != Some(&choice) {
            self.set_choice(mesh, choice);
        }
    }
    /// The memory that this state holds and the other does not.
    fn bytes_beside(&self, other: &State) -> usize {
        let meshes = self.doc.bodies.iter().map(|(id, body)| body.bytes_beside(other.doc.body(*id)));
        let pictures = self.doc.pictures().filter(|(id, p)| other.doc.picture(*id).is_none_or(|twin| twin != *p));
        let pictures: usize = pictures.map(|(_, p)| p.bytes()).sum();
        let baked = self.doc.sheets().iter().filter_map(|s| Some((s.id, s.under.as_ref()?)));
        let baked = baked.filter(|(id, n)| other.doc.sheet(*id).and_then(|s| s.under.as_ref()) != Some(*n));
        let pictures = pictures + baked.map(|(_, n)| n.px().len()).sum::<usize>();
        // A piece of a choice takes about as much as its number and its share of the tree.
        let choices = self.selection.choices.iter().filter(|(id, c)| other.selection.choices.get(id).is_none_or(|o| !Arc::ptr_eq(c, o)));
        let pieces: usize = choices.map(|(_, c)| c.pieces().len()).sum();
        meshes.sum::<usize>() + pictures + pieces * 2 * size_of::<u32>() + size_of_val(self.doc.objects.as_slice())
    }
}

/// The state and its undo. Everything that changes the scene goes through `change`, or through `begin` and `finish` for
/// what goes on over many frames, such as a drag.
pub struct Work {
    state: State,
    steps: Steps<State>,
    /// The state before the change that is going on.
    before: Option<State>,
}
impl Default for Work {
    fn default() -> Self {
        Work::new(Doc::default())
    }
}
impl Work {
    pub fn new(doc: Doc) -> Work {
        let state = State { doc, selection: Selection::default(), revision: stamp() };
        Work { state, steps: Steps::new(MOST_STEPS, MOST_BYTES), before: None }
    }
    pub fn state(&self) -> &State {
        &self.state
    }
    pub fn doc(&self) -> &Doc {
        &self.state.doc
    }
    pub fn selection(&self) -> &Selection {
        &self.state.selection
    }
    /// What `Tab::revision` answers: another number whenever the scene is another, but not for a selection.
    pub fn revision(&self) -> u64 {
        self.state.revision
    }

    /// One change, as one step of undo. No step when nothing is different afterwards.
    pub fn change<R>(&mut self, name: &str, change: impl FnOnce(&mut State) -> R) -> R {
        self.cancel();
        let before = self.state.clone();
        let out = change(&mut self.state);
        self.record(name, before, false);
        out
    }
    /// Undoes the last step and makes it again in another way, under a name that can be
    /// another too: the settings of the last action. It stays a step even when
    /// nothing is different, so that the settings can go on from there. After an error it is as it was.
    pub fn change_last<E>(&mut self, name: &str, change: impl FnOnce(&mut State) -> Result<(), E>) -> Result<(), E> {
        self.cancel();
        if !self.steps.undo(&mut self.state) {
            return Ok(());
        }
        let before = self.state.clone();
        let done = change(&mut self.state);
        if done.is_ok() {
            self.record(name, before, true);
        } else {
            self.state = before;
            self.steps.redo(&mut self.state);
        }
        done
    }
    /// The state to change over several frames, always from how it was at the start.
    pub fn begin(&mut self) -> &mut State {
        match &self.before {
            Some(before) => self.state = before.clone(),
            None => self.before = Some(self.state.clone()),
        }
        // What is drawn goes by this number, and the change is not finished yet.
        self.state.revision = stamp();
        &mut self.state
    }
    pub fn is_going_on(&self) -> bool {
        self.before.is_some()
    }
    /// Makes one step of what has happened since `begin`.
    pub fn finish(&mut self, name: &str) {
        self.finish_as(name, false);
    }
    /// `always`: also when nothing is different.
    pub fn finish_as(&mut self, name: &str, always: bool) {
        if let Some(before) = self.before.take() {
            self.record(name, before, always);
        }
    }
    /// Puts everything back to how it was at `begin`.
    pub fn cancel(&mut self) {
        if let Some(before) = self.before.take() {
            self.state = before;
        }
    }
    fn record(&mut self, name: &str, before: State, always: bool) {
        self.state.settle();
        // A mesh that was worked on and is as before is the one from before: that is no change.
        for (id, body) in &mut self.state.doc.bodies {
            let old = before.doc.bodies.get(id).filter(|old| old.key != body.key);
            if let Some(old) = old.filter(|old| old.is_same(body)) {
                *body = old.clone();
            }
        }
        let same_doc = before.doc == self.state.doc;
        self.state.revision = if same_doc { before.revision } else { stamp() };
        if always || !same_doc || before.selection != self.state.selection {
            let size = (before.bytes_beside(&self.state) + self.state.bytes_beside(&before)) / 2;
            self.steps.record(Snapshot { name: name.to_string(), before, after: self.state.clone(), size });
        }
    }

    /// Undoes or redoes a step; false when there is none. A change that is going on is dropped first.
    pub fn step(&mut self, redo: bool) -> bool {
        self.cancel();
        if redo { self.steps.redo(&mut self.state) } else { self.steps.undo(&mut self.state) }
    }
    /// The name of the step that Undo or Redo takes next.
    pub fn next_step(&self, redo: bool) -> Option<&str> {
        if redo { self.steps.redo_name() } else { self.steps.undo_name() }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/work/tests.rs"]
mod tests;
