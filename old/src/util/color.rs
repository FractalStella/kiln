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

/// 0 to 1 as the nearest 8-bit code (`as` keeps it in range). Not `round`, which calls a function on processors as old as
/// Kiln supports: far too slow for every pixel of a big stamp.
pub fn to_byte(v: f32) -> u8 {
    (v * 255.0 + 0.5) as u8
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
            BlendSpace::Gamma => to_byte(v),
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

/// How far apart two colours look, from 0 to about 1: weighted by how the eye sees red, green and blue at that redness.
pub fn apart(a: [u8; 3], b: [u8; 3]) -> f32 {
    let d = |k: usize| (f32::from(a[k]) - f32::from(b[k])) / 255.0;
    let red = (f32::from(a[0]) + f32::from(b[0])) / 510.0;
    let (r, g, b) = (d(0), d(1), d(2));
    (((2.0 + red) * r * r + 4.0 * g * g + (3.0 - red) * b * b) / 9.0).sqrt()
}

/// Colours closer than this are one colour in a list of the main ones: the shades of paper, an edge that is smoothed.
const SAME_COLOUR: f32 = 0.055;

/// The at most `n` main colours of `rgba` that look different, each with the share of the picture it stands for, the
/// largest first.
pub fn main_colours_by_share(rgba: &[u8], n: usize) -> Vec<([u8; 3], f32)> {
    // More than asked for: a large plain area takes several of them, which then become one.
    let mut kept: Vec<[u8; 3]> = vec![];
    for c in main_colours(rgba, n * 4) {
        if kept.iter().all(|k| apart(*k, c) > SAME_COLOUR) {
            kept.push(c);
        }
    }
    let mut counts = vec![0usize; kept.len()];
    let step = ((rgba.len() / 4) / 20000).max(1);
    for p in rgba.chunks_exact(4).step_by(step).filter(|p| p[3] > 8) {
        let c = [p[0], p[1], p[2]];
        if let Some(k) = (0..kept.len()).min_by(|x, y| apart(kept[*x], c).total_cmp(&apart(kept[*y], c))) {
            counts[k] += 1;
        }
    }
    let all = counts.iter().sum::<usize>().max(1) as f32;
    let mut out: Vec<([u8; 3], f32)> = kept.into_iter().zip(counts).filter(|(_, k)| *k > 0).map(|(c, k)| (c, k as f32 / all)).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.truncate(n);
    out
}

#[cfg(test)]
#[path = "../../tests/unit/util/color/shares.rs"]
mod share_tests;
