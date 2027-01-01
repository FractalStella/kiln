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
