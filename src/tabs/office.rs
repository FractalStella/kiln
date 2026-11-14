//! The office modules: Scribe (documents), Present (slides) and Database (tables). The Markdown reader and CSV helpers stay in the
//! engine because other modules use them too; the three workspaces are separate module files in the `plugins` build.
pub mod csv; pub mod md;
#[cfg(not(feature = "plugins"))] pub mod database;
#[cfg(not(feature = "plugins"))] pub mod present;
#[cfg(not(feature = "plugins"))] pub mod scribe;
