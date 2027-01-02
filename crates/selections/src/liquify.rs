//! Liquify: a brush that pushes the pixels of a picture about. The picture itself stays: a field says for each pixel where its
//! colour comes from.

use std::sync::Arc;

use kiln_layers::corners::Point;
use kiln_layers::resample::{Rows, straight};
use kiln_layers::{Area, Pixels};
use serde::{Deserialize, Serialize};

/// What the brush does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Does {
    /// Takes the pixels along.
    #[default]
    Push,
    /// Turns them round its middle, clockwise.
    Twirl,
    /// Pulls them to its middle.
    Pinch,
    /// Pushes them away from it.
    Bloat,
    /// Brings them back to where they were.
    Restore,
}

/// How much a pixel at the middle of the brush is turned, in radians, and how much nearer or farther it goes, by a dab with all
/// its strength.
const TURN: f32 = 0.15;
const PULL: f32 = 0.08;
/// The part of the way back that such a dab of Restore goes.
const BACK: f32 = 0.5;
/// How many rows of a field are kept together.
const BAND: usize = 64;

/// For each pixel of a picture, how far from it its colour comes from. A copy shares what neither changes, so undo can keep one
/// for each stroke.
#[derive(Clone, Debug)]
pub struct Field {
    size: [i32; 2],
    bands: Vec<Arc<Vec<Point>>>,
}

impl PartialEq for Field {
    fn eq(&self, other: &Field) -> bool {
        // Most bands are shared, and those need no look at every pixel.
        let mut bands = self.bands.iter().zip(&other.bands);
        self.size == other.size && bands.all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

/// A stamp of the brush.
#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub does: Does,
    /// In the picture.
    pub at: Point,
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// How far the brush came since the last one. Only for Push.
    pub push: Point,
    /// Twirl turns the other way, and Pinch and Bloat are each other.
    pub reverse: bool,
}

/// How much of a dab there is so far from its middle: all in the middle, and nothing at its edge.
fn falloff(far: f32, radius: f32) -> f32 {
    if radius <= 0.0 || far >= radius {
        return 0.0;
    }
    let part = 1.0 - (far / radius).powi(2);
    part * part
}

impl Field {
    /// For a picture of this size, with every pixel where it was.
    pub fn new(size: [u32; 2]) -> Field {
        let [w, h] = size.map(|side| side.max(1) as usize);
        let bands = (0..h.div_ceil(BAND)).map(|band| Arc::new(vec![[0.0; 2]; w * BAND.min(h - band * BAND)])).collect();
        Field { size: [w as i32, h as i32], bands }
    }

    fn place(&self, [x, y]: [i32; 2]) -> (usize, usize) {
        (y as usize / BAND, y as usize % BAND * self.size[0] as usize + x as usize)
    }

    /// Past the edge, that of the nearest pixel.
    fn at(&self, at: [i32; 2]) -> Point {
        let (band, place) = self.place([0, 1].map(|n| at[n].clamp(0, self.size[n] - 1)));
        self.bands[band][place]
    }

    fn set(&mut self, at: [i32; 2], off: Point) {
        let (band, place) = self.place(at);
        Arc::make_mut(&mut self.bands[band])[place] = off;
    }

    /// At a point between pixels.
    fn sample(&self, at: Point) -> Point {
        let [u, v] = at.map(|v| v - 0.5);
        let [x, y] = [u.floor() as i32, v.floor() as i32];
        let (right, low) = (u - x as f32, v - y as f32);
        let corners = [self.at([x, y]), self.at([x + 1, y]), self.at([x, y + 1]), self.at([x + 1, y + 1])];
        [0, 1].map(|n| {
            let [a, b, c, d] = corners.map(|corner| corner[n]);
            (a * (1.0 - right) + b * right) * (1.0 - low) + (c * (1.0 - right) + d * right) * low
        })
    }

    /// The field of the picture when that is mirrored: left to right, or top to bottom.
    pub fn flipped(&self, left_right: bool) -> Field {
        let [w, h] = self.size;
        let mut out = Field::new(self.size.map(|side| side as u32));
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
            let [across, down] = self.at([x, y]);
            match left_right {
                true => out.set([w - 1 - x, y], [-across, down]),
                false => out.set([x, h - 1 - y], [across, -down]),
            }
        }
        out
    }

    /// Stamps the brush. Gives the part of the picture that it changed, which is empty when it did nothing.
    pub fn dab(&mut self, dab: &Dab) -> Area {
        let Dab { at: [cx, cy], radius, strength, push, .. } = *dab;
        let is_still = dab.does == Does::Push && push[0].abs() + push[1].abs() < 1e-4;
        if radius < 0.5 || strength <= 0.0 || is_still {
            return Area::default();
        }
        let [left, top] = [cx, cy].map(|v| (v - radius).floor() as i32);
        let [right, bottom] = [cx, cy].map(|v| (v + radius).ceil() as i32);
        let area = Area::new(left, top, right - left, bottom - top).meet(&Area::new(0, 0, self.size[0], self.size[1]));
        // It reads what was there before it.
        let old = self.clone();
        let does = match (dab.does, dab.reverse) {
            (Does::Pinch, true) => Does::Bloat,
            (Does::Bloat, true) => Does::Pinch,
            (does, _) => does,
        };
        let spin = if dab.reverse { -TURN } else { TURN } * strength;
        let mut changed = Area::default();
        for (x, y) in (area.y..area.end()[1]).flat_map(|y| (area.x..area.end()[0]).map(move |x| (x, y))) {
            let [px, py] = [x as f32 + 0.5, y as f32 + 0.5];
            let (across, down) = (px - cx, py - cy);
            let much = falloff((across * across + down * down).sqrt(), radius);
            if much <= 0.0 {
                continue;
            }
            let scaled = |by: f32| [cx + across * by, cy + down * by];
            let from = match does {
                Does::Restore => {
                    let keep = 1.0 - (strength * much * BACK).min(1.0);
                    let was = old.at([x, y]);
                    if was != [0.0; 2] {
                        changed = area;
                        self.set([x, y], was.map(|v| v * keep));
                    }
                    continue;
                }
                Does::Push => [px - push[0] * strength * much, py - push[1] * strength * much],
                Does::Twirl => {
                    let (sin, cos) = (spin * much).sin_cos();
                    [cx + across * cos - down * sin, cy + across * sin + down * cos]
                }
                Does::Pinch => scaled(1.0 + PULL * strength * much),
                Does::Bloat => scaled(1.0 - PULL * strength * much),
            };
            changed = area;
            let there = old.sample(from);
            self.set([x, y], [there[0] + from[0] - px, there[1] + from[1] - py]);
        }
        changed
    }

    /// Draws a part of the picture again, as it is through the field.
    pub fn draw(&self, picture: &Rows, smooth: bool, area: Area, out: &mut Pixels) {
        out.change(area, |part, square| {
            for ([x, y], row) in part.rows() {
                for (pixel, x) in square[row].iter_mut().zip(x..) {
                    let [across, down] = self.at([x, y]);
                    let sample = picture.sample(x as f32 + 0.5 + across, y as f32 + 0.5 + down, smooth);
                    *pixel = straight(sample, sample[3]);
                }
            }
        });
        out.tidy(area);
    }

    /// All of the picture through the field.
    pub fn through(&self, picture: &Pixels, smooth: bool) -> Pixels {
        let mut out = Pixels::new(picture.size());
        self.draw(&Rows::new(picture), smooth, out.area(), &mut out);
        out
    }
}
