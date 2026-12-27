//! A project folder and its git repository: what is in it, its state, and everything Kiln does to it with git. Git
//! Tracker, Forge's git dock and Home show it; the commands themselves run through `platform::git`.
pub mod folder;
pub mod history;
pub mod ignored;
pub mod kiln_merge;
pub mod net;
pub mod private_files;
pub mod shelf;
pub mod vcs;
