//! The points, edges or faces of a mesh that are chosen to work on.
use super::{Mesh, draft::Finished};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum Element {
    #[default]
    Point,
    Edge,
    Face,
}

/// How pieces join what is chosen already.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    Replace,
    Add,
    Remove,
}
impl Join {
    /// As the keys held at a click say it: Shift adds, Ctrl takes out.
    pub fn of(mods: eframe::egui::Modifiers) -> Join {
        match () {
            () if mods.shift => Join::Add,
            () if mods.command => Join::Remove,
            () => Join::Replace,
        }
    }
}

/// Pieces of one kind. The other kinds follow from them: an edge counts as chosen when both its points are, a face when
/// all of its points or edges are.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Choice {
    kind: Element,
    pieces: BTreeSet<u32>,
    /// The piece chosen last, which some tools start from.
    active: Option<u32>,
}

impl Choice {
    pub fn new(kind: Element, pieces: impl IntoIterator<Item = u32>) -> Choice {
        Choice { kind, pieces: pieces.into_iter().collect(), active: None }
    }
    pub fn kind(&self) -> Element {
        self.kind
    }
    pub fn pieces(&self) -> &BTreeSet<u32> {
        &self.pieces
    }
    pub fn active(&self) -> Option<u32> {
        self.active
    }
    /// Makes one of the pieces the one chosen last.
    pub fn make_active(&mut self, piece: u32) {
        self.active = Some(piece).filter(|p| self.pieces.contains(p));
    }
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
    /// A click on a piece. With `add`, a second click on the active one takes it out again.
    pub fn click(&mut self, piece: u32, add: bool) {
        if add && self.active == Some(piece) {
            self.pieces.remove(&piece);
            self.active = None;
            return;
        }
        if !add {
            self.pieces.clear();
        }
        self.pieces.insert(piece);
        self.active = Some(piece);
    }
    pub fn join(&mut self, pieces: impl IntoIterator<Item = u32>, how: Join) {
        if how == Join::Replace {
            self.pieces.clear();
        }
        for p in pieces {
            if how == Join::Remove {
                self.pieces.remove(&p);
            } else {
                self.pieces.insert(p);
            }
        }
        self.active = self.active.filter(|a| self.pieces.contains(a));
    }
    pub fn clear(&mut self) {
        self.join([], Join::Replace);
    }

    pub fn points(&self, m: &Mesh) -> BTreeSet<u32> {
        match self.kind {
            Element::Point => self.pieces.clone(),
            Element::Edge => self.pieces.iter().map(|e| m.edges()[*e as usize]).flat_map(|e| [e.0, e.1]).collect(),
            Element::Face => self.pieces.iter().flat_map(|f| m.face(*f)).copied().collect(),
        }
    }
    pub fn edges(&self, m: &Mesh) -> BTreeSet<u32> {
        match self.kind {
            Element::Point => edges_between(m, &self.pieces).into_iter().filter(|e| !m.is_hidden(Element::Edge, *e)).collect(),
            Element::Edge => self.pieces.clone(),
            Element::Face => self.pieces.iter().flat_map(|f| m.face_edges(*f)).copied().collect(),
        }
    }
    pub fn faces(&self, m: &Mesh) -> BTreeSet<u32> {
        let faces = (0..m.face_count() as u32).filter(|f| !m.is_hidden(Element::Face, *f));
        match self.kind {
            Element::Point => faces.filter(|f| m.face(*f).iter().all(|p| self.pieces.contains(p))).collect(),
            Element::Edge => faces.filter(|f| m.face_edges(*f).iter().all(|e| self.pieces.contains(e))).collect(),
            Element::Face => self.pieces.clone(),
        }
    }
    /// The same place on the mesh, chosen by another kind of piece.
    pub fn become_kind(&mut self, kind: Element, m: &Mesh) {
        if kind != self.kind {
            *self = Choice::new(kind, self.of_kind(kind, m));
        }
    }
    fn of_kind(&self, kind: Element, m: &Mesh) -> BTreeSet<u32> {
        match kind {
            Element::Point => self.points(m),
            Element::Edge => self.edges(m),
            Element::Face => self.faces(m),
        }
    }

    pub fn all(&mut self, m: &Mesh) {
        self.join(0..count(self.kind, m), Join::Add);
    }
    pub fn invert(&mut self, m: &Mesh) {
        *self = Choice::new(self.kind, (0..count(self.kind, m)).filter(|p| !self.pieces.contains(p)));
    }
    /// One step further over the mesh in every direction, across faces too.
    pub fn grow(&mut self, m: &Mesh) {
        let points = self.points(m);
        let more: BTreeSet<u32> = match self.kind {
            Element::Face => points.iter().flat_map(|p| m.point_faces(*p)).collect(),
            kind => {
                let wider: Vec<u32> = points.iter().flat_map(|p| around(m, *p)).chain(points.iter().copied()).collect();
                Choice::new(Element::Point, wider).of_kind(kind, m)
            }
        };
        self.join(more, Join::Add);
    }
    /// Takes the outermost pieces out. The border of the mesh is no edge of what is chosen.
    pub fn shrink(&mut self, m: &Mesh) {
        let inside: BTreeSet<u32> = match self.kind {
            Element::Face => {
                let surrounded = |f: &u32| m.face(*f).iter().all(|p| m.point_faces(*p).all(|g| self.pieces.contains(&g)));
                self.pieces.iter().copied().filter(surrounded).collect()
            }
            kind => {
                let points = self.points(m);
                let inner = points.iter().copied().filter(|p| around(m, *p).all(|q| points.contains(&q)));
                let inner = Choice::new(Element::Point, inner).of_kind(kind, m);
                inner.intersection(&self.pieces).copied().collect()
            }
        };
        self.join(inside, Join::Replace);
    }
    /// Everything that hangs together with what is chosen.
    pub fn grow_linked(&mut self, m: &Mesh) {
        let linked = Choice::new(Element::Point, m.linked(self.points(m)));
        self.join(linked.of_kind(self.kind, m), Join::Add);
    }

    /// The same pieces after a tool has changed the mesh.
    pub fn follow(&self, old: &Mesh, done: &Finished) -> Choice {
        let to = |piece: u32| match self.kind {
            Element::Point => done.points[piece as usize],
            Element::Edge => {
                let (a, b) = old.edges()[piece as usize];
                done.mesh.edge_between(done.points[a as usize]?, done.points[b as usize]?)
            }
            Element::Face => done.faces[piece as usize],
        };
        Choice { kind: self.kind, pieces: self.pieces.iter().filter_map(|p| to(*p)).collect(), active: self.active.and_then(to) }
    }
    /// Whether the mesh has all the pieces, and none is hidden.
    pub fn fits(&self, m: &Mesh) -> bool {
        self.pieces.last().max(self.active.as_ref()).is_none_or(|p| *p < count(self.kind, m))
            && !self.pieces.iter().chain(&self.active).any(|p| m.is_hidden(self.kind, *p))
    }
    /// Lets go of pieces that the mesh does not have, or that are hidden.
    pub fn fit(&mut self, m: &Mesh) {
        let count = count(self.kind, m);
        self.pieces.split_off(&count);
        self.pieces.retain(|p| !m.is_hidden(self.kind, *p));
        self.active = self.active.filter(|a| *a < count && !m.is_hidden(self.kind, *a));
    }
}

/// How many pieces of a kind a mesh has.
pub fn count(kind: Element, m: &Mesh) -> u32 {
    match kind {
        Element::Point => m.points().len() as u32,
        Element::Edge => m.edges().len() as u32,
        Element::Face => m.face_count() as u32,
    }
}
fn edges_between(m: &Mesh, points: &BTreeSet<u32>) -> BTreeSet<u32> {
    (0u32..).zip(m.edges()).filter(|(_, e)| points.contains(&e.0) && points.contains(&e.1)).map(|(i, _)| i).collect()
}
/// The points that share an edge or a face with this one.
fn around(m: &Mesh, p: u32) -> impl Iterator<Item = u32> + '_ {
    m.neighbours(p).chain(m.point_faces(p).flat_map(|f| m.face(f).iter().copied()))
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/choice/tests.rs"]
mod tests;
