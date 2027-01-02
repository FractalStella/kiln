//! Halftones and screentones: a picture as dots or lines on an even grid, larger where it is darker, as in print and manga.

use crate::picture::{Picture, light};

/// The shape that the dots grow in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dots {
    Round,
    Square,
    Diamond,
    Lines,
}

/// What it is printed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// Dots of one colour, and nothing between them: a tone to lay over a drawing.
    Tone([u8; 3]),
    /// Black dots on white.
    Black,
    /// Red, green and blue each have dots of their own, at an angle of their own, as in print.
    Colours,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halftone {
    /// How far apart the middles of two dots are, in pixels: 2 or more.
    pub cell: f32,
    /// How the grid is turned, in degrees.
    pub angle: f32,
    pub dots: Dots,
    pub ink: Ink,
    /// One even tone with so much ink, 0 to 100, and not that of the picture.
    pub even: Option<f32>,
}

impl Dots {
    /// How much of its square a dot covers when its edge reaches a point, which is given from the middle of the square, -0.5 to
    /// 0.5. So a point has ink when this is less than the share of ink, and the ink is exactly that share.
    fn share(self, across: f32, down: f32) -> f32 {
        use std::f32::consts::PI;
        let (u, v) = (across.abs(), down.abs());
        match self {
            Dots::Square => (u.max(v) * 2.0).powi(2),
            Dots::Lines => v * 2.0,
            Dots::Diamond => {
                let far = u + v;
                if far <= 0.5 { 2.0 * far * far } else { 1.0 - 2.0 * (1.0 - far).powi(2) }
            }
            Dots::Round => {
                let square = u * u + v * v;
                let far = square.sqrt();
                // Past the middle of a side, the circle goes out of the square on all four of them.
                let out = || 4.0 * (square * (0.5 / far).acos() - 0.5 * (square - 0.25).sqrt());
                if far <= 0.5 { PI * square } else { (PI * square - out()).min(1.0) }
            }
        }
    }
}

/// A grid of dots on the canvas.
struct Screen {
    dots: Dots,
    cell: f32,
    cos: f32,
    sin: f32,
}

impl Screen {
    /// How much of a pixel has ink, 0 to 1, for a share of ink from 0 to 1. It looks at 3 by 3 points in the pixel: with fewer,
    /// small dots are ragged.
    fn covers(&self, [x, y]: [f32; 2], ink: f32) -> f32 {
        const POINTS: [f32; 3] = [1.0 / 6.0, 0.5, 5.0 / 6.0];
        if ink <= 0.0 || ink >= 1.0 {
            return if ink >= 1.0 { 1.0 } else { 0.0 };
        }
        let has_ink = |across: f32, down: f32| {
            let (x, y) = (x + across, y + down);
            let [u, v] = [(x * self.cos + y * self.sin) / self.cell, (y * self.cos - x * self.sin) / self.cell];
            self.dots.share(u - u.round(), v - v.round()) < ink
        };
        let count = POINTS.iter().flat_map(|down| POINTS.map(|across| has_ink(across, *down))).filter(|has| *has).count();
        count as f32 / (POINTS.len() * POINTS.len()) as f32
    }
}

impl Halftone {
    pub(crate) fn run(&self, picture: &mut Picture) {
        let screen = |turned: f32| {
            let angle = (self.angle + turned).to_radians();
            Screen { dots: self.dots, cell: self.cell.max(2.0), cos: angle.cos(), sin: angle.sin() }
        };
        let main = screen(0.0);
        // The usual angles of print, so that the three do not make a pattern together.
        let of_colours = [-30.0, 30.0, -45.0].map(screen);
        let even = self.even.map(|ink| (ink / 100.0).clamp(0.0, 1.0));
        let [left, top] = picture.at.map(|at| at as f32);
        let paper = |covered: f32| ((1.0 - covered) * 255.0).round() as u8;
        picture.each(|[x, y], pixel| {
            let at = [x as f32 + left, y as f32 + top];
            let dark = || even.unwrap_or_else(|| 1.0 - light(*pixel));
            match self.ink {
                Ink::Tone([r, g, b]) => {
                    let part = if even.is_some() { 1.0 } else { f32::from(pixel[3]) / 255.0 };
                    *pixel = [r, g, b, (main.covers(at, dark()) * part * 255.0).round() as u8];
                    return;
                }
                Ink::Black => {
                    let grey = paper(main.covers(at, dark()));
                    pixel[..3].fill(grey);
                }
                Ink::Colours => {
                    for (v, screen) in pixel.iter_mut().zip(&of_colours) {
                        *v = paper(screen.covers(at, even.unwrap_or(1.0 - f32::from(*v) / 255.0)));
                    }
                }
            }
            if even.is_some() {
                pixel[3] = 255;
            }
        });
    }
}
