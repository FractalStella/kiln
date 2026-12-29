//! Talks to git. Every job runs the `git` program, so that logins are those already set up on the computer (Windows'
//! credentials, SSH keys).
//!
//! `run` starts it. `folder`, `changes`, `history` and `graph` only read. `repo` is a project that Kiln changes, and the jobs
//! that do so are in `commit`, `undo`, `branches`, `stash`, `merge`, `server` and `rewrite`. `ignored` looks first that none
//! of them replaces a file that git ignores.
//!
//! It knows nothing about the types of files. What a drawing needs, or how two versions of a scene become one, comes from
//! `repo::Files`.

pub mod address;
pub mod branches;
pub mod changes;
pub mod commit;
pub mod folder;
pub mod graph;
pub mod history;
mod ignored;
pub mod merge;
pub mod nested;
pub mod repo;
pub mod rewrite;
pub mod run;
pub mod server;
pub mod stash;
pub mod undo;
