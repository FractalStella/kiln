//! The 47 tiles that ground needs to meet itself on any mix of sides and corners ("blob"), in the order the Tiles module
//! and its Blob 47 template have them.
use std::sync::OnceLock;

/// The tiles in a picture of all of them: so many beside each other and below. The last place is empty.
pub const ACROSS: u32 = 8;
pub const DOWN: u32 = 6;

// Which neighbours a tile has, clockwise from the one above.
const N: u8 = 1;
const NE: u8 = 2;
const E: u8 = 4;
const SE: u8 = 8;
const S: u8 = 16;
const SW: u8 = 32;
const W: u8 = 64;
const NW: u8 = 128;

/// The neighbours of each tile. One at a corner counts only when both sides beside it are there.
pub fn masks() -> &'static [u8] {
    static MASKS: OnceLock<Vec<u8>> = OnceLock::new();
    MASKS.get_or_init(|| {
        let whole =
            |m: &u8| [(NE, N | E), (SE, S | E), (SW, S | W), (NW, N | W)].iter().all(|(c, sides)| m & c == 0 || m & sides == *sides);
        (0..=u8::MAX).filter(whole).collect()
    })
}

/// Square tiles of one size, RGBA. The edge is that of ground which ends above it, the corner of ground which ends above
/// and to the left.
pub struct Parts<'a> {
    pub middle: &'a [u8],
    pub edge: &'a [u8],
    pub corner: Option<&'a [u8]>,
}

/// All 47 tiles, each `side` pixels large, in rows of `ACROSS`. The other edges and corners are the given ones turned over;
/// a corner that is not given, and the one where ground goes round a gap, are where two edges meet.
pub fn draw(parts: &Parts, side: usize) -> Vec<u8> {
    let wide = side * ACROSS as usize;
    let mut out = vec![0u8; wide * side * DOWN as usize * 4];
    for (n, m) in masks().iter().enumerate() {
        let (left, top) = (n % ACROSS as usize * side, n / ACROSS as usize * side);
        for y in 0..side {
            for x in 0..side {
                let (from, sx, sy) = pick(parts, side, *m, x, y);
                let (to, i) = (((top + y) * wide + left + x) * 4, (sy * side + sx) * 4);
                out[to..to + 4].copy_from_slice(&from[i..i + 4]);
            }
        }
    }
    out
}

/// The part and the pixel of it that a tile with the neighbours `m` has at `x`, `y`.
fn pick<'a>(parts: &Parts<'a>, side: usize, m: u8, x: usize, y: usize) -> (&'a [u8], usize, usize) {
    let (right, low) = (x * 2 >= side, y * 2 >= side);
    // How far from the nearest upright and level side.
    let (u, v) = (if right { side - 1 - x } else { x }, if low { side - 1 - y } else { y });
    let beside = m & if right { E } else { W } != 0;
    let above = m & if low { S } else { N } != 0;
    let corner = m & match (right, low) {
        (true, false) => NE,
        (true, true) => SE,
        (false, true) => SW,
        (false, false) => NW,
    } != 0;
    let level = (parts.edge, x, v);
    let upright = (parts.edge, y, u);
    match (beside, above, parts.corner) {
        (true, true, _) if corner => (parts.middle, x, y),
        // Round a gap the farther side counts, at an outer corner the nearer one.
        (true, true, _) => {
            if u > v {
                upright
            } else {
                level
            }
        }
        (true, false, _) => level,
        (false, true, _) => upright,
        (false, false, Some(c)) => (c, u, v),
        (false, false, None) => {
            if u < v {
                upright
            } else {
                level
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/blob_tiles/tests.rs"]
mod tests;
