//! The 47 tiles that ground needs to meet itself on any mix of sides and corners ("blob"): one for each way its neighbours
//! can be, in the order of their [`masks`].

use std::sync::OnceLock;

use crate::picture::{Picture, Pixel};

/// The tiles in a picture of all of them: so many beside each other, and so many rows. The last place is empty.
pub const ACROSS: u32 = 8;
pub const DOWN: u32 = 6;
/// The largest a tile may be, so that all of them fit one picture.
const MOST_SIDE: usize = 512;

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

/// Square tiles of one size. The edge is that of ground which ends above it, the corner of ground which ends above and to the
/// left.
struct Parts<'a> {
    middle: &'a [Pixel],
    edge: &'a [Pixel],
    corner: Option<&'a [Pixel]>,
}

/// Draws the 47 tiles of ground in rows of [`ACROSS`], each as large as the middle is wide. The edge is that of ground which ends
/// above it, the corner of ground which ends above and to the left. The other edges and corners are the given ones turned over;
/// a corner that is not given, and the one where ground goes round a gap, are where two edges meet.
pub fn tiles(middle: &Picture, edge: &Picture, corner: Option<&Picture>) -> Picture {
    let side = middle.size[0].min(middle.size[1]).clamp(1, MOST_SIDE);
    let square = |picture: &Picture| -> Vec<Pixel> {
        let from = |x: usize, y: usize| picture.pixels[y * picture.size[1] / side * picture.size[0] + x * picture.size[0] / side];
        (0..side * side).map(|n| from(n % side, n / side)).collect()
    };
    let (middle, edge, corner) = (square(middle), square(edge), corner.map(square));
    let parts = Parts { middle: &middle, edge: &edge, corner: corner.as_deref() };
    let mut out = Picture::clear([side * ACROSS as usize, side * DOWN as usize]);
    for (n, neighbours) in masks().iter().enumerate() {
        let (left, top) = (n % ACROSS as usize * side, n / ACROSS as usize * side);
        for (x, y) in (0..side * side).map(|n| (n % side, n / side)) {
            let (part, from_x, from_y) = pick(&parts, side, *neighbours, x, y);
            out.pixels[(top + y) * side * ACROSS as usize + left + x] = part[from_y * side + from_x];
        }
    }
    out
}

/// The part and the pixel of it that a tile with the neighbours `m` has at `x`, `y`.
fn pick<'a>(parts: &Parts<'a>, side: usize, m: u8, x: usize, y: usize) -> (&'a [Pixel], usize, usize) {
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
