//! Symmetry: the copies that every stroke is drawn as. Mirrored across one line or two, turned around a middle, or both as in a
//! kaleidoscope.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ops::RangeInclusive;

/// How many copies go round the middle.
pub const COUNTS: RangeInclusive<u32> = 2..=32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Mirror,
    /// The stroke again and again around the middle.
    Turned,
    /// The same, each one mirrored too.
    Kaleidoscope,
}

impl Kind {
    /// Each with its name in files and for the user.
    pub const ALL: [(Kind, &str, &str); 3] =
        [(Kind::Mirror, "mirror", "Mirror"), (Kind::Turned, "turned", "Radial"), (Kind::Kaleidoscope, "kaleidoscope", "Kaleidoscope")];

    pub fn key(self) -> &'static str {
        Kind::ALL.into_iter().find(|row| row.0 == self).map_or("", |row| row.1)
    }

    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|row| row.1 == key).map(|row| row.0)
    }
}

/// How it is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Symmetry {
    pub kind: Kind,
    /// Of a mirror: to the other side of the upright line, and of the level one.
    pub across: bool,
    pub down: bool,
    /// How many copies go round, for the other kinds.
    pub count: u32,
    /// How far its lines are turned, in degrees.
    pub angle: f32,
    /// Where its middle is, in parts of the canvas.
    pub middle: [f32; 2],
}

impl Default for Symmetry {
    fn default() -> Symmetry {
        Symmetry { kind: Kind::Mirror, across: false, down: false, count: 6, angle: 0.0, middle: [0.5; 2] }
    }
}

/// How one copy lies: turned or mirrored around a middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    /// Row by row: what of x and y makes the new x, and the same for the new y.
    pub by: [f32; 4],
    pub middle: (f32, f32),
}

impl Turn {
    /// The one that leaves everything where it is.
    pub const NONE: Turn = Turn { by: [1.0, 0.0, 0.0, 1.0], middle: (0.0, 0.0) };

    pub fn place(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let ([a, b, c, d], (mx, my)) = (self.by, self.middle);
        let (x, y) = (x - mx, y - my);
        (mx + a * x + b * y, my + c * x + d * y)
    }

    /// A direction in radians, turned along.
    pub fn direction(&self, angle: f32) -> f32 {
        let ([a, b, c, d], (sin, cos)) = (self.by, angle.sin_cos());
        (c * cos + d * sin).atan2(a * cos + b * sin)
    }

    /// The pixel that the middle of this one lands on.
    pub fn pixel(&self, [x, y]: [i32; 2]) -> [i32; 2] {
        let (x, y) = self.place((x as f32 + 0.5, y as f32 + 0.5));
        [x.floor() as i32, y.floor() as i32]
    }

    /// The way back. These only turn and mirror, so that is the same with rows and columns swapped.
    pub fn back(&self) -> Turn {
        let [a, b, c, d] = self.by;
        Turn { by: [a, c, b, d], middle: self.middle }
    }

    /// Whether each pixel lands on exactly one: it only mirrors, or turns by quarters.
    pub fn is_straight(&self) -> bool {
        self.by.iter().all(|v| v.abs() < 1e-4 || (v.abs() - 1.0).abs() < 1e-4)
    }
}

fn then([a, b, c, d]: [f32; 4], [e, f, g, h]: [f32; 4]) -> [f32; 4] {
    [a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h]
}

fn turned(angle: f32) -> [f32; 4] {
    let (s, c) = angle.sin_cos();
    [c, -s, s, c]
}

/// Scales along two lines that are turned by `angle`. With -1, it mirrors.
fn along(angle: f32, x: f32, y: f32) -> [f32; 4] {
    let (s, c) = angle.sin_cos();
    [c * c * x + s * s * y, c * s * (x - y), c * s * (x - y), s * s * x + c * c * y]
}

impl Symmetry {
    /// Whether it makes any copies.
    pub fn is_on(&self) -> bool {
        self.kind != Kind::Mirror || self.across || self.down
    }

    /// Without copies. Where it stood stays.
    pub fn off(&mut self) {
        (self.kind, self.across, self.down) = (Kind::Mirror, false, false);
    }

    /// Where its middle is on a canvas of this size.
    pub fn middle_on(&self, [w, h]: [u32; 2]) -> (f32, f32) {
        (w as f32 * self.middle[0], h as f32 * self.middle[1])
    }

    fn count(&self) -> u32 {
        self.count.clamp(*COUNTS.start(), *COUNTS.end())
    }

    /// Every copy on a canvas of this size. The first is the stroke itself.
    pub fn copies(&self, size: [u32; 2]) -> Vec<Turn> {
        let (angle, count) = (self.angle.to_radians(), self.count());
        let part = |n: u32| turned(TAU * n as f32 / count as f32);
        let all: Vec<[f32; 4]> = match self.kind {
            Kind::Mirror => {
                let ways = [(true, 1.0, 1.0), (self.across, -1.0, 1.0), (self.down, 1.0, -1.0), (self.across && self.down, -1.0, -1.0)];
                let own = |(n, (_, x, y)): (usize, (bool, f32, f32))| along(if n == 0 { 0.0 } else { angle }, x, y);
                ways.into_iter().enumerate().filter(|(_, way)| way.0).map(own).collect()
            }
            Kind::Turned => (0..count).map(part).collect(),
            Kind::Kaleidoscope => (0..count).flat_map(|n| [part(n), then(part(n), along(angle, -1.0, 1.0))]).collect(),
        };
        all.into_iter().map(|by| Turn { by, middle: self.middle_on(size) }).collect()
    }

    /// The directions of its lines from the middle, in radians.
    pub fn lines(&self) -> Vec<f32> {
        let (level, upright, count) = (self.angle.to_radians(), self.angle.to_radians() + FRAC_PI_2, self.count());
        match self.kind {
            Kind::Mirror => {
                let both = [(self.across, upright), (self.down, level)];
                both.into_iter().filter(|(on, _)| *on).flat_map(|(_, angle)| [angle, angle + PI]).collect()
            }
            Kind::Turned => (0..count).map(|n| upright + TAU * n as f32 / count as f32).collect(),
            Kind::Kaleidoscope => (0..count * 2).map(|n| upright + PI * n as f32 / count as f32).collect(),
        }
    }

    /// How far the line with the handle is from the angle.
    fn handle_from_angle(&self) -> f32 {
        if self.kind == Kind::Mirror && self.down && !self.across { 0.0 } else { FRAC_PI_2 }
    }

    /// The direction from the middle in which the handle stands that turns it.
    pub fn handle(&self) -> f32 {
        self.angle.to_radians() + self.handle_from_angle()
    }

    /// The angle that brings the handle towards `to`, -180 to 180.
    pub fn angle_towards(&self, size: [u32; 2], to: (f32, f32)) -> f32 {
        let (x, y) = self.middle_on(size);
        let angle = ((to.1 - y).atan2(to.0 - x) - self.handle_from_angle()).to_degrees();
        (angle + 180.0).rem_euclid(360.0) - 180.0
    }
}
