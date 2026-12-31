//! What is sculpted on a mesh. The scene, its UVs and the game keep the simple mesh; the finer levels and the sculpt layers
//! stand beside it and follow it.
use super::{Body, Doc};
use crate::gfx::gfx3d::mesh::{
    Mesh,
    layers::{FACE_SET, HIDDEN, MASK},
    levels::{Levels, Refusal},
};
use glam::Mat4;
use std::{borrow::Cow, sync::Arc};

/// Why a mesh with detail cannot get other faces.
pub const DETAILED: Refusal = "It has sculpted detail, which needs these faces: delete its levels and layers in Sculpt first";

#[derive(Clone, Debug)]
pub(super) struct Detail {
    levels: Levels,
    /// The level that is sculpted, with the last strokes, its mask and its face sets.
    shown: Mesh,
    /// The simple mesh as the levels know it.
    simple: Mesh,
}
impl Detail {
    fn read(bytes: &[u8]) -> Option<Detail> {
        let levels = Levels::from_bytes(bytes)?;
        Some(Detail { shown: levels.build(levels.level()), simple: levels.build(0), levels })
    }
    fn bytes_beside(&self, other: Option<&Detail>) -> usize {
        self.levels.bytes_beside(other.map(|o| &o.levels)) + self.shown.bytes_beside(other.map_or(&Mesh::default(), |o| &o.shown))
    }
}

impl Body {
    /// The levels and layers as they stand on the mesh now, with the level that is sculpted. None for a mesh without.
    fn detail(&self) -> Option<Cow<'_, Detail>> {
        let detail = self.detail.as_deref()?;
        if detail.simple.is_same(&self.mesh) {
            return Some(Cow::Borrowed(detail));
        }
        let mut new = detail.clone();
        new.shown = new.levels.follow(&detail.shown, &self.mesh).ok()?;
        new.simple = self.mesh.clone();
        Some(Cow::Owned(new))
    }
    pub fn is_detailed(&self) -> bool {
        self.detail.as_ref().is_some_and(|d| d.levels.is_detailed())
    }
    /// Whether both show and hold the same, also in what is sculpted.
    pub fn is_same(&self, other: &Body) -> bool {
        let is_detail_same = match (&self.detail, &other.detail) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.shown.is_same(&b.shown) && a.levels == b.levels,
            (a, b) => a.is_none() && b.is_none(),
        };
        self.slots == other.slots && self.mesh.is_same(&other.mesh) && is_detail_same
    }
    /// The mesh that the brushes work on.
    pub fn sculpted(&self) -> Mesh {
        self.detail().map_or_else(|| self.mesh.clone(), |d| d.shown.clone())
    }
    /// Keeps what a stroke made of that mesh.
    pub fn set_sculpted(&mut self, mesh: Mesh) {
        let Some(mut detail) = self.detail().map(Cow::into_owned) else {
            self.mesh = mesh;
            return;
        };
        if detail.levels.level() == 0 {
            self.mesh = mesh.clone();
            detail.simple = mesh.clone();
        }
        detail.shown = mesh;
        self.detail = Some(Arc::new(detail));
    }
    /// Why the current sculpt layer takes no strokes.
    pub fn why_not_sculpt(&self) -> Option<Refusal> {
        self.detail.as_ref().and_then(|d| d.levels.why_not())
    }
    /// The levels as they were at the last change of them: enough to list them, without the last strokes.
    pub fn listed_levels(&self) -> Option<&Levels> {
        self.detail.as_ref().map(|d| &d.levels)
    }
    /// The levels with the last strokes in them, to look at.
    pub fn levels(&self) -> Levels {
        self.both().0
    }
    /// The levels, and the mesh that shows.
    fn both(&self) -> (Levels, Mesh) {
        let Some(detail) = self.detail() else { return (Levels::new(&self.mesh), self.mesh.clone()) };
        let Detail { mut levels, shown, .. } = detail.into_owned();
        // A mesh that does not fit has nothing to bring in.
        _ = levels.take(&shown);
        (levels, shown)
    }
    /// Changes the levels or the layers; `change` gets the mesh that shows, and gives the one that shows then. A mesh
    /// without any detail left becomes a plain one again.
    pub fn change_levels(&mut self, change: impl FnOnce(&mut Levels, &Mesh) -> Result<Mesh, Refusal>) -> Result<(), Refusal> {
        let (mut levels, shown) = self.both();
        let shown = change(&mut levels, &shown)?;
        self.mesh = if levels.level() == 0 { shown.clone() } else { levels.build(0) };
        let detail = Detail { simple: self.mesh.clone(), levels, shown };
        self.detail = Some(Arc::new(detail)).filter(|d| d.levels.is_detailed());
        Ok(())
    }
    /// Puts another mesh in its place, without any detail.
    pub fn replace_mesh(&mut self, mesh: Mesh) {
        (self.mesh, self.detail) = (mesh, None);
    }
    /// The same with levels over the new mesh, and the one of them that shows.
    pub fn replace(&mut self, simple: Mesh, detail: Option<(Levels, Mesh)>) {
        self.replace_mesh(simple.clone());
        self.detail = detail.map(|(levels, shown)| Arc::new(Detail { levels, shown, simple }));
    }
    /// Moves, turns or stretches the mesh, and what is sculpted on it.
    pub fn place(&mut self, m: Mat4) {
        if self.is_detailed() {
            let levels = self.levels().placed(m);
            let shown = levels.build(levels.level());
            self.mesh = levels.build(0);
            self.detail = Some(Arc::new(Detail { levels, shown, simple: self.mesh.clone() }));
        } else {
            self.replace_mesh(self.mesh.placed(m));
        }
    }
    /// The detail for a saved file, and the mesh that shows when it has a mask, face sets or hidden faces, which the levels have not.
    pub(super) fn detail_bytes(&self) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let (levels, shown) = Some(self).filter(|b| b.is_detailed())?.both();
        let is_marked = [MASK.role, FACE_SET.role, HIDDEN.role].iter().any(|role| shown.layers().iter().any(|l| l.is(*role, "")));
        Some((levels.to_bytes(), is_marked.then(|| shown.to_bytes())))
    }
    /// False when these are not the bytes of sound detail for this mesh.
    pub(super) fn read_detail(&mut self, levels: &[u8], marked: Option<&[u8]>) -> bool {
        let Some(mut detail) = Detail::read(levels).filter(|d| d.levels.fits(&self.mesh)) else { return false };
        if let Some(bytes) = marked {
            let Some(shown) = Mesh::from_bytes(bytes).filter(|m| m.is_shaped_as(&detail.shown)) else { return false };
            detail.shown = shown;
        }
        self.detail = Some(Arc::new(detail));
        true
    }
    /// The memory that this body holds and the other does not, for undo.
    pub(super) fn bytes_beside(&self, other: Option<&Body>) -> usize {
        let detail = self.detail.as_ref().map_or(0, |detail| {
            let theirs = other.and_then(|o| o.detail.as_ref());
            if theirs.is_some_and(|t| Arc::ptr_eq(t, detail)) { 0 } else { detail.bytes_beside(theirs.map(|t| &**t)) }
        });
        self.mesh.bytes_beside(other.map_or(&Mesh::default(), |o| &o.mesh)) + detail
    }
}
impl Doc {
    /// Refuses a scene in which a mesh got other faces than its detail stands on.
    pub fn check_detail(&self) -> Result<(), Refusal> {
        let is_lost = |b: &Body| b.is_detailed() && b.detail.as_ref().is_some_and(|d| !d.levels.fits(&b.mesh));
        if self.bodies.values().any(|b| is_lost(b)) { Err(DETAILED) } else { Ok(()) }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/detail/tests.rs"]
mod tests;
