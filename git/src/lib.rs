//! Talks to git. Every job runs the `git` program, so that logins are those already set up on the computer (Windows'
//! credentials, SSH keys).

pub mod address;
pub mod changes;
pub mod folder;
pub mod history;
pub mod merge;
pub mod run;
