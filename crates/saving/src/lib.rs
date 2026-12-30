//! Where files go, and how the user says so. It knows no module: each one says what it saves and which kinds of folder
//! suit it.
//!
//! - [`Choose`]: the system's own window, to open a file or to save one anywhere on the computer.
//! - [`SaveInto`]: asks for a name and a folder of the project, and suggests the right one. A module saves with this.
//! - [`ExportCard`]: the one Export button, with the card of settings under it.
//! - [`brought`]: makes files of pictures and links that are dropped or pasted.

pub mod brought;
pub mod choose;
pub mod export;
pub mod save_into;

pub use choose::{Asked, Choose};
pub use export::ExportCard;
pub use save_into::{Answer, SaveInto};
