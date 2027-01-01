//! Brushes that bend the picture: grow, shrink, swirl, move, lens.

use crate::brush::Brush;
use crate::chance::dice;
use crate::copied::{Copied, bilinear};
use crate::dab::Dab;
use crate::lay::SKIP;
use crate::lifted::{Area, CoverRow, Lifted, Room};
use crate::settings::key;

/// The "deform" setting's values.
pub const GROW: usize = 1;

pub const SHRINK: usize = 2;

pub const SWIRL_CW: usize = 3;

pub const SWIRL_CCW: usize = 4;

pub const MOVE: usize = 5;

pub const LENS_IN: usize = 6;

pub const LENS_OUT: usize = 7;

pub const COLOUR: usize = 8;

/// The "deform" setting and its strength.
#[derive(Clone, Copy, Debug)]
pub struct Deform {
    pub mode: usize,
    pub amount: f32,
}

impl Deform {
    /// How the brush moves what is there. None when it does not.
    pub fn of(b: &Brush) -> Option<Deform> {
        let mode = b.pick(key::DEFORM);
        (mode > 0).then(|| Deform { mode, amount: b.num(key::DEFORM_AMOUNT) / 100.0 })
    }

    /// How far from a pixel stamp `d` reads, `half` being half the longer side of its box: no mode reads further than
    /// the tip's radius away, or than the last stamp.
    pub fn reach(d: &Dab, half: f32) -> f32 {
        d.r.max(0.5).max(d.back.0.abs()).max(d.back.1.abs()).max(half) + 2.0
    }

    /// Lays one deforming stamp: each pixel the stamp covers (`cover`, over the box `x0..=x1`, `y0..=y1`) takes the
    /// colour of a point displaced from it.
    pub fn stamp(&self, pic: &mut Lifted, d: &Dab, cover: &CoverRow, (x0, y0, x1, y1): Area) {
        let strength = (self.amount * d.alpha.min(1.0) * d.cap).clamp(0.0, 1.0);
        let r = d.r.max(0.5);
        let far = Deform::reach(d, (x1 - x0).max(y1 - y0) as f32 * 0.5);
        let look = Copied::of(pic.now(), (x0 as f32 - far, y0 as f32 - far), (x1 as f32 + far, y1 as f32 + far));
        let row = |y: usize, room: &mut Room, line: &mut [[f32; 4]], moved: &mut [bool]| {
            room.cover.resize(line.len(), SKIP);
            cover(y, &mut room.cover);
            for (((x, p), moved), &m) in (x0..).zip(line).zip(moved).zip(&room.cover) {
                let here = *p;
                if m < 0.0 || here[3] < 0.0 {
                    continue;
                }
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (ox, oy) = (px - d.x, py - d.y);
                let f = m.min(1.0);
                // Where the colour for this pixel is read from.
                let (sx, sy) = match self.mode {
                    // Grow reads nearer the middle, so the picture swells out; Shrink the other way.
                    GROW => (d.x + ox * (1.0 - 0.15 * strength * f), d.y + oy * (1.0 - 0.15 * strength * f)),
                    SHRINK => (d.x + ox * (1.0 + 0.15 * strength * f), d.y + oy * (1.0 + 0.15 * strength * f)),
                    // Swirl turns what is read about the middle, most at the middle and none at the edge.
                    SWIRL_CW | SWIRL_CCW => {
                        let turn = (if self.mode == SWIRL_CW { -1.0 } else { 1.0 }) * 0.35 * strength * f;
                        let (s, c) = turn.sin_cos();
                        (d.x + ox * c - oy * s, d.y + ox * s + oy * c)
                    }
                    // Move drags the picture along the stroke.
                    MOVE => (px + d.back.0 * strength * f, py + d.back.1 * strength * f),
                    // A lens: a bulge with the profile of a ball, strongest at the middle, nothing at the rim.
                    LENS_IN | LENS_OUT => {
                        let rho = (ox.hypot(oy) / r).min(1.0);
                        let bulge = 0.3 * strength * (1.0 - rho * rho) * f;
                        let k = if self.mode == LENS_IN { 1.0 - bulge } else { 1.0 + bulge };
                        (d.x + ox * k, d.y + oy * k)
                    }
                    // Colour deformation: every pixel takes the colour of a random neighbour.
                    _ => {
                        let a = dice(x as i32, y as i32, d.seed) * std::f32::consts::TAU;
                        let dist = dice(x as i32, y as i32, d.seed ^ 0x55) * r * 0.5 * strength * f;
                        (px + a.cos() * dist, py + a.sin() * dist)
                    }
                };
                let src = bilinear(&look, sx, sy).unwrap_or(here);
                let t = if self.mode == COLOUR || self.mode == MOVE { 1.0 } else { (f * 2.0).min(1.0) };
                *p = std::array::from_fn(|k| here[k] + (src[k] - here[k]) * t);
                *moved = true;
            }
        };
        pic.move_rows((x0, y0, x1, y1), &row);
    }
}
