//! Every size and gap by name (`docs/design.md`, Sizes): a panel, a row or a control takes its size from here, never from
//! a written number.

/// The width of every border.
pub const BORDER: f32 = 1.0;
/// The ring around the control that has the keyboard.
pub const FOCUS_RING: f32 = 2.0;
/// The corner of a control or a tile.
pub const ROUND: f32 = 4.0;
/// The edge on the left of a chosen row, and the outline of a chosen tile.
pub const SELECTED_EDGE: f32 = 2.0;
/// The seam between two panels, half on each side, so a panel alone keeps a thin dark edge.
pub const SEAM: f32 = 2.0;
/// The orange line of the open tab.
pub const TAB_LINE: f32 = 2.0;

/// Kiln's own bar at the top of the window.
pub const TOP_BAR: f32 = 32.0;
/// A bar at an edge of the window: one line of controls.
pub const BAR: f32 = 28.0;
/// The head of a panel: its tabs, menu and fold.
pub const HEADER: f32 = 28.0;
/// The foot of a panel.
pub const FOOTER: f32 = 30.0;
/// The status bar: one line of small print.
pub const STATUS: f32 = 24.0;

/// A control and the row it stands in, in the Comfortable density. `Ui::spacing().interact_size` has it for the density
/// the user picked.
pub const CONTROL: f32 = 22.0;
/// A text or number field in a property row.
pub const FIELD: f32 = 20.0;
/// A row of a list (layers, brushes, files).
pub const ROW: f32 = 24.0;
/// A row of a list with a picture.
pub const ROW_TALL: f32 = 34.0;
/// An entry of a menu.
pub const MENU_ROW: f32 = 22.0;
/// The width of a button that is only an icon.
pub const ICON_BUTTON: f32 = 24.0;
/// The width of a tool in a tool column or strip.
pub const TOOL: f32 = 30.0;
/// Its height.
pub const TOOL_HEIGHT: f32 = 28.0;

/// An icon.
pub const ICON: f32 = 16.0;
/// A small icon in the corner of a picture.
pub const BADGE: f32 = 12.0;

/// Seconds before a tooltip shows.
pub const TOOLTIP_DELAY: f32 = 0.5;

/// Gaps, smallest to largest. Nothing in between.
pub mod gap {
    /// An icon and its label.
    pub const XS: f32 = 2.0;
    /// Things of one group, such as the buttons of a tool bar.
    pub const S: f32 = 4.0;
    /// Rows of a list, fields of a form, and the room between a panel's edge and what is in it.
    pub const M: f32 = 8.0;
    /// Between groups.
    pub const L: f32 = 12.0;
    /// Inside a card, or before the body of a fold.
    pub const XL: f32 = 16.0;
    /// Between the sections of a screen.
    pub const XXL: f32 = 24.0;
}

/// Text sizes, one for each role.
pub mod text {
    /// Secondary details: shortcuts, hints, units.
    pub const SMALL: f32 = 11.0;
    /// Most text: buttons, labels, lists.
    pub const BODY: f32 = 12.0;
    /// Headings inside panels and cards, and the question on a start screen.
    pub const HEADING: f32 = 16.0;
    /// Titles of screens and of their sections.
    pub const TITLE: f32 = 22.0;
    /// Large headings, rare (Home).
    pub const DISPLAY: f32 = 28.0;
}
