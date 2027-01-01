//! Fill layers: one colour, or a pattern of two.

use crate::pixels::{Pixel, Pixels, Square};

/// What is drawn in a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pattern {
    /// The ink everywhere.
    #[default]
    Solid,
    Checker,
    Dots,
    Stripes,
    Diagonal,
    Grid,
}

impl Pattern {
    /// All of them in the order of the menu: each with its name in files, which never changes, and what the user reads.
    pub const ALL: [(Pattern, &str, &str); 6] = [
        (Pattern::Solid, "solid", "Solid colour"),
        (Pattern::Checker, "checker", "Checker"),
        (Pattern::Dots, "dots", "Dots"),
        (Pattern::Stripes, "stripes", "Stripes"),
        (Pattern::Diagonal, "diagonal", "Diagonal stripes"),
        (Pattern::Grid, "grid", "Grid"),
    ];

    /// Its name in files.
    pub fn key(self) -> &'static str {
        self.row().1
    }

    /// What the user reads.
    pub fn label(self) -> &'static str {
        self.row().2
    }

    /// The one with this name in files.
    pub fn from_key(key: &str) -> Option<Pattern> {
        Pattern::ALL.iter().find(|row| row.1 == key).map(|row| row.0)
    }

    fn row(self) -> &'static (Pattern, &'static str, &'static str) {
        &Pattern::ALL[self as usize]
    }
}

/// How a layer is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fill {
    pub pattern: Pattern,
    /// The colour of a solid fill, or of the marks of a pattern.
    pub ink: Pixel,
    /// What is between the marks.
    pub paper: Pixel,
    /// How many pixels a cell of the pattern is wide and high, 1 or more.
    pub cell: u32,
    /// Where a cell begins on the canvas.
    pub at: [i32; 2],
}

impl Default for Fill {
    /// Black on clear, in cells of a usual size.
    fn default() -> Fill {
        Fill { pattern: Pattern::Solid, ink: [0, 0, 0, 255], paper: [0; 4], cell: 16, at: [0; 2] }
    }
}

impl Fill {
    /// One colour.
    pub fn solid(ink: Pixel) -> Fill {
        Fill { ink, ..Fill::default() }
    }

    /// The colour at a place of the canvas.
    pub fn at_place(&self, place: [i32; 2]) -> Pixel {
        let cell = self.cell.clamp(1, i32::MAX as u32) as i32;
        let [x, y] = [0, 1].map(|k| place[k].wrapping_sub(self.at[k]));
        let inside = [x, y].map(|v| v.rem_euclid(cell));
        let is_even = |v: i32| v.div_euclid(cell).rem_euclid(2) == 0;
        let is_ink = match self.pattern {
            Pattern::Solid => true,
            Pattern::Checker => is_even(x) == is_even(y),
            Pattern::Dots => inside.map(|v| i64::from(v - cell / 2).pow(2)).iter().sum::<i64>() <= i64::from(cell / 3).pow(2),
            Pattern::Stripes => is_even(y),
            Pattern::Diagonal => is_even(x.wrapping_add(y)),
            Pattern::Grid => inside.iter().any(|v| *v < (cell / 5).max(1)),
        };
        if is_ink { self.ink } else { self.paper }
    }
}

/// A fill with the pixels it makes, which always fit each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    fill: Fill,
    pixels: Pixels,
}

impl Filled {
    /// Fills a canvas of this size.
    pub fn new(fill: Fill, size: [u32; 2]) -> Filled {
        let pixels = match fill.pattern {
            Pattern::Solid => Pixels::filled(size, fill.ink),
            _ => Pixels::make(size, [0; 4], |part, square: &mut Square| {
                for ([x, y], row) in part.rows() {
                    square[row].iter_mut().zip(x..).for_each(|(pixel, x)| *pixel = fill.at_place([x, y]));
                }
            }),
        };
        Filled { fill, pixels }
    }

    pub fn fill(&self) -> Fill {
        self.fill
    }

    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }
}
