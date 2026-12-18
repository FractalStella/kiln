//! Paint's symmetry (QA-0187): the copies a stroke is drawn as. Mirror (X and/or Y), radial (n turns) and kaleidoscope
//! (n turns, each also mirrored) about a centre that can be moved, with the axis turned by an angle. Every copy is a
//! plain 2x2 map about the centre, shared by the pixel tools, the smooth brush, the pen's lean and the on-canvas guide.

use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const MIN_N: u32 = 2;
pub const MAX_N: u32 = 32;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Kind {
    #[default]
    Mirror,
    Radial,
    Kaleido,
}

/// A map about a centre: `p' = c + m (p - c)`, with `m` row by row (`[a, b, c, d]` is `[[a, b], [c, d]]`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Aff {
    pub m: [f32; 4],
    pub c: (f32, f32),
}

impl Aff {
    /// The canvas seen mirrored left to right (the pen's lean only; the centre does not matter for a direction).
    pub const FLIP_X: Aff = Aff { m: [-1.0, 0.0, 0.0, 1.0], c: (0.0, 0.0) };
    pub fn apply(&self, p: (f32, f32)) -> (f32, f32) {
        let (dx, dy) = (p.0 - self.c.0, p.1 - self.c.1);
        (self.c.0 + self.m[0] * dx + self.m[1] * dy, self.c.1 + self.m[2] * dx + self.m[3] * dy)
    }
    /// The direction `az` (radians) as this map turns it.
    pub fn dir(&self, az: f32) -> f32 {
        let (s, c) = az.sin_cos();
        (self.m[2] * c + self.m[3] * s).atan2(self.m[0] * c + self.m[1] * s)
    }
    /// The pixel `(x, y)` (its centre is mapped) as the pixel it lands on.
    pub fn pixel(&self, x: i32, y: i32) -> (i32, i32) {
        let p = self.apply((x as f32 + 0.5, y as f32 + 0.5));
        (p.0.floor() as i32, p.1.floor() as i32)
    }
}

fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]]
}
fn turn(a: f32) -> [f32; 4] {
    let (s, c) = a.sin_cos();
    [c, -s, s, c]
}
/// `diag(sx, sy)` seen along axes turned by `a`.
fn along(a: f32, sx: f32, sy: f32) -> [f32; 4] {
    let (s, c) = a.sin_cos();
    [c * c * sx + s * s * sy, c * s * (sx - sy), c * s * (sx - sy), s * s * sx + c * c * sy]
}

/// A symmetry setup as a ruler layer keeps it (card 229): mirror (X and Y), radial or kaleidoscope copies, about `at`
/// (parts of the canvas), the axis turned `angle` degrees, `n` turns.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Symmetry {
    pub kind: Kind,
    pub x: bool,
    pub y: bool,
    pub n: u32,
    pub angle: f32,
    pub at: (f32, f32),
}

impl Default for Symmetry {
    fn default() -> Self {
        Symmetry { kind: Kind::Mirror, x: false, y: false, n: 6, angle: 0.0, at: (0.5, 0.5) }
    }
}

impl Symmetry {
    /// Radial and kaleidoscope always copy; mirror does when X or Y is on.
    pub fn active(&self) -> bool {
        self.kind != Kind::Mirror || self.x || self.y
    }
    /// Turned off, keeping where the axis was.
    pub fn off(&mut self) {
        (self.kind, self.x, self.y) = (Kind::Mirror, false, false);
    }
}

/// The symmetry in force for a canvas of `w` x `h`: a `Symmetry`, with the centre in pixels and the angle in radians.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sym {
    pub kind: Kind,
    pub x: bool,
    pub y: bool,
    pub n: u32,
    pub angle: f32,
    pub c: (f32, f32),
}

impl Sym {
    /// No copies: the stroke only.
    pub const NONE: Sym = Sym { kind: Kind::Mirror, x: false, y: false, n: MIN_N, angle: 0.0, c: (0.0, 0.0) };
    pub fn of(s: &Symmetry, w: f32, h: f32) -> Sym {
        Sym { kind: s.kind, x: s.x, y: s.y, n: s.n.clamp(MIN_N, MAX_N), angle: s.angle.to_radians(), c: (w * s.at.0, h * s.at.1) }
    }
    /// Radial and kaleidoscope always copy; mirror does when X or Y is on.
    pub fn active(&self) -> bool {
        self.kind != Kind::Mirror || self.x || self.y
    }
    pub fn count(&self) -> usize {
        match self.kind {
            Kind::Mirror => 1 + usize::from(self.x) + usize::from(self.y) + usize::from(self.x && self.y),
            Kind::Radial => self.n as usize,
            Kind::Kaleido => self.n as usize * 2,
        }
    }
    /// Copy `i` (0 is the stroke itself, as it is drawn).
    pub fn nth(&self, i: usize) -> Aff {
        let c = self.c;
        let m = match self.kind {
            Kind::Mirror => {
                let on = [true, self.x, self.y, self.x && self.y];
                let k = (0..4).filter(|k| on[*k]).nth(i).unwrap_or(0);
                match k {
                    0 => along(0.0, 1.0, 1.0),
                    1 => along(self.angle, -1.0, 1.0),
                    2 => along(self.angle, 1.0, -1.0),
                    _ => along(self.angle, -1.0, -1.0),
                }
            }
            Kind::Radial => turn(TAU * i as f32 / self.n as f32),
            Kind::Kaleido => {
                let r = turn(TAU * (i / 2) as f32 / self.n as f32);
                if i % 2 == 0 { r } else { mul(r, along(self.angle, -1.0, 1.0)) }
            }
        };
        Aff { m, c }
    }
    pub fn copies(&self) -> impl Iterator<Item = Aff> + '_ {
        (0..self.count()).map(|i| self.nth(i))
    }
    /// The directions (radians, as the canvas draws them) of the rays from the centre that show the symmetry.
    pub fn rays(&self) -> Vec<f32> {
        let a = self.angle + FRAC_PI_2;
        match self.kind {
            Kind::Mirror => {
                let mut v = vec![];
                if self.x {
                    v.extend([a, a + PI]);
                }
                if self.y {
                    v.extend([self.angle, self.angle + PI]);
                }
                v
            }
            Kind::Radial => (0..self.n).map(|k| a + TAU * k as f32 / self.n as f32).collect(),
            Kind::Kaleido => (0..self.n * 2).map(|k| a + PI * k as f32 / self.n as f32).collect(),
        }
    }
    /// The direction the turn handle sits in.
    pub fn handle_dir(&self) -> f32 {
        if self.kind == Kind::Mirror && self.y && !self.x { self.angle } else { self.angle + FRAC_PI_2 }
    }
    /// The axis angle (degrees, -180 to 180) that puts the turn handle toward `p`.
    pub fn angle_toward(&self, p: (f32, f32)) -> f32 {
        let a = (p.1 - self.c.1).atan2(p.0 - self.c.0);
        let off = if self.kind == Kind::Mirror && self.y && !self.x { 0.0 } else { FRAC_PI_2 };
        let d = (a - off).to_degrees();
        (d + 180.0).rem_euclid(360.0) - 180.0
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/symmetry/tests.rs"]
mod tests;
