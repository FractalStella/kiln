//! Brushes that push the picture along.

use crate::brush::Brush;
use crate::copied::{Copied, bilinear};
use crate::dab::Dab;
use crate::lay::{SKIP, Shown};
use crate::lifted::{Area, CoverRow, Lifted, Room};
use crate::settings::key;

/// How a smudge moves the picture (the "Engine" settings of a brush with Smear).
#[derive(Clone, Copy, Debug)]
pub struct Smudge {
    /// The Smear setting, 0 to 1.
    pub amount: f32,
    /// The Soften setting, 0 to 1: blurs the picture as it is pushed.
    pub soften: f32,
    /// Dulling: the stamp pulls every pixel towards the average colour around it, instead of dragging the picture.
    pub dull: bool,
    /// Smudge radius, 0 to 1: how far round the point the colour is read (0 uses Soften's reach).
    pub radius: f32,
    /// Paint thickness: only the lightness moves, the colours stay.
    pub light: bool,
}

impl Smudge {
    /// How the brush smears.
    pub fn of(b: &Brush) -> Smudge {
        Smudge {
            amount: b.num(key::SMEAR) / 100.0,
            soften: b.num(key::WET_BLUR) / 100.0,
            dull: b.pick(key::SMEAR_MODE) == 1,
            radius: b.num(key::SMEAR_RADIUS) / 100.0,
            light: b.on(key::SMEAR_LIGHTNESS),
        }
    }

    /// How far round a point a smudge reads, in pixels, for a tip of radius `r`. A dulling one reads round the stamp's
    /// middle only, and never less than half the tip.
    pub fn reach(&self, r: f32) -> f32 {
        r * (self.soften * 0.35).max(self.radius * 0.6).max(if self.dull { 0.5 } else { 0.0 })
    }

    /// The average of the picture round (x, y) out to `reach`: the colour a Dulling stamp pulls towards.
    pub fn average<S: Shown>(&self, buf: &S, x: f32, y: f32, reach: f32) -> Option<[f32; 4]> {
        let mut sum = [0.0f32; 4];
        let mut n = 0.0;
        for ring in 0..3 {
            let (count, dist) = if ring == 0 { (1, 0.0) } else { (8, reach * ring as f32 * 0.5) };
            for k in 0..count {
                let a = k as f32 / count as f32 * std::f32::consts::TAU;
                if let Some(p) = bilinear(buf, x + a.cos() * dist, y + a.sin() * dist) {
                    (0..4).for_each(|i| sum[i] += p[i]);
                    n += 1.0;
                }
            }
        }
        (n > 0.0).then(|| sum.map(|v| v / n))
    }

    /// `here` moved a share `t` towards `src` (both premultiplied): all four channels, or with Paint thickness only
    /// the lightness, so the colour stays and a thick stroke's highlights smear.
    pub fn blend(&self, here: [f32; 4], src: [f32; 4], t: f32) -> [f32; 4] {
        if !self.light {
            return std::array::from_fn(|k| here[k] + (src[k] - here[k]) * t);
        }
        let lum = |p: [f32; 4]| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
        let (lh, ls) = (lum(here), lum(src));
        let k = if lh > 1e-4 { (lh + (ls - lh) * t) / lh } else { 1.0 };
        let a = here[3];
        [(here[0] * k).min(a), (here[1] * k).min(a), (here[2] * k).min(a), a]
    }
}

/// Lays one stamp of a smearing brush: each pixel the stamp covers (`cover`, over the box `x0..=x1`, `y0..=y1`)
/// moves towards the picture where the last stamp was, by the stamp's strength times the smear. With soften or a
/// smudge radius it reads an average around that point, so the picture blurs as it is pushed; a dulling smudge pulls
/// every pixel towards the average colour round the stamp instead. Without Soften, Dulling or Paint thickness, bare
/// canvas takes away only a part (`DRAG_EMPTY`) of the paint it is pulled over. It reads a copy, so a
/// stamp moves the picture as it was, whichever core gets to a row first.
pub fn smear_stamp(
    pic: &mut Lifted,
    d: &Dab,
    cover: &CoverRow,
    (x0, y0, x1, y1): Area,
    smudge: &Smudge,
    (ink, ink_rate): (&(dyn Fn(usize, usize, f32) -> [f32; 3] + Sync), f32),
) {
    let reach = smudge.reach(d.r);
    let strength = (d.alpha.min(1.0) * d.cap * smudge.amount).clamp(0.0, 1.0);
    // Dulling reads one colour for the whole stamp: the average round its middle.
    let dulled = if smudge.dull { smudge.average(pic.now(), d.x, d.y, reach) } else { None };
    // Where the pixels read, the box where it was at the last stamp: a copy, or an average of each point of it with a
    // ring of eight points around it.
    let from = (x0 as f32 + d.back.0.min(0.0) - 2.0, y0 as f32 + d.back.1.min(0.0) - 2.0);
    let to = (x1 as f32 + d.back.0.max(0.0) + 2.0, y1 as f32 + d.back.1.max(0.0) + 2.0);
    let pushed = match dulled {
        Some(_) => None,
        None if reach >= 0.5 => Some(pic.now().averaged(reach, from, to)),
        None => Some(Copied::of(pic.now(), from, to)),
    };
    let drag = dulled.is_none() && smudge.soften <= 0.0 && !smudge.light;
    let row = |y: usize, room: &mut Room, line: &mut [[f32; 4]], moved: &mut [bool]| {
        room.cover.resize(line.len(), SKIP);
        cover(y, &mut room.cover);
        let Some(first) = room.cover.iter().position(|m| *m >= 0.0) else { return };
        let on = first..room.cover.iter().rposition(|m| *m >= 0.0).unwrap_or(first) + 1;
        room.read.clear();
        room.read.resize(on.len(), dulled.unwrap_or(Copied::GAP));
        if let Some(pushed) = &pushed {
            pushed.read_row((x0 + on.start) as f32 + 0.5 + d.back.0, y as f32 + 0.5 + d.back.1, &mut room.read);
        }
        let (line, moved) = (&mut line[on.clone()], &mut moved[on.clone()]);
        for (i, (((out, moved), &m), &src)) in line.iter_mut().zip(moved).zip(&room.cover[on.clone()]).zip(&room.read).enumerate() {
            let here = *out;
            if m < 0.0 || here[3] < 0.0 {
                continue;
            }
            let src = if src[3] >= 0.0 { src } else { here };
            let t = m.min(1.0) * strength;
            let mut p: [f32; 4] = smudge.blend(here, src, t);
            // Bare canvas pulled over paint takes only part of it away, so the colours stay full (Krita's Smear) and
            // the drag's tail still goes pale. Soften blurs instead: an edge melts into the canvas as a blur should.
            if drag && p[3] < here[3] {
                let kept = here[3] - (here[3] - p[3]) * DRAG_EMPTY;
                let (from, a) = if p[3] > 1e-4 { (p, p[3]) } else { (here, here[3]) };
                p = from.map(|v| v * kept / a);
            }
            if ink_rate > 0.0 {
                // Colour added to the smear: towards the tip's colour, fully opaque.
                let add = (m.min(1.0) * d.alpha.min(1.0) * d.cap * ink_rate).clamp(0.0, 1.0);
                let ink = ink(x0 + on.start + i, y, m);
                p = [p[0] + (ink[0] - p[0]) * add, p[1] + (ink[1] - p[1]) * add, p[2] + (ink[2] - p[2]) * add, p[3] + (1.0 - p[3]) * add];
            }
            *out = p;
            *moved = true;
        }
    };
    pic.move_rows((x0, y0, x1, y1), &row);
}

/// How much of the paint is lost where a drag pulls barer canvas over it, 0 to 1 (see `smear_stamp`).
const DRAG_EMPTY: f32 = 0.5;
