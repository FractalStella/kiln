//! The colour profiles of Paint's export. They go with Paint, on `moxcms`: `ColorProfile::new_srgb()`, `new_display_p3()`,
//! `new_adobe_rgb()` and `new_bt2020()`.

/// The RGB spaces Kiln can convert to and embed: sRGB is the working space of every canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Space {
    #[default]
    Srgb,
    DisplayP3,
    AdobeRgb,
    Rec2020,
}
impl Space {
    pub const ALL: [Space; 4] = [Space::Srgb, Space::DisplayP3, Space::AdobeRgb, Space::Rec2020];
    pub fn label(self) -> &'static str {
        match self {
            Space::Srgb => "sRGB",
            Space::DisplayP3 => "Display P3",
            Space::AdobeRgb => "Adobe RGB (1998)",
            Space::Rec2020 => "Rec. 2020",
        }
    }
}
