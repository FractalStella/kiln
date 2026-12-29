// Sizes, gaps and densities are in crates/look/src/{sizes,density}.rs. What is left goes to controls/, to the panels
// (dock, strip and bar sizes) or to the one screen that uses it.
use super::*;

/// A row of a form: as tall as the control on it.
pub const ROW_H: f32 = size::CONTROL;

/// Chrome sizes of the redesign (docs/design.md, Redesign system): every panel, row and control takes its size from
/// here, never from a written number.
pub mod size {
    /// How near, in points, the pointer snaps to a guide or grid line, or grabs a guide.
    pub const SNAP_REACH: f32 = 6.0;
    /// The window width from which the top bar's Help, Settings and name show their words. Docks have no width
    /// breakpoints: they narrow, then fold, by room (crate::ui::dock::adaptive::plan).
    pub const LAPTOP: f32 = 1200.0;
    /// How far past a width something must go before it changes, so a drag near it does not flicker.
    pub const BREAK_SLACK: f32 = 32.0;
    /// The smallest share of the width, and of the height, the work area keeps.
    pub const WORK_SHARE: f32 = 0.6;
    /// An icon strip: one tool button with a gap each side.
    pub const STRIP: f32 = TOOL_BUTTON + 2.0 * GAP_S;
    /// A floating panel card opened from an icon strip.
    pub const CARD_W: f32 = 280.0;
    pub const CARD_H: f32 = 420.0;
    /// How wide (or, for a bottom dock, how tall) a docked panel starts and how far its edge may be dragged.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct DockSize {
        pub default: f32,
        pub min: f32,
        pub max: f32,
    }
    /// A list or tool column.
    pub const DOCK_NARROW: DockSize = DockSize { default: 190.0, min: 160.0, max: 280.0 };
    /// A properties or settings column.
    pub const DOCK_MEDIUM: DockSize = DockSize { default: 260.0, min: 200.0, max: 380.0 };
    /// A list with detail lines.
    pub const DOCK_WIDE: DockSize = DockSize { default: 330.0, min: 260.0, max: 480.0 };
    /// Paint's tool docks at the left and floating (the right side is DOCK_SIDE): the narrowest that does not cut off
    /// their buttons and text (QA-0154), and a wide drag limit for the colour wheel.
    pub const DOCK_TOOLS: DockSize = DockSize { default: 260.0, min: 256.0, max: 420.0 };
    /// The right side of every module (owner's pictures, 2026-12-22): the dock host gives it, modules do not choose.
    pub const DOCK_SIDE: DockSize = DockSize { default: 344.0, min: 256.0, max: 480.0 };
    /// A number field in a tool bar or a transform box.
    pub const NUMBER_W: f32 = 74.0;
    /// A drop-down panel with a section list beside its rows (the brush settings).
    pub const DROP_WIDE: f32 = 500.0;
    /// A drop-down panel of one column of rows (gradient, symmetry).
    pub const DROP_NARROW: f32 = 300.0;
    /// A gallery popover (Paint's canvases).
    pub const GALLERY_W: f32 = 472.0;
    /// A small tool window (an adjustment).
    pub const WINDOW_NARROW_W: f32 = 340.0;
    /// A log or type-test strip under the work area.
    pub const DOCK_BOTTOM: DockSize = DockSize { default: 120.0, min: 60.0, max: 300.0 };
    /// A modal-sized window that shows a picture or a board.
    pub const WINDOW_PICTURE: (f32, f32) = (720.0, 520.0);
    /// A generator window.
    pub const WINDOW_FORM_W: f32 = 560.0;
}

/// A design width for a popover or window, never wider than the window less a gap each side: a small window shows
/// it narrower, not cut off.
pub fn fit_width(ctx: &egui::Context, design: f32) -> f32 {
    design.min(ctx.content_rect().width() - 2.0 * size::GAP_L)
}

pub const LABEL_W: f32 = 150.0;

/// Width of a small question window (one sentence and its buttons).
pub const MODAL_W: f32 = 420.0;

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

pub fn enter_pressed(ui: &egui::Ui) -> bool {
    ui.input(|i| i.key_pressed(egui::Key::Enter))
}

pub fn esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

pub fn enter_ctx(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Enter))
}

pub fn submitted(ui: &egui::Ui, r: &egui::Response) -> bool {
    r.lost_focus() && enter_pressed(ui)
}

pub fn autofocus(r: &egui::Response) {
    if r.ctx.memory(|m| m.focused().is_none()) {
        r.request_focus();
    }
}

pub fn focus(ctx: &egui::Context, id: egui::Id) {
    ctx.memory_mut(|m| m.request_focus(id));
}

/// True on the frame the pointer is pressed on the plain background, outside every window and popup: floating windows close on it.
pub fn pressed_outside_windows(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.primary_pressed())
        && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| ctx.layer_id_at(p).is_some_and(|l| l.order == egui::Order::Background))
}
