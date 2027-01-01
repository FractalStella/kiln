//! The board of a document: its canvases, nodes and groups, and what can be done with them. What is in a canvas belongs to
//! its module; the base asks for it through [`Contents`].

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::fields::Wrong;
use crate::form::{Form, Thing};
use crate::id::Id;
use crate::kind::Kinds;
use crate::steps::{Change, Part};
use crate::wires::{Dot, From, Refused, Took};

/// What can have wires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    Canvas(Id),
    Node(Id),
}

/// An item, and the document it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub document: Id,
    pub item: Item,
}

/// What the user changes directly. What is in it is kept by its module.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Canvas {
    pub name: String,
    pub at: [i32; 2],
    /// The group it is in.
    pub group: Option<Id>,
    /// The fields of its module, and those of a newer Kiln.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Changes what passes through it, and holds only its settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    /// The key of its kind. A kind that is not known is kept, as a newer Kiln may have written it.
    pub kind: String,
    pub at: [i32; 2],
    /// None while the user has not made it wider or smaller.
    pub width: Option<u32>,
    /// What the user set, by the key of each setting. What is as at the start is not in it.
    pub settings: Map<String, Value>,
    /// Where the wires into its dots come from.
    #[serde(skip)]
    pub takes: BTreeMap<String, Took>,
    pub text: String,
    /// The colours it keeps.
    #[serde(with = "crate::save::colours")]
    pub colours: Vec<[u8; 3]>,
    pub folded: bool,
    /// The group it is in.
    pub group: Option<Id>,
    /// Fields that a newer Kiln wrote.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Canvases, nodes and other groups that stand together. What is in it says so itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    /// Which of the colours for groups.
    pub colour: u8,
    /// Left, top, width and height while nothing is in it. A group without one goes with the last thing in it.
    pub home: Option<[i32; 4]>,
    /// The settings of its nodes that it shows while it is closed.
    pub shown: Vec<Shown>,
    /// The group it is in.
    pub group: Option<Id>,
    /// Fields that a newer Kiln wrote.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// A setting of a node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub node: Id,
    pub setting: String,
    /// Fields that a newer Kiln wrote.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// All that stands on the board of one document.
#[derive(Clone, Debug)]
pub struct Board {
    /// The id of the document.
    pub id: Id,
    /// The kinds of nodes of its module.
    pub kinds: Arc<Kinds>,
    pub canvases: BTreeMap<Id, Canvas>,
    pub nodes: BTreeMap<Id, Node>,
    pub groups: BTreeMap<Id, Group>,
}

/// What a canvas holds. Paint's is a stack of layers. A module whose own undo brings back something with a wire asks
/// [`Whole::refuses`] first, as other wires can have come since.
pub trait Content {
    /// The dots on its right.
    fn gives(&self) -> Vec<Given>;
    /// The wires that come into it, each with the dot it goes to.
    fn receives(&self) -> Vec<(Dot, From)>;
    /// Why the dot does not take this, as the user reads it. None when it does. The canvas decides what it makes of it.
    fn refuses(&self, into: &Dot, form: &Form) -> Option<String>;
    /// Takes what a new wire brings, and gives the dot that the wire goes to from now on: that of the new layer, for example.
    /// Only for what it does not refuse.
    fn take(&mut self, into: &Dot, from: &From, form: &Form) -> Dot;
    /// Makes what a wire brought follow another source. What was added on top of it stays.
    fn follow(&mut self, into: &Dot, from: &From);
    /// Takes away what a wire brought. None when there is no such wire.
    fn lose(&mut self, into: &Dot) -> Option<Lost>;
    /// Puts back what `lose` took away.
    fn give_back(&mut self, lost: Lost);
    /// What goes out by a dot, made with what came in. Called again only when `version` or something that came in changed.
    fn shows(&self, dot: &Dot, received: &[(Dot, Arc<dyn Thing>)]) -> Option<Arc<dyn Thing>>;
    /// Another number each time something in it changes, and never one that it had before.
    fn version(&self) -> u64;
}

/// A dot on the right of a canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    pub dot: Dot,
    pub name: String,
    pub form: Form,
}

/// Something that was taken away and can come back. Only what took it away can read it.
pub struct Lost {
    pub held: Box<dyn Any + Send>,
    /// Roughly how much memory it needs.
    pub bytes: usize,
}

/// The contents of all canvases, of every module. Kiln passes each question on to the module that the document belongs to.
/// A document that is not open still has to say what its canvases receive.
pub trait Contents {
    fn get(&self, canvas: Place) -> Option<&dyn Content>;
    fn get_mut(&mut self, canvas: Place) -> Option<&mut dyn Content>;
    /// Takes away what a canvas holds, when it is deleted.
    fn remove(&mut self, canvas: Place) -> Option<Lost>;
    /// Puts back what `remove` took away.
    fn give_back(&mut self, canvas: Place, lost: Lost);
}

/// The boards of all documents, with what their canvases hold. Everything that changes a board goes through here, and gives
/// a [`Change`] that can be undone.
pub struct Whole<'a> {
    pub boards: &'a mut BTreeMap<Id, Board>,
    pub contents: &'a mut dyn Contents,
}

impl Item {
    pub fn id(self) -> Id {
        let (Item::Canvas(id) | Item::Node(id)) = self;
        id
    }
}

impl Place {
    pub fn canvas(document: Id, id: Id) -> Place {
        Place { document, item: Item::Canvas(id) }
    }
    pub fn node(document: Id, id: Id) -> Place {
        Place { document, item: Item::Node(id) }
    }
}

impl Board {
    /// A board with nothing on it.
    pub fn new(id: Id, kinds: Arc<Kinds>) -> Board {
        Board { id, kinds, canvases: BTreeMap::new(), nodes: BTreeMap::new(), groups: BTreeMap::new() }
    }
    /// Whether the item is on it.
    pub fn has(&self, item: Item) -> bool {
        match item {
            Item::Canvas(id) => self.canvases.contains_key(&id),
            Item::Node(id) => self.nodes.contains_key(&id),
        }
    }
    /// The group that an item is in itself.
    pub fn group_of(&self, item: Item) -> Option<Id> {
        match item {
            Item::Canvas(id) => self.canvases.get(&id)?.group,
            Item::Node(id) => self.nodes.get(&id)?.group,
        }
    }
    /// The canvases and nodes that are in a group itself, not in a group inside it.
    pub fn items_in(&self, group: Id) -> impl Iterator<Item = Item> + '_ {
        let canvases = self.canvases.iter().filter(move |(_, canvas)| canvas.group == Some(group)).map(|(id, _)| Item::Canvas(*id));
        canvases.chain(self.nodes.iter().filter(move |(_, node)| node.group == Some(group)).map(|(id, _)| Item::Node(*id)))
    }
    /// A group and the groups round it, from the inside out. Each once, also when a damaged file has them in a circle.
    pub fn round(&self, group: Id) -> Vec<Id> {
        let mut round = vec![];
        let mut next = Some(group);
        while let Some(id) = next.filter(|id| !round.contains(id) && self.groups.contains_key(id)) {
            round.push(id);
            next = self.groups[&id].group;
        }
        round
    }
    /// Those of `shown` whose node is in the group, or in a group inside it.
    pub(crate) fn shown_in(&self, group: Id, shown: &[Shown]) -> Vec<Shown> {
        let round = |node: Id| self.group_of(Item::Node(node)).map_or(vec![], |own| self.round(own));
        shown.iter().filter(|shown| round(shown.node).contains(&group)).cloned().collect()
    }
    /// All canvases and nodes in a group and in the groups inside it.
    pub fn all_in(&self, group: Id) -> Vec<Item> {
        let inside = self.groups.keys().filter(|id| self.round(**id).contains(&group));
        inside.flat_map(|id| self.items_in(*id)).collect()
    }
}

impl Whole<'_> {
    /// What the user calls an item.
    pub fn name(&self, place: Place) -> String {
        let board = self.boards.get(&place.document);
        let name = board.and_then(|board| match place.item {
            Item::Canvas(id) => board.canvases.get(&id).map(|canvas| canvas.name.clone()),
            Item::Node(id) => {
                board.nodes.get(&id).map(|node| board.kinds.get(&node.kind).map_or(node.kind.clone(), |kind| kind.name.into()))
            }
        });
        name.filter(|name| !name.is_empty()).unwrap_or_else(|| "Something without a name".into())
    }

    pub fn node(&self, place: Place) -> Option<&Node> {
        let Item::Node(id) = place.item else { return None };
        self.boards.get(&place.document)?.nodes.get(&id)
    }

    /// Does one part of a change, and remembers how to undo it.
    pub(crate) fn turn(&mut self, mut part: Part, change: &mut Change) {
        part.turn(self);
        change.parts.push(part);
    }

    /// Puts a canvas on the board whose content its module just made.
    pub fn add_canvas(&mut self, place: Place, canvas: Canvas) -> Change {
        let mut change = Change::default();
        // Already there, so this part is done: undoing it takes the content away.
        change.parts.push(Part::Content(place, None));
        self.turn(Part::Canvas(place.document, place.item.id(), Some(canvas)), &mut change);
        change
    }

    /// Puts a node on the board, and says which it is.
    pub fn add_node(&mut self, document: Id, node: Node) -> (Place, Change) {
        let (id, mut change) = (Id::random(), Change::default());
        self.turn(Part::Node(document, id, Some(node)), &mut change);
        (Place::node(document, id), change)
    }

    /// Changes a canvas on the board: its name, for example.
    pub fn edit_canvas(&mut self, place: Place, edit: impl FnOnce(&mut Canvas)) -> Change {
        let id = place.item.id();
        let now = self.boards.get(&place.document).and_then(|board| board.canvases.get(&id)).cloned();
        self.edit(now, edit, |new| Part::Canvas(place.document, id, Some(new)))
    }

    /// Changes a node. Its wires are changed with `join` and `cut`, and its settings with `set`.
    pub fn edit_node(&mut self, place: Place, edit: impl FnOnce(&mut Node)) -> Change {
        let now = self.node(place).cloned();
        self.edit(now, edit, |new| Part::Node(place.document, place.item.id(), Some(new)))
    }

    /// Changes a group: its name, for example. `put_in` changes the group it is in.
    pub fn edit_group(&mut self, document: Id, id: Id, edit: impl FnOnce(&mut Group)) -> Change {
        let now = self.boards.get(&document).and_then(|board| board.groups.get(&id)).cloned();
        self.edit(now, edit, |new| Part::Group(document, id, Some(new)))
    }

    /// Changes something that is there. Nothing to undo when it stays the same.
    fn edit<T: Clone + PartialEq>(&mut self, now: Option<T>, edit: impl FnOnce(&mut T), part: impl FnOnce(T) -> Part) -> Change {
        let mut change = Change::default();
        if let Some(now) = now {
            let mut new = now.clone();
            edit(&mut new);
            if new != now {
                self.turn(part(new), &mut change);
            }
        }
        change
    }

    /// Sets a setting of a node. Fails when the node has no such setting, or the value is outside its limits.
    pub fn set(&mut self, place: Place, key: &str, mut value: Value) -> Result<Change, Wrong> {
        let kind = self.node(place).and_then(|node| self.boards[&place.document].kinds.get(&node.kind));
        let wrong = |says: String| Wrong { at: kind.map_or("Node", |kind| kind.name).into(), says };
        let Some(setting) = kind.and_then(|kind| kind.setting(key)) else { return Err(wrong(format!("It has no setting {key}"))) };
        setting.field.check(&mut value, "", &mut vec![]).map_err(wrong)?;
        let is_start = setting.field.is_start(&value);
        Ok(self.edit_node(place, |node| {
            if is_start {
                node.settings.shift_remove(key);
            } else {
                node.settings.insert(key.into(), value);
            }
        }))
    }

    /// Moves items to new places.
    pub fn put_at(&mut self, places: &[(Place, [i32; 2])]) -> Change {
        let mut change = Change::default();
        for (place, at) in places {
            change.and(match place.item {
                Item::Canvas(_) => self.edit_canvas(*place, |canvas| canvas.at = *at),
                Item::Node(_) => self.edit_node(*place, |node| node.at = *at),
            });
        }
        change
    }

    /// Makes a group of items and groups of one document. It stands in the group that all of them were in, if they shared
    /// one. With `home`, it stays when nothing is in it.
    pub fn group(&mut self, document: Id, items: &[Item], groups: &[Id], new: Group) -> (Id, Change) {
        let (id, mut change) = (Id::random(), Change::default());
        let Some(board) = self.boards.get(&document) else { return (id, change) };
        let round = |group: Option<Id>| group.map_or(vec![], |group| board.round(group));
        let of_items = items.iter().map(|item| round(board.group_of(*item)));
        let of_groups = groups.iter().map(|id| round(board.groups.get(id).and_then(|group| group.group)));
        // The innermost group that is round everything.
        let shared = of_items.chain(of_groups).reduce(|mut a, b| {
            a.retain(|group| b.contains(group));
            a
        });
        let group = shared.and_then(|shared| shared.first().copied()).or(new.group);
        self.turn(Part::Group(document, id, Some(Group { group, ..new })), &mut change);
        // A new group is in none of them, so nothing can be refused.
        change.and(self.put_in(document, items, groups, Some(id)).unwrap_or_default());
        (id, change)
    }

    /// Puts items and groups in a group, or takes them out of all with None. Refused for a group that would be in itself.
    pub fn put_in(&mut self, document: Id, items: &[Item], groups: &[Id], into: Option<Id>) -> Result<Change, Refused> {
        let mut change = Change::default();
        let Some(board) = self.boards.get(&document) else { return Ok(change) };
        if into.is_some_and(|into| board.round(into).iter().any(|round| groups.contains(round))) {
            return Err(Refused::GroupInItself);
        }
        let left: BTreeSet<Id> = items.iter().filter_map(|item| board.group_of(*item)).collect();
        let left = left.into_iter().chain(groups.iter().filter_map(|id| board.groups.get(id)?.group)).collect();
        for item in items {
            let place = Place { document, item: *item };
            change.and(match item {
                Item::Canvas(_) => self.edit_canvas(place, |canvas| canvas.group = into),
                Item::Node(_) => self.edit_node(place, |node| node.group = into),
            });
        }
        for group in groups {
            change.and(self.edit_group(document, *group, |group| group.group = into));
        }
        self.drop_shown(document, &mut change);
        self.drop_empty(document, left, &mut change);
        Ok(change)
    }

    /// Lets groups show only settings of nodes that are in them.
    fn drop_shown(&mut self, document: Id, change: &mut Change) {
        let Some(board) = self.boards.get(&document) else { return };
        let gone: Vec<(Id, Vec<Shown>)> = board.groups.iter().map(|(id, group)| (*id, board.shown_in(*id, &group.shown))).collect();
        for (id, shown) in gone {
            change.and(self.edit_group(document, id, |group| group.shown = shown));
        }
    }

    /// Removes groups, and leaves what is in them where it is, in the group round each.
    pub fn ungroup(&mut self, document: Id, groups: &[Id]) -> Change {
        let mut change = Change::default();
        for id in groups {
            let Some(board) = self.boards.get(&document) else { break };
            let Some(round) = board.groups.get(id).map(|group| group.group) else { continue };
            let items: Vec<Item> = board.items_in(*id).collect();
            let inside: Vec<Id> = board.groups.iter().filter(|(_, group)| group.group == Some(*id)).map(|(id, _)| *id).collect();
            for item in items {
                let place = Place { document, item };
                change.and(match item {
                    Item::Canvas(_) => self.edit_canvas(place, |canvas| canvas.group = round),
                    Item::Node(_) => self.edit_node(place, |node| node.group = round),
                });
            }
            for group in inside {
                change.and(self.edit_group(document, group, |group| group.group = round));
            }
            self.turn(Part::Group(document, *id, None), &mut change);
        }
        change
    }

    /// Removes those of these groups that have nothing in them, unless they have a place of their own, and the groups round
    /// them that are empty then.
    fn drop_empty(&mut self, document: Id, groups: BTreeSet<Id>, change: &mut Change) {
        let mut open: Vec<Id> = groups.into_iter().collect();
        while let Some(id) = open.pop() {
            let Some(board) = self.boards.get(&document) else { return };
            let Some(group) = board.groups.get(&id).filter(|group| group.home.is_none()) else { continue };
            if board.items_in(id).next().is_none() && !board.groups.values().any(|other| other.group == Some(id)) {
                open.extend(group.group);
                self.turn(Part::Group(document, id, None), change);
            }
        }
    }

    /// Deletes items, with their wires. Refused when something that stays uses one of the canvases: the user is told what, and
    /// cuts the wire there first.
    pub fn remove(&mut self, places: &[Place]) -> Result<Change, Refused> {
        let mut change = Change::default();
        let out: Vec<_> =
            self.wires().into_iter().filter(|wire| places.contains(&wire.from.place) && !places.contains(&wire.to.place)).collect();
        let users: BTreeSet<Place> =
            out.iter().filter(|wire| matches!(wire.from.place.item, Item::Canvas(_))).map(|wire| wire.to.place).collect();
        if !users.is_empty() {
            let names = users.iter().map(|place| self.name(*place)).collect();
            return Err(Refused::InUse { users: users.into_iter().collect(), names });
        }
        for wire in &out {
            change.and(self.cut(&wire.to));
        }
        for place in places {
            let (document, id) = (place.document, place.item.id());
            let Some(board) = self.boards.get(&document).filter(|board| board.has(place.item)) else { continue };
            let left = board.group_of(place.item).into_iter().collect();
            match place.item {
                Item::Canvas(_) => {
                    self.turn(Part::Canvas(document, id, None), &mut change);
                    self.turn(Part::Content(*place, None), &mut change);
                }
                Item::Node(_) => {
                    self.turn(Part::Node(document, id, None), &mut change);
                    self.drop_shown(document, &mut change);
                }
            }
            self.drop_empty(document, left, &mut change);
        }
        Ok(change)
    }

    /// Copies nodes of one document, `aside` of where they are, with the wires between them and those that come into them.
    /// Wires that go out stay with the first ones. A group is copied when all of it is. Gives the new nodes.
    pub fn duplicate(&mut self, document: Id, nodes: &[Id], aside: [i32; 2]) -> (Vec<Id>, Change) {
        let Some(board) = self.boards.get(&document) else { return (vec![], Change::default()) };
        let mut copied = Board::new(document, board.kinds.clone());
        copied.nodes = board.nodes.iter().filter(|(id, _)| nodes.contains(id)).map(|(id, node)| (*id, node.clone())).collect();
        let is_whole = |group: Id| {
            let items = board.all_in(group);
            !items.is_empty() && items.iter().all(|item| matches!(item, Item::Node(id) if nodes.contains(id)))
        };
        let groups = board.groups.iter().filter(|(id, _)| is_whole(**id));
        copied.groups = groups.map(|(id, group)| (*id, group.clone())).collect();
        let (new, change) = self.put(document, &copied, true, |at| [at[0].saturating_add(aside[0]), at[1].saturating_add(aside[1])], 1.0);
        (new.into_values().collect(), change)
    }

    /// Puts copies of the nodes and groups of `from` on a board, each with a new id. Wires from outside come along with
    /// `from_outside`. `place` says where each goes, and `scale` how much wider it is. Gives the new id of each node.
    pub(crate) fn put(
        &mut self,
        document: Id,
        from: &Board,
        from_outside: bool,
        place: impl Fn([i32; 2]) -> [i32; 2],
        scale: f64,
    ) -> (BTreeMap<Id, Id>, Change) {
        let mut change = Change::default();
        let new = |ids: Vec<Id>| -> BTreeMap<Id, Id> { ids.into_iter().map(|id| (id, Id::random())).collect() };
        let nodes = new(from.nodes.keys().copied().collect());
        let groups = new(from.groups.keys().copied().collect());
        let outside = |id: Option<Id>| id.filter(|_| from_outside);
        let group_here = |id: Option<Id>| id.and_then(|id| groups.get(&id).copied()).or(outside(id));
        for (id, group) in &from.groups {
            let shown = group.shown.iter().filter_map(|shown| Some(Shown { node: *nodes.get(&shown.node)?, ..shown.clone() }));
            let home = group.home.map(|[left, top, width, height]| {
                let [left, top] = place([left, top]);
                [left, top, width, height]
            });
            let copy = Group { shown: shown.collect(), home, group: group_here(group.group), ..group.clone() };
            self.turn(Part::Group(document, groups[id], Some(copy)), &mut change);
        }
        for (id, node) in &from.nodes {
            let mut copy = Node { at: place(node.at), group: group_here(node.group), takes: BTreeMap::new(), ..node.clone() };
            copy.width = node.width.map(|width| ((f64::from(width) * scale).round() as u32).max(1));
            let here = |source: &From| {
                let inside = match source.place {
                    Place { document, item: Item::Node(id) } if document == from.id => nodes.get(&id),
                    _ => None,
                };
                match inside {
                    Some(id) => Some(From { place: Place::node(document, *id), dot: source.dot.clone() }),
                    None => from_outside.then(|| source.clone()),
                }
            };
            copy.takes = node.takes.iter().filter_map(|(key, took)| Some((key.clone(), took.each(here)?))).collect();
            self.turn(Part::Node(document, nodes[id], Some(copy)), &mut change);
        }
        (nodes, change)
    }
}
