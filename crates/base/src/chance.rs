//! Numbers that look like chance and are the same on every computer, and the ordered ones of a dither pattern.

/// Mixes a number, such as a seed or a place, into one that looks like chance. The numbers in it are from a published search
/// for the ones that mix best (Chris Wellons' hash-prospector, public domain).
pub fn scatter(mut number: u32) -> u32 {
    number = (number ^ (number >> 16)).wrapping_mul(0x7feb_352d);
    number = (number ^ (number >> 15)).wrapping_mul(0x846c_a68b);
    number ^ (number >> 16)
}

/// A number from 0 to 1 for a place, as by chance. Places beside each other have nothing in common.
pub fn speck(x: i32, y: i32, seed: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae35);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2c1b_3c6d);
    v ^= v >> 13;
    (v >> 8) as f32 / 16_777_216.0
}

/// The smooth change between the [`speck`]s at whole places. It repeats after `repeat` of them.
fn hills(x: f32, y: f32, repeat: i32, seed: u32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let [across, down] = [x - left, y - top].map(|t| t * t * (3.0 - 2.0 * t));
    let at = |i: i32, j: i32| speck((left as i32 + i).rem_euclid(repeat), (top as i32 + j).rem_euclid(repeat), seed);
    let row = |j: i32| at(0, j) + (at(1, j) - at(0, j)) * across;
    row(0) + (row(1) - row(0)) * down
}

/// Soft noise from 0 to 1, like clouds. It is `layers` noises over each other, each half as large and half as strong as the
/// one before, and it repeats after `repeat` (1 or more).
pub fn clouds(x: f32, y: f32, repeat: i32, seed: u32, layers: u32) -> f32 {
    let (mut sum, mut all, mut strength, mut scale) = (0.0, 0.0, 1.0, 1.0);
    for layer in 0..layers {
        sum += hills(x * scale, y * scale, (repeat as f32 * scale) as i32, seed + layer) * strength;
        all += strength;
        strength *= 0.5;
        scale *= 2.0;
    }
    if all > 0.0 { sum / all } else { 0.0 }
}

/// Where the steps of an ordered dither are at a pixel, from 0 to 1: the well-known pattern of Bayer, which repeats after 4
/// pixels.
pub fn ordered(x: i32, y: i32) -> f32 {
    const ORDER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    (f32::from(ORDER[(y & 3) as usize][(x & 3) as usize]) + 0.5) / 16.0
}
