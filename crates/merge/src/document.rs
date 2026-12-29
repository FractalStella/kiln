//! Puts two versions of a document together, entry by entry.

use kiln_documents::document_text::to_text;
use serde_json::{Map, Value};

use crate::file::Merged;
use crate::items::{Items, keep_apart, only_once};
use crate::json::{Merge, larger_version};

/// Puts two versions of the text of a document together. A picture or a sound that both changed is never mixed: it is named,
/// and mine stays.
pub fn merge(base: Option<&Value>, mine: &Value, mut theirs: Value, items: &[Items]) -> Merged {
    // Two documents that only share their name have nothing in common, and one of another format cannot be compared.
    let is_other = |other: &Value| ["kiln", "format"].iter().any(|key| other[key] != mine[key]);
    let Some(base) = base.filter(|base| !is_other(base) && !is_other(&theirs)) else {
        return Merged { bytes: to_text(mine).into(), clashes: vec!["The whole document".into()] };
    };
    let was = &base["entries"];
    let mut whole = mine.clone();
    keep_apart(was, &mut whole["entries"], &mut theirs["entries"], items);
    let mut merge = Merge::default();
    let empty = Map::new();
    let [was, own, their] = [was, &whole["entries"], &theirs["entries"]].map(|entries| entries.as_object().unwrap_or(&empty));
    let entries = merge.objects(Some(was), own, their, "", &mut merge_entry);
    whole["entries"] = Value::Object(entries);
    if let Some(version) = larger_version(&mine["version"], &theirs["version"]) {
        whole["version"] = version;
    }
    only_once(&mut whole["entries"], &mine["entries"], items, &mut merge.clashes);
    Merged { bytes: to_text(&whole).into(), clashes: merge.clashes }
}

/// Puts an entry together that both changed. `json` is data of a module and `text` is a text. Anything else is a picture or
/// other bytes, of which the document only holds the names of the pieces.
fn merge_entry(merge: &mut Merge, base: Option<&Value>, mine: &Value, theirs: &Value, place: &str) -> Value {
    for key in ["json", "text"] {
        if let (Some(own), Some(their)) = (mine.get(key), theirs.get(key)) {
            let mut whole = mine.clone();
            whole[key] = merge.values(base.and_then(|base| base.get(key)), own, their, place);
            return whole;
        }
    }
    merge.clash(place);
    mine.clone()
}
