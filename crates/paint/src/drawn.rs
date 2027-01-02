//! What is being drawn while the pen is down: a stroke of a brush, one of hard pixels, or a shape.

use kiln_base::blend::BlendSpace;
use kiln_brushes::hard::{Ink, Tip, shape, trail};
use kiln_brushes::shapes::{Shape, even_pixels};
use kiln_brushes::{Carry, Copy, Damp, Pen, Stroke};
use kiln_layers::Pixels;
use kiln_layers::symmetry::Turn;
use kiln_selections::Keeper;

use crate::painting::On;

/// What is painted with by tools that have no brush.
#[derive(Clone, Debug)]
pub struct Plain {
    /// None takes the paint away.
    pub colour: Option<[u8; 3]>,
    /// The layer says more on this: see [`crate::Painting::press`].
    pub(crate) lock_opacity: bool,
    pub(crate) turns: Vec<Turn>,
    pub(crate) goes_round: bool,
    pub(crate) space: BlendSpace,
}

impl Plain {
    fn ink(&self) -> Ink<'_> {
        Ink { colour: self.colour, lock_opacity: self.lock_opacity, turns: &self.turns, goes_round: self.goes_round }
    }
}

/// One end of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub at: (f32, f32),
    /// The pixel that it is on, for a shape of hard pixels. That is not always the one under `at`: what is drawn up to a guide ends
    /// with the pixel before it.
    pub pixel: [i32; 2],
}

pub(crate) enum Does {
    Brush {
        /// Each with where it lies. The first is the one that follows the pen.
        copies: Vec<(Copy, Stroke)>,
        brush: String,
        keeps_paint: bool,
    },
    Hard {
        tip: Tip,
        plain: Plain,
        last: [i32; 2],
    },
    Shape {
        shape: Shape,
        /// Its tip when the pen presses fully.
        full: Tip,
        /// Or else of hard pixels.
        smooth: bool,
        plain: Plain,
        from: End,
    },
    /// Anything else, see [`crate::Job`].
    Job,
}

fn strokes(copies: &mut [(Copy, Stroke)]) -> Vec<&mut Stroke> {
    copies.iter_mut().map(|(_, stroke)| stroke).collect()
}

fn pixel_of(at: (f32, f32)) -> [i32; 2] {
    [at.0.floor() as i32, at.1.floor() as i32]
}

/// The stroke or the shape.
pub(crate) struct Drawn {
    pub on: On,
    pub name: &'static str,
    /// The colours it paints with, for a canvas with few colours. None for a brush that works on what is there.
    pub inks: Vec<[u8; 3]>,
    pub before: Pixels,
    /// Keeps it in the selection.
    pub keeper: Option<Keeper>,
    /// The last point of the pen.
    pub last: Pen,
    pub does: Does,
}

impl Drawn {
    /// Takes in a point of the pen. A brush shows it with the next [`Drawn::show`]. A shape has [`Drawn::end_at`].
    pub fn follow(&mut self, pixels: &mut Pixels, pen: &Pen, steady: bool) {
        self.last = *pen;
        match &mut self.does {
            Does::Brush { copies, .. } => copies.iter_mut().for_each(|(copy, stroke)| stroke.follow(pixels, &copy.pen(pen), steady)),
            Does::Hard { tip, plain, last } => {
                let to = pixel_of(pen.at);
                plain.ink().lay(pixels, &trail(tip.pressed(pen.pressure), *last, to));
                *last = to;
                self.look(pixels);
            }
            Does::Shape { .. } | Does::Job => {}
        }
    }

    /// Takes back what was drawn past the selection.
    fn look(&mut self, pixels: &mut Pixels) {
        if let Some(keeper) = &mut self.keeper {
            keeper.look(pixels);
        }
    }

    /// Draws it again from the pixels of before.
    pub fn anew(&mut self, pixels: &mut Pixels, draw: impl FnOnce(&mut Pixels)) {
        pixels.clone_from(&self.before);
        draw(pixels);
        // One of its own for each time, as this has nothing to do with what was there the last time.
        if let Some(mut keeper) = self.keeper.clone() {
            keeper.look(pixels);
        }
    }

    /// Draws the shape again, up to another place. With `is_even` its sides are equal, or it goes in one of eight directions.
    pub fn end_at(&mut self, pixels: &mut Pixels, to: End, pressure: f32, is_even: bool) {
        let Does::Shape { shape: what, full, smooth, plain, from } = &mut self.does else { return };
        // The pen presses less and less when it lifts, which does not make the shape thinner.
        what.tip.size = what.tip.size.max(full.pressed(pressure).size);
        let pixel = if is_even { even_pixels(what.outline, from.pixel, to.pixel) } else { to.pixel };
        let (what, smooth, plain, from) = (*what, *smooth, plain.clone(), *from);
        self.anew(pixels, |pixels| {
            // Each of these has its own copies of pixels only.
            if smooth && !plain.goes_round && plain.turns.len() <= 1 {
                let at = if is_even { (pixel[0] as f32 + 0.5, pixel[1] as f32 + 0.5) } else { to.at };
                what.draw(pixels, from.at, at, plain.colour, plain.lock_opacity, plain.space);
            } else {
                let ink = plain.ink();
                ink.lay(pixels, &shape(&what, from.pixel, pixel, ink.within(pixels)));
            }
        });
    }

    pub fn rest(&mut self, pixels: &mut Pixels, pen: &Pen) -> bool {
        let Does::Brush { copies, .. } = &mut self.does else { return false };
        // All of them, also when the first says that it goes on.
        copies.iter_mut().fold(false, |goes_on, (copy, stroke)| stroke.rest(pixels, &copy.pen(pen)) || goes_on)
    }

    pub fn show(&mut self, pixels: &mut Pixels) {
        if let Does::Brush { copies, .. } = &mut self.does {
            Stroke::show_together(&mut strokes(copies), pixels);
            self.look(pixels);
        }
    }

    /// The pen lifted.
    pub fn finish(&mut self, pixels: &mut Pixels, damp: &mut Damp, now: f64) {
        // A steadied brush is behind the pen: it still goes to where that was.
        if let Does::Brush { .. } = self.does {
            self.follow(pixels, &Pen { time: now, ..self.last }, false);
        }
        if let Does::Brush { copies, .. } = &mut self.does {
            Stroke::finish_together(&mut strokes(copies), pixels, damp, now);
            self.look(pixels);
        }
    }

    /// The paint that is left on the brush, for its next stroke.
    pub fn carried(self) -> Option<(String, Carry)> {
        match self.does {
            Does::Brush { copies, brush, keeps_paint: true } => Some((brush, copies.first()?.1.carried()?)),
            _ => None,
        }
    }

    pub fn keeps_paint(&self) -> bool {
        matches!(self.does, Does::Brush { keeps_paint: true, .. })
    }
}
