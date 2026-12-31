//! What the user can ask for: each thing a module can do is described once, as an [`Action`], and everything else reads
//! it from there. Menus, buttons and tips take its name, icon and keys, the search and the help list it, and the user can
//! give it other keys.
//!
//! - [`action`]: an action, and the list of those of a module.
//! - [`keys`]: which keys run an action now, the user's or its own.
//! - [`buttons`]: the buttons of controllers and tablets, which run actions too.
//! - [`fixed`]: the keys that do the same in all of Kiln, which nobody can change.
//! - [`hear`]: which actions the user asked for with the keyboard or a button in this frame. The window asks it, no module does.
//! - [`change`]: the page of the settings where keys are changed.
//! - [`search`]: the one search. [`help`]: the one help window.
pub mod action;
pub mod buttons;
pub mod change;
pub mod fixed;
pub mod hear;
pub mod help;
pub mod keys;
pub mod search;

pub use action::{Action, ActionList};
pub use fixed::Fixed;
pub use keys::Keys;
