//! The node system that every module uses: canvases, nodes, groups and the wires between them. It draws nothing and knows no
//! module.
//!
//! - A **canvas** holds content, which its module keeps ([`board::Content`]). A **node** changes what passes through it and
//!   holds only its settings. A **wire** carries content and never changes it.
//! - [`board::Whole`] is where everything is done: adding, moving, grouping, deleting, and joining and cutting wires
//!   ([`wires`]). What is done gives a [`steps::Change`], which can be undone.
//! - A module describes its kinds of nodes as [`kind::Kinds`], and what its wires carry as [`form::Form`].
//! - [`follow::Follow`] works out again what changed, and what comes after it.
//! - [`save`] reads and writes a board and checks every field, with the lists in [`fields`]. [`merge`] puts two versions of a
//!   board together. [`templates`] keeps a group of nodes to use again.
//! - The documents of a project stand on a board of its own, its big canvas ([`board::Item::Document`]), which [`grid`] keeps
//!   in `project.kgrid`. Everything on the board of a document is as far from its corner as the document says there.

pub mod board;
pub mod fields;
pub mod follow;
pub mod form;
pub mod grid;
pub mod id;
pub mod kind;
pub mod logic;
pub mod merge;
pub mod save;
pub mod steps;
pub mod templates;
pub mod wires;
