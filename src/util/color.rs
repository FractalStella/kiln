// Colours as plain numbers (no egui); egui conversions are in ui::egui_util.

pub fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn hex_to_f32(h: u32) -> [f32; 3] {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}

// Office files (Word, PowerPoint) write colours as six upper-case hex digits with no '#'.
pub fn ooxml_hex(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// The sRGB transfer function: an encoded value (0..1) to linear light.
pub fn srgb_to_linear(v: f32) -> f32 {
    if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 }
}

/// The sRGB transfer function backwards: linear light (0..1) to an encoded value.
pub fn linear_to_srgb(v: f32) -> f32 {
    if v > 0.003_130_8 { 1.055 * v.powf(1.0 / 2.4) - 0.055 } else { v * 12.92 }
}
