// Rows with a name are in crates/controls/src/property.rs, Enter and Esc in crates/controls/src/keyboard.rs.
// Sizes, gaps and densities are in crates/look/src/{sizes,density}.rs. What is left goes to controls/ or to the one screen
// that uses it. The sizes of docks, strips and bars are in crates/panels/src/room.rs.
use super::*;

/// Chrome sizes of the redesign (docs/design.md, Redesign system): every panel, row and control takes its size from
/// here, never from a written number.
pub mod size {
    /// How near, in points, the pointer snaps to a guide or grid line, or grabs a guide.
    pub const SNAP_REACH: f32 = 6.0;
    /// The window width from which the top bar's Help, Settings and name show their words. Docks have no width
    /// breakpoints: they narrow, then fold, by room (crate::ui::dock::adaptive::plan).
    pub const LAPTOP: f32 = 1200.0;
    /// A number field in a tool bar or a transform box.
    pub const NUMBER_W: f32 = 74.0;
    /// A drop-down panel with a section list beside its rows (the brush settings).
    pub const DROP_WIDE: f32 = 500.0;
    /// A drop-down panel of one column of rows (gradient, symmetry).
    pub const DROP_NARROW: f32 = 300.0;
    /// A gallery popover (Paint's canvases).
    pub const GALLERY_W: f32 = 660.0;
    /// Paint's canvas button.
    pub const CANVAS_BUTTON_W: f32 = 220.0;
    /// A small tool window (an adjustment).
    pub const WINDOW_NARROW_W: f32 = 340.0;
    /// A modal-sized window that shows a picture or a board.
    pub const WINDOW_PICTURE: (f32, f32) = (720.0, 520.0);
    /// A generator window.
    pub const WINDOW_FORM_W: f32 = 560.0;
}

pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.set_min_height(ROW_H);
        add(ui)
    })
    .inner
}

pub fn grid(id: impl std::hash::Hash + std::fmt::Debug) -> egui::Grid {
    egui::Grid::new(id).spacing([GAP * 2.0, GAP]).min_row_height(ROW_H)
}

pub fn cell_label(ui: &mut egui::Ui, text: impl Into<egui::RichText>) -> egui::Response {
    ui.add(egui::Label::new(text.into().color(TEXT_SECONDARY)).truncate())
}

/// True on the frame the pointer is pressed on the plain background, outside every window and popup: floating windows close on it.
pub fn pressed_outside_windows(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.primary_pressed())
        && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| ctx.layer_id_at(p).is_some_and(|l| l.order == egui::Order::Background))
}
