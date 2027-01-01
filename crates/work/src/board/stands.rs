//! How the boards stand together. The documents of a project stand on its own board: each has a place there, and can be in a
//! group there, so what is in a document can be in groups of two boards.
use super::Thing;
use egui::{Vec2, vec2};
use kiln_nodes::board::{Board, Item, Place, Standing};
use kiln_nodes::id::Id;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A group, by its document and its own id.
pub(super) type Key = (Id, Id);

/// Which board each document stands on, and where.
#[derive(Default)]
pub(super) struct Stands(HashMap<Id, (Id, Standing)>);

impl Stands {
    pub fn new(boards: &BTreeMap<Id, Board>) -> Stands {
        let of = |board: &Board| board.documents.iter().map(|(id, standing)| (*id, (board.id, standing.clone()))).collect::<Vec<_>>();
        Stands(boards.values().flat_map(of).collect())
    }
    /// Where a document stands, as an item of the other board.
    pub fn place(&self, document: Id) -> Option<Place> {
        self.0.get(&document).map(|(project, _)| Place::document(*project, document))
    }
    /// How far everything in a document is from its own corner.
    pub fn corner(&self, document: Id) -> Vec2 {
        self.0.get(&document).map_or(Vec2::ZERO, |(_, standing)| vec2(standing.at[0] as f32, standing.at[1] as f32))
    }
    /// The same, in whole units.
    pub fn whole_corner(&self, document: Id) -> [i32; 2] {
        self.0.get(&document).map_or([0, 0], |(_, standing)| standing.at)
    }
    /// The groups round something whose own group is `group`, from the inside out.
    pub fn round(&self, boards: &BTreeMap<Id, Board>, document: Id, group: Option<Id>) -> Vec<Key> {
        let own = |document: Id, group: Option<Id>| {
            let round = group.and_then(|group| Some(boards.get(&document)?.round(group)));
            round.unwrap_or_default().into_iter().map(move |id| (document, id))
        };
        let outside = self.0.get(&document).map(|(project, standing)| own(*project, standing.group));
        own(document, group).chain(outside.into_iter().flatten()).collect()
    }
    /// The groups round an item.
    pub fn round_item(&self, boards: &BTreeMap<Id, Board>, place: Place) -> Vec<Key> {
        let group = boards.get(&place.document).and_then(|board| board.group_of(place.item));
        self.round(boards, place.document, group)
    }
    /// All that is in a group and in the groups inside it, with everything in the documents that stand there.
    pub fn all_in(&self, boards: &BTreeMap<Id, Board>, (document, group): Key) -> Vec<Place> {
        let items = boards.get(&document).map_or(vec![], |board| board.all_in(group));
        items.into_iter().flat_map(|item| all_of(boards, Place { document, item })).collect()
    }
    /// The documents of which everything is among `items`, as items of the board that they stand on.
    pub fn whole(&self, boards: &BTreeMap<Id, Board>, items: &BTreeSet<Place>) -> Vec<Place> {
        let is_whole = |document: &Id| {
            let board = boards.get(document);
            let mut own = board.into_iter().flat_map(Board::items).map(|item| Place { document: *document, item }).peekable();
            own.peek().is_some() && own.all(|place| items.contains(&place))
        };
        let documents: BTreeSet<Id> = items.iter().map(|place| place.document).collect();
        documents.iter().filter(|id| is_whole(id)).filter_map(|id| self.place(*id)).collect()
    }
}

/// An item, and when it is a document everything in it too.
pub(super) fn all_of(boards: &BTreeMap<Id, Board>, place: Place) -> Vec<Place> {
    let Item::Document(id) = place.item else { return vec![place] };
    let inside = boards.get(&id).into_iter().flat_map(Board::items).map(|item| Place { document: id, item });
    [place].into_iter().chain(inside).collect()
}

/// The same as things that can be picked: a document is picked by what is in it.
pub(super) fn things_of(boards: &BTreeMap<Id, Board>, place: Place) -> impl Iterator<Item = Thing> {
    all_of(boards, place).into_iter().filter(|place| !matches!(place.item, Item::Document(_))).map(Thing::Item)
}
