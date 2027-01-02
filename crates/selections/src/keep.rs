//! Keeps what is painted inside the selection.

use kiln_base::gradient::mix;
use kiln_layers::{Part, Pixel, Pixels};

use crate::selection::Selection;

/// Looks after a layer that is painted on. What was painted past the selection goes again, and of its soft edge a part.
#[derive(Clone, Debug)]
pub struct Keeper {
    selection: Option<Selection>,
    /// Every pixel keeps the opacity that it had.
    lock_opacity: bool,
    before: Pixels,
    /// As it left the layer the last time: what still is so was seen to already.
    left: Pixels,
}

impl Keeper {
    /// For a layer on which nothing is painted yet. None when nothing has to be kept.
    pub fn new(pixels: &Pixels, selection: Option<&Selection>, lock_opacity: bool) -> Option<Keeper> {
        let keeper = || Keeper { selection: selection.cloned(), lock_opacity, before: pixels.clone(), left: pixels.clone() };
        (selection.is_some() || lock_opacity).then(keeper)
    }

    /// What stays of a pixel that was painted.
    fn kept(&self, at: [i32; 2], was: Pixel, now: Pixel) -> Pixel {
        let cover = self.selection.as_ref().map_or(u8::MAX, |selection| selection.cover(at));
        let painted = match (self.lock_opacity, was[3]) {
            (false, _) => now,
            (true, 0) => was,
            (true, opacity) => [now[0], now[1], now[2], opacity],
        };
        match cover {
            0 => was,
            u8::MAX => painted,
            _ => mix(was, painted, f32::from(cover) / 255.0, 0.0),
        }
    }

    /// Goes over what was painted since the last time.
    pub fn look(&mut self, pixels: &mut Pixels) {
        let changed: Vec<Part> = pixels.changed_since(&self.left);
        if changed.is_empty() {
            return;
        }
        let own = &*self;
        for part in changed {
            let old = |from: &Pixels, place: usize| from.square(part.square).map_or(from.empty(), |square| square[place]);
            pixels.change(part.area, |part, square| {
                for ([x, y], row) in part.rows() {
                    for (place, x) in row.zip(x..) {
                        let (was, left, now) = (old(&own.before, place), old(&own.left, place), square[place]);
                        if now != was && now != left {
                            square[place] = own.kept([x, y], was, now);
                        }
                    }
                }
            });
        }
        self.left = pixels.clone();
    }
}
