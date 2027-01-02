//! Pictures read between their pixels: made larger or smaller, and turned.

use rayon::prelude::*;

use crate::area::Area;
use crate::pixels::{Pixel, Pixels};

/// A picture as rows, to read pixels between its pixels.
#[derive(Clone, Debug)]
pub struct Rows {
    pub size: [i32; 2],
    pixels: Vec<Pixel>,
}

impl Rows {
    pub fn new(picture: &Pixels) -> Rows {
        Rows { size: picture.size().map(|side| side as i32), pixels: picture.read(picture.area()) }
    }

    /// A pixel with its colour multiplied by its opacity, as all sums here have it. Clear outside the picture.
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let [w, h] = self.size;
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        let [r, g, b, a] = self.pixels[(y * w + x) as usize].map(f32::from);
        [r * a, g * a, b * a, a]
    }

    /// What is at a point: a mix of the four pixels round it when it is smooth, or else the pixel that it is in.
    pub fn sample(&self, u: f32, v: f32, smooth: bool) -> [f32; 4] {
        if !smooth {
            /// A point on the edge of two pixels is in the second, also when counting made it a little less.
            const EDGE: f32 = 1e-4;
            return self.at((u + EDGE).floor() as i32, (v + EDGE).floor() as i32);
        }
        let (u, v) = (u - 0.5, v - 0.5);
        let (x, y) = (u.floor(), v.floor());
        let (right, low) = (u - x, v - y);
        let mut sum = [0.0; 4];
        let round = [(0, 0, (1.0 - right) * (1.0 - low)), (1, 0, right * (1.0 - low)), (0, 1, (1.0 - right) * low), (1, 1, right * low)];
        for (across, down, much) in round {
            let pixel = self.at(x as i32 + across, y as i32 + down);
            (0..4).for_each(|n| sum[n] += pixel[n] * much);
        }
        sum
    }

    /// The mean of each so many pixels across and down, so that a picture that is drawn smaller loses none of them.
    pub fn reduced(&self, [across, down]: [i32; 2]) -> Rows {
        let [w, h] = self.size;
        let size = [(w + across - 1) / across, (h + down - 1) / down];
        let mut pixels = vec![[0; 4]; (size[0] * size[1]) as usize];
        pixels.par_chunks_mut(size[0] as usize).zip(0..size[1]).for_each(|(row, y)| {
            for (pixel, x) in row.iter_mut().zip(0..) {
                let (mut sum, mut count) = ([0.0_f32; 4], 0.0_f32);
                for from_y in y * down..((y + 1) * down).min(h) {
                    for from_x in x * across..((x + 1) * across).min(w) {
                        let one = self.at(from_x, from_y);
                        (0..4).for_each(|n| sum[n] += one[n]);
                        count += 1.0;
                    }
                }
                let [r, g, b, a] = sum;
                *pixel = straight([r, g, b, a], a / count);
            }
        });
        Rows { size, pixels }
    }
}

/// A stored pixel again, from colours multiplied by the opacity `sum[3]`, with this opacity.
pub fn straight([r, g, b, all]: [f32; 4], opacity: f32) -> Pixel {
    if all <= 0.0 {
        return [0; 4];
    }
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [byte(r / all), byte(g / all), byte(b / all), byte(opacity)]
}

/// How a picture is moved round its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    /// To the right and down, in pixels.
    pub by: [f32; 2],
    /// How much larger it is across and down. Below zero it is flipped.
    pub scale: [f32; 2],
    /// In degrees, clockwise.
    pub turn: f32,
    /// Off, its pixels stay hard, for pixel art.
    pub smooth: bool,
}

/// The picture moved, on a canvas as large as it was.
pub fn moved(picture: &Pixels, how: &Moved) -> Pixels {
    moved_onto(picture, how, picture.size())
}

/// The picture moved on another canvas. Before it is moved, it lies in the upper left corner.
pub fn moved_onto(picture: &Pixels, how: &Moved, canvas: [u32; 2]) -> Pixels {
    /// A picture is never made smaller than this, or nothing would be left to read.
    const LEAST: f32 = 0.01;
    /// So that a picture with a whole size stays as large when counting made it a little more.
    const SLACK: f32 = 0.01;
    let mut out = Pixels::new(canvas);
    if picture.size().contains(&0) {
        return out;
    }
    let (sin, cos) = how.turn.to_radians().sin_cos();
    let scale = how.scale.map(|scale| if scale.abs() < LEAST { LEAST } else { scale });
    let half = picture.size().map(|side| side as f32 / 2.0);
    let [wide, high] = [0, 1].map(|n| (half[n] * scale[n]).abs());
    // The rectangle round the turned picture, which lies on whole pixels.
    let size = [wide * cos.abs() + high * sin.abs(), wide * sin.abs() + high * cos.abs()].map(|v| ((v * 2.0 - SLACK).ceil() as i32).max(1));
    let at = [0, 1].map(|n| (half[n] + how.by[n] - size[n] as f32 / 2.0).round() as i32);
    let area = Area::new(at[0], at[1], size[0], size[1]).meet(&out.area());
    let whole = Rows::new(picture);
    // One that is drawn at half its size or less is made smaller in whole steps first, so that no pixel is skipped.
    let step = |n: usize| ((1.0 / scale[n].abs()).floor() as i32).clamp(1, whole.size[n].max(1));
    let steps = if how.smooth { [step(0), step(1)] } else { [1, 1] };
    let rows = if steps == [1, 1] { whole } else { whole.reduced(steps) };
    out.change(area, |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let [right, down] = [(x, 0), (y, 1)].map(|(v, n)| (v - at[n]) as f32 + 0.5 - size[n] as f32 / 2.0);
                let u = ((right * cos + down * sin) / scale[0] + half[0]) / steps[0] as f32;
                let v = ((-right * sin + down * cos) / scale[1] + half[1]) / steps[1] as f32;
                let sample = rows.sample(u, v, how.smooth);
                *pixel = straight(sample, sample[3]);
            }
        }
    });
    out.tidy(area);
    out
}

/// How much a pixel so far from the one that is made counts, in a smooth resize (Catmull-Rom).
fn cubic(far: f32) -> f32 {
    let far = far.abs();
    if far <= 1.0 {
        (1.5 * far - 2.5) * far * far + 1.0
    } else if far < 2.0 {
        ((-0.5 * far + 2.5) * far - 4.0) * far + 2.0
    } else {
        0.0
    }
}

/// The picture in another size. With `smooth` off its pixels stay hard, for pixel art.
pub fn resized(picture: &Pixels, size: [u32; 2], smooth: bool) -> Pixels {
    let mut out = Pixels::new(size);
    if size == picture.size() {
        return picture.clone();
    }
    if size.contains(&0) || picture.size().contains(&0) {
        return out;
    }
    let rows = Rows::new(picture);
    let part = [0, 1].map(|n| rows.size[n] as f32 / size[n] as f32);
    // Made smaller, more pixels count for each, so that none is skipped.
    let wide = part.map(|part| part.max(1.0));
    let reach = wide.map(|wide| (2.0 * wide).ceil() as i32);
    let make = |at: [i32; 2]| {
        if !smooth {
            let [x, y] = [0, 1].map(|n| (i64::from(at[n]) * i64::from(rows.size[n]) / i64::from(size[n])) as i32);
            return rows.pixels[(y * rows.size[0] + x) as usize];
        }
        let from = [0, 1].map(|n| (at[n] as f32 + 0.5) * rows.size[n] as f32 / size[n] as f32 - 0.5);
        let first = from.map(|v| v.floor() as i32);
        let rest = [0, 1].map(|n| from[n] - first[n] as f32);
        let (mut sum, mut all) = ([0.0_f32; 4], 0.0_f32);
        for down in 1 - reach[1]..=reach[1] {
            let low = cubic((rest[1] - down as f32) / wide[1]);
            let y = (first[1] + down).clamp(0, rows.size[1] - 1);
            for right in 1 - reach[0]..=reach[0] {
                let much = cubic((rest[0] - right as f32) / wide[0]) * low;
                let [r, g, b, a] = rows.pixels[(y * rows.size[0] + (first[0] + right).clamp(0, rows.size[0] - 1)) as usize].map(f32::from);
                // In this order, as another one rounds some pixels otherwise.
                [r, g, b].into_iter().enumerate().for_each(|(n, v)| sum[n] += much * a * v);
                sum[3] += much * a;
                all += much;
            }
        }
        straight(sum, sum[3] / all)
    };
    out.change(Area::whole(size), |part, square| {
        for ([x, y], row) in part.rows() {
            square[row].iter_mut().zip(x..).for_each(|(pixel, x)| *pixel = make([x, y]));
        }
    });
    out.tidy(Area::whole(size));
    out
}
