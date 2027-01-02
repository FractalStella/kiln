// What is left of the colour helpers after the general ones moved to `crates/base/src/colour.rs`. Each goes with its own piece:
// `hex_digits` with the interface, `hex_to_f32` with the 3D engine, and `ooxml_hex` with the Office files.

/// The digits of a hex colour, without its '#'.
pub fn hex_digits(text: &str) -> &str {
    text.trim().trim_start_matches('#')
}

pub fn hex_to_f32(h: u32) -> [f32; 3] {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}

// Office files (Word, PowerPoint) write colours as six upper-case hex digits with no '#'.
pub fn ooxml_hex(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
