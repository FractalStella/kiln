//! The board of a document: its canvases, nodes and groups, and what can be done with them. What is in a canvas belongs to
//! its module; the base asks for it through [`Contents`].

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kiln_undo::Step;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::fields::Wrong;
use crate::follow::Passed;
use crate::form::{Form, Thing};
use crate::id::Id;
use crate::kind::{Kinds, Setting};
use crate::steps::{Change, Part};
use crate::wires::{Dot, From, Refused, Took};

/// What stands on a board by itself. A comment has no dots, so no wire goes to one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    Canvas(Id),
    Node(Id),
    Comment(Id),
    /// Another document that stands on this board, with a board of its own. Only the board of a project has these.
    Document(Id),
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
    pub folded: bool,
    /// The group it is in.
    pub group: Option<Id>,
    /// Fields that a newer Kiln wrote.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Words on the board, for people.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub text: String,
    pub at: [i32; 2],
    /// Width and height.
    pub size: [u32; 2],
    /// The group it is in.
    pub group: Option<Id>,
    /// Fields that a newer Kiln wrote.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Where another document stands on the board of a project. Everything in that document is that far from its own corner.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Standing {
    pub at: [i32; 2],
    /// The group it is in: that of its module, or one inside it.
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
    /// The key of the module that this is the group of: the documents of the module stand in it. Each module has one at most,
    /// and it stands in no other group.
    pub module: Option<String>,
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
    /// What the user calls the document: the name of its file, which does not have it in it. Empty when nobody said.
    pub name: String,
    /// The kinds of nodes of its module.
    pub kinds: Arc<Kinds>,
    pub canvases: BTreeMap<Id, Canvas>,
    pub nodes: BTreeMap<Id, Node>,
    pub comments: BTreeMap<Id, Comment>,
    pub groups: BTreeMap<Id, Group>,
    /// The documents that stand on it, by their ids.
    pub documents: BTreeMap<Id, Standing>,
}

/// What a canvas holds. Paint's is a stack of layers. A module whose own undo brings back something with a wire asks
/// [`Whole::refuses`] first, as other wires can have come since.
pub trait Content {
    /// The dots on its right.
    fn gives(&self) -> Vec<Given>;
    /// The dots on its left that a new wire can go to.
    fn takes(&self) -> Vec<Free>;
    /// The wires that come into it, each with the dot it goes to.
    fn receives(&self) -> Vec<(Dot, From)>;
    /// Why the dot does not take this, as the user reads it. None when it does. The canvas decides what it makes of it.
    fn refuses(&self, into: &Dot, form: &Form) -> Option<String>;
    /// Whether what a wire brings into this dot is only to look at: it goes out by no dot. So two canvases can each show the
    /// other, as nothing feeds itself.
    fn is_guide(&self, _into: &Dot) -> bool {
        false
    }
    /// Whether a new wire into this free dot can be one that is only to look at. Then it can come from what uses this canvas.
    fn takes_guide(&self, _into: &Dot, _form: &Form) -> bool {
        false
    }
    /// Takes a new wire, and gives the dot that it goes to from now on: that of the new layer, for example. What it brings comes
    /// later, with `receive`. Only for what it does not refuse.
    fn take(&mut self, into: &Dot, new: &New) -> Dot;
    /// Makes what a wire brought follow another source. What was added on top of it stays.
    fn follow(&mut self, into: &Dot, from: &From);
    /// Takes away what a wire brought. None when there is no such wire.
    fn lose(&mut self, into: &Dot) -> Option<Lost>;
    /// Puts back what `lose` took away.
    fn give_back(&mut self, lost: Lost);
    /// The version of what it was given last by this wire, as `receive` told it. Some(0) when it was told that nothing comes, and
    /// None when it was told nothing yet.
    fn has(&self, into: &Dot) -> Option<u64>;
    /// What a wire brings now, or None when it brings nothing any more. This is no step to undo, as undo goes by what it comes
    /// from.
    fn receive(&mut self, into: &Dot, passed: Option<&Passed>);
    /// What a node that gives nothing yet begins with, once it is joined to this dot: see [`Setting::keeps`](crate::kind::Setting).
    fn begins(&self, _into: &Dot) -> Option<Arc<dyn Thing>> {
        None
    }
    /// Nodes that its menu adds and joins to it.
    fn adds(&self) -> Vec<Adds> {
        vec![]
    }
    /// Whether all of it was read. What only says what it receives gives nothing yet, and is given nothing.
    fn is_open(&self) -> bool {
        true
    }
    /// What makes the things that go out by these dots, one for each. It runs on a thread, and only when `version` changed.
    fn shows(&self, dots: &[Dot]) -> Work;
    /// Another number each time something changes in what goes out of it, and never one that it had before.
    fn version(&self) -> u64;
}

/// What a node or a canvas gives by each of its dots, or why it cannot.
/// A node can give one more thing after those: what it shows, where that is none of them.
pub type Answer = Result<Vec<Option<Arc<dyn Thing>>>, String>;
/// Works that out.
pub type Work = Box<dyn FnOnce() -> Answer + Send>;

/// A wire that is joined to a free dot of a canvas.
pub struct New<'a> {
    pub from: &'a From,
    pub form: Form,
    /// What the user calls what it comes from.
    pub name: &'a str,
    /// It is only to look at, as it comes from what uses this canvas.
    pub is_guide: bool,
}

/// A dot on the right of a canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    pub dot: Dot,
    pub name: String,
    pub form: Form,
}

/// A dot on the left of a canvas that is still free.
#[derive(Clone, Debug, PartialEq)]
pub struct Free {
    pub dot: Dot,
    /// What a wire makes there, such as "New layer".
    pub name: String,
}

/// A node that the menu of a canvas adds.
#[derive(Clone, Debug, PartialEq)]
pub struct Adds {
    /// The key of its kind.
    pub kind: &'static str,
    /// The dot of the canvas that it is joined to.
    pub into: Dot,
    /// What the menu says.
    pub name: &'static str,
    pub tip: &'static str,
    /// Why it cannot be added now.
    pub why_off: Option<&'static str>,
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

/// What something is called that has no name.
const NAMELESS: &str = "Something without a name";

impl Item {
    pub fn id(self) -> Id {
        let (Item::Canvas(id) | Item::Node(id) | Item::Comment(id) | Item::Document(id)) = self;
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
    pub fn comment(document: Id, id: Id) -> Place {
        Place { document, item: Item::Comment(id) }
    }
    /// Another document that stands on the board of `project`.
    pub fn document(project: Id, id: Id) -> Place {
        Place { document: project, item: Item::Document(id) }
    }
}

impl Board {
    /// A board with nothing on it.
    pub fn new(id: Id, kinds: Arc<Kinds>) -> Board {
        let (canvases, nodes, comments, groups, documents) = Default::default();
        Board { id, name: String::new(), kinds, canvases, nodes, comments, groups, documents }
    }
    /// Its canvas, when it has only one. The user then has one name for both, which is that of the document.
    pub fn only_canvas(&self) -> Option<Id> {
        let mut all = self.canvases.keys();
        all.next().copied().filter(|_| all.next().is_none())
    }
    /// What the user calls an item.
    pub fn name(&self, item: Item) -> String {
        let name = match item {
            Item::Canvas(id) if !self.name.is_empty() && self.only_canvas() == Some(id) => Some(self.name.clone()),
            Item::Canvas(id) => self.canvases.get(&id).map(|canvas| canvas.name.clone()),
            Item::Node(id) => self.nodes.get(&id).map(|node| self.kinds.get(&node.kind).map_or(node.kind.clone(), |kind| kind.name.into())),
            Item::Comment(id) => self.comments.get(&id).map(|_| "Comment".into()),
            Item::Document(_) => None,
        };
        name.filter(|name| !name.is_empty()).unwrap_or_else(|| NAMELESS.into())
    }
    /// Whether the item is on it.
    pub fn has(&self, item: Item) -> bool {
        match item {
            Item::Canvas(id) => self.canvases.contains_key(&id),
            Item::Node(id) => self.nodes.contains_key(&id),
            Item::Comment(id) => self.comments.contains_key(&id),
            Item::Document(id) => self.documents.contains_key(&id),
        }
    }
    /// The group that an item is in itself.
    pub fn group_of(&self, item: Item) -> Option<Id> {
        match item {
            Item::Canvas(id) => self.canvases.get(&id)?.group,
            Item::Node(id) => self.nodes.get(&id)?.group,
            Item::Comment(id) => self.comments.get(&id)?.group,
            Item::Document(id) => self.documents.get(&id)?.group,
        }
    }
    /// Everything that stands on it by itself.
    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        let canvases = self.canvases.keys().map(|id| Item::Canvas(*id));
        let nodes = self.nodes.keys().map(|id| Item::Node(*id));
        let comments = self.comments.keys().map(|id| Item::Comment(*id));
        canvases.chain(nodes).chain(comments).chain(self.documents.keys().map(|id| Item::Document(*id)))
    }
    /// The items that are in a group itself, not in a group inside it.
    pub fn items_in(&self, group: Id) -> impl Iterator<Item = Item> + '_ {
        self.items().filter(move |item| self.group_of(*item) == Some(group))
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
    /// The group of a module that is round this group, or is this group itself.
    pub fn module_round(&self, group: Option<Id>) -> Option<Id> {
        self.round(group?).into_iter().find(|id| self.groups[id].module.is_some())
    }
    /// The group of a module, by its key.
    pub fn module_group(&self, module: &str) -> Option<Id> {
        self.groups.iter().find(|(_, group)| group.module.as_deref() == Some(module)).map(|(id, _)| *id)
    }
    /// Those of `shown` whose node is in the group, or in a group inside it.
    pub(crate) fn shown_in(&self, group: Id, shown: &[Shown]) -> Vec<Shown> {
        let round = |node: Id| self.group_of(Item::Node(node)).map_or(vec![], |own| self.round(own));
        shown.iter().filter(|shown| round(shown.node).contains(&group)).cloned().collect()
    }
    /// All items in a group and in the groups inside it.
    pub fn all_in(&self, group: Id) -> Vec<Item> {
        let inside = self.groups.keys().filter(|id| self.round(**id).contains(&group));
        inside.flat_map(|id| self.items_in(*id)).collect()
    }
}

impl Whole<'_> {
    /// What the user calls an item.
    pub fn name(&self, place: Place) -> String {
        self.boards.get(&place.document).map_or(NAMELESS.into(), |board| board.name(place.item))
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

    /// Lets a document stand on the board of `project`. Its own board, and what its canvases hold, are there already.
    pub fn add_document(&mut self, project: Id, id: Id, standing: Standing) -> Change {
        let mut change = Change::default();
        // These parts are done: undoing them takes the document away.
        let canvases = self.boards.get(&id).into_iter().flat_map(|board| board.canvases.keys());
        change.parts.extend(canvases.map(|canvas| Part::Content(Place::canvas(id, *canvas), None)));
        change.parts.push(Part::Board(id, None));
        self.turn(Part::Document(project, id, Some(standing)), &mut change);
        change
    }

    /// Puts a node on the board, and says which it is.
    pub fn add_node(&mut self, document: Id, node: Node) -> (Place, Change) {
        let (id, mut change) = (Id::random(), Change::default());
        self.turn(Part::Node(document, id, Some(node)), &mut change);
        (Place::node(document, id), change)
    }

    /// Puts a comment on the board, and says which it is.
    pub fn add_comment(&mut self, document: Id, comment: Comment) -> (Place, Change) {
        let (id, mut change) = (Id::random(), Change::default());
        self.turn(Part::Comment(document, id, Some(comment)), &mut change);
        (Place::comment(document, id), change)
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

    /// Gives a canvas another name, and its document too when it is the only one there.
    pub fn rename_canvas(&mut self, place: Place, name: &str) -> Change {
        let is_only = self.boards.get(&place.document).is_some_and(|board| board.only_canvas() == Some(place.item.id()));
        let mut change = self.edit_canvas(place, |canvas| canvas.name = name.into());
        if is_only {
            change.and(self.rename_document(place.document, name));
        }
        change
    }

    /// Gives a document another name.
    pub fn rename_document(&mut self, id: Id, name: &str) -> Change {
        let mut change = Change::default();
        if self.boards.get(&id).is_some_and(|board| board.name != name) {
            self.turn(Part::Name(id, name.into()), &mut change);
        }
        change
    }

    /// Changes a comment: its text, for example.
    pub fn edit_comment(&mut self, place: Place, edit: impl FnOnce(&mut Comment)) -> Change {
        let id = place.item.id();
        let now = self.boards.get(&place.document).and_then(|board| board.comments.get(&id)).cloned();
        self.edit(now, edit, |new| Part::Comment(place.document, id, Some(new)))
    }

    /// Changes a group: its name, for example. `put_in` changes the group it is in.
    pub fn edit_group(&mut self, document: Id, id: Id, edit: impl FnOnce(&mut Group)) -> Change {
        let now = self.boards.get(&document).and_then(|board| board.groups.get(&id)).cloned();
        self.edit(now, edit, |new| Part::Group(document, id, Some(new)))
    }

    /// Changes where a document stands.
    pub fn edit_document(&mut self, place: Place, edit: impl FnOnce(&mut Standing)) -> Change {
        let id = place.item.id();
        let now = self.boards.get(&place.document).and_then(|board| board.documents.get(&id)).cloned();
        self.edit(now, edit, |new| Part::Document(place.document, id, Some(new)))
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

    /// Makes a node another kind of its family. Settings that the new kind has too stay, and so do all wires but those into
    /// settings that are gone.
    pub fn turn_into(&mut self, place: Place, key: &str) -> Change {
        let Some(node) = self.node(place) else { return Change::default() };
        let kinds = self.boards[&place.document].kinds.clone();
        let Some(was) = kinds.get(&node.kind) else { return Change::default() };
        let Some(kind) = kinds.family(was).into_iter().find(|kind| kind.key == key) else { return Change::default() };
        let mut change = self.edit_node(place, |node| {
            node.kind = key.into();
            node.settings.retain(|key, value| {
                let field = kind.setting(key).map(|setting| setting.field);
                // What a newer Kiln wrote is none of this.
                field.map_or(was.setting(key).is_none(), |field| !field.is_start(value) && field.check(value, "", &mut vec![]).is_ok())
            });
            let fits = |key: &str| kind.setting(key).and_then(Setting::takes) == was.setting(key).and_then(Setting::takes);
            node.takes.retain(|key, _| was.setting(key).is_none() || fits(key));
        });
        let id = place.item.id();
        let shows: Vec<Id> = self.boards[&place.document]
            .groups
            .iter()
            .filter(|(_, group)| group.shown.iter().any(|shown| shown.node == id))
            .map(|(id, _)| *id)
            .collect();
        for group in shows {
            change.and(self.edit_group(place.document, group, |group| {
                group.shown.retain(|shown| shown.node != id || kind.setting(&shown.setting).is_some_and(Setting::is_plain));
            }));
        }
        change
    }

    /// Moves items to new places.
    pub fn put_at(&mut self, places: &[(Place, [i32; 2])]) -> Change {
        let mut change = Change::default();
        for (place, at) in places {
            change.and(match place.item {
                Item::Canvas(_) => self.edit_canvas(*place, |canvas| canvas.at = *at),
                Item::Node(_) => self.edit_node(*place, |node| node.at = *at),
                Item::Comment(_) => self.edit_comment(*place, |comment| comment.at = *at),
                Item::Document(_) => self.edit_document(*place, |standing| standing.at = *at),
            });
        }
        change
    }

    /// Makes a group of items and groups of one document. It stands in the group that all of them were in, if they shared
    /// one. With `home`, it stays when nothing is in it. Refused when they belong to different modules.
    pub fn group(&mut self, document: Id, items: &[Item], groups: &[Id], new: Group) -> Result<(Id, Change), Refused> {
        let (id, mut change) = (Id::random(), Change::default());
        let Some(board) = self.boards.get(&document) else { return Ok((id, change)) };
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
        match self.put_in(document, items, groups, Some(id)) {
            Ok(put) => change.and(put),
            Err(why) => {
                change.undo(self);
                return Err(why);
            }
        }
        Ok((id, change))
    }

    /// Puts items and groups in a group, or takes them out of all with None. Refused for a group that would be in itself, and
    /// for the group of a module. A document stays in the group of its module.
    pub fn put_in(&mut self, document: Id, items: &[Item], groups: &[Id], into: Option<Id>) -> Result<Change, Refused> {
        let mut change = Change::default();
        let Some(board) = self.boards.get(&document) else { return Ok(change) };
        if into.is_some_and(|into| board.round(into).iter().any(|round| groups.contains(round))) {
            return Err(Refused::GroupInItself);
        }
        if groups.iter().any(|id| board.groups.get(id).is_some_and(|group| group.module.is_some())) {
            return Err(Refused::ModuleGroup);
        }
        let has_document = |group: Id| board.all_in(group).iter().any(|item| matches!(item, Item::Document(_)));
        // The group of the module that something has to stay in.
        let bound = |group: Option<Id>, is_bound: bool| board.module_round(group).filter(|_| is_bound);
        let of_items = items.iter().map(|item| bound(board.group_of(*item), matches!(item, Item::Document(_))));
        let of_groups = groups.iter().map(|id| bound(board.groups.get(id).and_then(|group| group.group), has_document(*id)));
        let (of_items, of_groups): (Vec<_>, Vec<_>) = (of_items.collect(), of_groups.collect());
        let goes_to = board.module_round(into);
        if into.is_some() && of_items.iter().chain(&of_groups).flatten().any(|module| Some(*module) != goes_to) {
            return Err(Refused::OtherModule);
        }
        let left: BTreeSet<Id> = items.iter().filter_map(|item| board.group_of(*item)).collect();
        let left = left.into_iter().chain(groups.iter().filter_map(|id| board.groups.get(id)?.group)).collect();
        for (item, module) in items.iter().zip(of_items) {
            let place = Place { document, item: *item };
            change.and(self.set_group(place, into.or(module)));
        }
        for (group, module) in groups.iter().zip(of_groups) {
            change.and(self.edit_group(document, *group, |group| group.group = into.or(module)));
        }
        self.drop_shown(document, &mut change);
        self.drop_empty(document, left, &mut change);
        Ok(change)
    }

    /// Writes down the group that an item is in.
    fn set_group(&mut self, place: Place, group: Option<Id>) -> Change {
        match place.item {
            Item::Canvas(_) => self.edit_canvas(place, |canvas| canvas.group = group),
            Item::Node(_) => self.edit_node(place, |node| node.group = group),
            Item::Comment(_) => self.edit_comment(place, |comment| comment.group = group),
            Item::Document(_) => self.edit_document(place, |standing| standing.group = group),
        }
    }

    /// Lets groups show only settings of nodes that are in them.
    fn drop_shown(&mut self, document: Id, change: &mut Change) {
        let Some(board) = self.boards.get(&document) else { return };
        let gone: Vec<(Id, Vec<Shown>)> = board.groups.iter().map(|(id, group)| (*id, board.shown_in(*id, &group.shown))).collect();
        for (id, shown) in gone {
            change.and(self.edit_group(document, id, |group| group.shown = shown));
        }
    }

    /// Removes groups, and leaves what is in them where it is, in the group round each. The group of a module stays.
    pub fn ungroup(&mut self, document: Id, groups: &[Id]) -> Change {
        let mut change = Change::default();
        for id in groups {
            let Some(board) = self.boards.get(&document) else { break };
            let Some(round) = board.groups.get(id).filter(|group| group.module.is_none()).map(|group| group.group) else { continue };
            let items: Vec<Item> = board.items_in(*id).collect();
            let inside: Vec<Id> = board.groups.iter().filter(|(_, group)| group.group == Some(*id)).map(|(id, _)| *id).collect();
            for item in items {
                change.and(self.set_group(Place { document, item }, round));
            }
            for group in inside {
                change.and(self.edit_group(document, group, |group| group.group = round));
            }
            self.turn(Part::Group(document, *id, None), &mut change);
        }
        change
    }

    /// Removes a group in which nothing is left, with the empty groups in it. One that still has something in it stays.
    pub fn remove_group(&mut self, document: Id, id: Id) -> Change {
        let mut change = Change::default();
        let Some(board) = self.boards.get(&document).filter(|board| board.all_in(id).is_empty()) else { return change };
        let inside: Vec<Id> = board.groups.keys().filter(|inner| board.round(**inner).contains(&id)).copied().collect();
        for group in inside {
            self.turn(Part::Group(document, group, None), &mut change);
        }
        change
    }

    /// Removes those of these groups that have nothing in them, unless they have a place of their own, and the groups round
    /// them that are empty then.
    fn drop_empty(&mut self, document: Id, groups: BTreeSet<Id>, change: &mut Change) {
        let mut open: Vec<Id> = groups.into_iter().collect();
        while let Some(id) = open.pop() {
            let Some(board) = self.boards.get(&document) else { return };
            let Some(group) = board.groups.get(&id).filter(|group| group.home.is_none() && group.module.is_none()) else { continue };
            if board.items_in(id).next().is_none() && !board.groups.values().any(|other| other.group == Some(id)) {
                open.extend(group.group);
                self.turn(Part::Group(document, id, None), change);
            }
        }
    }

    /// Deletes items, with their wires. Refused when something that stays uses one of the canvases: the user is told what, and
    /// cuts the wire there first. A document goes with its whole board, also when everything on that board is deleted.
    pub fn remove(&mut self, places: &[Place]) -> Result<Change, Refused> {
        let mut change = Change::default();
        let (places, documents) = self.with_documents(places);
        let out: Vec<_> =
            self.wires().into_iter().filter(|wire| places.contains(&wire.from.place) && !places.contains(&wire.to.place)).collect();
        let users: BTreeSet<Place> =
            out.iter().filter(|wire| matches!(wire.from.place.item, Item::Canvas(_))).map(|wire| wire.to.place).collect();
        if !users.is_empty() {
            let names = users.iter().map(|place| self.name(*place)).collect();
            return Err(Refused::InUse { users: users.into_iter().collect(), names });
        }
        for wire in &out {
            match self.take_out(&wire.to) {
                Ok(cut) => change.and(cut),
                Err(why) => {
                    change.undo(self);
                    return Err(why);
                }
            }
        }
        // The board of a document goes as a whole, below.
        for place in places.iter().filter(|place| !documents.iter().any(|gone| gone.item.id() == place.document)) {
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
                Item::Comment(_) => self.turn(Part::Comment(document, id, None), &mut change),
                Item::Document(_) => {}
            }
            self.drop_empty(document, left, &mut change);
        }
        for place in documents {
            let (project, id) = (place.document, place.item.id());
            let left = self.boards.get(&project).and_then(|board| board.group_of(place.item)).into_iter().collect();
            let canvases: Vec<Id> = self.boards.get(&id).map_or(vec![], |board| board.canvases.keys().copied().collect());
            for canvas in canvases {
                self.turn(Part::Content(Place::canvas(id, canvas), None), &mut change);
            }
            self.turn(Part::Board(id, None), &mut change);
            self.turn(Part::Document(project, id, None), &mut change);
            self.drop_empty(project, left, &mut change);
        }
        Ok(change)
    }

    /// What is deleted with these: all that is on the board of a document that goes, and the documents themselves.
    fn with_documents(&self, places: &[Place]) -> (BTreeSet<Place>, BTreeSet<Place>) {
        let mut all: BTreeSet<Place> = places.iter().copied().collect();
        let mut documents = BTreeSet::new();
        for (project, board) in self.boards.iter() {
            for id in board.documents.keys() {
                let on_it = self.boards.get(id).into_iter().flat_map(Board::items);
                let on_it: Vec<Place> = on_it.map(|item| Place { document: *id, item }).collect();
                let place = Place::document(*project, *id);
                if all.contains(&place) || (!on_it.is_empty() && on_it.iter().all(|place| all.contains(place))) {
                    all.extend(on_it);
                    documents.insert(place);
                }
            }
        }
        (all, documents)
    }

    /// Copies nodes and comments of one document, `aside` of where they are, with the wires between them and those that come
    /// into them. Wires that go out stay with the first ones. A group is copied when all of it is. Canvases are not: what is
    /// in one is copied by its module. Gives the new items.
    pub fn duplicate(&mut self, document: Id, items: &[Item], aside: [i32; 2]) -> (Vec<Item>, Change) {
        let Some(board) = self.boards.get(&document) else { return (vec![], Change::default()) };
        let mut copied = Board::new(document, board.kinds.clone());
        let is_copied = |item: Item| !matches!(item, Item::Canvas(_) | Item::Document(_)) && items.contains(&item);
        let nodes = board.nodes.iter().filter(|(id, _)| is_copied(Item::Node(**id)));
        copied.nodes = nodes.map(|(id, node)| (*id, node.clone())).collect();
        let comments = board.comments.iter().filter(|(id, _)| is_copied(Item::Comment(**id)));
        copied.comments = comments.map(|(id, comment)| (*id, comment.clone())).collect();
        let is_whole = |group: Id| {
            let inside = board.all_in(group);
            !inside.is_empty() && inside.iter().all(|item| is_copied(*item))
        };
        // A module has one group only.
        let groups = board.groups.iter().filter(|(id, group)| group.module.is_none() && is_whole(**id));
        copied.groups = groups.map(|(id, group)| (*id, group.clone())).collect();
        let (new, change) = self.put(document, &copied, true, |at| [at[0].saturating_add(aside[0]), at[1].saturating_add(aside[1])], 1.0);
        (new.into_values().collect(), change)
    }

    /// Puts copies of the nodes, comments and groups of `from` on a board, each with a new id. Wires from outside come along
    /// with `from_outside`. `place` says where each goes, and `scale` how much wider it is. Gives the new item of each.
    pub(crate) fn put(
        &mut self,
        document: Id,
        from: &Board,
        from_outside: bool,
        place: impl Fn([i32; 2]) -> [i32; 2],
        scale: f64,
    ) -> (BTreeMap<Id, Item>, Change) {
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
            // A module has one group only.
            let copy = Group { shown: shown.collect(), home, group: group_here(group.group), module: None, ..group.clone() };
            self.turn(Part::Group(document, groups[id], Some(copy)), &mut change);
        }
        let scaled = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
        for (id, node) in &from.nodes {
            let mut copy = Node { at: place(node.at), group: group_here(node.group), takes: BTreeMap::new(), ..node.clone() };
            copy.width = node.width.map(scaled);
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
        let mut made: BTreeMap<Id, Item> = nodes.into_iter().map(|(old, new)| (old, Item::Node(new))).collect();
        for (id, comment) in &from.comments {
            let (new, size) = (Id::random(), comment.size.map(scaled));
            let copy = Comment { at: place(comment.at), size, group: group_here(comment.group), ..comment.clone() };
            self.turn(Part::Comment(document, new, Some(copy)), &mut change);
            made.insert(*id, Item::Comment(new));
        }
        (made, change)
    }
}
