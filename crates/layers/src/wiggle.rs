//! Lines that shake: a layer that looks as if every line was drawn again a few times. Its pixels stay as they were painted.
//! [`PICTURES`] bent copies of it are shown one after another.

use kiln_base::chance::clouds;
use kiln_gpu::Bend;

use crate::pixels::{Pixel, Pixels, Square};

/// How many bent copies follow each other. Two only jump back and forth, and more hardly look different.
pub const PICTURES: u8 = 3;
/// How long each one shows, in milliseconds: about 12 in a second, like animation drawn by hand.
pub const PICTURE_MS: u32 = 80;
/// How many points of the grid are along one wave: enough to look round.
const POINTS: f32 = 3.0;
/// The most cells of the grid along the longer side of the canvas.
const MOST_CELLS: f32 = 128.0;
/// The farthest a point moves, as a part of the wave. Any more and the picture would fold over itself.
const FOLD: f32 = 1.0 / 3.0;

/// How a layer shakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Wiggle {
    /// How far the lines move, in pixels, at most [`Wiggle::MOST`].
    pub amount: u32,
    /// How long one wave along a line is, in pixels, one of [`Wiggle::SIZES`]: short shivers, long sways.
    pub size: u32,
}

impl Default for Wiggle {
    fn default() -> Wiggle {
        Wiggle { amount: 3, size: 24 }
    }
}

impl Wiggle {
    pub const MOST: u32 = 40;
    pub const SIZES: std::ops::RangeInclusive<u32> = 8..=200;

    /// How far past the paint it can show, in pixels.
    pub fn reach(self) -> i32 {
        self.amount as i32 + 1
    }

    /// Copy number `picture` on a canvas of this size. Its edges stay where they are, or a filled layer would leave them.
    /// Not `smooth`, no colours are mixed.
    pub(crate) fn bend(self, size: [u32; 2], picture: u8, smooth: bool) -> Bend {
        let [w, h] = size.map(|v| v.max(1) as f32);
        let wave = self.size.max(1) as f32;
        let cell = (wave / POINTS).max(w.max(h) / MOST_CELLS);
        let cells = [w, h].map(|v| (v / cell).ceil() as u32);
        let far = (self.amount as f32).min(wave * FOLD);
        let push = |x: f32, y: f32, seed: u32| (clouds(x / wave, y / wave, i32::MAX, seed, 1) * 2.0 - 1.0) * far;
        let corner = |i: u32, j: u32| {
            let (x, y) = (i as f32 / cells[0] as f32 * w, j as f32 / cells[1] as f32 * h);
            let seed = u32::from(picture) * 2;
            let across = if i == 0 || i == cells[0] { 0.0 } else { push(x, y, seed) };
            let down = if j == 0 || j == cells[1] { 0.0 } else { push(x, y, seed + 1) };
            [x + across, y + down]
        };
        Bend { cells, corners: (0..=cells[1]).flat_map(|j| (0..=cells[0]).map(move |i| corner(i, j))).collect(), smooth }
    }
}

/// How far a bent picture moves at a place.
fn moved(bend: &Bend, size: [u32; 2], at: [f32; 2]) -> [f32; 2] {
    let steps = [0, 1].map(|k| size[k].max(1) as f32 / bend.cells[k] as f32);
    let cell = [0, 1].map(|k| (at[k] / steps[k]).clamp(0.0, bend.cells[k] as f32));
    let first = [0, 1].map(|k| (cell[k] as u32).min(bend.cells[k] - 1));
    let part = [0, 1].map(|k| cell[k] - first[k] as f32);
    let corner = |i: u32, j: u32| {
        let (i, j) = (first[0] + i, first[1] + j);
        let to = bend.corners[(j * (bend.cells[0] + 1) + i) as usize];
        [to[0] - i as f32 * steps[0], to[1] - j as f32 * steps[1]]
    };
    let (top, bottom) = ([corner(0, 0), corner(1, 0)], [corner(0, 1), corner(1, 1)]);
    [0, 1].map(|k| {
        let row = |ends: [[f32; 2]; 2]| ends[0][k] * (1.0 - part[0]) + ends[1][k] * part[0];
        row(top) * (1.0 - part[1]) + row(bottom) * part[1]
    })
}

/// The picture as the graphics card bends it.
pub(crate) fn bent(pixels: &Pixels, bend: &Bend) -> Pixels {
    let size = pixels.size();
    let mut out = Pixels::make(size, pixels.empty(), |part, square: &mut Square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let to = [x as f32 + 0.5, y as f32 + 0.5];
                // What lands here came from about as far as this place moves. Asking again there finds it.
                let near = moved(bend, size, to);
                let back = moved(bend, size, [to[0] - near[0], to[1] - near[1]]);
                *pixel = sample(pixels, [to[0] - back[0], to[1] - back[1]], bend.smooth);
            }
        }
    });
    out.tidy(out.area());
    out
}

/// The colour at a place between pixels: the four around it mixed when `smooth`, else the one it is in. Outside the canvas, its
/// edge goes on, as on the card.
fn sample(pixels: &Pixels, [x, y]: [f32; 2], smooth: bool) -> Pixel {
    let [w, h] = pixels.size().map(|v| v as i32);
    let get = |x: i32, y: i32| pixels.get([x.clamp(0, w - 1), y.clamp(0, h - 1)]);
    if !smooth {
        return get((x + 1e-4).floor() as i32, (y + 1e-4).floor() as i32);
    }
    let (left, top) = ((x - 0.5).floor(), (y - 0.5).floor());
    let (right, down) = (x - 0.5 - left, y - 0.5 - top);
    let around = [(0, 0, (1.0 - right) * (1.0 - down)), (1, 0, right * (1.0 - down)), (0, 1, (1.0 - right) * down), (1, 1, right * down)];
    let mut sum = [0.0; 4];
    for (i, j, share) in around {
        let [r, g, b, a] = get(left as i32 + i, top as i32 + j).map(f32::from);
        // Each colour counts as much as it can be seen.
        sum = [sum[0] + r * a * share, sum[1] + g * a * share, sum[2] + b * a * share, sum[3] + a * share];
    }
    let [r, g, b, a] = sum;
    if a > 0.0 { [r / a, g / a, b / a, a].map(|v| v.round() as u8) } else { [0; 4] }
}
