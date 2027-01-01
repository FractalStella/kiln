//! Two people changed the same board. Each change that only one of them made is taken. What fits together by itself is done
//! and told; only what both set to something else is asked about.

use kiln_merge::json::{Rules, merge_values};
use serde_json::{Map, Value};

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
/// and nobody is asked. It is taken whole: the left of one and the top of the other is a place that nobody chose.
fn is_place(place: &str) -> bool {
    let parts: Vec<_> = place.split('/').collect();
    matches!(parts[..], ["canvases" | "nodes" | "groups", _, "at" | "home" | "width"])
}

/// Puts two versions of a board together, as they are in files. `base` is what both began with. Read the result with
/// `save::read`, and call `Whole::mend` once all documents are there: two changes that are right can be wrong together.
pub fn merge(base: &Map<String, Value>, mine: &Map<String, Value>, theirs: &Map<String, Value>) -> Merged {
    let [base, mine, theirs] = [base, mine, theirs].map(|file| Value::from(file.clone()));
    // Half of one wire and half of another is a wire that nobody drew.
    let is_one = |value: &Value| value["canvas"].is_string() || value["node"].is_string();
    let merged = merge_values(&base, &mine, &theirs, Rules { is_quiet: is_place, is_one });
    let Value::Object(file) = merged.value else { unreachable!("two objects make an object") };
    Merged { file, clashes: merged.clashes, kept: merged.kept }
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
