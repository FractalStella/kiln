//! Two people changed the same board. Each change that only one of them made is taken. What fits together by itself is done
//! and told; only what both set to something else is asked about.

use std::collections::BTreeSet;

use kiln_merge::json::{Rules, merge_values};
use serde_json::{Map, Value, json};

use crate::board::Whole;
use crate::wires::{Refused, in_loops};

/// Two versions in one.
#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    pub file: Map<String, Value>,
    /// What both set to something else, by its place in the file. Mine is in `file`, and the user is asked.
    pub clashes: Vec<String>,
    /// What one deleted and the other changed, by its place in the file. It stays, and the user is told.
    pub kept: Vec<String>,
}

/// Whether this is where an item stands, and not a setting that has the same name. When both moved the same thing, mine stays
/// and nobody is asked. It is taken whole: the left of one and the top of the other is a place that nobody chose. The group of a
/// document is a place too: two people who open a new drawing first each make a group for its module.
fn is_place(place: &str) -> bool {
    let parts: Vec<_> = place.split('/').collect();
    matches!(
        parts[..],
        ["canvases" | "nodes" | "comments" | "groups" | "documents", _, "at" | "home" | "width"]
            | ["comments", _, "size"]
            | ["documents", _, "group"]
    )
}

/// Puts two versions of a board together, as they are in files. `base` is what both began with. Read the result with
/// `save::read`, and call `Whole::mend` once all documents are there: two changes that are right can be wrong together.
pub fn merge(base: &Map<String, Value>, mine: &Map<String, Value>, theirs: &Map<String, Value>) -> Merged {
    let mut files = [base, mine, theirs].map(|file| Value::from(file.clone()));
    fill(&mut files);
    let [base, mine, theirs] = files;
    // Half of one wire and half of another is a wire that nobody drew. The same goes for where something lies by its corners.
    let is_one = |value: &Value| value["canvas"].is_string() || value["node"].is_string() || value["corners"].is_array();
    let merged = merge_values(&base, &mine, &theirs, Rules { is_quiet: is_place, is_one });
    let Value::Object(mut file) = merged.value else { unreachable!("two objects make an object") };
    empty(&mut file);
    Merged { file, clashes: merged.clashes, kept: merged.kept }
}

/// The lists of a board.
const LISTS: [&str; 5] = ["canvases", "nodes", "comments", "groups", "documents"];

/// Writes out the lists and the fields of nodes that are left out while they are empty. Without them, removing the last one
/// of something looks like a change of all of it.
fn fill(files: &mut [Value; 3]) {
    let many: BTreeSet<(String, String)> = files.iter().flat_map(dots_for_many).collect();
    for file in files {
        for list in LISTS {
            if file[list].is_null() {
                file[list] = json!([]);
            }
        }
        for node in file["nodes"].as_array_mut().into_iter().flatten().filter(|node| node.is_object()) {
            for key in ["settings", "takes"] {
                if node[key].is_null() {
                    node[key] = json!({});
                }
            }
            let id = node["id"].as_str().unwrap_or_default().to_string();
            for (_, dot) in many.iter().filter(|(own, _)| *own == id) {
                if node["takes"].is_object() && node["takes"][dot].is_null() {
                    node["takes"][dot] = json!([]);
                }
            }
        }
    }
}

/// The dots with a list of wires: the id of each node, and the key of the dot.
fn dots_for_many(file: &Value) -> Vec<(String, String)> {
    let nodes = file["nodes"].as_array().into_iter().flatten();
    let dots = nodes.filter_map(|node| Some((node["id"].as_str()?, node["takes"].as_object()?)));
    dots.flat_map(|(id, takes)| takes.iter().filter(|(_, wires)| wires.is_array()).map(move |(dot, _)| (id.into(), dot.clone()))).collect()
}

/// Leaves them out again.
fn empty(file: &mut Map<String, Value>) {
    for node in file.get_mut("nodes").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        if let Some(takes) = node.get_mut("takes").and_then(Value::as_object_mut) {
            takes.retain(|_, wires| *wires != json!([]));
        }
        node.retain(|key, value| !["settings", "takes"].contains(&key.as_str()) || *value != json!({}));
    }
    file.retain(|key, value| !LISTS.contains(&key.as_str()) || *value != json!([]));
}

impl Whole<'_> {
    /// Cuts the wires that cannot be there, which two people can cause together, and says which. Everyone who has the same
    /// files cuts the same ones. Call it when a project was opened or merged; there is no undo for it.
    pub fn mend(&mut self) -> Vec<String> {
        let mut told = vec![];
        for wire in self.wires() {
            // What comes out is not known while its document is gone, and a dot that is not known is of a newer Kiln.
            let Some(form) = self.form(&wire.from).filter(|_| self.knows(&wire.to)) else { continue };
            if let Some(Refused::DoesNotFit { .. } | Refused::Canvas(_)) = self.does_not_fit(&form, &wire.to, &mut vec![]) {
                told.push(format!("{} does not take what {} gives: the wire is cut", self.name(wire.to.place), self.name(wire.from.place)));
                drop(self.cut(&wire.to));
            }
        }
        // The last of all the wires in loops is the same for everyone.
        while let Some(wire) = in_loops(&self.wires()).max().cloned() {
            told.push(format!("{} and {} fed each other: one wire is cut", self.name(wire.from.place), self.name(wire.to.place)));
            let before = self.wires().len();
            drop(self.cut(&wire.to));
            // A canvas that does not let go would keep this going for ever.
            if self.wires().len() == before {
                break;
            }
        }
        told
    }
}
