//! The screen with the settings of Kiln, as a module: the list of its pages with a search, and the picked page beside it.
//! What the user chose is kept by `kiln_settings`; this only shows and changes it.
//!
//! - [`Preferences`]: what the program gives to the screen, and the choices for the whole interface. It is made and shared
//!   when Kiln starts, before the first frame, because it also uses these choices.
//! - [`Page`]: the pages. Each has a file here, except the keys, which are in `kiln_commands::change`.
pub mod about;
mod computer;
mod interface;
mod jobs;
mod look;
mod page;
mod screen;
pub mod storage;
mod updates;
mod yours;

pub use interface::{Interface, Preferences};
pub use page::Page;
pub use screen::SETTINGS;
