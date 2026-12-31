//! The Select menu: one function for each row, for objects as well as for the pieces of a mesh.
use crate::{
    gfx::gfx3d::mesh::{
        Mesh,
        choice::{Choice, Element, Join},
    },
    modules::model::doc::{
        Id,
        work::{Mode, State},
    },
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    All,
    Nothing,
    Invert,
    /// Everything that hangs together with it: in Object mode what is under the selected objects.
    Linked,
    More,
    Less,
    /// The edge loops that the chosen edges are part of, or the rings of edges side by side.
    Loops,
    Rings,
}

/// What a click or a box can take: neither hidden nor locked.
pub fn open_objects(state: &State) -> Vec<Id> {
    let doc = &state.doc;
    doc.objects().iter().map(|o| o.id).filter(|id| state.is_shown(*id) && !doc.is_locked(*id)).collect()
}

/// Changes the choice of the mesh that is edited.
pub fn choose(state: &mut State, change: impl FnOnce(&mut Choice, &Mesh)) {
    let Some((_, id)) = state.edited() else { return };
    let mut choice = state.choice(id).cloned().unwrap_or_else(|| Choice::new(state.selection.element(), []));
    let Some(body) = state.doc.body(id) else { return };
    change(&mut choice, &body.mesh);
    state.set_choice(id, choice);
}

pub fn select(state: &mut State, what: Pick) {
    if state.selection.mode() == Mode::Edit {
        return choose(state, |choice, mesh| match what {
            Pick::All => choice.all(mesh),
            Pick::Nothing => choice.clear(),
            Pick::Invert => choice.invert(mesh),
            Pick::Linked => choice.grow_linked(mesh),
            Pick::More => choice.grow(mesh),
            Pick::Less => choice.shrink(mesh),
            Pick::Loops | Pick::Rings => {
                for edge in choice.edges(mesh) {
                    run_along(choice, mesh, edge, what == Pick::Rings, Join::Add);
                }
            }
        });
    }
    let open = open_objects(state);
    let now = state.selection.objects().clone();
    match what {
        Pick::All => state.selection.set(open),
        Pick::Nothing => state.selection.set([]),
        Pick::Invert => state.selection.set(open.into_iter().filter(|id| !now.contains(id))),
        Pick::Linked | Pick::More => {
            let depth =
                |id: Id| if what == Pick::More { state.doc.children(Some(id)).map(|o| o.id).collect() } else { state.doc.branch(id) };
            let with: BTreeSet<Id> = now.iter().flat_map(|id| depth(*id)).chain(now.iter().copied()).collect();
            state.selection.set(open.into_iter().filter(|id| with.contains(id) || now.contains(id)));
        }
        Pick::Less => {
            let under_one = |id: &Id| state.doc.object(*id).and_then(|o| o.parent).is_some_and(|p| now.contains(&p));
            let kept: Vec<Id> = now.iter().copied().filter(under_one).collect();
            state.selection.set(kept);
        }
        Pick::Loops | Pick::Rings => {}
    }
}

/// Adds the shortest way from the piece chosen last to another one, which is then the last.
pub fn run_to(choice: &mut Choice, mesh: &Mesh, piece: u32) {
    let from = choice.active().filter(|from| choice.pieces().contains(from));
    let way = from.and_then(|from| mesh.shortest_path(choice.kind(), from, piece));
    choice.join(way.unwrap_or_else(|| vec![piece]), Join::Add);
    choice.make_active(piece);
}

/// The loop that an edge is part of, or with `ring` the row of edges side by side. Faces are chosen along the ring, as the
/// strip that a loop cut would go through.
pub fn run_along(choice: &mut Choice, mesh: &Mesh, edge: u32, ring: bool, how: Join) {
    let pieces: Vec<u32> = match choice.kind() {
        Element::Face => mesh.face_loop(edge),
        kind => {
            let edges = if ring { mesh.edge_ring(edge) } else { mesh.edge_loop(edge) };
            let points = || edges.iter().map(|e| mesh.edges()[*e as usize]).flat_map(|(a, b)| [a, b]).collect();
            if kind == Element::Point { points() } else { edges }
        }
    };
    let open: Vec<u32> = pieces.into_iter().filter(|p| !mesh.is_hidden(choice.kind(), *p)).collect();
    choice.join(open, how);
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/select/tests.rs"]
mod tests;
