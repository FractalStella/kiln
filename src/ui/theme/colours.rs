//! The palette: every colour Kiln draws is one of these roles (docs/design.md, Colours).
//! The guard test (tests/unit/ui/theme/colour_tests.rs) refuses raw colours anywhere else.
use eframe::egui::Color32;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

// Surfaces, darkest to lightest.
/// The window's back.
pub const BACKGROUND: Color32 = hex(0x0c0605);
/// Inputs, meters.
pub const SURFACE_SUNKEN: Color32 = hex(0x110b09);
/// Panels, cards.
pub const SURFACE: Color32 = hex(0x160f0d);
/// Hovered, or on top.
pub const SURFACE_RAISED: Color32 = hex(0x6a3425);
/// The selected card.
pub const SURFACE_SELECTED: Color32 = hex(0x7a3c2a);
/// The one border style.
pub const BORDER: Color32 = hex(0xa8714f);

// Text.
pub const TEXT: Color32 = hex(0xfff4e8);
pub const TEXT_SECONDARY: Color32 = hex(0xe0d0c2);
/// Hints, dim labels.
pub const TEXT_MUTED: Color32 = hex(0xb8a396);

// Accents.
/// Selection, focus: the ember orange.
pub const ACCENT: Color32 = hex(0xff7a2e);
/// The one filled main-action button per screen.
pub const ACCENT_FILL: Color32 = hex(0xd44a00);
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
