use super::*;

pub const GAP: f32 = 8.0;

// The spacing scale of docs/design.md ("Spacing"): every gap by name.
/// An icon and its label.
pub const SPACE_XS: f32 = 2.0;
/// Items in a row (buttons in a toolbar).
pub const SPACE_S: f32 = 4.0;
/// Rows in a list, fields in a form.
pub const SPACE_M: f32 = 8.0;
/// Between groups, inside panels and cards.
pub const SPACE_L: f32 = 16.0;
/// Between sections of a screen.
pub const SPACE_XL: f32 = 24.0;

/// The one border width (docs/design.md, Spacing).
pub const BORDER_WIDTH: f32 = 1.0;

/// A row of a form: as tall as the control on it.
pub const ROW_H: f32 = size::CONTROL;

/// Chrome sizes of the redesign (docs/design.md, Redesign system): every panel, row and control takes its size from
/// here, never from a written number.
pub mod size {
    /// A panel header: tabs, menu and fold.
    pub const HEADER: f32 = 28.0;
    /// A bar docked at a window edge (module bar, tool bar, status bar): one line of `CONTROL` items, centred.
    pub const BAR: f32 = 28.0;
    /// Kiln's own bar at the top of the window: menus stay below it.
    pub const TOP_BAR: f32 = 32.0;
    /// A status bar: one line of small print.
    pub const STATUS: f32 = 24.0;
    /// A body row in a panel list (layers, brushes, files).
    pub const ROW: f32 = 24.0;
    /// An entry of a menu.
    pub const MENU_ROW: f32 = 22.0;
    /// A tall body row, with a thumbnail.
    pub const ROW_TALL: f32 = 34.0;
    /// A control row and the controls on it (dropdown, bar slider, icon toggle).
    pub const CONTROL: f32 = 22.0;
    /// A text or number field in a property row.
    pub const FIELD_H: f32 = 20.0;
    /// An icon.
    pub const ICON: f32 = 16.0;
    /// A small icon in a corner of a thumbnail (a layer's kind): `theme::corner_badge`.
    pub const BADGE: f32 = 12.0;
    /// The width of a button that is only an icon; it is as tall as every control.
    pub const ICON_BUTTON: f32 = 24.0;
    /// A tool button in a tool column or strip, and its height.
    pub const TOOL_BUTTON: f32 = 30.0;
    pub const TOOL_BUTTON_H: f32 = 28.0;
    /// A tool with its name under the icon, as wide as this at the least.
    pub const TOOL_TILE_W: f32 = 52.0;
    pub const TOOL_TILE_H: f32 = 44.0;
    /// A panel footer: create actions left, Delete right.
    pub const FOOTER: f32 = 30.0;
    /// Room between a panel's edge and its content.
    pub const INSET: f32 = 8.0;
    /// Gaps: inside a group, between items, between groups.
    pub const GAP_S: f32 = 4.0;
    pub const GAP_M: f32 = 8.0;
    pub const GAP_L: f32 = 12.0;
    /// The dark gap between two docks (half on each side, so a dock alone keeps a thin dark edge).
    pub const SPLIT: f32 = 2.0;
    /// The ember underline under the active tab.
    pub const TAB_UNDERLINE: f32 = 2.0;
    /// A ruler along a canvas edge.
    pub const RULER: f32 = 18.0;
    /// How near, in points, the pointer snaps to a guide or grid line, or grabs a guide.
    pub const SNAP_REACH: f32 = 6.0;
    /// The edge on the left of a selected row.
    pub const SELECTED_EDGE: f32 = 2.0;
    /// Seconds before a tooltip shows.
    pub const TOOLTIP_DELAY: f32 = 0.5;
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
    // Narrower than 320 squeezed Paint's brush search to "..." and cut off the Timelapse buttons, at any interface size.
    pub const DOCK_SIDE: DockSize = DockSize { default: 344.0, min: 320.0, max: 480.0 };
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

pub fn hit_rules(style: &mut egui::Style) {
    style.interaction.interact_radius = 8.0;
    style.interaction.resize_grab_radius_side = 8.0;
    style.interaction.resize_grab_radius_corner = 14.0;
    style.spacing.icon_width = 15.0;
    style.spacing.icon_width_inner = 10.0;
    style.spacing.scroll.handle_min_length = 24.0;
}

// Density is apart from the interface size: each is picked by itself.
pub const DENSITIES: [(u8, &str, &str); 3] =
    [(1, "Compact", "Tighter rows: more fits on screen"), (0, "Comfortable", "The usual Kiln"), (2, "Large", "More room between things")];

static DENSITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn density() -> u8 {
    DENSITY.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_density(ctx: &egui::Context, kind: u8) {
    DENSITY.store(kind, std::sync::atomic::Ordering::Relaxed);
    let mut style = (*ctx.global_style()).clone();
    spacing_rules(&mut style);
    ctx.set_global_style(style);
}

pub fn spacing_rules(style: &mut egui::Style) {
    let (gap, pad, row) = match density() {
        1 => (vec2(6.0, 3.0), vec2(6.0, 2.0), size::CONTROL - 2.0),
        2 => (vec2(10.0, 6.0), vec2(10.0, 5.0), size::CONTROL + 4.0),
        _ => (vec2(size::GAP_M, size::GAP_S), vec2(size::GAP_M, 3.0), size::CONTROL),
    };
    style.spacing.item_spacing = gap;
    style.spacing.button_padding = pad;
    style.spacing.interact_size = vec2(32.0, row);
    style.spacing.combo_height = 320.0;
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
