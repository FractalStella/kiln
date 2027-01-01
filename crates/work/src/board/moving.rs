//! Dragging things over the board. They follow the hand on screen, and the boards change once, when they are let go.
use super::laid::{LaidGroup, LaidNode};
use super::view::{BoardView, Frame};
use super::{Desk, Thing, wire};
use crate::canvas::View;
use egui::{CursorIcon, Key, Modifiers, Pos2, Rect, Ui, Vec2, pos2};
use kiln_nodes::board::{Item, Place};
use kiln_nodes::id::Id;
use kiln_nodes::logic::REROUTE;
use kiln_nodes::steps::Change;
use kiln_nodes::wires::Wire;
use std::collections::{BTreeMap, BTreeSet};

/// How far from a wire the middle of a node can be to go in it, at least.
const ON_WIRE: f32 = 12.0;
/// The room between what is in a closed group and what is dropped on it.
const BESIDE: f32 = 32.0;

pub(super) struct Moving {
    /// Where the button went down, on the board.
    from: Pos2,
    /// How far the things are from where they were, on the board.
    pub by: Vec2,
    items: BTreeSet<Place>,
    /// The groups of which everything moves, by document and id, with those in them.
    groups: BTreeSet<(Id, Id)>,
    /// The group that they go in when they are let go here.
    pub into: Option<(Id, Id)>,
    /// The wire that the node goes in.
    pub wire: Option<Wire>,
}

impl Moving {
    pub fn begin(ui: &Ui, desk: &Desk, view: &View, picked: &BTreeSet<Thing>, items: BTreeSet<Place>) -> Option<Moving> {
        let from = view.to_picture(ui.input(|i| i.pointer.press_origin())?);
        let mut groups = BTreeSet::new();
        for (document, board) in desk.boards.iter() {
            for id in board.groups.keys() {
                let inside = board.all_in(*id);
                let is_picked = board.round(*id).into_iter().any(|round| picked.contains(&Thing::Group(*document, round)));
                // The only thing in a group can still be dragged out of it.
                let has_all = inside.len() > 1 && inside.iter().all(|item| items.contains(&Place { document: *document, item: *item }));
                if is_picked || has_all {
                    groups.insert((*document, *id));
                }
            }
        }
        Some(Moving { from, by: Vec2::ZERO, items, groups, into: None, wire: None })
    }
    pub fn items(&self) -> impl Iterator<Item = Place> {
        self.items.iter().copied()
    }
    pub fn groups(&self) -> impl Iterator<Item = (Id, Id)> {
        self.groups.iter().copied()
    }
    pub fn carries(&self, place: Place) -> bool {
        self.items.contains(&place)
    }
    pub fn carries_group(&self, document: Id, id: Id) -> bool {
        self.groups.contains(&(document, id))
    }
    /// Goes along with the pointer, by whole units.
    pub fn follow(&mut self, ui: &Ui, view: &View) {
        if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
            self.by = (view.to_picture(at) - self.from).round();
        }
    }
    fn documents(&self) -> BTreeSet<Id> {
        self.items.iter().map(|place| place.document).chain(self.groups.iter().map(|(document, _)| *document)).collect()
    }
}

impl BoardView {
    /// Finds out where the dragged things would land, so that it can be shown.
    pub(super) fn aim_moving(&mut self, desk: &mut Desk, frame: &Frame) {
        let Some(moving) = &mut self.moving else { return };
        let documents = moving.documents();
        let can_take = |group: &LaidGroup| !group.is_moving && documents.contains(&group.document);
        moving.into = frame.pointer.and_then(|at| frame.laid.group_at(at, can_take)).map(LaidGroup::key);
        moving.wire = None;
        let (Some(place), 1) = (moving.items.first().copied(), moving.items.len()) else { return };
        let Some(node) = frame.laid.nodes.iter().find(|node| node.place == place) else { return };
        if !frame.laid.wires.iter().any(|wire| wire.from.place == place || wire.to.place == place) {
            let wire = frame.laid.wires.iter().find(|wire| lies_on(frame, node, wire) && can_go_in(desk, node, wire)).cloned();
            moving.wire = wire;
        }
    }

    /// Puts the dragged things down when the button is let go. Esc puts them back.
    pub(super) fn move_things(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame) {
        if self.moving.is_none() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.moving = None;
            return;
        }
        if ui.input(|i| i.pointer.primary_down()) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            return;
        }
        let Some(moving) = self.moving.take().filter(|moving| moving.by != Vec2::ZERO) else { return };
        let mut change = Change::default();
        for document in moving.documents() {
            change.and(put_down(desk, frame, &moving, document));
        }
        let mut name = format!("Move {}", self.picked_words());
        if let Some(wire) = &moving.wire
            && let Some(node) = moving.items().next()
        {
            match desk.whole().insert(node, wire) {
                Ok(joined) => {
                    change.and(joined);
                    name = "Put node in a wire".into();
                }
                Err(why) => self.refuse(ui, &why),
            }
        }
        self.did(name, change);
    }
}

/// Puts what is dragged of one document where it is now, and in the group there.
fn put_down(desk: &mut Desk, frame: &Frame, moving: &Moving, document: Id) -> Change {
    let (laid, mut by) = (&frame.laid, moving.by);
    let into = moving.into.filter(|(own, _)| *own == document);
    let board = &desk.boards[&document];
    let own: Vec<Place> = moving.items().filter(|place| place.document == document).collect();
    let union = |items: &mut dyn Iterator<Item = Place>| items.filter_map(|place| laid.places.get(&place).copied()).reduce(Rect::union);
    if let Some((_, id)) = into.filter(|key| laid.groups.iter().any(|group| group.key() == *key && group.is_closed)) {
        // Its box says nothing about where things are in it, so they go below the rest.
        let rest = union(&mut board.all_in(id).into_iter().map(|item| Place { document, item }));
        if let (Some(rest), Some(all)) = (rest, union(&mut own.iter().copied())) {
            by = (pos2(rest.left(), rest.bottom() + BESIDE) - all.min).round();
        }
    }
    let shift = |at: [i32; 2]| [at[0].saturating_add(by.x as i32), at[1].saturating_add(by.y as i32)];
    let at = |place: &Place| match place.item {
        Item::Canvas(id) => board.canvases.get(&id).map(|canvas| canvas.at),
        Item::Node(id) => board.nodes.get(&id).map(|node| node.at),
        Item::Comment(id) => board.comments.get(&id).map(|comment| comment.at),
    };
    let places: Vec<(Place, [i32; 2])> = own.iter().filter_map(|place| Some((*place, shift(at(place)?)))).collect();

    // Which group each goes in. What is in a dragged group stays in it.
    let frame_of = |id: Id| laid.groups.iter().find(|group| group.key() == (document, id)).map(|group| group.at);
    let goes_in = |from: Option<Id>, now: Option<Rect>| match into {
        Some((_, id)) => Some(id),
        // It leaves a group only when it is all out of its frame.
        None => from
            .map_or(vec![], |from| board.round(from))
            .into_iter()
            .find(|id| frame_of(*id).is_none_or(|frame| now.is_some_and(|now| now.intersects(frame)))),
    };
    let is_carried = |group: Option<Id>| group.is_some_and(|id| moving.carries_group(document, id));
    let mut goes: BTreeMap<Option<Id>, (Vec<Item>, Vec<Id>)> = BTreeMap::new();
    for place in &own {
        let from = board.group_of(place.item);
        let new = goes_in(from, laid.shown.get(place).copied());
        if !is_carried(from) && new != from {
            goes.entry(new).or_default().0.push(place.item);
        }
    }
    let groups: Vec<Id> = moving.groups.iter().filter(|(own, _)| *own == document).map(|(_, id)| *id).collect();
    for id in &groups {
        let from = board.groups[id].group;
        let new = goes_in(from, frame_of(*id));
        if !is_carried(from) && new != from {
            goes.entry(new).or_default().1.push(*id);
        }
    }

    let mut whole = desk.whole();
    let mut change = whole.put_at(&places);
    for id in groups {
        change.and(whole.edit_group(document, id, |group| {
            if let Some(home) = &mut group.home {
                [home[0], home[1]] = shift([home[0], home[1]]);
            }
        }));
    }
    for (into, (items, groups)) in goes {
        // A dragged group is never a place to drop, so none can end up in itself.
        change.and(whole.put_in(document, &items, &groups, into).unwrap_or_default());
    }
    change
}

/// Whether a node is on a wire.
fn lies_on(frame: &Frame, node: &LaidNode, wire: &Wire) -> bool {
    let near = (node.at.size().min_elem() * 0.5).max(ON_WIRE);
    let middle = node.at.center();
    let ends = frame.laid.ends(wire);
    ends.is_some_and(|(a, b)| wire::room(a, b).expand(near).contains(middle) && wire::distance(a, b, middle) < near)
}

/// Whether what the wire brings can go through the node.
fn can_go_in(desk: &mut Desk, node: &LaidNode, wire: &Wire) -> bool {
    let whole = desk.whole();
    let (Some(kind), Some(form)) = (node.card.kind, whole.form(&wire.from)) else { return false };
    let takes = kind.takes.iter().any(|takes| takes.forms.is_empty() || takes.forms.contains(&form));
    takes && kind.gives.iter().any(|gives| whole.fits(if kind.key == REROUTE { &form } else { &gives.form }, &wire.to))
}
