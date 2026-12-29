//! Saving and opening the documents of a project: drawings, models, boards and the rest.
//!
//! A document (`document`) is made of named `entries`. Its text part is written by `document_text`. Pictures and other bytes
//! are cut into `pieces`, which are kept in `project-data/` (`data`). `in_git` keeps them safe from what git does with it.

pub mod data;
pub mod document;
pub mod document_text;
pub mod entries;
pub mod in_git;
pub mod pieces;
