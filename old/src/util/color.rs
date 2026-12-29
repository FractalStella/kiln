// What is left of the colour helpers after the general ones moved to `crates/base/src/colour.rs`. Each goes with its own piece:
// `hex_digits` with the interface, `hex_to_f32` with the 3D engine, `ooxml_hex` with the Office files, `BlendSpace` with
// the painting engine.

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
}
