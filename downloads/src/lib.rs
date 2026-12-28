//! What Kiln downloads: files that are checked, several at once, and the programs it uses.
//! `get`, `unpack` and `tools` wait for the network or the disk, so they run on a thread; `list` gives them one.

pub mod get;
pub mod list;
pub mod place;
pub mod tools;
pub mod unpack;
