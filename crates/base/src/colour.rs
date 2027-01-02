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
/// colours differ most, and repeat. Each group gives its average colour. A colour that covers much of the picture can be in
/// several groups, and then comes several times. Pictures made with older versions of Kiln count on exactly these colours.
pub fn main_colours(rgba: &[u8], most: usize) -> Vec<[u8; 3]> {
    /// Looking at more pixels than about these changes nothing that can be seen.
    const LOOKED_AT: usize = 20_000;
    let pixels = rgba.as_chunks::<4>().0;
    let seen = pixels.iter().step_by((pixels.len() / LOOKED_AT).max(1)).filter(|pixel| pixel[3] > 8);
    let seen: Vec<[u8; 3]> = seen.map(|[r, g, b, _]| [*r, *g, *b]).collect();
    if seen.is_empty() || most == 0 {
        return vec![];
    }
    let mut groups = vec![seen];
    while groups.len() < most {
        let Some(biggest) = (0..groups.len()).filter(|n| groups[*n].len() > 1).max_by_key(|n| groups[*n].len()) else { break };
        let mut low = groups.swap_remove(biggest);
        let (channel, spread) = widest_channel(&low);
        if spread == 0 {
            // All the same: nothing to cut, now or later.
            low.truncate(1);
            groups.push(low);
            continue;
        }
        low.sort_unstable_by_key(|colour| colour[channel]);
        let high = low.split_off(low.len() / 2);
        groups.extend([low, high]);
    }
    groups.iter().map(|group| mean(group)).collect()
}

/// How far two colours are apart, squared. To find the nearest one among few, where all that counts is which.
pub fn apart(a: [u8; 3], b: [u8; 3]) -> u32 {
    a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b)).pow(2)).sum()
}

/// How far two colours are apart as the eye sees it, from 0 to 1. Two that look alike are near each other.
pub fn eye_apart(a: [u8; 3], b: [u8; 3]) -> f32 {
    let far = |n: usize| (f32::from(a[n]) - f32::from(b[n])) / 255.0;
    let red = (f32::from(a[0]) + f32::from(b[0])) / 510.0;
    let (r, g, b) = (far(0), far(1), far(2));
    (((2.0 + red) * r * r + 4.0 * g * g + (3.0 - red) * b * b) / 9.0).sqrt()
}

/// Finds the main colours of a picture (RGBA bytes) that look different, `most` at most, each with the part of the picture that
/// it stands for, the largest first.
pub fn main_shares(rgba: &[u8], most: usize) -> Vec<([u8; 3], f32)> {
    /// Nearer than this, two are one: the shades of paper, or an edge that is smoothed.
    const SAME: f32 = 0.055;
    /// Counting more pixels than about these changes nothing that can be seen.
    const LOOKED_AT: usize = 20_000;
    let mut kept: Vec<[u8; 3]> = vec![];
    // More than asked for, as a large plain area takes several of them, which then become one.
    for colour in main_colours(rgba, most * 4) {
        if kept.iter().all(|other| eye_apart(*other, colour) > SAME) {
            kept.push(colour);
        }
    }
    let mut counts = vec![0_usize; kept.len()];
    let pixels = rgba.as_chunks::<4>().0;
    for [r, g, b, _] in pixels.iter().step_by((pixels.len() / LOOKED_AT).max(1)).filter(|pixel| pixel[3] > 8) {
        let far = |n: &usize| eye_apart(kept[*n], [*r, *g, *b]);
        if let Some(nearest) = (0..kept.len()).min_by(|a, b| far(a).total_cmp(&far(b))) {
            counts[nearest] += 1;
        }
    }
    let all = counts.iter().sum::<usize>().max(1) as f32;
    let shares = kept.into_iter().zip(counts).filter(|(_, count)| *count > 0);
    let mut shares: Vec<_> = shares.map(|(colour, count)| (colour, count as f32 / all)).collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    shares.truncate(most);
    shares
}

/// Picks about `most` pixels spread evenly over a picture (RGBA bytes); all of them when it is small.
fn sample(rgba: &[u8], most: usize) -> impl Iterator<Item = [u8; 4]> {
    let pixels = rgba.as_chunks::<4>().0;
    pixels.iter().step_by(pixels.len().div_ceil(most).max(1)).copied()
}

/// Finds the channel (0 red, 1 green, 2 blue) where some colours differ most, the first of them when several do, and by how
/// much.
fn widest_channel(colours: &[[u8; 3]]) -> (usize, u8) {
    let spread = |channel: usize| {
        let values = colours.iter().map(|c| c[channel]);
        values.clone().max().unwrap_or(0) - values.min().unwrap_or(0)
    };
    (0..3).rev().map(|channel| (channel, spread(channel))).max_by_key(|(_, spread)| *spread).unwrap_or((0, 0))
}

/// Gives the average of some colours, rounded down; there must be at least one.
fn mean(colours: &[[u8; 3]]) -> [u8; 3] {
    std::array::from_fn(|channel| (colours.iter().map(|c| u64::from(c[channel])).sum::<u64>() / colours.len() as u64) as u8)
}
