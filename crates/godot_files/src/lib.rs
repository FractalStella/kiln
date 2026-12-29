//! Reading and writing the text files of Godot, which Kiln's engine uses too: settings, scenes, resources, imports and
//! export presets.
//!
//! `text` reads and writes all of them, and `value` is a value in one. On top of it, `scene` knows the nodes of a scene,
//! `merge` puts two versions of a file together, and `resource` writes new resources. `ids` is about the engine's ids of files.
//!
//! It knows nothing about projects or about where a game is.

pub mod ids;
pub mod merge;
pub mod resource;
pub mod scene;
pub mod text;
pub mod value;
