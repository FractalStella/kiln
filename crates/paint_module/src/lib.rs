//! Paint as a module of Kiln: what is seen of it on the big canvas, its windows, and what it does with a drawing. The drawing
//! itself (its file, layers and strokes) is in `kiln_paint`, which knows nothing of the interface.
//!
//! - [`PAINT`] is what Kiln's window knows of it.
//! - [`size`] are the sizes of a canvas, in pixels and on paper, and [`new_canvas`] is the window that asks for one.
//! - [`cropping`] is the frame of the Crop tool, and [`resizing`] the window for another size.
//! - [`place`] is the box of the Move tool: its handles and what they do.
//! - [`aids`] are the guides, the grids and the lines of a page, and how the ends of a shape snap to them.
//! - [`pen_curve`] is what counts of the pressure of the pen.
//! - [`points`] is what the mouse or the pen did on a canvas.

mod actions;
pub mod aids;
mod bars;
mod boxing;
mod correction_form;
pub mod cropping;
mod cursor;
mod deleted;
mod drawing_rulers;
mod edit_menu;
mod files;
mod filter_brush;
mod filtering;
mod hand;
mod kit;
mod layer_acts;
mod module;
mod moving;
pub mod new_canvas;
mod node_faces;
mod notes;
mod own;
mod palette_acts;
pub mod palette_files;
mod palette_form;
mod panels;
pub mod pen_curve;
mod picks;
pub mod place;
pub mod points;
pub mod resizing;
mod results;
mod scribbling;
mod select_acts;
mod select_bar;
mod select_values;
mod selecting;
mod setting_form;
pub mod size;
mod stock;
mod told_faces;
mod tool_order;
mod view_menu;
mod wires;

use kiln_look::Icon;
use kiln_look::colours::GROUP_5;
use kiln_window::{Files, Kind, Part};

/// The module.
pub static PAINT: Kind = Kind {
    id: "paint",
    name: "Paint",
    icon: Icon::Brush,
    colour: GROUP_5,
    about: "Draw and animate.",
    files: Some(FILES),
    is_plain: false,
    has_example: false,
    parts: &[
        Part { id: module::CANVAS, name: "New canvas", tip: "One more canvas in the drawing that you are in" },
        Part { id: module::DELETED, name: "Restore a deleted canvas", tip: "Brings back one that was deleted in the last two weeks" },
    ],
    actions: &[&actions::ACTIONS],
    make: |ctx| Box::new(module::Paint::new(ctx)),
};

const FILES: Files = Files {
    name: "Drawing",
    end: kiln_paint::file::EXTENSION,
    folder: "source/art",
    look: files::look,
    load: files::load,
    write: files::write,
    picture: files::picture,
    results: Some(results::RESULTS),
    // Steps share the squares that did not change, so this is many strokes.
    undo: 512 << 20,
};
