//! Lines, arrows, boxes and ellipses, from one place to another.

use std::f32::consts::{FRAC_PI_4, SQRT_2};

use kiln_base::blend::BlendSpace;
use kiln_base::geom::segment_distance;
use kiln_layers::{Area, Part, Pixels};

use crate::blend::{erased, locked, over};
use crate::hard::Tip;

type Point = (f32, f32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outline {
    #[default]
    Line,
    Box,
    Ellipse,
}

/// What is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub outline: Outline,
    /// What its lines are drawn with. A round one also rounds the corners of a smooth box.
    pub tip: Tip,
    /// For a box and an ellipse: all of it, and not only its edge.
    pub filled: bool,
    /// For a line: with a head at its end.
    pub arrow: bool,
}

/// The head of an arrow: how long it is for the width of the line, at least in pixels, and at most for the length of the line; and
/// how far its sides spread for its length.
const HEAD: f32 = 3.5;
const LEAST_HEAD: f32 = 10.0;
const MOST_HEAD: f32 = 0.6;
const SPREAD: f32 = 0.6;

/// The lines of an arrow: itself, and the two sides of its head. None when it is too short for one.
pub(crate) fn arrow(from: Point, to: Point, width: f32) -> Option<[[Point; 2]; 3]> {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let length = (x * x + y * y).sqrt();
    if length < 1.0 {
        return None;
    }
    let (x, y) = (x / length, y / length);
    let head = (width * HEAD).max(LEAST_HEAD).min(length * MOST_HEAD);
    let side = |way: f32| [to, (to.0 - x * head - y * way * head * SPREAD, to.1 - y * head + x * way * head * SPREAD)];
    Some([[from, to], side(1.0), side(-1.0)])
}

/// Where a shape ends whose sides are to be equal, or a line that is to go in one of eight directions.
pub fn even(outline: Outline, from: Point, to: Point) -> Point {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    if outline == Outline::Line {
        let (angle, length) = ((y.atan2(x) / FRAC_PI_4).round() * FRAC_PI_4, x.hypot(y));
        (from.0 + angle.cos() * length, from.1 + angle.sin() * length)
    } else {
        let side = x.abs().max(y.abs());
        (from.0 + if x < 0.0 { -side } else { side }, from.1 + if y < 0.0 { -side } else { side })
    }
}

/// The same between whole pixels.
pub fn even_pixels(outline: Outline, from: [i32; 2], to: [i32; 2]) -> [i32; 2] {
    let of = |[x, y]: [i32; 2]| (x as f32, y as f32);
    let (x, y) = even(outline, of(from), of(to));
    [x.round() as i32, y.round() as i32]
}

/// How far a place is from the edge of a box: less than 0 inside. Its corners are rounded by `round`.
fn from_box(p: Point, middle: Point, [across, down]: [f32; 2], round: f32) -> f32 {
    let round = round.min(across).min(down).max(0.0);
    let (x, y) = ((p.0 - middle.0).abs() - (across - round), (p.1 - middle.1).abs() - (down - round));
    (x.max(0.0).powi(2) + y.max(0.0).powi(2)).sqrt() + x.max(y).min(0.0) - round
}

impl Shape {
    /// The lines that a line is made of: more than one when it is an arrow.
    pub(crate) fn lines(&self, [from, to]: [Point; 2], width: f32) -> Vec<[Point; 2]> {
        arrow(from, to, width).filter(|_| self.arrow).map_or_else(|| vec![[from, to]], Vec::from)
    }

    /// Draws it with smooth edges. None as a colour takes the paint away, which
    /// changes nothing where the opacity is locked.
    pub fn draw(&self, pixels: &mut Pixels, from: Point, to: Point, colour: Option<[u8; 3]>, lock_opacity: bool, space: BlendSpace) {
        if colour.is_none() && lock_opacity {
            return;
        }
        let lines = if self.outline == Outline::Line { self.lines([from, to], self.tip.size as f32) } else { vec![[from, to]] };
        let parts: Vec<Smooth> = lines.iter().map(|[from, to]| Smooth::new(self, *from, *to)).collect();
        let Some(area) = parts.iter().map(|part| part.area).reduce(|all, area| all.join(&area)) else { return };
        let is_near = |square: &Part| {
            let Area { x, y, w, h } = square.area;
            let touches = |part: &Smooth| (y..y + h).any(|y| part.near(y).iter().any(|[first, end]| *first < x + w && *end > x));
            parts.iter().any(touches)
        };
        pixels.change_where(area, is_near, |square, own| {
            // The lines of an arrow lie on each other: the opacity is put back once they are all there.
            let before = lock_opacity.then(|| own.to_vec());
            for part in &parts {
                // Not past its own box, which cuts a corner that sticks out far.
                let Area { x: left, y: top, .. } = part.area;
                let [right, bottom] = part.area.end();
                for ([x, y], row) in square.rows().filter(|([_, y], _)| (top..bottom).contains(y)) {
                    for [first, end] in part.near(y) {
                        let row_end = x + row.len() as i32;
                        for at in first.max(x).max(left)..end.min(row_end).min(right) {
                            let covers = (0.5 - part.off_edge((at as f32 + 0.5, y as f32 + 0.5))).clamp(0.0, 1.0);
                            // So little changes nothing.
                            if covers <= 0.003 {
                                continue;
                            }
                            let pixel = &mut own[row.start + (at - x) as usize];
                            *pixel = colour.map_or_else(|| erased(*pixel, covers), |colour| over(*pixel, colour, covers, false, space));
                        }
                    }
                }
            }
            for (pixel, was) in own.iter_mut().zip(before.iter().flatten()) {
                *pixel = locked(*was, *pixel);
            }
        });
        pixels.tidy(area);
    }
}

/// A shape, or a line of an arrow, that is being drawn.
struct Smooth {
    shape: Shape,
    from: Point,
    to: Point,
    /// Of its line.
    half_width: f32,
    /// The box that it fills.
    least: Point,
    most: Point,
    middle: Point,
    halves: [f32; 2],
    area: Area,
    /// How far paint can be from the line through its middle.
    reach: f32,
}

impl Smooth {
    fn new(shape: &Shape, from: Point, to: Point) -> Smooth {
        let width = shape.tip.size as f32;
        let half_width = (width * 0.5).max(0.5);
        let (least, most) = ((from.0.min(to.0), from.1.min(to.1)), (from.0.max(to.0), from.1.max(to.1)));
        Smooth {
            shape: *shape,
            from,
            to,
            half_width,
            least,
            most,
            middle: ((least.0 + most.0) * 0.5, (least.1 + most.1) * 0.5),
            halves: [((most.0 - least.0) * 0.5).max(0.01), ((most.1 - least.1) * 0.5).max(0.01)],
            area: Area::new(
                (least.0 - half_width - 2.0).floor() as i32,
                (least.1 - half_width - 2.0).floor() as i32,
                (most.0 - least.0 + width + 5.0).ceil() as i32,
                (most.1 - least.1 + width + 5.0).ceil() as i32,
            ),
            // The corners of a flat end stick out.
            reach: half_width * if shape.tip.round { 1.0 } else { SQRT_2 } + 2.0,
        }
    }

    /// The parts of a row that can have paint: a long line or a large frame would else be worked out over all of its box at every
    /// move of the pen.
    fn near(&self, y: i32) -> [[i32; 2]; 2] {
        let (y, reach) = (y as f32 + 0.5, self.reach);
        let around = |from: f32, to: f32| [(from - reach).floor() as i32, (to + reach).ceil() as i32];
        match self.shape.outline {
            Outline::Line => {
                let down = self.to.1 - self.from.1;
                let parts = if down.abs() < 1e-4 {
                    [0.0, 1.0]
                } else {
                    let [a, b] = [y - reach, y + reach].map(|y| (y - self.from.1) / down);
                    [a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0)]
                };
                let [a, b] = parts.map(|part| self.from.0 + (self.to.0 - self.from.0) * part);
                [around(a.min(b), a.max(b)), [0, 0]]
            }
            Outline::Box if !self.shape.filled && (y - self.middle.1).abs() < self.halves[1] - reach && self.halves[0] > reach * 1.5 => {
                [around(self.least.0, self.least.0), around(self.most.0, self.most.0)]
            }
            _ => [[self.area.x, self.area.end()[0]], [0, 0]],
        }
    }

    /// How far a place is from its edge: less than 0 inside.
    fn off_edge(&self, p: Point) -> f32 {
        let (Smooth { from, to, middle, halves, .. }, half) = (self, self.half_width);
        let [across, down] = *halves;
        let round = if self.shape.tip.round { half } else { 0.0 };
        match self.shape.outline {
            Outline::Line if self.shape.tip.round => segment_distance(p.into(), (*from).into(), (*to).into()) - half,
            Outline::Line => {
                // Its flat ends are half its width past its two places.
                let (x, y) = (to.0 - from.0, to.1 - from.1);
                let length = x.hypot(y).max(0.01);
                let (x, y) = (x / length, y / length);
                let (right, below) = (p.0 - (from.0 + to.0) * 0.5, p.1 - (from.1 + to.1) * 0.5);
                let along = (right * x + below * y).abs() - (length * 0.5 + half);
                along.max((right * y - below * x).abs() - half)
            }
            Outline::Box if self.shape.filled => from_box(p, *middle, *halves, round),
            Outline::Box => {
                let outer = from_box(p, *middle, [across + half, down + half], round);
                let inner = from_box(p, *middle, [across - half, down - half], 0.0);
                if across <= half || down <= half { outer } else { outer.max(-inner) }
            }
            Outline::Ellipse => {
                let (x, y) = ((p.0 - middle.0) / across, (p.1 - middle.1) / down);
                let (far, steep) = ((x * x + y * y).sqrt(), (x * x / (across * across) + y * y / (down * down)).sqrt());
                let off_edge = if steep < 1e-6 { -across.min(down) } else { far * (far - 1.0) / steep };
                if self.shape.filled { off_edge } else { off_edge.abs() - half }
            }
        }
    }
}
