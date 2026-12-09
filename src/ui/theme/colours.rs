//! The palette: every colour Kiln draws is one of these roles (docs/design.md, Colours).
//! The guard test (tests/unit/ui/theme/colour_tests.rs) refuses raw colours anywhere else.
use eframe::egui::Color32;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

// Surfaces, darkest to lightest.
/// The window's back.
pub const BACKGROUND: Color32 = hex(0x100908);
/// Inputs, meters.
pub const SURFACE_SUNKEN: Color32 = hex(0x16100e);
/// Panels, cards.
pub const SURFACE: Color32 = hex(0x211816);
/// Hovered, or on top.
pub const SURFACE_RAISED: Color32 = hex(0x432019);
/// The selected card.
pub const SURFACE_SELECTED: Color32 = hex(0x482a1d);
/// The one border style.
pub const BORDER: Color32 = hex(0x744931);

// Text.
pub const TEXT: Color32 = hex(0xf6ece0);
pub const TEXT_SECONDARY: Color32 = hex(0xcebdaf);
/// Hints, dim labels.
pub const TEXT_MUTED: Color32 = hex(0xa08c80);

// Accents.
/// Selection, focus: the ember orange.
pub const ACCENT: Color32 = hex(0xff7a2e);
/// The one filled main-action button per screen.
pub const ACCENT_FILL: Color32 = hex(0xb63f00);
/// Small details only: outlines, ornaments.
pub const DECORATION: Color32 = hex(0xe8b65e);

// States.
pub const DANGER: Color32 = hex(0xf14d4c);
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

/// Draws an image with its own colours (an image tint, not a colour).
pub const NO_TINT: Color32 = Color32::WHITE;

// Old names, kept while the code moves to the roles; deleted at the end of the named-colours task.
pub const DEEP: Color32 = BACKGROUND;
pub const INK0: Color32 = BACKGROUND;
pub const INK1: Color32 = SURFACE_SUNKEN;
pub const INK2: Color32 = SURFACE;
pub const INK3: Color32 = SURFACE_RAISED;
pub const LINE: Color32 = BORDER;
pub const BONE: Color32 = TEXT;
pub const BONE2: Color32 = TEXT_SECONDARY;
pub const BONE3: Color32 = TEXT_MUTED;
pub const EMBER: Color32 = ACCENT;
pub const EMBER_HI: Color32 = ACCENT;
pub const EMBER_DIM: Color32 = ACCENT_FILL;
pub const TEAL: Color32 = INFO;
pub const MOSS: Color32 = SUCCESS;
pub const RUST: Color32 = DANGER;
pub const PANEL_BG: Color32 = SURFACE;
pub const CARD: Color32 = SURFACE;
pub const CARD_HOVER: Color32 = SURFACE_RAISED;
pub const CARD_SEL: Color32 = SURFACE_SELECTED;
pub const WELL: Color32 = SURFACE_SUNKEN;
pub const FRAME: Color32 = BORDER;
pub const GOLD: Color32 = DECORATION;
pub const WARN: Color32 = WARNING;
pub const PLAY_FILL: Color32 = PLAY;
pub const STOP_FILL: Color32 = STOP;
pub const ACTION_FILL: Color32 = ACCENT_FILL;
