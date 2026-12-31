//! Home, the page that Kiln opens on: the modules, the user's projects and their recent files.
pub mod arranged;
mod clone;
mod home;
mod modules;
mod new_project;
mod open_folder;
mod project_settings;
mod projects;
mod tile;
pub mod work;

pub use home::Home;
