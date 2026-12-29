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

/// The grey that looks as light as an sRGB colour: its value, as painters mean it. Luminance is added up in linear light
/// (Rec. 709 weights), so this grey has the colour's CIELAB lightness. `luma` and taking the saturation away do not: they
/// make pure red and blue far darker or lighter than they look.
pub fn value_of([r, g, b]: [u8; 3]) -> u8 {
    let table = decode_table();
    let lit = 0.2126 * table[r as usize] + 0.7152 * table[g as usize] + 0.0722 * table[b as usize];
    BlendSpace::Linear.encode(lit)
}

/// The average colour of RGBA pixels, 0 to 1, from at most a few thousand of them. White when there are none.
pub fn average(rgba: &[u8]) -> [f32; 3] {
    const SAMPLES: usize = 4096;
    let pixels = rgba.len() / 4;
    if pixels == 0 {
        return [1.0; 3];
    }
    let (mut sum, mut taken) = ([0f32; 3], 0f32);
    for pixel in rgba.chunks_exact(4).step_by((pixels / SAMPLES).max(1)) {
        for (total, channel) in sum.iter_mut().zip(pixel) {
            *total += f32::from(*channel);
        }
        taken += 1.0;
    }
    sum.map(|total| total / taken / 255.0)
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
    /// A working value back to an sRGB-encoded 0..1 value, kept at full precision.
    pub fn encode_f(self, v: f32) -> f32 {
        match self {
            BlendSpace::Linear => linear_to_srgb(v.clamp(0.0, 1.0)),
            BlendSpace::Gamma => v,
        }
    }
}

/// The `n` colours the see-through or solid pixels of `rgba` are mostly made of (median cut over a sample of them).
pub fn main_colours(rgba: &[u8], n: usize) -> Vec<[u8; 3]> {
    let step = ((rgba.len() / 4) / 20000).max(1);
    let mut px: Vec<[u8; 3]> = vec![];
    for i in (0..rgba.len() / 4).step_by(step) {
        let p = &rgba[i * 4..i * 4 + 4];
        if p[3] > 8 {
            px.push([p[0], p[1], p[2]]);
        }
    }
    if px.is_empty() {
        return vec![];
    }
    let mut boxes = vec![px];
    while boxes.len() < n {
        let Some((bi, _)) = boxes.iter().enumerate().filter(|(_, b)| b.len() > 1).max_by_key(|(_, b)| b.len()) else { break };
        let mut b = boxes.swap_remove(bi);
        let (mut ch, mut rg) = (0, -1i32);
        for c in 0..3 {
            let lo = b.iter().map(|p| p[c]).min().unwrap() as i32;
            let hi = b.iter().map(|p| p[c]).max().unwrap() as i32;
            if hi - lo > rg {
                rg = hi - lo;
                ch = c;
            }
        }
        if rg <= 0 {
            boxes.push(vec![b[0]]);
            continue;
        }
        b.sort_unstable_by_key(|p| p[ch]);
        let mid = b.len() / 2;
        let hi = b.split_off(mid);
        boxes.push(b);
        boxes.push(hi);
    }
    boxes
        .iter()
        .map(|b| {
            let mut s = [0u64; 3];
            for p in b {
                for c in 0..3 {
                    s[c] += p[c] as u64;
                }
            }
            [(s[0] / b.len() as u64) as u8, (s[1] / b.len() as u64) as u8, (s[2] / b.len() as u64) as u8]
        })
        .collect()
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
