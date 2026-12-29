//! Puts two versions of a file together, when two people changed the same one. Every change that only one of them made is
//! taken. Where both changed the same thing, mine stays and is named, so that the user can be asked.
//!
//! `file` picks the way for each type. `document` is for Kiln's own documents, `json` for the values in them and for other
//! JSON files, and `items` keeps the numbers apart that two people gave to new things at the same time. Scenes are merged by
//! `kiln_godot_files::merge`, and what no way fits is text for git.

pub mod document;
pub mod file;
pub mod items;
pub mod json;
