//! Sharing a project with others through git. It joins what `git/` does with what the rest of Kiln knows about the files:
//! how two versions of a drawing or a scene become one, and which drawing data a commit needs.
//!
//! `shared` gives a repository with all of git's jobs, for a project. `driver` does the merging when git runs in a terminal,
//! and `github` puts a project on GitHub.

pub mod driver;
pub mod github;
pub mod shared;
