//! Filters that work on the edges and the fine detail. They keep the opacity, but for Despeckle.

use rayon::prelude::*;

use crate::blurs::soft;
use crate::picture::{Picture, Pixel, light};

fn byte(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// A grey with the opacity that the pixel has. `v` is from 0 to 1.
fn grey(pixel: &mut Pixel, v: f32) {
    pixel[..3].fill((v.clamp(0.0, 1.0) * 255.0).round() as u8);
}

/// Gives each channel of each pixel something from itself and the blurred picture.
fn beside_soft(picture: &mut Picture, radius: f32, f: impl Fn(f32, f32) -> f32 + Sync) {
    let mut blurred = picture.clone();
    soft(&mut blurred, radius);
    picture.pixels.par_iter_mut().zip(&blurred.pixels).for_each(|(pixel, blurred)| {
        (0..3).for_each(|k| pixel[k] = byte(f(f32::from(pixel[k]), f32::from(blurred[k]))));
    });
}

/// Adds so many times what a blur takes away.
pub(crate) fn sharpen(picture: &mut Picture, radius: f32, amount: f32) {
    beside_soft(picture, radius, |own, blurred| own + (own - blurred) * amount);
}

/// What a blur takes away, on middle grey.
pub(crate) fn high_pass(picture: &mut Picture, radius: f32) {
    beside_soft(picture, radius, |own, blurred| 128.0 + own - blurred);
}

/// How much stronger than a whole step the strongest relief and edges are.
const STRONGEST: f32 = 4.0;

/// Grey relief: what is lighter towards the light than away from it gets lighter.
pub(crate) fn emboss(picture: &mut Picture, angle: f32, depth: f32) {
    let (down, across) = angle.to_radians().sin_cos();
    let much = depth / 100.0 * STRONGEST;
    let was = picture.clone();
    // How light it is between pixels.
    let at = |x: f32, y: f32| {
        let (left, top) = (x.floor(), y.floor());
        let (right, low) = (x - left, y - top);
        let row = |y: i32| light(was.near(left as i32, y)) * (1.0 - right) + light(was.near(left as i32 + 1, y)) * right;
        row(top as i32) * (1.0 - low) + row(top as i32 + 1) * low
    };
    picture.each(|[x, y], pixel| {
        let (x, y) = (x as f32, y as f32);
        grey(pixel, 0.5 + (at(x + across, y - down) - at(x - across, y + down)) * much);
    });
}

/// Dark lines on white where the lightness changes, found with the sums of Sobel.
pub(crate) fn find_edges(picture: &mut Picture, strength: f32) {
    let much = strength / 100.0 * STRONGEST;
    let was = picture.clone();
    picture.each(|[x, y], pixel| {
        let at = |across: i32, down: i32| light(was.near(x + across, y + down));
        let across = at(1, -1) + 2.0 * at(1, 0) + at(1, 1) - at(-1, -1) - 2.0 * at(-1, 0) - at(-1, 1);
        let down = at(-1, 1) + 2.0 * at(0, 1) + at(1, 1) - at(-1, -1) - 2.0 * at(0, -1) - at(1, -1);
        grey(pixel, 1.0 - (across * across + down * down).sqrt() * much);
    });
}

/// Oil paint: every pixel takes the mean of the most even of the four squares that it is a corner of (Kuwahara and others,
/// 1976). So patches get even, and edges stay crisp.
pub(crate) fn oil_paint(picture: &mut Picture, patch: usize) {
    /// The rows that are worked on together: their sums stay small.
    const BAND: usize = 64;
    /// Of a square: its colours and how light it is, both times the opacity, the square of that lightness, and the opacity.
    type Sums = [f64; 6];
    let [w, h] = picture.size;
    if patch == 0 {
        return;
    }
    let was = picture.pixels.clone();
    picture.pixels.par_chunks_mut(w * BAND).enumerate().for_each(|(band, out)| {
        let top = band * BAND;
        let (from, to) = (top.saturating_sub(patch), (top + out.len() / w + patch).min(h));
        // Each has the sums of all that is above and left of a corner, so any square is a sum of four.
        let wide = w + 1;
        let mut sums: Vec<Sums> = vec![[0.0; 6]; wide * (to - from + 1)];
        for y in from..to {
            let mut line: Sums = [0.0; 6];
            for x in 0..w {
                let pixel = was[y * w + x];
                let (a, l) = (f64::from(pixel[3]) / 255.0, f64::from(light(pixel)));
                let [r, g, b, _] = pixel.map(f64::from);
                let own = [r * a, g * a, b * a, l * a, l * l * a, a];
                let above = sums[(y - from) * wide + x + 1];
                line = std::array::from_fn(|k| line[k] + own[k]);
                sums[(y - from + 1) * wide + x + 1] = std::array::from_fn(|k| above[k] + line[k]);
            }
        }
        let square = |[x0, y0]: [usize; 2], [x1, y1]: [usize; 2]| -> Sums {
            let at = |x: usize, y: usize| sums[(y - from) * wide + x];
            let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
            std::array::from_fn(|k| d[k] - b[k] - c[k] + a[k])
        };
        for (n, pixel) in out.iter_mut().enumerate().filter(|(_, pixel)| pixel[3] > 0) {
            let (x, y) = (n % w, top + n / w);
            let (left, above) = (x.saturating_sub(patch), y.saturating_sub(patch));
            let (right, below) = ((x + patch + 1).min(w), (y + patch + 1).min(h));
            let four = [
                square([left, above], [x + 1, y + 1]),
                square([x, above], [right, y + 1]),
                square([left, y], [x + 1, below]),
                square([x, y], [right, below]),
            ];
            let uneven = |s: &Sums| s[4] / s[5] - (s[3] / s[5]).powi(2);
            /// Less paint than this is none.
            const NONE: f64 = 1e-6;
            let best = four.iter().filter(|s| s[5] > NONE).min_by(|a, b| uneven(a).total_cmp(&uneven(b)));
            if let Some(best) = best {
                (0..3).for_each(|k| pixel[k] = (best[k] / best[5]).round().clamp(0.0, 255.0) as u8);
            }
        }
    });
}

/// How often each value is there, also counted by sixteens, to find the middle one fast.
struct Counts {
    each: [u16; 256],
    by_16: [u16; 16],
    all: u16,
}

impl Counts {
    const NONE: Counts = Counts { each: [0; 256], by_16: [0; 16], all: 0 };

    fn add(&mut self, v: u8, by: i16) {
        for count in [&mut self.each[usize::from(v)], &mut self.by_16[usize::from(v / 16)], &mut self.all] {
            *count = count.wrapping_add_signed(by);
        }
    }

    /// The value that as many are below as above. None when there are none.
    fn middle(&self) -> Option<u8> {
        let mut left = self.all / 2;
        let mut find = |counts: &[u16]| {
            counts.iter().position(|count| {
                let is_it = left < *count;
                if !is_it {
                    left -= count;
                }
                is_it
            })
        };
        let block = find(&self.by_16)? * 16;
        Some((block + find(&self.each[block..block + 16])?) as u8)
    }
}

/// Every pixel takes the middle value of the square round it, so that small specks go and edges stay.
pub(crate) fn despeckle(picture: &mut Picture, speck: usize) {
    let [w, h] = picture.size;
    if speck == 0 {
        return;
    }
    let was = picture.pixels.clone();
    picture.pixels.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let mut counts = [Counts::NONE; 4];
        let column = |counts: &mut [Counts; 4], x: usize, by: i16| {
            for y in y.saturating_sub(speck)..(y + speck + 1).min(h) {
                let pixel = was[y * w + x];
                counts[3].add(pixel[3], by);
                // What is clear has no colour.
                if pixel[3] > 0 {
                    (0..3).for_each(|k| counts[k].add(pixel[k], by));
                }
            }
        };
        (0..speck.min(w)).for_each(|x| column(&mut counts, x, 1));
        for (x, pixel) in row.iter_mut().enumerate() {
            if x + speck < w {
                column(&mut counts, x + speck, 1);
            }
            if x > speck {
                column(&mut counts, x - speck - 1, -1);
            }
            pixel.iter_mut().zip(&counts).for_each(|(v, counts)| *v = counts.middle().unwrap_or(*v));
        }
    });
}
