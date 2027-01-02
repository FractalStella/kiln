//! Lays a gradient over a layer.

use kiln_base::blend::BlendSpace;
use kiln_base::chance::{ordered, scatter};
use kiln_base::gradient::{Ramp, Shape, Stop, around};
use kiln_brushes::blend::over;
use kiln_layers::{Area, Pixel, Pixels};

/// A gradient from one pixel to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub shape: Shape,
    /// In order.
    pub stops: Vec<Stop>,
    /// Only the colours of the stops, in a pattern of dots, for pixel art.
    pub dots: bool,
    pub from: [i32; 2],
    pub to: [i32; 2],
}

/// Any large odd number: it takes rows beside each other apart.
const APART: u32 = 0x9e37_79b9;

impl Gradient {
    /// Lays it over an area. What is see-through in it shows what was there.
    pub fn lay(&self, pixels: &mut Pixels, area: Area, space: BlendSpace) {
        let [from, to] = [self.from, self.to];
        let end = [0, 1].map(|n| (to[n] - from[n]) as f32);
        let ramp = (!self.dots).then(|| Ramp::new(&self.stops));
        let colour = |at: [i32; 2]| -> Pixel {
            let place = self.shape.place(end, [0, 1].map(|n| (at[n] - from[n]) as f32));
            match &ramp {
                // Each pixel is moved a little by chance, or a long gradient would show bands.
                Some(ramp) => {
                    let chance = scatter(at[0] as u32 ^ (at[1] as u32).wrapping_mul(APART));
                    ramp.at(place, chance as f32 / u32::MAX as f32 - 0.5)
                }
                None => {
                    let (before, after, between) = around(&self.stops, place);
                    if ordered(at[0], at[1]) < between { after } else { before }
                }
            }
        };
        pixels.change(area, |part, square| {
            for ([x, y], row) in part.rows() {
                for (pixel, x) in square[row].iter_mut().zip(x..) {
                    let [r, g, b, a] = colour([x, y]);
                    match a {
                        0 => {}
                        u8::MAX => *pixel = [r, g, b, a],
                        _ => *pixel = over(*pixel, [r, g, b], f32::from(a) / 255.0, false, space),
                    }
                }
            }
        });
        pixels.tidy(area);
    }
}
