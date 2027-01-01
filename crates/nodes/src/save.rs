//! Reads and writes a board, the same way for every module. Every field is checked with the lists here, and what is wrong is
//! told. A module puts the fields of its own in [`Canvas::other`] before writing and takes them out after reading.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::board::{Board, Canvas, Comment, Group, Item, Node, Place, Standing};
use crate::fields::{Field, Holds, Start, Wrong, check, thin};
use crate::id::Id;
use crate::kind::Kinds;
use crate::wires::{Dot, From, Took, WHOLE};

/// A whole number that fits a place on the board.
const PLACE: Holds = Holds::Whole(i32::MIN as i64, i32::MAX as i64);

const ID: Field = Field { key: "id", holds: Holds::Id, start: Start::Needed };
const AT: Field = Field { key: "at", holds: Holds::Row(2, &PLACE), start: Start::Zeros(2) };
const GROUP: Field = Field { key: "group", holds: Holds::Id, start: Start::None };
const NAME: Field = Field { key: "name", holds: Holds::Words, start: Start::Words("") };

/// The fields that a canvas has in every module.
pub const CANVAS_FIELDS: &[Field] = &[ID, NAME, AT, GROUP];

pub const NODE_FIELDS: &[Field] = &[
    ID,
    Field { key: "kind", holds: Holds::Words, start: Start::Needed },
    AT,
    Field { key: "width", holds: Holds::Whole(1, i32::MAX as i64), start: Start::None },
    // The kind of the node has the list of its settings.
    Field { key: "settings", holds: Holds::Item(&[]), start: Start::None },
    // Read by `read_from`, for each dot.
    Field { key: "takes", holds: Holds::Item(&[]), start: Start::None },
    Field { key: "text", holds: Holds::Words, start: Start::Words("") },
    Field { key: "colours", holds: Holds::List(&Holds::Colour), start: Start::Empty },
    Field { key: "folded", holds: Holds::YesNo, start: Start::YesNo(false) },
    GROUP,
];

pub const COMMENT_FIELDS: &[Field] = &[
    ID,
    Field { key: "text", holds: Holds::Words, start: Start::Words("") },
    AT,
    Field { key: "size", holds: Holds::Row(2, &Holds::Whole(0, i32::MAX as i64)), start: Start::Zeros(2) },
    GROUP,
];

pub const GROUP_FIELDS: &[Field] = &[
    ID,
    NAME,
    Field { key: "colour", holds: Holds::Whole(0, u8::MAX as i64), start: Start::Whole(0) },
    Field { key: "module", holds: Holds::Words, start: Start::None },
    Field { key: "home", holds: Holds::Row(4, &PLACE), start: Start::None },
    Field { key: "shown", holds: Holds::List(&Holds::Item(SHOWN_FIELDS)), start: Start::Empty },
    GROUP,
];

/// The documents that stand on the board of a project.
pub const DOCUMENT_FIELDS: &[Field] = &[ID, AT, GROUP];

/// A setting that a closed group shows.
const SHOWN_FIELDS: &[Field] =
    &[Field { key: "node", holds: Holds::Id, start: Start::Needed }, Field { key: "setting", holds: Holds::Words, start: Start::Needed }];

/// Where a wire comes from. Either `canvas` or `node` is there; without `document` it is in the same one.
pub const FROM_FIELDS: &[Field] = &[
    Field { key: "document", holds: Holds::Id, start: Start::None },
    Field { key: "canvas", holds: Holds::Id, start: Start::None },
    Field { key: "node", holds: Holds::Id, start: Start::None },
    Field { key: "dot", holds: Holds::Words, start: Start::Words(WHOLE) },
    Field { key: "of", holds: Holds::Id, start: Start::None },
];

/// A board that was read.
#[derive(Debug)]
pub struct Read {
    pub board: Board,
    /// What could not be used. The user is told, and the file must not be saved over without asking.
    pub wrongs: Vec<Wrong>,
    /// Links to things that are gone, which two people can cause together. They are mended, and nothing is lost by saving.
    pub mended: Vec<Wrong>,
}

/// The lists of a board, as they are in a file.
pub fn write(board: &Board) -> Map<String, Value> {
    let canvases = board.canvases.iter().map(|(id, canvas)| item(*id, canvas, CANVAS_FIELDS, None));
    let nodes = board.nodes.iter().map(|(id, node)| item(*id, node, NODE_FIELDS, Some(write_takes(&node.takes, board.id))));
    let comments = board.comments.iter().map(|(id, comment)| item(*id, comment, COMMENT_FIELDS, None));
    let groups = board.groups.iter().map(|(id, group)| item(*id, group, GROUP_FIELDS, None));
    let documents = board.documents.iter().map(|(id, standing)| item(*id, standing, DOCUMENT_FIELDS, None));
    let lists = [
        ("canvases", canvases.collect()),
        ("nodes", nodes.collect()),
        ("comments", comments.collect()),
        ("groups", groups.collect::<Value>()),
        ("documents", documents.collect()),
    ];
    lists.into_iter().filter(|(_, list)| *list != json!([])).map(|(key, list)| (key.into(), list)).collect()
}

/// One item with its id, without the fields that are as at the start.
fn item(id: Id, item: &impl Serialize, fields: &[Field], takes: Option<Map<String, Value>>) -> Value {
    // Only text, numbers and lists are in it, and all of these can be written.
    let Ok(Value::Object(fields_of)) = serde_json::to_value(item) else { unreachable!("an item has fields") };
    let mut whole = Map::from_iter([("id".into(), id.to_string().into())]);
    whole.extend(fields_of);
    whole.extend(takes.filter(|takes| !takes.is_empty()).map(|takes| ("takes".into(), takes.into())));
    if whole.get("settings") == Some(&json!({})) {
        whole.shift_remove("settings");
    }
    thin(fields, &mut whole);
    whole.into()
}

/// The wires into a node, by the dot each goes to.
fn write_takes(takes: &BTreeMap<String, Took>, own: Id) -> Map<String, Value> {
    let write = |took: &Took| match took {
        Took::One(from) => write_from(from, own).into(),
        Took::Many(wires) => wires
            .iter()
            .map(|(id, from)| {
                let mut wire = Map::from_iter([("id".into(), id.to_string().into())]);
                wire.extend(write_from(from, own));
                Value::from(wire)
            })
            .collect(),
    };
    takes.iter().map(|(key, took)| (key.clone(), write(took))).collect()
}

/// Where a wire comes from, as it is in the document `own`. Modules use it for the wires into their canvases.
pub fn write_from(from: &From, own: Id) -> Map<String, Value> {
    let Place { document, item } = from.place;
    let (key, id) = match item {
        Item::Canvas(id) => ("canvas", id),
        // Nothing goes out of a comment, or out of a document as a whole.
        Item::Node(id) | Item::Comment(id) | Item::Document(id) => ("node", id),
    };
    let text = |id: Id| Value::from(id.to_string());
    let fields = [
        ("document", (document != own).then(|| text(document))),
        (key, Some(text(id))),
        ("dot", (from.dot.key != WHOLE).then(|| from.dot.key.clone().into())),
        ("of", from.dot.of.map(text)),
    ];
    fields.into_iter().filter_map(|(key, value)| Some((key.into(), value?))).collect()
}

/// Reads what `write_from` wrote. Says why it cannot be used.
pub fn read_from(value: &Value, own: Id) -> Result<From, String> {
    let mut fields = value.as_object().cloned().ok_or("a wire has to say where it comes from")?;
    let mut wrongs = vec![];
    check(FROM_FIELDS, &mut fields, "", &mut wrongs)?;
    // A wire to somewhere else than it was would be worse than none.
    if let Some(wrong) = wrongs.pop() {
        return Err(wrong.says);
    }
    let id = |key: &str| fields.get(key).and_then(Value::as_str).and_then(|id| id.parse::<Id>().ok());
    let item = match (id("canvas"), id("node")) {
        (Some(id), None) => Item::Canvas(id),
        (None, Some(id)) => Item::Node(id),
        _ => return Err("a wire has to come from one canvas or one node".into()),
    };
    let key = fields.get("dot").and_then(Value::as_str).unwrap_or(WHOLE);
    Ok(From { place: Place { document: id("document").unwrap_or(own), item }, dot: Dot { key: key.into(), of: id("of") } })
}

/// Reads the board of the document `id`. What cannot be used is left out or as at the start, and told.
pub fn read(id: Id, kinds: Arc<Kinds>, file: &Map<String, Value>) -> Read {
    let mut read = Read { board: Board::new(id, kinds), wrongs: vec![], mended: vec![] };
    let mut seen = BTreeSet::new();
    let mut items = |key: &str, fields: &[Field], wrongs: &mut Vec<Wrong>| read_items(file, key, fields, &mut seen, wrongs);
    let canvases = items("canvases", CANVAS_FIELDS, &mut read.wrongs);
    let nodes = items("nodes", NODE_FIELDS, &mut read.wrongs);
    let comments = items("comments", COMMENT_FIELDS, &mut read.wrongs);
    let groups = items("groups", GROUP_FIELDS, &mut read.wrongs);
    let documents = items("documents", DOCUMENT_FIELDS, &mut read.wrongs);
    read.board.canvases =
        canvases.into_iter().filter_map(|(id, name, item)| Some((id, typed::<Canvas>(item, &name, &mut read.wrongs)?))).collect();
    read.board.comments =
        comments.into_iter().filter_map(|(id, name, item)| Some((id, typed::<Comment>(item, &name, &mut read.wrongs)?))).collect();
    read.board.groups =
        groups.into_iter().filter_map(|(id, name, item)| Some((id, typed::<Group>(item, &name, &mut read.wrongs)?))).collect();
    read.board.documents =
        documents.into_iter().filter_map(|(id, name, item)| Some((id, typed::<Standing>(item, &name, &mut read.wrongs)?))).collect();
    for (node, name, mut item) in nodes {
        let takes = item.shift_remove("takes");
        let Some(mut made) = typed::<Node>(item, &name, &mut read.wrongs) else { continue };
        let kind = read.board.kinds.get(&made.kind);
        let name = kind.map_or(&*name, |kind| kind.name);
        if let Some(kind) = kind {
            let fields: Vec<_> = kind.settings.iter().map(|setting| setting.field).collect();
            // Nothing among the settings has to be there, so this cannot fail as a whole.
            let _ = check(&fields, &mut made.settings, name, &mut read.wrongs);
        }
        for (key, value) in takes.iter().filter_map(Value::as_object).flatten() {
            let is_many = kind.and_then(|kind| kind.takes(key)).map(|takes| takes.many);
            let mut whys = vec![];
            made.takes.extend(read_took(value, is_many, id, &mut whys).map(|took| (key.clone(), took)));
            read.wrongs.extend(whys.into_iter().map(|why| Wrong { at: name.into(), says: format!("{key}: {why}") }));
        }
        read.board.nodes.insert(node, made);
    }
    mend_modules(&mut read.board, &mut read.mended);
    mend_groups(&mut read.board, &mut read.mended);
    mend_sources(&mut read.board, &mut read.mended);
    read
}

/// Whether a file that is about to be saved gives back the same board. When not, the old file has to stay.
pub fn reads_back(board: &Board, file: &Map<String, Value>) -> bool {
    let read = read(board.id, board.kinds.clone(), file);
    let all = |board: &Board| {
        let (canvases, nodes, comments) = (board.canvases.clone(), board.nodes.clone(), board.comments.clone());
        (canvases, nodes, comments, board.groups.clone(), board.documents.clone())
    };
    read.wrongs.is_empty() && read.mended.is_empty() && all(&read.board) == all(board)
}

/// Reads one list of items: the id of each, what the user calls it, and its other fields, checked. `seen` are the ids that
/// were there already.
fn read_items(
    file: &Map<String, Value>,
    list: &str,
    fields: &[Field],
    seen: &mut BTreeSet<Id>,
    wrongs: &mut Vec<Wrong>,
) -> Vec<(Id, String, Map<String, Value>)> {
    let items = match file.get(list) {
        Some(Value::Array(items)) => &items[..],
        None => &[],
        Some(_) => {
            wrongs.push(Wrong { at: list.into(), says: "has to be a list. It is left out".into() });
            &[]
        }
    };
    let mut found = vec![];
    for (place, item) in items.iter().enumerate() {
        let text = |key: &str| item.get(key).and_then(Value::as_str).filter(|text| !text.is_empty());
        let name = text("name").or(text("kind")).map_or_else(|| format!("{list}, number {}", place + 1), String::from);
        let mut wrong = |says: String| wrongs.push(Wrong { at: name.clone(), says });
        let Some(mut item) = item.as_object().cloned() else {
            wrong("has to have fields. It is left out".into());
            continue;
        };
        if let Err(why) = check(fields, &mut item, &name, wrongs) {
            wrongs.push(Wrong { at: name, says: format!("{why}. It is left out") });
            continue;
        }
        let id = item.shift_remove("id").and_then(|id| id.as_str()?.parse().ok()).unwrap_or_else(Id::random);
        let id = if seen.insert(id) {
            id
        } else {
            wrongs.push(Wrong { at: name.clone(), says: "its id is there twice. This one gets a new one".into() });
            Id::random()
        };
        thin(fields, &mut item);
        found.push((id, name, item));
    }
    found
}

/// Makes an item of fields that were checked.
fn typed<T: DeserializeOwned>(item: Map<String, Value>, name: &str, wrongs: &mut Vec<Wrong>) -> Option<T> {
    let made = serde_json::from_value(item.into());
    // The lists of fields and the types belong together, and a test compares them. Should they differ, nothing is hidden.
    wrongs.extend(made.as_ref().err().map(|why| Wrong { at: name.into(), says: format!("{why}. It is left out") }));
    made.ok()
}

/// Reads the wires into one dot, and says in `whys` what could not be used. One that is wrong does not take the others with
/// it. `is_many` is None for a dot that is not known, of which both forms are kept.
fn read_took(value: &Value, is_many: Option<bool>, own: Id, whys: &mut Vec<String>) -> Option<Took> {
    let mut read = |wire: &Value| {
        let known = |key: &str| key == "id" || FROM_FIELDS.iter().any(|field| field.key == key);
        let unknown = wire.as_object().into_iter().flat_map(Map::keys).filter(|key| !known(key));
        whys.extend(unknown.map(|key| format!("this Kiln does not know {key} of a wire, and loses it when it saves")));
        read_from(wire, own).map_err(|why| whys.push(format!("{why}. The wire is left out"))).ok()
    };
    match (value, is_many) {
        (Value::Array(wires), Some(true) | None) => {
            let read: Vec<_> =
                wires.iter().filter_map(|wire| Some((wire["id"].as_str().and_then(|id| id.parse::<Id>().ok()), read(wire)?))).collect();
            let mut seen = BTreeSet::new();
            let wires = read.into_iter().map(|(id, from)| {
                // The wire itself is right, so it only needs a name of its own.
                let id = id.filter(|id| seen.insert(*id)).unwrap_or_else(|| {
                    whys.push("a wire has no id of its own, and gets one".into());
                    Id::random()
                });
                (id, from)
            });
            let wires: Vec<_> = wires.collect();
            (!wires.is_empty()).then_some(Took::Many(wires))
        }
        (Value::Object(_), Some(false) | None) => read(value).map(Took::One),
        (_, is_many) => {
            whys.push(format!("has to be {}. It is left out", if is_many == Some(true) { "a list of wires" } else { "one wire" }));
            None
        }
    }
}

/// Leaves each module one group: two people can each have added it. What is in the second one goes in the first.
fn mend_modules(board: &mut Board, mended: &mut Vec<Wrong>) {
    let mut first: BTreeMap<String, Id> = BTreeMap::new();
    let mut goes: BTreeMap<Id, Id> = BTreeMap::new();
    for (id, group) in &mut board.groups {
        let Some(module) = &group.module else { continue };
        if group.group.take().is_some() {
            mended.push(Wrong { at: group.name.clone(), says: "the group of a module was inside another one".into() });
        }
        if let Some(first) = first.get(module) {
            goes.insert(*id, *first);
            mended.push(Wrong { at: group.name.clone(), says: "the module was there twice. Both are one now".into() });
        } else {
            first.insert(module.clone(), *id);
        }
    }
    let go = |group: &mut Option<Id>| *group = group.map(|id| goes.get(&id).copied().unwrap_or(id));
    for (from, to) in &goes {
        // What a newer Kiln wrote in it, and the settings that it showed, go along.
        let (Some(gone), Some(stays)) = (board.groups.remove(from), board.groups.get_mut(to)) else { continue };
        for (key, value) in gone.other {
            stays.other.entry(key).or_insert(value);
        }
        stays.shown.extend(gone.shown);
    }
    board.groups.values_mut().for_each(|group| go(&mut group.group));
    board.canvases.values_mut().for_each(|canvas| go(&mut canvas.group));
    board.nodes.values_mut().for_each(|node| go(&mut node.group));
    board.comments.values_mut().for_each(|comment| go(&mut comment.group));
    board.documents.values_mut().for_each(|standing| go(&mut standing.group));
}

/// Takes things out of groups that are gone, and groups out of a circle.
fn mend_groups(board: &mut Board, mended: &mut Vec<Wrong>) {
    let there: BTreeSet<Id> = board.groups.keys().copied().collect();
    let mut keep = |group: &mut Option<Id>, name: &str| {
        if group.take_if(|group| !there.contains(group)).is_some() {
            mended.push(Wrong { at: name.into(), says: "the group it was in is gone".into() });
        }
    };
    board.canvases.values_mut().for_each(|canvas| keep(&mut canvas.group, &canvas.name));
    board.nodes.values_mut().for_each(|node| keep(&mut node.group, &node.kind));
    board.comments.values_mut().for_each(|comment| keep(&mut comment.group, &comment.text));
    board.groups.values_mut().for_each(|group| keep(&mut group.group, &group.name));
    board.documents.values_mut().for_each(|standing| keep(&mut standing.group, "documents"));
    // From the last id down, so that everyone who has this file mends it the same way.
    for id in there.iter().rev() {
        // Out of a circle there is no way: what `round` ends with is then in this group again.
        let outermost = board.round(*id).last().copied();
        if outermost.is_some_and(|last| board.groups[&last].group == Some(*id))
            && let Some(group) = board.groups.get_mut(id)
        {
            group.group = None;
            mended.push(Wrong { at: group.name.clone(), says: "it was inside itself".into() });
        }
    }
    let shown: BTreeMap<Id, _> = board.groups.iter().map(|(id, group)| (*id, board.shown_in(*id, &group.shown))).collect();
    for (id, shown) in shown {
        let Some(group) = board.groups.get_mut(&id).filter(|group| group.shown != shown) else { continue };
        group.shown = shown;
        mended.push(Wrong { at: group.name.clone(), says: "it showed a setting of a node that is not in it".into() });
    }
}

/// Cuts the wires into nodes that come from something in this document that is gone. What comes from another document stays:
/// it works again when that document comes back.
fn mend_sources(board: &mut Board, mended: &mut Vec<Wrong>) {
    let own = board.id;
    let there: BTreeSet<Item> =
        board.canvases.keys().copied().map(Item::Canvas).chain(board.nodes.keys().copied().map(Item::Node)).collect();
    for node in board.nodes.values_mut() {
        let count = |takes: &BTreeMap<String, Took>| takes.values().flat_map(Took::wires).count();
        let before = count(&node.takes);
        let keep = |from: &From| (from.place.document != own || there.contains(&from.place.item)).then(|| from.clone());
        node.takes = std::mem::take(&mut node.takes).into_iter().filter_map(|(key, took)| Some((key, took.each(keep)?))).collect();
        if count(&node.takes) < before {
            mended.push(Wrong { at: node.kind.clone(), says: "what was joined to it is gone, so the wire is cut".into() });
        }
        // Two people can each have joined the same thing, which would count twice.
        for took in node.takes.values_mut() {
            let Took::Many(wires) = took else { continue };
            let (mut seen, before) = (BTreeSet::new(), wires.len());
            wires.retain(|(_, from)| seen.insert(from.clone()));
            if wires.len() < before {
                mended.push(Wrong { at: node.kind.clone(), says: "the same wire was there twice".into() });
            }
        }
    }
}

/// Colours in files, such as `#d64a3e`.
pub(crate) mod colours {
    use serde::{Deserialize, Deserializer, Serializer, de};

    use kiln_base::colour::rgb_hex;

    use crate::fields::read_colour;

    pub fn serialize<S: Serializer>(colours: &[[u8; 3]], to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq(colours.iter().map(|colour| rgb_hex(*colour)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<[u8; 3]>, D::Error> {
        let texts = Vec::<String>::deserialize(from)?;
        texts.iter().map(|text| read_colour(text).ok_or_else(|| de::Error::custom("not a colour"))).collect()
    }
}
