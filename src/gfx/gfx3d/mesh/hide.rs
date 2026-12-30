//! Faces put aside while the mesh is edited. An edge or a point is hidden with the last face on it.
use super::{
    Mesh,
    choice::{Choice, Element, count},
    layers::{HIDDEN, Role},
};
use std::collections::BTreeSet;

impl Mesh {
    /// Of every face whether it is put aside, or None when none is.
    pub fn hidden_faces(&self) -> Option<&[bool]> {
        self.layer(HIDDEN, "")
    }
    pub fn is_hidden(&self, kind: Element, piece: u32) -> bool {
        let Some(hidden) = self.hidden_faces() else { return false };
        let all = |faces: &mut dyn Iterator<Item = u32>| {
            let mut faces = faces.peekable();
            faces.peek().is_some() && faces.all(|f| hidden[f as usize])
        };
        let edge = |e: u32| all(&mut self.edge_faces(e));
        match kind {
            Element::Face => hidden[piece as usize],
            Element::Edge => edge(piece),
            Element::Point => {
                let edges = self.topology().point_edges.row(piece);
                !edges.is_empty() && edges.iter().all(|e| edge(*e))
            }
        }
    }
    /// Puts the chosen faces aside, and every face on a chosen point or edge; with `others` all but the chosen faces.
    pub fn hide(&mut self, chosen: &Choice, others: bool) {
        let faces: BTreeSet<u32> = match chosen.kind() {
            _ if others => {
                let kept = chosen.faces(self);
                (0..self.face_count() as u32).filter(|f| !kept.contains(f)).collect()
            }
            Element::Point => chosen.pieces().iter().flat_map(|p| self.point_faces(*p)).collect(),
            Element::Edge => chosen.pieces().iter().flat_map(|e| self.edge_faces(*e)).collect(),
            Element::Face => chosen.pieces().clone(),
        };
        if !faces.is_empty() {
            let hidden = self.layer_mut(HIDDEN, "");
            faces.into_iter().for_each(|f| hidden[f as usize] = true);
        }
    }
    /// Brings everything back. Returns the pieces of this kind that were hidden.
    pub fn reveal(&mut self, kind: Element) -> Vec<u32> {
        let were = (0..count(kind, self)).filter(|p| self.is_hidden(kind, *p)).collect();
        self.remove_layer(Role::Hidden, "");
        were
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/hide/tests.rs"]
mod tests;
