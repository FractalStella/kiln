//! Colours as plain numbers. A stored colour is what files and screens use: red, green and blue, 0 to 255 or 0 to 1.

/// Writes a colour as text: red is "#ff0000".
pub fn rgb_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The same with the opacity, which is left out of a solid colour: half-clear red is "#ff000080".
pub fn rgba_hex([r, g, b, a]: [u8; 4]) -> String {
    let solid = rgb_hex([r, g, b]);
    if a == 255 { solid } else { format!("{solid}{a:02x}") }
}

/// Reads a colour with its opacity from text: "#f80", "#ff8800" or "#ff880080", with or without the "#". None when it is
/// not a colour. Without an opacity it is solid (255).
pub fn parse_hex(text: &str) -> Option<[u8; 4]> {
    let digits = text.trim().trim_start_matches('#');
    // `from_str_radix` alone would take a sign as a digit ("+f").
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let at = |i: usize, n: usize| u8::from_str_radix(digits.get(i..i + n)?, 16).ok();
    match digits.len() {
        // One digit stands for two of it: "f80" is "ff8800".
        3 => Some([at(0, 1)? * 17, at(1, 1)? * 17, at(2, 1)? * 17, 255]),
        6 => Some([at(0, 2)?, at(2, 2)?, at(4, 2)?, 255]),
        8 => Some([at(0, 2)?, at(2, 2)?, at(4, 2)?, at(6, 2)?]),
        _ => None,
    }
}

/// Reads a colour from text like `parse_hex`, and leaves out the opacity.
pub fn parse_rgb(text: &str) -> Option<[u8; 3]> {
    parse_hex(text).map(|[r, g, b, _]| [r, g, b])
}

/// Turns a stored value (0 to 1) into real light. Screens store dark tones in finer steps, so half of 1 is only a fifth
/// of the light. Sums that mix or light colours need real light. This is the sRGB standard.
pub fn srgb_to_linear(v: f32) -> f32 {
    if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 }
}

/// Turns real light (0 to 1) back into a stored value: the reverse of `srgb_to_linear`.
pub fn linear_to_srgb(v: f32) -> f32 {
    if v > 0.003_130_8 { 1.055 * v.powf(1.0 / 2.4) - 0.055 } else { v * 12.92 }
}

/// Tells how bright a stored colour looks, 0 (black) to 1 (white). Green counts most and blue least, as for the eye.
pub fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// Tells how bright a colour is when its values are real light (from `srgb_to_linear`), 0 (black) to 1 (white).
pub fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Finds the average colour of a picture (RGBA bytes), each value 0 to 1. It looks at a few thousand pixels at most and
/// ignores opacity. White when there are no pixels.
pub fn average_colour(rgba: &[u8]) -> [f32; 3] {
    let mut sum = [0.0; 3];
    let mut taken = 0.0;
    for pixel in sample(rgba, 4096) {
        for (total, value) in sum.iter_mut().zip(pixel) {
            *total += f32::from(value);
        }
        taken += 1.0;
    }
    if taken == 0.0 { [1.0; 3] } else { sum.map(|total| total / taken / 255.0) }
}

/// Finds the main colours of a picture (RGBA bytes), `most` at most. Pixels that are almost invisible do not count.
/// This is the "median cut" method: put all pixels in one group, cut the biggest group in two along the channel where its
/// colours differ most, and repeat. Each group gives its average colour.
pub fn main_colours(rgba: &[u8], most: usize) -> Vec<[u8; 3]> {
    let pixels: Vec<[u8; 3]> = sample(rgba, 20_000).filter(|p| p[3] > 8).map(|[r, g, b, _]| [r, g, b]).collect();
    if pixels.is_empty() || most == 0 {
        return vec![];
    }
    let mut groups = vec![pixels];
    while groups.len() < most {
        let Some(biggest) = (0..groups.len()).filter(|&i| widest_channel(&groups[i]).1 > 0).max_by_key(|&i| groups[i].len()) else {
            break;
        };
        let mut low = groups.swap_remove(biggest);
        let channel = widest_channel(&low).0;
        low.sort_unstable_by_key(|p| p[channel]);
        // Cut as near the middle as possible, but never between two equal values: one colour must not end up in both groups.
        let half = low.len() / 2;
        let middle = low[half][channel];
        let around = [low.partition_point(|p| p[channel] < middle), low.partition_point(|p| p[channel] <= middle)];
        let cuts = around.into_iter().filter(|&cut| cut > 0 && cut < low.len());
        let Some(cut) = cuts.min_by_key(|cut| cut.abs_diff(half)) else { break };
        let high = low.split_off(cut);
        groups.extend([low, high]);
    }
    groups.iter().map(|group| mean(group)).collect()
}

/// Picks about `most` pixels spread evenly over a picture (RGBA bytes); all of them when it is small.
fn sample(rgba: &[u8], most: usize) -> impl Iterator<Item = [u8; 4]> {
    let pixels = rgba.as_chunks::<4>().0;
    pixels.iter().step_by(pixels.len().div_ceil(most).max(1)).copied()
}

/// Finds the channel (0 red, 1 green, 2 blue) where some colours differ most, and by how much.
fn widest_channel(colours: &[[u8; 3]]) -> (usize, u8) {
    let spread = |channel: usize| {
        let values = colours.iter().map(|c| c[channel]);
        values.clone().max().unwrap_or(0) - values.min().unwrap_or(0)
    };
    (0..3).map(|channel| (channel, spread(channel))).max_by_key(|(_, spread)| *spread).unwrap_or((0, 0))
}

/// Gives the average of some colours; there must be at least one.
fn mean(colours: &[[u8; 3]]) -> [u8; 3] {
    let count = colours.len() as u64;
    std::array::from_fn(|channel| ((colours.iter().map(|c| u64::from(c[channel])).sum::<u64>() + count / 2) / count) as u8)
}
