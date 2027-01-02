//! Blurs, and the bend of a lens. Each pixel is made from others around it, where a colour counts as much as it can be seen: so
//! clear parts do not darken the edges.

use kiln_base::blur::{Edge, blur};
use kiln_base::colour::luma;
use rayon::prelude::*;

use crate::picture::{Picture, Pixel};

/// How a radial blur goes.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Way {
    /// Round the middle.
    Spin,
    /// To and from the middle.
    Zoom,
    /// Only away from the middle.
    Out,
}

/// A picture with its colours multiplied by their opacity (0 to 1), and the opacity itself from 0 to 255.
struct Seen {
    size: [usize; 2],
    values: Vec<f32>,
}

impl Seen {
    fn of(picture: &Picture) -> Seen {
        let seen = |[r, g, b, a]: &Pixel| {
            let part = f32::from(*a) / 255.0;
            [f32::from(*r) * part, f32::from(*g) * part, f32::from(*b) * part, f32::from(*a)]
        };
        Seen { size: picture.size, values: picture.pixels.iter().flat_map(seen).collect() }
    }

    /// The pixel there, or the nearest one of the edge.
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let inside = |at: i32, side: usize| at.clamp(0, side as i32 - 1) as usize;
        let from = (inside(y, self.size[1]) * self.size[0] + inside(x, self.size[0])) * 4;
        std::array::from_fn(|k| self.values[from + k])
    }

    /// What is at a point between pixels: a mix of the four round it.
    fn between(&self, x: f32, y: f32) -> [f32; 4] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (right, low) = (x - left, y - top);
        let (left, top) = (left as i32, top as i32);
        let round = [(0, 0, (1.0 - right) * (1.0 - low)), (1, 0, right * (1.0 - low)), (0, 1, (1.0 - right) * low), (1, 1, right * low)];
        let mut sum = [0.0; 4];
        for (across, down, much) in round {
            add(&mut sum, self.at(left + across, top + down), much);
        }
        sum
    }
}

fn add(sum: &mut [f32; 4], values: [f32; 4], much: f32) {
    sum.iter_mut().zip(values).for_each(|(sum, v)| *sum += v * much);
}

/// Turns what `Seen` has for a pixel back into one.
fn straight(v: [f32; 4]) -> Pixel {
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    let part = v[3] / 255.0;
    std::array::from_fn(|k| match k {
        3 => byte(v[3]),
        _ if part > 0.0 => byte(v[k] / part),
        _ => 0,
    })
}

/// Makes every pixel from the picture as it was.
fn gather(picture: &mut Picture, f: impl Fn(&Seen, i32, i32) -> [f32; 4] + Sync) {
    let seen = Seen::of(picture);
    picture.each(|[x, y], pixel| *pixel = straight(f(&seen, x, y)));
}

/// The radius that [`soft`] really uses.
pub(crate) fn usable(radius: f32) -> f32 {
    radius.clamp(0.1, 100.0)
}

/// Up to this radius the sum of the real curve is used. Above it, three simple blurs come close enough and cost the same for
/// any radius, but small ones are too coarse.
const EXACT: f32 = 3.0;

/// The Gaussian blur. `radius` is its standard deviation.
pub(crate) fn soft(picture: &mut Picture, radius: f32) {
    let radius = usable(radius);
    let [w, h] = picture.size;
    let mut seen = Seen::of(picture);
    if radius > EXACT {
        blur::<4>(&mut seen.values, w, h, &three_blurs(radius), Edge::Repeat);
    } else {
        exact(&mut seen, radius);
    }
    picture.pixels.par_iter_mut().zip(seen.values.as_chunks::<4>().0).for_each(|(pixel, v)| *pixel = straight(*v));
}

/// The radii of three simple blurs that together come close to a Gaussian with this standard deviation.
fn three_blurs(radius: f32) -> [usize; 3] {
    let wide = (12.0 * radius * radius / 3.0 + 1.0).sqrt();
    let mut low = wide.floor() as i32;
    if low % 2 == 0 {
        low -= 1;
    }
    let of_low = ((12.0 * radius * radius - (3 * low * low + 12 * low + 9) as f32) / (-4 * low - 4) as f32).round() as i32;
    std::array::from_fn(|n| ((if (n as i32) < of_low { low } else { low + 2 }) as usize - 1) / 2)
}

/// Sums up the curve itself, along the rows and then along the columns.
fn exact(seen: &mut Seen, radius: f32) {
    let reach = (radius * 3.0).ceil() as i32;
    let mut curve: Vec<f32> = (-reach..=reach).map(|i| (-((i * i) as f32) / (2.0 * radius * radius)).exp()).collect();
    let all: f32 = curve.iter().sum();
    curve.iter_mut().for_each(|v| *v /= all);
    for down in [false, true] {
        let mut made = vec![0.0_f32; seen.values.len()];
        made.par_chunks_mut(seen.size[0] * 4).enumerate().for_each(|(y, row)| {
            for (x, out) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                for (by, much) in (-reach..=reach).zip(&curve) {
                    let (x, y) = if down { (x as i32, y as i32 + by) } else { (x as i32 + by, y as i32) };
                    add(out, seen.at(x, y), *much);
                }
            }
        });
        seen.values = made;
    }
}

/// Points spread evenly over the opening of a lens, in a spiral as in a sunflower. Each is taken from the picture once.
fn opening(radius: f32, blades: u32, turn: f32) -> Vec<[i32; 2]> {
    use std::f32::consts::{PI, TAU};
    /// More than these make no better picture.
    const COUNTS: [usize; 2] = [8, 192];
    let count = ((PI * radius * radius).round() as usize).clamp(COUNTS[0], COUNTS[1]);
    let golden = PI * (3.0 - 5.0_f32.sqrt());
    let blade = TAU / blades.max(1) as f32;
    let point = |n: usize| {
        let far = ((n as f32 + 0.5) / count as f32).sqrt();
        let angle = n as f32 * golden;
        // Between two corners the edge is nearer to the middle than at them.
        let edge = if blades >= 3 {
            let from_middle = (angle - turn.to_radians()).rem_euclid(blade) - blade / 2.0;
            (blade / 2.0).cos() / from_middle.cos()
        } else {
            1.0
        };
        [far * edge * angle.cos() * radius, far * edge * angle.sin() * radius].map(|v| v.round() as i32)
    };
    (0..count).map(point).collect()
}

/// Out of focus: each pixel is the mean of what is under the opening, where light pixels count more with `highlights`.
pub(crate) fn lens(picture: &mut Picture, radius: f32, blades: u32, turn: f32, highlights: f32) {
    /// A smaller opening has nothing but the pixel in it.
    const LEAST: f32 = 0.3;
    /// How much more white counts than black at most.
    const MORE: f32 = 8.0;
    if radius < LEAST {
        return;
    }
    let points = opening(radius, blades, turn);
    let more = highlights / 100.0 * MORE;
    gather(picture, |seen, x, y| {
        let (mut sum, mut all) = ([0.0; 4], 0.0);
        for [across, down] in &points {
            let v = seen.at(x + across, y + down);
            let light = if v[3] > 0.0 { luma([v[0], v[1], v[2]]) / v[3] } else { 0.0 };
            let much = 1.0 + more * light.powi(2);
            add(&mut sum, v, much);
            all += much;
        }
        sum.map(|v| v / all)
    });
}

/// The mean of the picture along a line of this length, with each pixel in its middle.
pub(crate) fn motion(picture: &mut Picture, angle: f32, distance: f32) {
    if distance < 0.5 {
        return;
    }
    let (down, across) = angle.to_radians().sin_cos();
    let count = (distance.ceil() as usize + 1).clamp(3, 257);
    gather(picture, |seen, x, y| {
        mean(count, |along| {
            let far = along * distance;
            seen.between(x as f32 + 0.5 + across * far, y as f32 + 0.5 + down * far)
        })
    });
}

/// The mean of so many values, asked for from -0.5 to 0.5.
fn mean(count: usize, f: impl Fn(f32) -> [f32; 4]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for n in 0..count {
        add(&mut sum, f(n as f32 / (count - 1) as f32 - 0.5), 1.0);
    }
    sum.map(|v| v / count as f32)
}

/// Turns each pixel round a point by `amount` degrees, or pulls it along the line to that by `amount` of 100 of its length. The
/// point is a share of the width and the height.
pub(crate) fn radial(picture: &mut Picture, way: Way, amount: f32, [across, down]: [f32; 2]) {
    if amount.abs() < 0.01 {
        return;
    }
    let [w, h] = picture.size.map(|side| side as f32);
    let middle = [across * w, down * h];
    // How far the pixels that are farthest from the middle move.
    let share = if way == Way::Spin { amount.abs().to_radians() } else { amount.abs() / 100.0 };
    let count = ((share * w.max(h) * 0.5).ceil() as usize).clamp(4, 129);
    gather(picture, |seen, x, y| {
        let (x, y) = (x as f32 + 0.5 - middle[0], y as f32 + 0.5 - middle[1]);
        mean(count, |along| {
            let (x, y) = match way {
                Way::Spin => {
                    let (sin, cos) = (along * amount.to_radians()).sin_cos();
                    (x * cos - y * sin, x * sin + y * cos)
                }
                Way::Zoom | Way::Out => {
                    let along = if way == Way::Out { along - 0.5 } else { along };
                    let far = 1.0 + along * amount / 100.0;
                    (x * far, y * far)
                }
            };
            seen.between(middle[0] + x, middle[1] + y)
        })
    });
}

/// Bulges the picture out from its middle, or pulls it in. Bulged out, its corners stay where they are. Pulled in, its edge goes
/// on where there is no picture.
pub(crate) fn bend(picture: &mut Picture, amount: f32) {
    /// How much nearer the middle is read at 100.
    const MOST: f32 = 0.6;
    let [x0, y0] = picture.size.map(|side| side as f32 / 2.0);
    let far = (x0 * x0 + y0 * y0).max(1.0);
    let much = amount / 100.0 * MOST;
    gather(picture, |seen, x, y| {
        let (x, y) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
        let part = 1.0 - much * (1.0 - (x * x + y * y) / far);
        seen.between(x0 + x * part, y0 + y * part)
    });
}
