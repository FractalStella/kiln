//! Templates: a group of nodes with their settings and the wires between them, to put down again anywhere. Those of the user
//! are a file each, in a folder for each module, and are there in every project. Others come with a module ([`Ready`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kiln_base::files::{has_ext, save_json};
use kiln_base::text::{file_name, numbered_name};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::board::{Board, Content, Contents, Group, Item, Lost, Node, Place, Whole};
use crate::fields::Wrong;
use crate::form::Form;
use crate::id::Id;
use crate::kind::Kinds;
use crate::save::{self, Read};
use crate::steps::Change;
use crate::wires::{Dot, From, To, Took};

/// What a file says. One with a higher number is of a newer Kiln and is left alone.
const FORMAT: u64 = 1;

/// A group of nodes to use again, with the comments in it.
#[derive(Clone, Debug)]
pub struct Template {
    pub name: String,
    /// Its nodes and the groups in it. The upper left corner of them all is at 0, 0.
    board: Board,
    /// The dots that had a wire from outside, those of one source together: one wire feeds them all again.
    feeds: Vec<Vec<At>>,
    /// The dot that gave what went on outside.
    out: Option<At>,
    /// What could not be used of its file. The user is told before it is saved over.
    pub wrongs: Vec<Wrong>,
}

/// A dot of one of its nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct At {
    pub node: Id,
    pub dot: String,
}

/// A template that comes with a module.
#[derive(Debug)]
pub struct Ready {
    pub template: Template,
    pub icon: &'static str,
    /// What it does, in a few words.
    pub what: &'static str,
    /// What other people call it, for the search.
    pub also: &'static str,
}

/// A template while it is made by code, with the same rules as by hand.
pub struct Making {
    boards: BTreeMap<Id, Board>,
    document: Id,
    /// The dots that the one wire from outside goes to.
    feeds: Vec<At>,
}

/// Where no canvas is, as in a template.
struct NoCanvases;

impl Contents for NoCanvases {
    fn get(&self, _: Place) -> Option<&dyn Content> {
        None
    }
    fn get_mut(&mut self, _: Place) -> Option<&mut dyn Content> {
        None
    }
    fn remove(&mut self, _: Place) -> Option<Lost> {
        None
    }
    fn give_back(&mut self, _: Place, _: Lost) {}
}

impl Making {
    pub fn new(kinds: Arc<Kinds>) -> Making {
        let document = Id::random();
        Making { boards: [(document, Board::new(document, kinds))].into(), document, feeds: vec![] }
    }
    fn change<R>(&mut self, job: impl FnOnce(&mut Whole) -> R) -> R {
        job(&mut Whole { boards: &mut self.boards, contents: &mut NoCanvases })
    }
    /// A node of this kind with these settings.
    pub fn node(&mut self, kind: &str, at: [i32; 2], settings: &[(&str, Value)]) -> Id {
        let document = self.document;
        self.change(|whole| {
            let (place, _) = whole.add_node(document, Node { kind: kind.into(), at, ..Node::default() });
            for (key, value) in settings {
                let set = whole.set(place, key, value.clone());
                debug_assert!(set.is_ok(), "{kind}: {key} can't be {value}");
            }
            place.item.id()
        })
    }
    /// Joins a dot of one node to a dot of another.
    pub fn join(&mut self, from: At, to: At) {
        let place = |id: Id| Place::node(self.document, id);
        let (from, to) = (From { place: place(from.node), dot: Dot::new(from.dot) }, To { place: place(to.node), dot: Dot::new(to.dot) });
        let joined = self.change(|whole| whole.join(from, to));
        debug_assert!(joined.is_ok(), "{:?}", joined.err());
    }
    /// The wire that the template is put on goes into this dot, and into all others that are fed.
    pub fn feed(&mut self, at: At) {
        self.feeds.push(at);
    }
    /// All of it, in a group with its name.
    pub fn done(mut self, name: &str) -> Option<Template> {
        let (document, feeds) = (self.document, std::mem::take(&mut self.feeds));
        let template = self.change(|whole| {
            let items: Vec<Item> = whole.boards[&document].nodes.keys().map(|id| Item::Node(*id)).collect();
            let (group, _) = whole.group(document, &items, &[], Group { name: name.into(), ..Group::default() }).ok()?;
            whole.template(document, group)
        })?;
        Some(Template { feeds: vec![feeds], ..template })
    }
}

/// What is in the file besides the board.
#[derive(Serialize, Deserialize)]
struct File {
    format: u64,
    name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    feeds: Vec<Vec<At>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    out: Option<At>,
    #[serde(flatten)]
    board: Map<String, Value>,
}

impl Template {
    /// Its nodes.
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Its nodes from left to right, as they are read. The order of their ids says nothing.
    fn in_order(&self) -> Vec<(&Id, &Node)> {
        let mut nodes: Vec<_> = self.board.nodes.iter().collect();
        nodes.sort_by_key(|(_, node)| node.at);
        nodes
    }

    /// The dots that a wire with this goes to: those that one wire from outside fed, else the first that is free. None of
    /// them when it takes no such thing.
    pub fn takes(&self, form: &Form) -> Vec<At> {
        let fits = |at: &At| {
            let kind = self.board.nodes.get(&at.node).and_then(|node| self.board.kinds.get(&node.kind));
            kind.and_then(|kind| kind.takes(&at.dot)).is_some_and(|takes| takes.forms.is_empty() || takes.forms.contains(form))
        };
        let is_fed = |at: &At| self.feeds.iter().flatten().any(|fed| fed == at) || self.board.nodes[&at.node].takes.contains_key(&at.dot);
        let dots = self.in_order().into_iter().flat_map(|(id, node)| {
            let takes = self.board.kinds.get(&node.kind).map_or(&[][..], |kind| kind.takes);
            takes.iter().map(|takes| At { node: *id, dot: takes.key.into() })
        });
        let free = dots.filter(|at| !is_fed(at)).map(|at| vec![at]);
        let all = self.feeds.iter().cloned().chain(free);
        all.map(|dots| dots.into_iter().filter(fits).collect::<Vec<_>>()).find(|dots| !dots.is_empty()).unwrap_or_default()
    }

    /// The dot that gives something for which `fits` says yes: the one that went on outside, else one of a node that
    /// nothing in it uses.
    pub fn gives(&self, fits: impl Fn(&Form) -> bool) -> Option<At> {
        let kind = |id: &Id| self.board.nodes.get(id).and_then(|node| self.board.kinds.get(&node.kind));
        let is_right = |at: &At| kind(&at.node).and_then(|kind| kind.gives(&at.dot)).is_some_and(|gives| fits(&gives.form));
        let used: BTreeSet<Item> =
            self.board.nodes.values().flat_map(|node| node.takes.values().flat_map(Took::wires)).map(|(_, from)| from.place.item).collect();
        let ends = self.in_order().into_iter().rev().map(|(id, _)| id).filter(|id| !used.contains(&Item::Node(**id)));
        let dots = ends.flat_map(|id| {
            let gives = kind(id).map_or(&[][..], |kind| kind.gives);
            gives.iter().map(|gives| At { node: *id, dot: gives.key.into() })
        });
        self.out.clone().filter(&is_right).or_else(|| { dots }.find(&is_right))
    }

    /// As it is in a file.
    fn file(&self) -> File {
        let (feeds, out) = (self.feeds.clone(), self.out.clone());
        File { format: FORMAT, name: self.name.clone(), feeds, out, board: save::write(&self.board) }
    }

    /// Reads one. None when it is damaged, of a newer Kiln, or empty.
    fn read(bytes: &[u8], kinds: Arc<Kinds>) -> Option<Template> {
        let file: File = serde_json::from_slice(bytes).ok().filter(|file: &File| file.format <= FORMAT)?;
        let Read { board, wrongs, .. } = save::read(Id::random(), kinds, &file.board);
        (!board.nodes.is_empty()).then_some(Template { name: file.name, board, feeds: file.feeds, out: file.out, wrongs })
    }
}

impl Whole<'_> {
    /// What is in a group, by its name. None without a node in it. Canvases stay behind: a wire from one is a wire from
    /// outside.
    pub fn template(&self, document: Id, group: Id) -> Option<Template> {
        let from = self.boards.get(&document)?;
        let mut board = Board::new(document, from.kinds.clone());
        let nodes = from.all_in(group).into_iter().filter_map(|item| if let Item::Node(id) = item { Some(id) } else { None });
        board.nodes = nodes.map(|id| (id, from.nodes[&id].clone())).collect();
        let comments = from.comments.iter().filter(|(_, comment)| comment.group.is_some_and(|own| from.round(own).contains(&group)));
        board.comments = comments.map(|(id, comment)| (*id, comment.clone())).collect();
        let places = || board.nodes.values().map(|node| node.at).chain(board.comments.values().map(|comment| comment.at));
        let corner = |side: usize| places().map(|at| at[side]).min();
        let (left, top) = (corner(0)?, corner(1)?);
        if board.nodes.is_empty() {
            return None;
        }
        let is_inside = |place: Place| place.document == document && matches!(place.item, Item::Node(id) if board.nodes.contains_key(&id));
        let mut fed: BTreeMap<From, Vec<At>> = BTreeMap::new();
        let mut out = None;
        for wire in self.wires() {
            match (is_inside(wire.from.place), is_inside(wire.to.place)) {
                (false, true) => fed.entry(wire.from).or_default().push(At { node: wire.to.place.item.id(), dot: wire.to.dot.key }),
                (true, false) => out = out.or(Some(At { node: wire.from.place.item.id(), dot: wire.from.dot.key })),
                _ => {}
            }
        }
        // A group in it comes along when something else than canvases is in it, or in a group inside it.
        let has_more = |id: &Id| from.all_in(*id).iter().any(|item| !matches!(item, Item::Canvas(_)));
        let groups = from.groups.iter().filter(|(id, _)| from.round(**id).contains(&group) && has_more(id));
        board.groups = groups.map(|(id, group)| (*id, group.clone())).collect();
        let inside: BTreeSet<Id> = board.nodes.keys().copied().collect();
        let keep = |from: &From| {
            let is_kept = from.place.document == document && matches!(from.place.item, Item::Node(id) if inside.contains(&id));
            is_kept.then(|| from.clone())
        };
        let from_corner = |at: [i32; 2]| [at[0].saturating_sub(left), at[1].saturating_sub(top)];
        for comment in board.comments.values_mut() {
            comment.at = from_corner(comment.at);
        }
        for node in board.nodes.values_mut() {
            node.at = from_corner(node.at);
            node.takes = std::mem::take(&mut node.takes).into_iter().filter_map(|(key, took)| Some((key, took.each(keep)?))).collect();
        }
        for (id, own) in &mut board.groups {
            // The group itself comes along, without the one it is in here.
            own.group = own.group.filter(|_| *id != group);
            own.home = None;
            own.shown.retain(|shown| inside.contains(&shown.node));
        }
        Some(Template { name: from.groups.get(&group)?.name.clone(), board, feeds: fed.into_values().collect(), out, wrongs: vec![] })
    }

    /// Puts a template on a board with its upper left corner at `at`, and everything in it `scale` times as large. Gives the
    /// place that each of its nodes has now, by the id it has in the template.
    pub fn put_template(&mut self, document: Id, template: &Template, at: [i32; 2], scale: f64) -> (BTreeMap<Id, Place>, Change) {
        let place = |own: [i32; 2]| [0, 1].map(|side| at[side].saturating_add((f64::from(own[side]) * scale).round() as i32));
        let (new, change) = self.put(document, &template.board, false, place, scale);
        (new.into_iter().map(|(old, item)| (old, Place { document, item })).collect(), change)
    }

    /// Joins one wire to each of these dots of a template that was just put down. What does not fit is left out.
    pub fn feed_template(&mut self, from: &From, dots: &[At], put: &BTreeMap<Id, Place>) -> Change {
        let mut change = Change::default();
        for at in dots {
            let Some(place) = put.get(&at.node) else { continue };
            change.and(self.join(from.clone(), To { place: *place, dot: Dot::new(&at.dot) }).unwrap_or_default());
        }
        change
    }
}

/// The user's own templates in a folder, by name, with the file of each.
pub fn list(folder: &Path, kinds: &Arc<Kinds>) -> Vec<(PathBuf, Template)> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let read = |path: PathBuf| Some((path.clone(), Template::read(&fs::read(&path).ok()?, kinds.clone())?));
    let mut all: Vec<_> = files.filter(|path| has_ext(path, &["json"])).filter_map(read).collect();
    all.sort_by_key(|(_, template)| template.name.to_lowercase());
    all
}

/// Whether two names are the same to people.
pub fn is_same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Deletes the template with this file.
pub fn remove(path: &Path) -> Result<()> {
    fs::remove_file(path)
}

/// Keeps a template, in place of the one with its name.
pub fn save(folder: &Path, template: &Template) -> Result<()> {
    let old = list(folder, &template.board.kinds).into_iter().find(|(_, old)| is_same_name(&old.name, &template.name));
    let new = || {
        let name = numbered_name(&file_name(&template.name, "Template"), " ", |name| folder.join(format!("{name}.json")).exists());
        folder.join(format!("{name}.json"))
    };
    save_json(old.map_or_else(new, |(path, _)| path), &template.file())
}
