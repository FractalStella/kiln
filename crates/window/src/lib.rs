//! Kiln's window: the top bar, the tabs of modules and files, modules in windows of their own, work that is not saved,
//! and messages. It knows no module by name.
//!
//! - A module is a [`Kind`] and, for each open file, a [`Module`]. It gets [`Requests`] to ask Kiln for something.
//! - The [`Program`] gives the kinds and draws Home; [`KilnWindow`] draws all the rest and calls the modules.
//! - Without a screen: which tabs there are ([`order`]), what is open ([`open`]) and the safety copies ([`copies`]).
//!
//! ```ignore
//! let mut window = KilnWindow::start(ctx, folders, Box::new(MyProgram));
//! window.show(ui); // every frame
//! ```

/// Where the copies of unsaved work are, in `state/`. Only the Kiln that made them may touch them.
pub const UNSAVED: &str = "window/unsaved";
pub mod copies;
mod file_tabs;
mod files;
mod find;
mod keys;
mod leave;
pub mod messages;
pub mod module;
mod module_tabs;
pub mod open;
pub mod order;
mod own_window;
mod project;
mod top_bar;
mod window;
pub mod zoom;

pub use messages::Level;
pub use module::{Files, Kind, Module, Now, Request, Requests, Work, Write};
pub use window::{KilnWindow, LEAST, Place, Program};
