//! A project of the user: its own file and settings (`project`), what Kiln keeps beside its files (`private`), the
//! documents that were open in it (`session`), and the list of projects on this computer (`list`).
//!
//! A document (`document`) is made of named `entries`. They are cut into `pieces`, which are kept in `project-data/` (`data`).

pub mod data;
pub mod document;
pub mod entries;
pub mod json;
pub mod list;
pub mod pieces;
pub mod private;
pub mod project;
pub mod session;
