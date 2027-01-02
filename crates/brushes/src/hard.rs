//! Hard pixels: the pencil, the eraser for pixel art, and shapes without smooth edges. Every pixel is painted whole or not at all.

use kiln_layers::symmetry::Turn;
use kiln_layers::{Area, Part, Pixel, Pixels};

use serde::{Deserialize, Serialize};

use crate::shapes::{Outline, Shape};

/// What a tool stamps or draws a line with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tip {
    /// In pixels.
    pub size: i32,
    /// Or else square.
    pub round: bool,
}

/// How much of its size a pen gives it that hardly presses.
const LIGHTEST: f32 = 0.25;

impl Tip {
    /// As wide as a pen that presses like this makes it.
    pub fn pressed(self, pressure: f32) -> Tip {
        let part = LIGHTEST + (1.0 - LIGHTEST) * pressure.clamp(0.0, 1.0);
        Tip { size: ((self.size as f32 * part).round() as i32).max(1), ..self }
    }

    /// The pixels that a stamp on this one is in.
    pub fn area(self, [x, y]: [i32; 2]) -> Area {
        Area::new(x + self.corner(), y + self.corner(), self.size, self.size)
    }

    /// Where a stamp begins, from the pixel that it is on.
    fn corner(self) -> i32 {
        -((self.size - 1) / 2)
    }

    /// The rows of a stamp: how far each one begins and ends from its corner.
    fn rows(self) -> Vec<[i32; 2]> {
        // Two pixels have no round form.
        if !self.round || self.size <= 2 {
            return vec![[0, self.size - 1]; self.size.max(0) as usize];
        }
        let middle = (self.size - 1) as f32 / 2.0;
        // A little less than the whole circle, or the sides of a small one would each have a single pixel on them.
        let most = (self.size as f32 / 2.0).powi(2) - 0.2;
        let is_in = |x: i32, y: i32| (x as f32 - middle).powi(2) + (y as f32 - middle).powi(2) <= most;
        let row = |y| (0..self.size).find(|x| is_in(*x, y)).map_or([0, -1], |first| [first, self.size - 1 - first]);
        (0..self.size).map(row).collect()
    }
}

/// Which pixels of an area are meant: a bit for each, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dots {
    area: Area,
    /// The words that a row takes.
    words: usize,
    bits: Vec<u64>,
}

const BITS: usize = u64::BITS as usize;

impl Dots {
    /// None of them.
    fn new(area: Area) -> Dots {
        let words = (area.w.max(0) as usize).div_ceil(BITS);
        Dots { area, words, bits: vec![0; words * area.h.max(0) as usize] }
    }

    fn place(&self, [x, y]: [i32; 2]) -> (usize, usize) {
        let (x, y) = ((x - self.area.x) as usize, (y - self.area.y) as usize);
        (y * self.words + x / BITS, x % BITS)
    }

    fn has(&self, at: [i32; 2]) -> bool {
        let is_in = self.area.contains(at);
        is_in && {
            let (word, bit) = self.place(at);
            self.bits[word] >> bit & 1 == 1
        }
    }

    /// The words that a part of a row is in, each with the bits of it that are meant.
    fn words_of(&self, row: Area) -> impl Iterator<Item = (usize, u64)> + use<> {
        let ((first, low), (last, high)) = (self.place([row.x, row.y]), self.place([row.x + row.w - 1, row.y]));
        (first..=last).map(move |word| {
            let low = if word == first { u64::MAX << low } else { u64::MAX };
            let high = if word == last { u64::MAX >> (BITS - 1 - high) } else { u64::MAX };
            (word, low & high)
        })
    }

    /// Adds the pixels of a row from `from` to `to`, as far as they are in the area.
    fn add(&mut self, y: i32, from: i32, to: i32) {
        let row = Area::new(from, y, to - from + 1, 1).meet(&self.area);
        if row.is_empty() {
            return;
        }
        for (word, meant) in self.words_of(row) {
            self.bits[word] |= meant;
        }
    }

    /// Gives `f` every pixel of a row from `from` up to `end`.
    fn each_in(&self, y: i32, from: i32, end: i32, mut f: impl FnMut(i32)) {
        let row = Area::new(from, y, end - from, 1).meet(&self.area);
        if row.is_empty() {
            return;
        }
        let (first, low) = self.place([row.x, y]);
        let left = row.x - low as i32;
        for (word, meant) in self.words_of(row) {
            let mut bits = self.bits[word] & meant;
            while bits != 0 {
                f(left + ((word - first) * BITS) as i32 + bits.trailing_zeros() as i32);
                bits &= bits - 1;
            }
        }
    }

    /// The copy that a symmetry makes of them. One at an angle has no holes.
    fn turned(&self, turn: &Turn) -> Dots {
        let Area { x, y, w, h } = self.area;
        let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|(x, y)| turn.place((x as f32, y as f32)));
        let least = corners.iter().fold((f32::MAX, f32::MAX), |all, at| (all.0.min(at.0), all.1.min(at.1)));
        let most = corners.iter().fold((f32::MIN, f32::MIN), |all, at| (all.0.max(at.0), all.1.max(at.1)));
        let (left, top) = (least.0.floor() as i32 - 1, least.1.floor() as i32 - 1);
        let mut made = Dots::new(Area::new(left, top, most.0.ceil() as i32 + 1 - left, most.1.ceil() as i32 + 1 - top));
        let (back, is_straight) = (turn.back(), turn.is_straight());
        for row in y..y + h {
            self.each_in(row, x, x + w, |column| {
                let [x, y] = turn.pixel([column, row]);
                made.add(y, x, x);
                if is_straight {
                    return;
                }
                // Pixels beside it that no other one lands on belong to the copy when the way back leads to one of these.
                for at in (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| [x, y])) {
                    if self.has(back.pixel(at)) {
                        made.add(at[1], at[0], at[0]);
                    }
                }
            });
        }
        made
    }
}

/// Gives `f` every pixel of a line, from one end to the other.
fn line([mut x, mut y]: [i32; 2], [to_x, to_y]: [i32; 2], mut f: impl FnMut([i32; 2])) {
    let (across, down) = ((to_x - x).abs(), -(to_y - y).abs());
    let (right, below) = (if x < to_x { 1 } else { -1 }, if y < to_y { 1 } else { -1 });
    let mut off = across + down;
    loop {
        f([x, y]);
        if [x, y] == [to_x, to_y] {
            return;
        }
        let twice = 2 * off;
        if twice >= down {
            off += down;
            x += right;
        }
        if twice <= across {
            off += across;
            y += below;
        }
    }
}

/// Where a tip has to be stamped to paint around these places.
fn around(tip: Tip, places: impl IntoIterator<Item = [i32; 2]>) -> Area {
    let all = places.into_iter().fold(Area::default(), |all, [x, y]| all.join(&Area::new(x, y, 1, 1)));
    all.grown(tip.size)
}

fn stamp(dots: &mut Dots, tip: Tip, rows: &[[i32; 2]], [x, y]: [i32; 2]) {
    let corner = tip.corner();
    for (row, [from, to]) in rows.iter().enumerate() {
        dots.add(y + corner + row as i32, x + corner + from, x + corner + to);
    }
}

/// What a tip paints on its way from one pixel to the next. It is not stamped again on `from`, unless it stays there.
pub fn trail(tip: Tip, from: [i32; 2], to: [i32; 2]) -> Dots {
    let mut dots = Dots::new(around(tip, [from, to]));
    let (rows, every) = (tip.rows(), (tip.size / 4).max(1));
    let mut n = 0;
    line(from, to, |at| {
        if at == to || (n > 0 && n % every == 0) {
            stamp(&mut dots, tip, &rows, at);
        }
        n += 1;
    });
    dots
}

/// What a shape covers that is drawn from one pixel to another, as far as it is in `within`.
pub fn shape(shape: &Shape, [x, y]: [i32; 2], [to_x, to_y]: [i32; 2], within: Area) -> Dots {
    let (tip, rows) = (shape.tip, shape.tip.rows());
    let ([left, right], [top, bottom]) = ([x.min(to_x), x.max(to_x)], [y.min(to_y), y.max(to_y)]);
    let covered = Area::new(left, top, right - left + 1, bottom - top + 1);
    let lines: Vec<[[i32; 2]; 2]> = match shape.outline {
        Outline::Line => {
            let of = |(x, y): (f32, f32)| [x.round() as i32, y.round() as i32];
            let ends = [(x as f32, y as f32), (to_x as f32, to_y as f32)];
            shape.lines(ends, tip.size as f32).into_iter().map(|line| line.map(of)).collect()
        }
        Outline::Box if !shape.filled => vec![
            [[left, top], [right, top]],
            [[left, bottom], [right, bottom]],
            [[left, top], [left, bottom]],
            [[right, top], [right, bottom]],
        ],
        Outline::Box => {
            let mut dots = Dots::new(covered.meet(&within));
            (dots.area.y..dots.area.end()[1]).for_each(|y| dots.add(y, left, right));
            return dots;
        }
        Outline::Ellipse => return ellipse(covered, (!shape.filled).then_some(tip.size), within),
    };
    let mut dots = Dots::new(around(tip, lines.iter().flatten().copied()).meet(&within));
    for [from, to] in lines {
        line(from, to, |at| stamp(&mut dots, tip, &rows, at));
    }
    dots
}

/// An ellipse that fills a box, or only a ring of it that is so thick.
fn ellipse(all: Area, thick: Option<i32>, within: Area) -> Dots {
    let mut dots = Dots::new(all.meet(&within));
    let ([right, bottom], half) = (all.end(), |side: i32| side as f32 / 2.0);
    let (x, y) = ((all.x + right) as f32 / 2.0, (all.y + bottom) as f32 / 2.0);
    // The row of an ellipse with these halves, from its first to its last pixel.
    let row = |at: i32, across: f32, down: f32| {
        let inside = 1.0 - ((at as f32 + 0.5 - y) / down).powi(2);
        let reach = across * inside.max(0.0).sqrt();
        let (from, to) = ((x - reach - 0.5).ceil() as i32, (x + reach - 0.5).floor() as i32);
        (across > 0.0 && down > 0.0 && inside >= 0.0 && from <= to).then_some((from, to))
    };
    for at in dots.area.y..dots.area.end()[1] {
        let Some((from, to)) = row(at, half(all.w), half(all.h)) else { continue };
        let hole = thick.and_then(|thick| row(at, half(all.w) - thick as f32, half(all.h) - thick as f32));
        match hole {
            Some((first, last)) => {
                dots.add(at, from, first - 1);
                dots.add(at, last + 1, to);
            }
            None => dots.add(at, from, to),
        }
    }
    dots
}

/// How the pixels are painted.
#[derive(Clone, Copy, Debug)]
pub struct Ink<'a> {
    /// None takes the paint away.
    pub colour: Option<[u8; 3]>,
    /// Every pixel keeps its opacity.
    pub lock_opacity: bool,
    /// The copies of a symmetry, the first being the pixels themselves.
    pub turns: &'a [Turn],
    /// What leaves the canvas on one side comes in on the other.
    pub goes_round: bool,
}

impl Ink<'_> {
    /// How far a shape can reach outside of the canvas and still have a copy on it: the middle of a symmetry is always on the
    /// canvas, and so nothing that is farther from it than its corners comes back.
    pub fn within(&self, pixels: &Pixels) -> Area {
        let whole = pixels.area();
        let is_alone = self.turns.len() <= 1 && !self.goes_round;
        if is_alone { whole } else { whole.grown((whole.w as f32).hypot(whole.h as f32).ceil() as i32) }
    }

    /// Paints them with all their copies.
    pub fn lay(&self, pixels: &mut Pixels, dots: &Dots) {
        let paint = match self.colour {
            Some([r, g, b]) => [r, g, b, 255],
            None => [0; 4],
        };
        for (n, turn) in self.turns.iter().enumerate() {
            let turned = (n > 0).then(|| dots.turned(turn));
            self.lay_one(pixels, turned.as_ref().unwrap_or(dots), paint);
        }
    }

    fn lay_one(&self, pixels: &mut Pixels, dots: &Dots, paint: Pixel) {
        let whole = pixels.area();
        let sides = |from: i32, length: i32, side: i32| match self.goes_round {
            true => from.div_euclid(side)..=(from + length - 1).div_euclid(side),
            false => 0..=0,
        };
        if dots.area.is_empty() {
            return;
        }
        for (across, down) in sides(dots.area.y, dots.area.h, whole.h)
            .flat_map(|down| sides(dots.area.x, dots.area.w, whole.w).map(move |across| (across * whole.w, down * whole.h)))
        {
            let moved = Area { x: dots.area.x - across, y: dots.area.y - down, ..dots.area };
            let has_any = |part: &Part| {
                part.rows().any(|([x, y], row)| {
                    let mut any = false;
                    dots.each_in(y + down, x + across, x + across + row.len() as i32, |_| any = true);
                    any
                })
            };
            pixels.change_where(moved, has_any, |part, square| {
                for ([x, y], row) in part.rows() {
                    let row = &mut square[row];
                    dots.each_in(y + down, x + across, x + across + row.len() as i32, |at| {
                        let pixel = &mut row[(at - across - x) as usize];
                        *pixel = match (self.lock_opacity, pixel[3]) {
                            (false, _) => paint,
                            // Nothing can be taken away, and nothing is painted where nothing is.
                            (true, 0) => *pixel,
                            (true, alpha) => self.colour.map_or(*pixel, |[r, g, b]| [r, g, b, alpha]),
                        };
                    });
                }
            });
            pixels.tidy(moved);
        }
    }
}
