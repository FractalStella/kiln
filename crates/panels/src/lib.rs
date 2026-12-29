//! The panels of a module and the bars around them.
//!
//! - [`Panels`]: the panels a user moves around. They stand at the edges, share a place as tabs, float, have a window of
//!   their own or are hidden; in a small window they get narrower, then become a strip of icons.
//! - [`bar`]: the bar at the top of a module, the bar of the tool in use, the line of facts at the bottom.
//! - [`tools`]: the column of tools, and tools that share a button.
//! - [`documents`]: the tabs of what is open in a module.
//!
//! ```ignore
//! let mut panels = Panels::new(LIST, starting_layout());
//! panels.bring("layers");
//! panels.show(ui, &mut content);
//! if let Some(layout) = panels.changed() { save(layout) }
//! ```
//!
//! Nothing here reads or writes a file: a module saves the layout and the workspaces it is given, and hands them back
//! when it opens. **What is new here also goes in the gallery** (`crates/gallery`); a test there fails until it does.
mod aim;
mod arrange;
pub mod bar;
pub mod documents;
mod frame;
pub mod layout;
mod panel;
mod panels;
mod room;
mod tab_key;
pub mod tools;
mod workspace;

pub use layout::{Layout, Node, Place, Side};
pub use panel::{Content, Panel};
pub use panels::Panels;
pub use room::{Fit, Room};
pub use tab_key::{are_hidden, hide};
pub use workspace::{Workspace, Workspaces};
