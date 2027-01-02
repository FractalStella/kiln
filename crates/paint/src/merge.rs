//! Two people changed the same drawing. What only one of them changed is taken, layers they both painted are asked about, and
//! on a canvas with few colours the new paint of one follows the colours that the other changed.
//!
//! [`merge`] gives one drawing and its questions. Until they are answered it is as in mine. Call it again with the answers.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kiln_documents::entries::Entries;
use kiln_layers::few::FewColours;
use kiln_layers::flats::Flats;
use kiln_layers::{Kind, Layer, Layers, Pixels};
use kiln_merge::json::{Rules, merge_values};
use kiln_nodes::id::Id;
use kiln_nodes::merge as boards;
use serde_json::{Map, Value, json};

use crate::drawing::Drawing;
use crate::file::{Saved, from_entries, to_entries};
use crate::layer::{Pictures, Seen, mask_of, picture_of};
use crate::text::{self, colours_of, write_colours};

/// What the user says to a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Mine,
    Theirs,
    /// Theirs comes above mine, as a layer of its own. Only where [`Question::can_both`] says so.
    Both,
}

/// The answers so far, by the place of each question.
pub type Answers = BTreeMap<String, Answer>;

/// Something that both changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Where it is in the drawing. It stays the same when `merge` is called again.
    pub place: String,
    /// The same, as the user reads it.
    pub says: String,
    /// Whether both can stay.
    pub can_both: bool,
}

/// Two versions in one.
#[derive(Debug)]
pub struct Merged {
    pub drawing: Drawing,
    /// Every question, those that are answered too: one can be answered anew.
    pub questions: Vec<Question>,
    /// What was settled without asking, and the user should know.
    pub told: Vec<String>,
}

/// The name that stands for the picture of a layer or a mask while texts are merged: which of the versions it comes from.
const PICTURE: &str = "picture";
const SIDES: [&str; 3] = ["before", "mine", "theirs"];
/// The place of the canvases in the file.
const CANVASES: &str = "canvases";

/// Puts two versions of a drawing together. `base` is what both began with.
pub fn merge(base: &Drawing, mine: &Drawing, theirs: &Drawing, answers: &Answers) -> Result<Merged, String> {
    let mut questions = vec![];
    let mut sides = [base, mine, theirs].map(text::tidy);
    settle_sizes(&mut sides, answers, &mut questions);
    let was = sides.clone();
    settle_colours(&mut sides, answers, &mut questions);

    let mut files = vec![];
    for (place, side) in sides.iter().enumerate() {
        let (mut file, _) = text::write(&text::tidy(side));
        // Without it, the first colour that each of them adds looks like two lists that have nothing in common.
        file.entry("palette").or_insert_with(|| json!([]));
        for_each_picture(&mut file, |canvas, layer, is_mask, item| {
            item.shift_remove("plain");
            let from = comes_from(&was, &sides, place, [canvas, layer], is_mask);
            item.insert(PICTURE.into(), SIDES[from].into());
        });
        files.push(file);
    }
    let merged = boards::merge(&files[0], &files[1], &files[2]);
    let theirs_file = Value::from(files.remove(2));
    let mut file = Value::from(merged.file);
    let names = Names::of(&sides);
    for clash in merged.clashes {
        let (place, _) = split(&clash);
        let can_both = is_layer_picture(place);
        match answers.get(place) {
            Some(Answer::Theirs) => take_theirs(&mut file, &theirs_file, &clash),
            Some(Answer::Both) if can_both => add_theirs(&mut file, place),
            _ => {}
        }
        questions.push(Question { place: place.into(), says: names.says(&clash), can_both });
    }
    let Value::Object(mut file) = file else { return Err("the two versions do not fit together".into()) };
    let mut pictures = Pictures::new();
    for_each_picture(&mut file, |canvas, layer, is_mask, item| {
        let from = item.shift_remove(PICTURE).and_then(|from| SIDES.iter().position(|side| from == *side));
        // A copy for `Both` has an id of its own, and says whose picture it has.
        let of = item.shift_remove(PICTURE_OF).and_then(|id| id.as_str()?.parse().ok()).unwrap_or(layer);
        let Some(pixels) = from.and_then(|from| pixels_in(&sides[from], canvas, of, is_mask)) else { return };
        // Most kinds that Paint does not know have no picture, and it must not say that one is missing.
        if is_mask || is_paint(&sides, canvas, of) || *pixels != Pixels::new(pixels.size()) {
            pictures.insert(if is_mask { mask_of(canvas, layer) } else { picture_of(canvas, layer) }, pixels.clone());
        }
    });
    // So that none is missing. Which one is right shows once the strokes are read.
    for (canvas, layer, flats) in sides.iter().flat_map(all_flats) {
        pictures.entry(picture_of(canvas, layer)).or_insert_with(|| flats.pixels().clone());
    }
    let read = text::read(file, Seen::All(&pictures))?;
    let mut drawing = read.drawing;
    settle_flats(&mut drawing, &sides);
    drawing.files = merge_files([base, mine, theirs].map(|side| &*side.files), answers, &mut questions);
    let kept =
        merged.kept.iter().map(|place| format!("{} was deleted by one of you and changed by the other. It stays", names.place(place)));
    let told = kept.chain(read.wrongs.iter().chain(&read.mended).map(ToString::to_string)).collect();
    Ok(Merged { drawing, questions, told })
}

/// The field of a copied layer that says which layer had its picture.
const PICTURE_OF: &str = "picture_of";

/// The same for entries of files, as `kiln_sharing` has them: one file of two, what both changed, and what was settled
/// without asking. None when one of them cannot be read, or is not whole.
pub fn merge_entries(base: &Entries, mine: &Entries, theirs: &Entries) -> Option<(Entries, Vec<String>, Vec<String>)> {
    let read = |entries: &Entries| from_entries(entries.clone(), None, &Saved::default()).ok().filter(|read| read.wrongs.is_empty());
    let [base, mine, theirs] = [read(base)?.drawing, read(mine)?.drawing, read(theirs)?.drawing];
    if base.board.id != mine.board.id || theirs.board.id != mine.board.id {
        return None;
    }
    let merged = merge(&base, &mine, &theirs, &Answers::new()).ok()?;
    let entries = to_entries(&merged.drawing, &Saved::default()).ok()?;
    Some((entries, merged.questions.into_iter().map(|question| question.says).collect(), merged.told))
}

/// The canvases that all three have.
fn in_all(sides: &[Drawing; 3]) -> Vec<Id> {
    sides[0].canvases.keys().filter(|id| sides.iter().all(|side| side.canvases.contains_key(id))).copied().collect()
}

/// A canvas that one made larger or smaller while the other changed it: the pixels of the two do not fit each other, so it is
/// asked about as a whole. In `sides`, the one that does not count is as before.
fn settle_sizes(sides: &mut [Drawing; 3], answers: &Answers, questions: &mut Vec<Question>) {
    for id in in_all(sides) {
        let [was, mine, theirs] = [0, 1, 2].map(|side| &sides[side].canvases[&id]);
        let is_same = [mine, theirs].iter().all(|layers| layers.size() == was.size());
        if is_same || was == mine || was == theirs || mine == theirs {
            continue;
        }
        let place = format!("{CANVASES}/{id}");
        let loses = if answers.get(&place) == Some(&Answer::Theirs) { 1 } else { 2 };
        let says = format!("{}: one of you changed its size, and the other changed it too", name_of(&sides[1], id));
        questions.push(Question { place, says, can_both: false });
        let (layers, other) = (sides[0].canvases[&id].clone(), sides[0].board.canvases.get(&id).map(|canvas| canvas.other.clone()));
        sides[loses].canvases.insert(id, layers);
        if let (Some(canvas), Some(other)) = (sides[loses].board.canvases.get_mut(&id), other) {
            canvas.other = other;
        }
    }
}

/// Gives each canvas with few colours the same colours in all three: those of both together. Every pixel goes with its own
/// colour, so what one painted takes the look that the other gave to that colour.
fn settle_colours(sides: &mut [Drawing; 3], answers: &Answers, questions: &mut Vec<Question>) {
    for id in in_all(sides) {
        let all = [0, 1, 2].map(|side| sides[side].canvases[&id].colours().cloned());
        let lists = all.clone().map(|colours| colours.map_or(Value::Null, |colours| write_colours(&colours)));
        if lists[0] == lists[1] && lists[0] == lists[2] {
            continue;
        }
        // Without colours in one of them there is no list to put together: one of the two counts as a whole.
        if lists.iter().any(Value::is_null) {
            let place = format!("{CANVASES}/{id}/colours");
            let mut counts = if lists[0] == lists[1] { 2 } else { 1 };
            if lists[1] != lists[0] && lists[2] != lists[0] && lists[1] != lists[2] {
                if answers.get(&place) == Some(&Answer::Theirs) {
                    counts = 2;
                }
                let says = format!("{}: you both changed its few colours", name_of(&sides[1], id));
                questions.push(Question { place, says, can_both: false });
                // The palette they come from goes with them.
                let palette = sides[counts].canvases[&id].palette.clone();
                sides.iter_mut().filter_map(|side| side.canvases.get_mut(&id)).for_each(|layers| layers.palette.clone_from(&palette));
            }
            set_all(sides, id, all[counts].as_deref());
            continue;
        }
        let rules = Rules { is_quiet: |_| false, is_one: |_| false };
        let merged = merge_values(&lists[0], &lists[1], &lists[2], rules);
        let mut value = merged.value;
        for clash in merged.clashes {
            let (inside, _) = split(&clash);
            let place = format!("{CANVASES}/{id}/colours/{inside}");
            if answers.get(&place) == Some(&Answer::Theirs) {
                take_theirs(&mut value, &lists[2], &clash);
            }
            let looks = [&lists[1], &lists[2]].map(|list| at(list, inside).and_then(Value::as_str).map(String::from));
            let what = match looks {
                [Some(mine), Some(theirs)] if inside.ends_with("/colour") => format!("you made a colour {mine}, and they made it {theirs}"),
                _ => "you both changed its few colours".into(),
            };
            questions.push(Question { place, says: format!("{}: {what}", name_of(&sides[1], id)), can_both: false });
        }
        set_all(sides, id, colours_of(value).as_ref());
    }
}

/// Gives a canvas the same few colours in all versions, or none.
fn set_all(sides: &mut [Drawing; 3], id: Id, to: Option<&FewColours>) {
    for layers in sides.iter_mut().filter_map(|side| side.canvases.get_mut(&id)) {
        layers.set_colours(to.cloned());
    }
}

/// Which of the versions the picture of a layer in version `side` comes from: the earliest that has the same one. `was` is how
/// they were before they got the same colours.
fn comes_from(was: &[Drawing; 3], sides: &[Drawing; 3], side: usize, [canvas, layer]: [Id; 2], is_mask: bool) -> usize {
    let own = pixels_in(&sides[side], canvas, layer, is_mask);
    let is_as = |other: usize| {
        let same = pixels_in(&sides[other], canvas, layer, is_mask).is_some_and(|other| own == Some(other));
        // When a colour is gone, its pixels can end in another one by either way. The side that only took a colour out did not
        // paint: compare with the colours that it had.
        same || other == 0 && !is_mask && only_recoloured(was, side, canvas, layer)
    };
    (0..side).find(|other| is_as(*other)).unwrap_or(side)
}

/// Whether the layer is as it was before, but for the colours that this version changed.
fn only_recoloured(was: &[Drawing; 3], side: usize, canvas: Id, layer: Id) -> bool {
    let (Some(before), Some(now)) = (was[0].canvases.get(&canvas), was[side].canvases.get(&canvas)) else { return false };
    if before.colours() == now.colours() {
        return false;
    }
    let (Some(layer_before), Some(own)) = (before.get(layer), now.get(layer)) else { return false };
    let Some(mut alone) = Layers::new(before.size(), before.space, vec![kiln_layers::Layer { folder: None, ..layer_before.clone() }])
    else {
        return false;
    };
    alone.set_colours(before.colours().map(|colours| colours.as_ref().clone()));
    alone.set_colours(now.colours().map(|colours| colours.as_ref().clone()));
    alone.get(layer).and_then(|layer| layer.pixels()) == own.pixels()
}

/// The pixels of a layer that is painted or not known, or of its mask.
fn pixels_in(drawing: &Drawing, canvas: Id, layer: Id, is_mask: bool) -> Option<&Pixels> {
    let layer = drawing.canvases.get(&canvas)?.get(layer)?;
    match &layer.kind {
        _ if is_mask => layer.mask.as_ref().map(|mask| &mask.pixels),
        Kind::Paint(pixels) | Kind::Unknown(_, pixels) => Some(pixels),
        _ => None,
    }
}

/// The flats layers of a drawing, each with its canvas.
fn all_flats(drawing: &Drawing) -> impl Iterator<Item = (Id, Id, Flats)> {
    drawing.canvases.iter().flat_map(|(canvas, layers)| {
        let flats = |layer: &'_ Layer| Some((layer.id, layer.flats()?.clone()));
        layers.list().iter().filter_map(flats).map(|(layer, flats)| (*canvas, layer, flats))
    })
}

/// Gives each flats layer the picture of the version that has the same strokes, and changed it. Where the strokes or the picture
/// are of both it is made again.
fn settle_flats(merged: &mut Drawing, sides: &[Drawing; 3]) {
    let all: Vec<_> = all_flats(merged).collect();
    for (canvas, id, flats) in all {
        let Some(layers) = merged.canvases.get_mut(&canvas) else { continue };
        // The picture can also change with the strokes as they were, when somebody changed the lines.
        let fits = |side: &Flats| *side == flats && side.due().is_none() && side.pixels().size() == layers.size();
        let in_side =
            |side: &Drawing| side.canvases.get(&canvas)?.get(id)?.flats().filter(|side| fits(side)).map(|side| side.pixels().clone());
        let [base, mine, theirs] = sides.each_ref().map(in_side);
        let same = match (mine, theirs) {
            (Some(mine), Some(theirs)) if mine == theirs || base.as_ref() == Some(&theirs) => Some(mine),
            (Some(mine), Some(theirs)) => (base == Some(mine)).then_some(theirs),
            (one, other) => one.or(other),
        };
        match same {
            Some(pixels) => layers.show_flats(id, flats.scribbles(), Some(&pixels)),
            None => layers.flats_again(id),
        }
    }
}

/// Whether a layer is one painted by hand in any version.
fn is_paint(sides: &[Drawing; 3], canvas: Id, layer: Id) -> bool {
    sides.iter().any(|side| {
        side.canvases.get(&canvas).and_then(|layers| layers.get(layer)).is_some_and(|layer| matches!(layer.kind, Kind::Paint(_)))
    })
}

/// Calls `job` with each item of a file that has a picture, a layer or its mask: the canvas, the layer, and whether it is a mask.
fn for_each_picture(file: &mut Map<String, Value>, mut job: impl FnMut(Id, Id, bool, &mut Map<String, Value>)) {
    let id = |item: &Map<String, Value>| item.get("id").and_then(Value::as_str).and_then(|id| id.parse::<Id>().ok());
    for canvas in file.get_mut(CANVASES).and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        let Some(own) = id(canvas) else { continue };
        for layer in canvas.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            let Some(layer_id) = id(layer) else { continue };
            if let Some(mask) = layer.get_mut("mask").and_then(Value::as_object_mut) {
                job(own, layer_id, true, mask);
            }
            // That of a flats layer follows from its strokes: see `settle_flats`.
            if layer["kind"] == "flats" {
                layer.shift_remove("plain");
                continue;
            }
            if !["folder", "fill", "correction", "received"].iter().any(|kind| layer["kind"] == *kind) {
                job(own, layer_id, false, layer);
            }
        }
    }
}

/// Whether a place is the picture of a layer, and not of a mask.
fn is_layer_picture(place: &str) -> bool {
    matches!(place.split('/').collect::<Vec<_>>()[..], [CANVASES, _, "layers", _, PICTURE])
}

/// A clash as `kiln_merge` names it: its place, and what it says about it in brackets.
fn split(clash: &str) -> (&str, &str) {
    clash.split_once(" (").map_or((clash, ""), |(place, note)| (place, note.trim_end_matches(')')))
}

/// The value at a place. In a list, a step is the id of an item.
fn at<'a>(whole: &'a Value, place: &str) -> Option<&'a Value> {
    place.split('/').filter(|step| !step.is_empty()).try_fold(whole, |value, step| match value {
        Value::Array(list) => list.iter().find(|item| item["id"] == *step),
        _ => value.get(step),
    })
}

/// The same, to change it.
fn at_mut<'a>(whole: &'a mut Value, place: &str) -> Option<&'a mut Value> {
    place.split('/').filter(|step| !step.is_empty()).try_fold(whole, |value, step| match value {
        Value::Array(list) => list.iter_mut().find(|item| item["id"] == *step),
        _ => value.get_mut(step),
    })
}

/// Puts what a clash is about in `file` as it is in `theirs`, also when it is not there any more.
fn take_theirs(file: &mut Value, theirs: &Value, clash: &str) {
    let (place, note) = split(clash);
    let their = at(theirs, place);
    if note == "the order" {
        if let (Some(Value::Array(list)), Some(Value::Array(their))) = (at_mut(file, place), their) {
            order_like(list, their);
        }
        return;
    }
    let (inside, last) = place.rsplit_once('/').unwrap_or(("", place));
    match (at_mut(file, inside), their) {
        (Some(Value::Object(item)), Some(their)) => _ = item.insert(last.into(), their.clone()),
        (Some(Value::Object(item)), None) => _ = item.shift_remove(last),
        (Some(Value::Array(list)), Some(their)) => {
            if let Some(own) = list.iter_mut().find(|item| item["id"] == *last) {
                *own = their.clone();
            }
        }
        (Some(Value::Array(list)), None) => list.retain(|item| item["id"] != *last),
        _ => {}
    }
}

/// Puts a list in the order of another one. What only the first has stays after the item that it follows.
fn order_like(list: &mut Vec<Value>, like: &[Value]) {
    let mut ordered: Vec<Value> = like.iter().filter_map(|item| list.iter().find(|own| own["id"] == item["id"]).cloned()).collect();
    let mut before: Option<Value> = None;
    for item in list.drain(..) {
        let id = item["id"].clone();
        if ordered.iter().all(|own| own["id"] != id) {
            let after = before.and_then(|before| ordered.iter().position(|own| own["id"] == before)).map_or(0, |place| place + 1);
            ordered.insert(after, item);
        }
        before = Some(id);
    }
    *list = ordered;
}

/// Adds their version of a layer above mine.
fn add_theirs(file: &mut Value, place: &str) {
    let steps: Vec<&str> = place.split('/').collect();
    let [canvases, canvas, layers, layer, _] = steps[..] else { return };
    let Some(Value::Array(list)) = at_mut(file, &[canvases, canvas, layers].join("/")) else { return };
    let Some(own) = list.iter().position(|item| item["id"] == layer) else { return };
    let mut copy = list[own].clone();
    copy["id"] = Id::random().to_string().into();
    copy["name"] = format!("{} (theirs)", copy["name"].as_str().unwrap_or_default()).trim().into();
    copy[PICTURE] = SIDES[2].into();
    copy[PICTURE_OF] = layer.into();
    if let Some(item) = copy.as_object_mut() {
        // One layer at a time has it.
        item.shift_remove("reference");
        // Both have the same mask.
        if let Some(mask) = item.get_mut("mask").filter(|mask| mask.is_object()) {
            mask[PICTURE_OF] = layer.into();
        }
    }
    list.insert(own + 1, copy);
}

/// Puts together what Paint does not read: what only one changed is taken, and the rest is asked about.
fn merge_files([base, mine, theirs]: [&Entries; 3], answers: &Answers, questions: &mut Vec<Question>) -> Arc<Entries> {
    let names: BTreeSet<&String> = [base, mine, theirs].iter().flat_map(|side| side.0.keys()).collect();
    let mut merged = Entries::default();
    for name in names {
        let [was, own, their] = [base, mine, theirs].map(|side| side.bytes(name));
        let is_clash = own != their && was != own && was != their;
        if is_clash {
            questions.push(Question { place: name.clone(), says: format!("{name}: you both changed it"), can_both: false });
        }
        let is_theirs = was == own || is_clash && answers.get(name) == Some(&Answer::Theirs);
        if let Some(bytes) = if is_theirs { their } else { own } {
            merged.add(name, bytes.to_vec());
        }
    }
    Arc::new(merged)
}

/// What the user calls a canvas.
fn name_of(drawing: &Drawing, canvas: Id) -> String {
    drawing.board.name(kiln_nodes::board::Item::Canvas(canvas))
}

/// The names of everything in the three versions, by id.
struct Names(BTreeMap<String, String>);

impl Names {
    fn of(sides: &[Drawing; 3]) -> Names {
        let mut names = BTreeMap::new();
        // Mine comes last, and counts.
        for side in [0, 2, 1].map(|side| &sides[side]) {
            names.extend(side.board.items().map(|item| (item.id().to_string(), side.board.name(item))));
            names.extend(side.board.groups.iter().map(|(id, group)| (id.to_string(), group.name.clone())));
            let layers = side.canvases.values().flat_map(|layers| layers.list());
            names.extend(layers.map(|layer| (layer.id.to_string(), layer.name.clone())));
        }
        Names(names)
    }

    /// A place in words: what it is in, from the inside out.
    fn place(&self, place: &str) -> String {
        let named: Vec<&str> = place.split('/').rev().filter_map(|step| self.0.get(step)).map(String::as_str).collect();
        if named.is_empty() { "The drawing".into() } else { named.join(" in ") }
    }

    /// A clash in words.
    fn says(&self, clash: &str) -> String {
        let (place, note) = split(clash);
        let what =
            place.split('/').skip_while(|step| !self.0.contains_key(*step)).filter(|step| !self.0.contains_key(*step) && !is_list(step));
        let what: Vec<String> = what.map(|step| step.replace('_', " ")).collect();
        let what = match (&what[..], note) {
            ([one], _) if one == PICTURE => "you both painted on it".into(),
            ([one], _) if one == "received" => "you both moved it".into(),
            ([one], _) if one == "from" => "you both joined another wire to it".into(),
            ([mask, one], _) if mask == "mask" && one == PICTURE => "you both painted on its mask".into(),
            (_, "the order") => "you both changed the order".into(),
            ([], "") => format!("you both changed {}", place.replace('_', " ")),
            ([], note) => note.into(),
            (what, "") => format!("you both changed its {}", what.join(" ")),
            (what, note) => format!("its {}: {note}", what.join(" ")),
        };
        format!("{}: {what}", self.place(place))
    }
}

/// The steps of a place that only say in which list something is.
fn is_list(step: &str) -> bool {
    ["layers", "nodes", "comments", "groups", "documents", CANVASES].contains(&step)
}
