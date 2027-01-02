//! Laying one thing over a picture: what Blend, the effects round a shape and the fills have in common.

use kiln_base::blend::{Blend, BlendSpace, mix};
use kiln_layers::{Pixel, Pixels};
use kiln_nodes::fields::Choice;
use kiln_nodes::kind::{Asked, Setting, Takes, amount, choice};

use crate::mask::{MASK, Mask};

/// Every blend mode, by its name in files.
const MODES: [Choice; Blend::ALL.len()] = {
    let mut all = [Choice { key: "", name: "" }; Blend::ALL.len()];
    let mut n = 0;
    while n < all.len() {
        all[n] = Choice { key: Blend::ALL[n].1, name: Blend::ALL[n].2 };
        n += 1;
    }
    all
};

pub(crate) const MODE: Setting = choice("mode", "Blend mode", &MODES, "normal");
pub(crate) const STRENGTH: Setting = amount("strength", "Opacity", [0.0, 100.0], 100.0, "%");

const MASK_DOT: &str = "mask";
pub(crate) const TAKES_MASK: Takes = Takes { key: MASK_DOT, name: "Mask", forms: &[MASK], many: false, needed: false };

/// How something is laid over a picture.
pub(crate) struct Over {
    mode: Blend,
    /// From 0 to 1.
    strength: f32,
    /// As large as the picture.
    mask: Option<Mask>,
}

impl Over {
    /// As it is.
    pub const PLAIN: Over = Over { mode: Blend::Normal, strength: 1.0, mask: None };

    /// As a node with `MODE`, `STRENGTH` and `TAKES_MASK` is set, for a picture of this size.
    pub fn of(asked: &Asked, size: [u32; 2]) -> Over {
        let mask = asked.input(MASK_DOT).and_then(kiln_nodes::form::is::<Mask>).map(|mask| mask.fitted(size));
        let mode = Blend::from_key(&asked.choice(MODE.field.key)).unwrap_or(Blend::Normal);
        Over { mode, strength: part(asked, STRENGTH.field.key), mask }
    }

    /// Lays over each place of `under` what `top` has for it.
    pub fn lay(&self, under: &Pixels, top: impl Fn([i32; 2]) -> Pixel + Sync) -> Pixels {
        // The plain numbers and not real light, as an effect looks the same on every canvas.
        let space = BlendSpace::Gamma;
        let mut out = under.clone();
        out.change(under.area(), |part, square| {
            for ([x, y], row) in part.rows() {
                for (pixel, x) in square[row].iter_mut().zip(x..) {
                    let shown = self.mask.as_ref().map_or(1.0, |mask| f32::from(mask.at([x, y])) / 255.0);
                    let top = space.decode_pixel(top([x, y]));
                    *pixel = space.encode_pixel(mix(space.decode_pixel(*pixel), top, self.strength * shown, self.mode, [x, y]));
                }
            }
        });
        out.tidy(under.area());
        out
    }
}

/// A setting in percent, as a part of the whole.
pub(crate) fn part(asked: &Asked, key: &str) -> f32 {
    asked.number(key) as f32 / 100.0
}
