//! Undo of what is done on the board: each change remembers only what it touched, so what was drawn in a canvas since stays.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use kiln_undo::Step;

use crate::board::{Board, Canvas, Comment, Group, Lost, Node, Place, Standing, Whole};
use crate::id::Id;
use crate::wires::{Dot, From};

/// A change of the board, to give to `kiln_undo::Steps`. Nothing in it means that nothing changed.
///
/// There is one history for the boards of all documents, as they are one big canvas: undoing a step is only right when what
/// came after it is undone already, and a wire can join two documents. What is drawn in a canvas has a history of its own.
#[derive(Default)]
#[must_use = "a change that is not kept cannot be undone"]
pub struct Change {
    pub(crate) parts: Vec<Part>,
}

/// One part of a change. Each holds the other side of what is there now, so turning it round again is its undo.
pub(crate) enum Part {
    /// The document, the id, and what it was or will be. None when it was not there.
    Canvas(Id, Id, Option<Canvas>),
    Node(Id, Id, Option<Node>),
    Comment(Id, Id, Option<Comment>),
    Group(Id, Id, Option<Group>),
    /// Where another document stands on the board of a project.
    Document(Id, Id, Option<Standing>),
    /// What a document is called.
    Name(Id, String),
    /// The whole board of a document. None while it is there.
    Board(Id, Option<Board>),
    /// What a canvas holds. None while it is there.
    Content(Place, Option<Lost>),
    /// What a wire brought into this dot of a canvas. None while it is there.
    Brought(Place, Dot, Brought),
    /// Where what a canvas received comes from: before and after, and whether it is after now.
    Follow(Place, Dot, [From; 2], bool),
}

/// What a wire brought. A canvas can turn it into something of its own, which has an undo of its own. So each side is known, also
/// when nothing was there to take away: doing a step again never undoes it.
pub(crate) enum Brought {
    There,
    Away(Option<Lost>),
}

/// Roughly what a canvas, a node, a comment or a group needs in memory on a board. Their settings are short.
const SMALL: usize = 500;

impl Change {
    /// Whether nothing changed: then there is no step to add.
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
    /// The documents that it changes, so that they are there and are saved.
    pub fn documents(&self) -> BTreeSet<Id> {
        let of = |part: &Part| match part {
            Part::Canvas(document, ..)
            | Part::Node(document, ..)
            | Part::Comment(document, ..)
            | Part::Group(document, ..)
            | Part::Document(document, ..)
            | Part::Name(document, _)
            | Part::Board(document, _) => *document,
            Part::Content(place, _) | Part::Brought(place, ..) | Part::Follow(place, ..) => place.document,
        };
        self.parts.iter().map(of).collect()
    }
    /// Makes one step of this change and the one after it.
    pub fn and(&mut self, next: Change) {
        self.parts.extend(next.parts);
    }
}

/// Swaps one entry with the one held. It may not be there on either side.
fn swap<T>(map: &mut BTreeMap<Id, T>, id: Id, held: &mut Option<T>) {
    *held = match held.take() {
        Some(new) => map.insert(id, new),
        None => map.remove(&id),
    };
}

impl Part {
    /// Swaps what is there with what this part holds.
    pub(crate) fn turn(&mut self, whole: &mut Whole) {
        let Whole { boards, contents } = whole;
        match self {
            // A board that is closed cannot be changed, and its steps go with it.
            Part::Canvas(document, id, held) => drop(boards.get_mut(document).map(|board| swap(&mut board.canvases, *id, held))),
            Part::Node(document, id, held) => drop(boards.get_mut(document).map(|board| swap(&mut board.nodes, *id, held))),
            Part::Comment(document, id, held) => drop(boards.get_mut(document).map(|board| swap(&mut board.comments, *id, held))),
            Part::Group(document, id, held) => drop(boards.get_mut(document).map(|board| swap(&mut board.groups, *id, held))),
            Part::Document(document, id, held) => drop(boards.get_mut(document).map(|board| swap(&mut board.documents, *id, held))),
            Part::Name(document, held) => drop(boards.get_mut(document).map(|board| mem::swap(&mut board.name, held))),
            Part::Board(id, held) => swap(boards, *id, held),
            Part::Content(place, held) => match held.take() {
                Some(lost) => contents.give_back(*place, lost),
                None => *held = contents.remove(*place),
            },
            Part::Brought(place, dot, held) => {
                let Some(content) = contents.get_mut(*place) else { return };
                *held = match mem::replace(held, Brought::There) {
                    Brought::There => Brought::Away(content.lose(dot)),
                    Brought::Away(lost) => {
                        lost.into_iter().for_each(|lost| content.give_back(lost));
                        Brought::There
                    }
                };
            }
            Part::Follow(place, dot, sources, is_after) => {
                let Some(content) = contents.get_mut(*place) else { return };
                *is_after = !*is_after;
                // The layer can be gone since: then there is nothing to follow.
                if content.receives().iter().any(|(own, _)| own == dot) {
                    content.follow(dot, &sources[usize::from(*is_after)]);
                }
            }
        }
    }

    /// Roughly how much memory it needs.
    fn bytes(&self) -> usize {
        match self {
            Part::Brought(_, _, Brought::There) => mem::size_of::<Part>(),
            Part::Content(_, lost) | Part::Brought(_, _, Brought::Away(lost)) => {
                lost.as_ref().map_or(0, |lost| lost.bytes) + mem::size_of::<Part>()
            }
            Part::Board(_, board) => board.as_ref().map_or(0, |board| board.items().count() * SMALL) + mem::size_of::<Part>(),
            _ => SMALL,
        }
    }
}

impl Step<Whole<'_>> for Change {
    fn undo(&mut self, whole: &mut Whole<'_>) {
        self.parts.iter_mut().rev().for_each(|part| part.turn(whole));
    }
    fn redo(&mut self, whole: &mut Whole<'_>) {
        self.parts.iter_mut().for_each(|part| part.turn(whole));
    }
    fn bytes(&self) -> usize {
        self.parts.iter().map(Part::bytes).sum()
    }
}
