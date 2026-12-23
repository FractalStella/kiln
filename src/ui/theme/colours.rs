//! The palette: every colour Kiln draws is one of these roles (docs/design.md, Colours).
//! The guard test (tests/unit/ui/theme/colour_tests.rs) refuses raw colours anywhere else.
use eframe::egui::Color32;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

// Chrome surfaces, darkest to lightest: quiet warm charcoal (docs/design.md, Colours).
/// The thin seam that splits docks from each other and from the work area; never an outline.
pub const WINDOW_GAP: Color32 = hex(0x191512);
/// How opaque the chrome is while the background picture shows behind it.
pub const CHROME_ALPHA: u8 = 168;
/// The top bar, tab strips, panel headers and the status bar.
pub const PANEL_HEADER: Color32 = hex(0x211c19);
/// Docks, panels, cards, dialogs and floating windows.
pub const DOCK: Color32 = hex(0x2b2622);
/// The work area around a canvas: the colour of the panels beside it.
pub const BACKGROUND: Color32 = DOCK;
/// Tool bars, tool columns, section headings, and the ground of a graph, a list or a picture inside a panel.
pub const BAR: Color32 = hex(0x39312c);
/// A hovered row.
pub const HOVER: Color32 = hex(0x403731);
/// A control at rest: buttons, dropdowns, sliders.
pub const CONTROL: Color32 = hex(0x4b4038);
/// A text or number field: like every control, lighter than its panel.
pub const FIELD: Color32 = CONTROL;
/// A chosen row, tile, choice or tool, and a pressed control (`theme::look` draws them).
pub const SELECTED: Color32 = hex(0x564a42);
/// A hovered control.
pub const CONTROL_HOVER: Color32 = hex(0x5a4d45);
/// Thin lines inside a panel (separators, grid lines); never around a control.
pub const SEPARATOR: Color32 = CONTROL_HOVER;
/// The filled part of a slider bar.
pub const SLIDER_FILL: Color32 = hex(0x5e5048);
/// Behind selected text in a field.
pub const TEXT_SELECTION: Color32 = hex(0x7a675a);
/// The light edge of a chosen row and the outline of a chosen tile.
pub const SELECTED_EDGE: Color32 = hex(0xc9bbb0);
/// Only see-through: the soft shadow under what floats, and the dimming behind words on a picture.
pub const SHADOW: Color32 = hex(0x120f0e);

// Text.
pub const TEXT: Color32 = hex(0xf3ebe4);
pub const TEXT_SECONDARY: Color32 = hex(0xe0d3c8);
/// Hints, dim labels, units and keys.
pub const TEXT_MUTED: Color32 = hex(0xcec0b4);
/// The label on ACCENT_FILL.
pub const TEXT_ON_ACCENT: Color32 = hex(0xfff7f0);

// Accents.
/// The ember orange: only what is current (active tab underline, active tool, playhead, selected key).
pub const ACCENT: Color32 = hex(0xff7a2e);
/// The one filled main action per screen, at the right of the module bar.
pub const ACCENT_FILL: Color32 = hex(0xc24a08);
/// The filled button of a dialog that removes something for good, in place of ACCENT_FILL. Its label is TEXT_ON_ACCENT.
pub const DANGER_FILL: Color32 = hex(0xb3322e);
/// Small details only: outlines, ornaments.
pub const DECORATION: Color32 = hex(0xe8b65e);

// States.
pub const DANGER: Color32 = hex(0xff7b76);
pub const WARNING: Color32 = hex(0xf0b840);
pub const SUCCESS: Color32 = hex(0x88c868);
pub const INFO: Color32 = hex(0x3fc4b2);
pub const PLAY: Color32 = hex(0x4a803e);
pub const STOP: Color32 = hex(0xa63e30);

// Groups: one colour per kind of thing, all the same brightness.
pub const GROUP_1: Color32 = hex(0xed8b8b);
pub const GROUP_2: Color32 = hex(0xdf9a53);
pub const GROUP_3: Color32 = hex(0xafb151);
pub const GROUP_4: Color32 = hex(0x6fc082);
pub const GROUP_5: Color32 = hex(0x25c2c2);
pub const GROUP_6: Color32 = hex(0x5cb4ef);
pub const GROUP_7: Color32 = hex(0xa3a0f3);
pub const GROUP_8: Color32 = hex(0xd58ecf);
pub const GROUPS: [Color32; 8] = [GROUP_1, GROUP_2, GROUP_3, GROUP_4, GROUP_5, GROUP_6, GROUP_7, GROUP_8];

// 3D axes: red, green, blue, as in other 3D tools.
pub const AXIS_X: Color32 = hex(0xeb4e42);
pub const AXIS_Y: Color32 = hex(0x6ecd50);
pub const AXIS_Z: Color32 = hex(0x508cf5);

// A printed page (Scribe's paper, the vector page).
pub const PAPER: Color32 = hex(0xfdfbf7);
pub const PAPER_TEXT: Color32 = hex(0x1c1816);

/// A sticky note's paper: soft, so it stands beside pictures and not over them. Its text is PAPER_TEXT.
pub const NOTE: Color32 = hex(0xd8c08c);

/// Draws an image with its own colours (an image tint, not a colour).
pub const NO_TINT: Color32 = Color32::WHITE;
