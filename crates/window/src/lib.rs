//! Kiln's window: the top bar, Home, the big canvas of the open project with more windows on it, the screens, work that is
//! not saved, and messages. It knows no module by name.
//!
//! - A module is a [`Kind`] and a [`Module`], which has all documents of its kind in the project. Its canvases stand on the big
//!   canvas, and its tools and panels show while the user is in its group. It gets [`Requests`] to ask Kiln for something.
//! - A [`Screen`] has nothing to do with a project, such as the settings.
//! - The [`Program`] gives the kinds and the screens and draws Home; [`KilnWindow`] draws all the rest and calls the modules.
//! - Without a window: the open project with its undo ([`open`]), what is read and written of it (`disk`), and the safety
//!   copies ([`copies`]).
//!
//! ```ignore
//! let mut window = KilnWindow::start(ctx, folders, Box::new(MyProgram));
//! window.show(ui); // every frame
//! ```

mod arranged;
pub mod copies;
mod disk;
mod files;
mod find;
mod fresh;
mod hands;
mod keys;
mod leave;
pub mod messages;
pub mod module;
pub mod open;
mod previews;
mod project;
mod templates;
mod top_bar;
mod views;
mod window;
pub mod zoom;

pub use arranged::Arranged;
pub use find::board;
pub use hands::{Document, State};
pub use messages::Level;
pub use module::{
    Answer, Asks, Files, Kind, Loaded, Look, Module, New, Now, Opened, Part, Picture, Request, Requests, Results, Said, Screen, ScreenKind,
    UNDO,
};
pub use open::OpenProject;
pub use project::{folders_of, version_of};
pub use views::View;
pub use window::{KilnWindow, LEAST, Page, Place, Program};

/// Where the copies of unsaved work are, in `state/`. Only the Kiln that made them may touch them.
pub const UNSAVED: &str = "window/unsaved";
