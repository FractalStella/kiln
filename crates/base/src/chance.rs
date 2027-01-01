//! Numbers that look like chance and are the same on every computer.

/// Mixes a number, such as a seed or a place, into one that looks like chance. The numbers in it are from a published search
/// for the ones that mix best (Chris Wellons' hash-prospector, public domain).
pub fn scatter(mut number: u32) -> u32 {
    number = (number ^ (number >> 16)).wrapping_mul(0x7feb_352d);
    number = (number ^ (number >> 15)).wrapping_mul(0x846c_a68b);
    number ^ (number >> 16)
}
