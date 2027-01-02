//! What Paint's Brushes dock (`brush_library.rs`) stands on (QA-0008): the brushes in the shared brush library
//! ("Mine", `gfx::brush::library`, which the Brushes module edits too), what is done to the current brush, picking a brush.

use super::Paint;
use super::soft;
use super::tools::Tool;
use crate::gfx::brush::{kiln, library, model::Brush};
use crate::modules::{Level, notify};
use eframe::egui;
use std::path::PathBuf;

const PREVIEW_W: usize = 96;
const PREVIEW_H: usize = 24;
/// The largest brush size a preview draws at; bigger brushes are drawn at this size so the stroke fits.
const PREVIEW_SIZE_MAX: f32 = 16.0;
/// The name field of the save form.
const NAME_FIELD_W: f32 = 200.0;
pub(super) const FAVOURITES: &str = "Favourites";
pub(super) const MINE: &str = "Mine";
pub(super) const LIBRARY_HINT: &str = "Drag tiles to reorder. The star keeps a brush in Favourites.";

/// The brushes in the shared library ("Mine"), listed again when the Brushes module saves or deletes one.
pub struct Mine {
    pub list: Vec<(PathBuf, Brush)>,
    rev: u64,
}

impl Paint {
    /// Picks a tool. The Brush button, from a pinned brush, goes back to the brush in use before the pinned ones.
    pub(super) fn select_tool(&mut self, t: Tool) {
        if t == Tool::Brush && self.on_pinned_brush() {
            let mine = &self.brushes.brushes_mine;
            self.kit.back_from_pin(&|id| stored(mine, id));
        }
        self.tool = t;
    }

    /// Whether the Brush tool's brush is pinned to the column, so its own button is lit rather than the Brush button.
    pub(super) fn on_pinned_brush(&self) -> bool {
        self.brushes.brush_shelf.is_pinned(&self.kit.brush().uuid)
    }

    /// Whether the tool column lights the tool `t`: the Brush button while the brush is not a pinned one.
    pub(super) fn tool_lit(&self, t: Tool) -> bool {
        match t {
            Tool::Brush => self.tool == Tool::Brush && !self.on_pinned_brush(),
            _ => self.tool == t,
        }
    }

    /// Whether the brush `uuid` is the one drawing now, as its tile, pinned button or Quick access button shows.
    pub(super) fn brush_lit(&self, uuid: &str) -> bool {
        self.tool == Tool::Brush && self.kit.brush().uuid == uuid
    }

    /// What a stroke of the current tool lays down (`paints_of`).
    pub(super) fn paints(&self) -> soft::Paints {
        paints_of(self.tool, self.kit.brush_for(self.tool))
    }

    /// The current tool lays the brush colour: not the eraser or a copying brush.
    pub(super) fn lays_colour(&self) -> bool {
        self.tool.spec().lays_colour && !self.paints().copies()
    }

    /// The current tool's strokes repeat in the symmetry's copies: not a copying brush's, whose source would repeat.
    pub(super) fn takes_symmetry(&self) -> bool {
        self.tool.spec().symmetry && !self.paints().copies()
    }

}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/brush_panel/tests.rs"]
mod tests;
