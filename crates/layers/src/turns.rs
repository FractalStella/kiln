//! A picture mirrored, turned by a quarter, or in another frame: every pixel stays as it is.

use crate::area::Area;
use crate::pixels::{Pixel, Pixels};

/// Reads each pixel of a new picture from a place in the old one.
fn placed(picture: &Pixels, size: [u32; 2], from: impl Fn([i32; 2]) -> [i32; 2] + Sync) -> Pixels {
    let mut out = Pixels::make(size, picture.empty(), |part, square| {
        for ([x, y], row) in part.rows() {
            square[row].iter_mut().zip(x..).for_each(|(pixel, x)| *pixel = picture.get(from([x, y])));
        }
    });
    out.tidy(Area::whole(size));
    out
}

/// Left to right, or top to bottom.
pub fn mirrored(picture: &Pixels, left_right: bool) -> Pixels {
    let [right, bottom] = picture.size().map(|side| side as i32 - 1);
    placed(picture, picture.size(), |[x, y]| if left_right { [right - x, y] } else { [x, bottom - y] })
}

/// By a quarter, clockwise or the other way.
pub fn quarter(picture: &Pixels, clockwise: bool) -> Pixels {
    let [w, h] = picture.size();
    let [right, bottom] = [w, h].map(|side| side as i32 - 1);
    placed(picture, [h, w], |[x, y]| if clockwise { [y, bottom - x] } else { [right - y, x] })
}

/// What of it is in an area, which can reach past it. What is new there has the colour `around`.
pub fn framed(picture: &Pixels, area: Area, around: Pixel) -> Pixels {
    let size = [area.w, area.h].map(|side| side.max(0) as u32);
    let mut out = Pixels::make(size, picture.empty(), |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let at = [x + area.x, y + area.y];
                *pixel = if picture.area().contains(at) { picture.get(at) } else { around };
            }
        }
    });
    out.tidy(Area::whole(size));
    out
}
