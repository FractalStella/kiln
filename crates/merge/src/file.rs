//! Picks how two versions of a file are put together, by its name and what is in it.

use kiln_documents::document::{Form, identify};
use serde_json::Value;

use crate::document;
use crate::items::Items;
use crate::json;

/// Files of the engine that `kiln_godot_files` can merge.
pub const OF_THE_ENGINE: [&str; 4] = ["tscn", "escn", "tres", "kgame"];

/// Two versions in one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merged {
    /// Where both changed the same thing, it is as in mine.
    pub bytes: Vec<u8>,
    /// What both changed, in words.
    pub clashes: Vec<String>,
}

/// Puts two versions of a file together. `base` is what both began with, if there was anything. `items` gives what the
/// module that a document belongs to numbers in it. None for a file that is only text, or that nothing here can read: git can
/// merge the first, and has to ask about the other.
pub fn merge(name: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8], items: impl Fn(&str) -> Vec<Items>) -> Option<Merged> {
    if mine == theirs || base == Some(theirs) {
        return Some(Merged { bytes: mine.into(), clashes: vec![] });
    }
    if base == Some(mine) {
        return Some(Merged { bytes: theirs.into(), clashes: vec![] });
    }
    if OF_THE_ENGINE.contains(&name.rsplit('.').next()?) {
        return Some(merge_scene(base.unwrap_or_default(), mine, theirs));
    }
    let start = |bytes: &'_ [u8]| identify(&bytes[..bytes.len().min(256)]);
    match (start(mine), start(theirs)) {
        (Some((Form::InProject, kind)), Some((Form::InProject, _))) if kind != PROJECT => {
            // A version with git's marks in it, for example, is no document any more. It must not get more marks.
            let read = |bytes| serde_json::from_slice::<Value>(bytes).ok().filter(|text| text["entries"].is_object());
            let (Some(mine_read), Some(their)) = (read(mine), read(theirs)) else { return Some(unread(mine)) };
            Some(document::merge(base.and_then(read).as_ref(), &mine_read, their, &items(&kind)))
        }
        _ => json::merge_file(base, mine, theirs),
    }
}

/// The kind of `project.kproject`, which is a list of settings and no document.
const PROJECT: &str = "kiln/project";

/// Merges a scene, a resource or the settings of a game.
fn merge_scene(base: &[u8], mine: &[u8], theirs: &[u8]) -> Merged {
    let [Ok(base), Ok(mine_text), Ok(theirs)] = [base, mine, theirs].map(std::str::from_utf8) else { return unread(mine) };
    match kiln_godot_files::merge::merge(base, mine_text, theirs) {
        Ok(merged) => Merged { bytes: merged.text.into(), clashes: merged.notes },
        Err(_) => unread(mine),
    }
}

/// Mine, for a file that cannot be read in one of the versions.
fn unread(mine: &[u8]) -> Merged {
    Merged { bytes: mine.into(), clashes: vec!["One of the versions is damaged".into()] }
}
