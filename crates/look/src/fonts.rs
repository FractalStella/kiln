//! Kiln's fonts: Inter for text, Chakra Petch for titles, JetBrains Mono for code, and Kiln Icons for symbols and emoji.
use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const INTER: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../fonts/Inter-Medium.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono.ttf");
const CHAKRA_PETCH: &[u8] = include_bytes!("../fonts/ChakraPetch-Regular.ttf");
const CHAKRA_PETCH_SEMIBOLD: &[u8] = include_bytes!("../fonts/ChakraPetch-SemiBold.ttf");
const KILN_ICONS: &[u8] = include_bytes!("../fonts/KilnIcons.ttf");

/// Buttons and headings: a little heavier than text.
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Titles of screens.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

/// The word KILN beside its mark.
pub fn logo() -> FontFamily {
    FontFamily::Name("logo".into())
}

/// Loads the fonts. `ligatures` joins letters such as `=>` in code into one sign, which some people switch off.
pub fn load(ctx: &Context, ligatures: bool) {
    ctx.set_fonts(definitions(ligatures));
}

/// Every font, and the order in which each family looks for a letter.
fn definitions(ligatures: bool) -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let plain = |font: &'static [u8]| if ligatures { FontData::from_static(font) } else { FontData::from_owned(without_ligatures(font)) };
    for (name, data) in [
        ("inter", plain(INTER)),
        ("inter medium", plain(INTER_MEDIUM)),
        ("mono", plain(JETBRAINS_MONO)),
        ("petch", FontData::from_static(CHAKRA_PETCH)),
        ("petch semibold", FontData::from_static(CHAKRA_PETCH_SEMIBOLD)),
        ("icons", FontData::from_static(KILN_ICONS)),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(data));
    }
    // The symbols come first, so that one symbol looks the same in every family.
    for (family, names) in [
        (FontFamily::Proportional, &["icons", "inter", "mono"][..]),
        (medium(), &["icons", "inter medium", "inter", "mono"]),
        (display(), &["icons", "petch", "inter", "mono"]),
        (logo(), &["icons", "petch semibold", "inter", "mono"]),
        (FontFamily::Monospace, &["icons", "mono", "inter"]),
    ] {
        fonts.families.insert(family, names.iter().map(|name| name.to_string()).collect());
    }
    fonts
}

/// The font without its list of ligatures (its GSUB table): renamed, so that nothing finds it.
fn without_ligatures(font: &[u8]) -> Vec<u8> {
    let mut font = font.to_vec();
    let tables = font.get(4..6).map_or(0, |count| u16::from_be_bytes([count[0], count[1]]) as usize);
    for start in (0..tables).map(|table| 12 + table * 16) {
        if font.get(start..start + 4) == Some(b"GSUB") {
            font[start + 3] = b'A';
        }
    }
    font
}
