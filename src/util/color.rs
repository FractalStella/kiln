// Colours as plain numbers (no egui); egui conversions are in ui::egui_util.

pub fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The digits of a hex colour, without its '#'.
pub fn hex_digits(text: &str) -> &str {
    text.trim().trim_start_matches('#')
}

/// Reads a hex colour of 3, 6 or 8 digits, the '#' being optional. The opacity is 255 when it has none.
pub fn parse_hex(text: &str) -> Option<[u8; 4]> {
    let digits = hex_digits(text);
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let at = |i: usize, n: usize| u8::from_str_radix(digits.get(i..i + n)?, 16).ok();
    match digits.len() {
        // One digit stands for two of it.
        3 => Some([at(0, 1)? * 17, at(1, 1)? * 17, at(2, 1)? * 17, 255]),
        6 => Some([at(0, 2)?, at(2, 2)?, at(4, 2)?, 255]),
        8 => Some([at(0, 2)?, at(2, 2)?, at(4, 2)?, at(6, 2)?]),
        _ => None,
    }
}

/// `parse_hex` without the opacity.
pub fn parse_rgb(text: &str) -> Option<[u8; 3]> {
    parse_hex(text).map(|[r, g, b, _]| [r, g, b])
}

pub fn hex_to_f32(h: u32) -> [f32; 3] {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}

// Office files (Word, PowerPoint) write colours as six upper-case hex digits with no '#'.
pub fn ooxml_hex(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// How bright an encoded colour (0..1) looks, 0 to 1 (Rec. 601 weights).
pub fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// The sRGB transfer function: an encoded value (0..1) to linear light.
pub fn srgb_to_linear(v: f32) -> f32 {
    if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 }
}

/// The sRGB transfer function backwards: linear light (0..1) to an encoded value.
pub fn linear_to_srgb(v: f32) -> f32 {
    if v > 0.003_130_8 { 1.055 * v.powf(1.0 / 2.4) - 0.055 } else { v * 12.92 }
}

/// The numbers colours are mixed in when one paints over another (card 238). Pixels stay stored sRGB-encoded in 8
/// bits either way; only the blending maths changes. `Linear` mixes light (Photoshop's "Blend RGB Colors Using Gamma
/// 1.0"), so saturated colours blend without going dark; `Gamma` mixes the encoded numbers, as older files did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BlendSpace {
    #[default]
    Linear,
    Gamma,
}

/// Every 8-bit sRGB code as linear light.
fn decode_table() -> &'static [f32; 256] {
    static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0)))
}
/// Linear light in ENCODE_STEPS + 1 steps, each as its nearest 8-bit sRGB code. Fine enough that the darkest codes
/// (where linear values crowd together) still round to the right one, so shadows keep every step and do not band.
const ENCODE_STEPS: usize = 65535;
fn encode_table() -> &'static [u8] {
    static T: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    T.get_or_init(|| (0..=ENCODE_STEPS).map(|i| (linear_to_srgb(i as f32 / ENCODE_STEPS as f32) * 255.0).round() as u8).collect())
}

impl BlendSpace {
    /// The name kept in saved files.
    pub fn key(self) -> &'static str {
        match self {
            BlendSpace::Linear => "linear",
            BlendSpace::Gamma => "gamma",
        }
    }
    pub fn from_key(k: &str) -> Option<BlendSpace> {
        match k {
            "linear" => Some(BlendSpace::Linear),
            "gamma" => Some(BlendSpace::Gamma),
            _ => None,
        }
    }
    /// A stored 8-bit channel as the 0..1 working value blending uses.
    pub fn decode(self, v: u8) -> f32 {
        match self {
            BlendSpace::Linear => decode_table()[v as usize],
            BlendSpace::Gamma => v as f32 / 255.0,
        }
    }
    /// A working value back to a stored 8-bit channel.
    pub fn encode(self, v: f32) -> u8 {
        match self {
            BlendSpace::Linear => encode_table()[(v.clamp(0.0, 1.0) * ENCODE_STEPS as f32 + 0.5) as usize],
            BlendSpace::Gamma => (v * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }
    /// An sRGB-encoded 0..1 value (a brush colour) as a working value. Runs for every channel of every stamped
    /// pixel, so it reads the 8-bit table between two codes instead of calling powf; the curve is smooth enough that
    /// the error stays far below one stored step.
    pub fn decode_f(self, v: f32) -> f32 {
        match self {
            BlendSpace::Linear => {
                let x = v.clamp(0.0, 1.0) * 255.0;
                let i = (x as usize).min(254);
                let t = decode_table();
                t[i] + (t[i + 1] - t[i]) * (x - i as f32)
            }
            BlendSpace::Gamma => v,
        }
    }
    /// A working value back to an sRGB-encoded 0..1 value, kept at full precision.
    pub fn encode_f(self, v: f32) -> f32 {
        match self {
            BlendSpace::Linear => linear_to_srgb(v.clamp(0.0, 1.0)),
            BlendSpace::Gamma => v,
        }
    }
}
