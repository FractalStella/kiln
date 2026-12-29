//! The game of a project: the folder that the engine runs.
//!
//! `game` finds it and changes its settings. `send` puts in it what the user saves in Kiln, `moves` keeps its files pointing
//! at each other when one gets another name, and `build` makes what players get, which `publish` sends to itch.io and Steam.
//!
//! All the engine's text files (settings, scenes, resources, imports, export presets) are read by `text`, whose values are
//! in `value`. On top of it, `scene` knows the nodes of a scene, `merge` puts two versions of one together, and `resource`
//! writes new resources.
//!
//! Nothing here draws or starts threads. Much of it reads every file of the game, so it runs on a thread of the caller.

pub mod build;
pub mod error;
pub mod folders;
pub mod game;
pub mod ids;
pub mod merge;
pub mod moves;
pub mod publish;
pub mod resource;
pub mod scene;
pub mod send;
pub mod text;
pub mod value;

pub use error::{Error, Result};
pub use game::Game;
