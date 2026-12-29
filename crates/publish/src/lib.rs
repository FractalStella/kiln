//! Getting the game to players: `build` makes what they get, and `stores` sends it to itch.io and Steam.
//!
//! Both wait for other programs, so they run on a thread of the caller.

pub mod build;
pub mod stores;
