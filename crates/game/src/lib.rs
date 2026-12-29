//! The game of a project: the folder that the engine runs.
//!
//! `game` finds it and changes its settings. `send` puts in it what the user saves in Kiln, in the `folders` for each kind
//! of file, and `moves` keeps its files pointing at each other when one gets another name.
//!
//! Nothing here draws or starts threads. Much of it reads every file of the game, so it runs on a thread of the caller.

pub mod error;
pub mod folders;
pub mod game;
pub mod moves;
pub mod send;

pub use error::{Error, Result};
pub use game::Game;
