//! Lays stamps: what each leaves at every pixel it covers.

use crate::brush::Brush;
use crate::chance::dice;
use crate::dab::Dab;
use crate::deform::Deform;
use crate::engines;
use crate::grain::{Grain, Paper, cut, cutoff_range};
use crate::lifted::{self, Lifted};
use crate::pictures::Pics;
use crate::round::{
    ROUGH_REACH, SAMPLED_RADIUS, SmallTip, SureParts, UNSEEN_BUMP, rough_edge, round_fall, spike_reach, tip_cover, tip_cover_row,
};
use crate::settings::{self, key};
use crate::smear::{Smudge, smear_stamp};
use crate::tips::{Mips, ceil, floor_rest};

/// What a stroke has laid down at one pixel: coverage, colour (premultiplied by the coverage), and the second
/// tip's coverage for dual brushes.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Paint {
    pub a: f32,
    pub c: [f32; 3],
    pub dual: f32,
    /// The pixel holds the whole picture there, not paint laid over it: a smearing brush moved it here, so `a` and
    /// `c` replace what was under the stroke.
    pub whole: bool,
}

impl Paint {
    /// The pixel once a smearing brush moved the picture `p` (premultiplied) onto it.
    #[inline]
    pub fn moved(self, [r, g, b, a]: [f32; 4]) -> Paint {
        Paint { a, c: [r, g, b], whole: true, ..self }
    }
}

/// Where stamps are laid: the pixels that a stroke touches.
pub trait Store: Shown {
    /// The part this store holds, as (x0, y0, x1, y1) inclusive: stamps are cut to it. The whole picture, unless a
    /// stroke is laid tile by tile. None when it is empty.
    fn area(&self) -> Option<(usize, usize, usize, usize)> {
        let (w, h) = self.size();
        (w > 0 && h > 0).then(|| (0, 0, w - 1, h - 1))
    }
    /// How much of the stroke's opacity a pixel has, without making the pixel part of the stroke as `get` does (a wet
    /// edge runs into every pixel that is).
    fn laid(&self, x: usize, y: usize) -> f32;
    /// None where the stroke may not paint (outside a selection).
    fn get(&mut self, x: usize, y: usize) -> Option<Paint>;
    /// Changes the paint of a pixel.
    fn set(&mut self, x: usize, y: usize, px: Paint);
    /// The stroke takes over what smearing stamps moved.
    fn put_back(&mut self, lifted: &Lifted) {
        let Some((x0, y0, x1, y1)) = lifted.changed() else { return };
        for (y, (x, p)) in (y0..=y1).flat_map(|y| lifted.moved(y, x0, x1).map(move |p| (y, p))) {
            if let Some(px) = self.get(x, y) {
                self.set(x, y, px.moved(p));
            }
        }
    }
}

/// A picture that brushes read, from every core at once.
pub trait Shown: Sync {
    fn size(&self) -> (usize, usize);
    /// The picture at (x, y) as it stands now, stroke included, premultiplied: what a smearing brush pushes along.
    /// None where the stroke may not paint.
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]>;
    /// `shown` for each pixel from (`x`, `y`) to the right, into `out`. Returns whether the stroke may paint on all of
    /// them; what `out` holds where it may not is up to the picture.
    fn shown_row(&self, x: usize, y: usize, out: &mut [[f32; 4]]) -> bool {
        let mut all = true;
        for (x, out) in (x..).zip(out) {
            match self.shown(x, y) {
                Some(p) => *out = p,
                None => all = false,
            }
        }
        all
    }
}

/// The brush colour `col` made lighter (`l` above a half) or darker (below), by `strength`.
fn lightened(col: [f32; 3], l: f32, strength: f32) -> [f32; 3] {
    let k = ((l - 0.5) * 2.0 * strength).clamp(-1.0, 1.0);
    col.map(|v| if k < 0.0 { v * (1.0 + k) } else { v + (1.0 - v) * k })
}

/// `a` towards `b` by `t`.
fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0))
}

/// Marks a pixel a stamp lays nothing on, in the coverage `paint_on` works out before laying a stamp.
pub const SKIP: f32 = -1.0;

/// Lays the stamps into `buf`. Returns the pixels it may have changed, as (x0, y0, x1, y1) inclusive, or None.
/// How close to its opacity a stroke's coverage must get at the middle of a stamp to count as covering.
const NEARLY_COVERED: f32 = 0.02;

/// `paint`, with the stamps catching on `paper` (canvas pixels in `buf`).
pub fn paint_on<'a, S: Store>(
    b: &Brush,
    pics: &Pics,
    paper: Option<&Paper>,
    buf: &mut S,
    dabs: impl IntoIterator<Item = &'a Dab>,
) -> Option<(usize, usize, usize, usize)> {
    let round_tip = b.pick(key::TIP_KIND) == settings::ROUND_TIP;
    let rough = b.num(key::ROUGH_EDGE) / 100.0;
    let speckle = b.num(key::SPECKLE) / 100.0;
    let smudge = Smudge::of(b);
    let deform = Deform::of(b);
    let hatch = engines::Hatch::of(b);
    let grid = engines::Grid::of(b);
    let grain_on = b.on(key::GRAIN_ON);
    let grain = Grain::new(b);
    let grain_pic = grain.read(&pics.grain);
    let tblend = b.pick(key::GRAIN_BLEND);
    let spikes = b.num(key::TIP_SPIKES).round();
    let gauss = b.on(key::TIP_BELL);
    let density = b.num(key::TIP_DENSITY) / 100.0;
    let tip_mode = b.pick(key::TIP_MODE);
    let strength = b.num(key::TIP_LIGHTNESS) / 100.0;
    let pattern = b.pick(key::COLOUR_FROM) == settings::FROM_PATTERN;
    let tex_tint = grain_on && tblend >= settings::TEX_TINT;
    // Some stamps colour each pixel on its own (a coloured tip, a texture that tints, a pattern colour source).
    let colourful = tip_mode > 0 || tex_tint || pattern;
    let smear_colour = if smudge.amount > 0.0 && colourful { b.num(key::SMEAR_COLOUR) / 100.0 } else { 0.0 };
    let cut_brush = (grain_on && b.pick(key::GRAIN_CUTOFF) == 2).then(|| cutoff_range(b));
    let area = buf.area()?;
    let mut touched: Option<(usize, usize, usize, usize)> = None;
    let dabs: Vec<&Dab> = dabs.into_iter().collect();
    // Smearing and deforming stamps move a part of the picture that is taken out for a run of them at a time.
    let moving = deform.is_some() || smudge.amount > 0.0;
    // Whether the tip is a plain round or oval one. Spikes and a Gaussian fade are worked out per pixel, which its
    // smooth edge does not do.
    let smooth_round = |d: &Dab| round_tip && !d.dual && spikes < 2.5 && !gauss;
    // Half the box around the tip turned by its angle (for a round tip, `SureParts` knows its reach).
    let half_box = |d: &Dab, sure: &SureParts, rough: f32, (s, c): (f32, f32)| {
        if smooth_round(d) {
            return (sure.half_row(0.0), sure.half_row(0.0));
        }
        let (ry, grow) = ((d.r * d.round).max(0.3), 1.0 + rough * ROUGH_REACH);
        ((d.r * c.abs() + ry * s.abs()) * grow + 1.0, (d.r * s.abs() + ry * c.abs()) * grow + 1.0)
    };
    // How far from its middle a moving stamp reads or writes.
    let far = |d: &Dab| {
        let half = half_box(d, &SureParts::of(d.r.max(0.4), d.round, rough, d.hard), rough, d.angle.sin_cos());
        let half = half.0.max(half.1);
        let reads = if deform.is_some() { Deform::reach(d, half) } else { smudge.reach(d.r) };
        half + reads + d.back.0.abs().max(d.back.1.abs()) + 5.0
    };
    let mut runs = if moving { lifted::runs(dabs.iter().copied().filter(|d| !d.dual), far) } else { vec![] }.into_iter();
    let mut lifted: Option<(usize, Lifted)> = None;
    // The last stamp's angle and its sine and cosine: a bristle brush's hairs share theirs.
    let mut turn = (0.0f32, (0.0f32, 1.0f32));
    for d in dabs {
        if moving && !d.dual {
            if lifted.as_ref().is_none_or(|(left, _)| *left == 0) {
                if let Some((_, done)) = lifted.take() {
                    buf.put_back(&done);
                }
                lifted = runs.next().map(|(n, from, to)| (n, Lifted::of(buf, from, to)));
            }
            if let Some((left, _)) = &mut lifted {
                *left -= 1;
            }
        }
        let smooth_round = smooth_round(d);
        let hard = d.hard;
        let speck = (d.r / 24.0).max(1.0) as i32;
        // Bumps this small do not show, and working them out cost a hair-thin bristle more than the rest of it.
        let rough = if d.dual || d.r * rough * ROUGH_REACH < UNSEEN_BUMP { 0.0 } else { rough };
        if turn.0 != d.angle {
            turn = (d.angle, d.angle.sin_cos());
        }
        let (s, c) = turn.1;
        let ry = (d.r * d.round).max(0.3);
        let sure = SureParts::of(d.r.max(0.4), d.round, rough, hard);
        let (ex, ey) = half_box(d, &sure, rough, (s, c));
        let (x0, x1) = (floor_rest(d.x - ex).0.max(area.0 as i32), ceil(d.x + ex).min(area.2 as i32));
        let (y0, y1) = (floor_rest(d.y - ey).0.max(area.1 as i32), ceil(d.y + ey).min(area.3 as i32));
        if x0 > x1 || y0 > y1 {
            continue;
        }
        let (x0, x1, y0, y1) = (x0 as usize, x1 as usize, y0 as usize, y1 as usize);
        touched = Some(touched.map_or((x0, y0, x1, y1), |t| (t.0.min(x0), t.1.min(y0), t.2.max(x1), t.3.max(y1))));
        let tip = if d.dual {
            &pics.dual
        } else if pics.anim.len() > 1 {
            &pics.anim[d.frame as usize % pics.anim.len()]
        } else {
            &pics.tip
        };
        // How many tip pixels one canvas pixel spans, along the tip's more squeezed side.
        let tip_texels = if smooth_round && pics.tint.is_none() {
            1.0
        } else {
            (tip.full().w as f32 / (2.0 * d.r.max(0.1))).max(tip.full().h as f32 / (2.0 * ry))
        };
        let tip_pic = tip.drawn(tip_texels);
        let turned = grain.turned(d);
        // How much the stamp covers at a pixel after tip, grain and paper, or SKIP where it lays nothing. It reads
        // only the stamp and the pictures, so a big stamp's pixels are worked out on every core.
        // The pixel's place in the stamp: its offset from the middle, and in the tip's own unit square (-1 to 1).
        let local = |x: usize, y: usize| -> (f32, f32, f32, f32) {
            let (mut dx, mut dy) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
            if rough > 0.0 {
                // A rough edge reads the tip nearer its middle where the edge pushes out, further where it pulls in.
                // The bumps are placed in the tip's own turn, so a mirrored stamp mirrors them.
                let (tx, ty) = (dx * c + dy * s, -dx * s + dy * c);
                let a = ty.atan2(tx) * if d.fx != d.fy { -1.0 } else { 1.0 };
                let k = 1.0 / (1.0 + rough_edge(a, d.seed) * rough * ROUGH_REACH * 2.0);
                dx *= k;
                dy *= k;
            }
            let mut lx = (dx * c + dy * s) / d.r;
            let mut ly = (-dx * s + dy * c) / ry;
            if d.fx {
                lx = -lx;
            }
            if d.fy {
                ly = -ly;
            }
            (dx, dy, lx, ly)
        };
        // Many brushes have none of these settings on.
        let round_specks = round_tip && density < 0.999;
        let plain = !(round_specks || hatch.is_some() || grid.is_some() || speckle > 0.0 || d.sharp > 0.0 || grain_on || paper.is_some());
        // What the brush's texture settings and the paper make of the tip's coverage `m` at a pixel, or SKIP.
        let textured = |mut m: f32, x: usize, y: usize| -> f32 {
            if round_specks && dice(x as i32, y as i32, d.seed ^ 0x5DEE_CE66) > density {
                return SKIP;
            }
            if let Some(h) = &hatch {
                m *= h.at(x as f32 + 0.5, y as f32 + 0.5, d.r);
            }
            if let Some(g) = &grid {
                m *= g.at(x as f32 + 0.5, y as f32 + 0.5, d.r);
            }
            if m <= 0.002 {
                return SKIP;
            }
            // Specks a pixel wide on small stamps, a little bigger on big ones, so they read as texture, not noise.
            if speckle > 0.0 && dice(x as i32 / speck, y as i32 / speck, d.seed) < speckle * 0.85 {
                return SKIP;
            }
            if d.sharp > 0.0 {
                // A threshold over the tip; Soften edge widens the step it makes.
                m = ((m - d.sharp) / (d.soft + 0.02) + 0.5).clamp(0.0, 1.0);
                if m <= 0.002 {
                    return SKIP;
                }
            }
            if grain_on {
                let g = grain.at(&grain_pic, x as f32, y as f32, d, turned);
                let dep = d.depth.min(1.0);
                m = match tblend {
                    1 => (m - (1.0 - g) * dep).max(0.0),
                    2 => m.min(1.0 - dep + g * dep),
                    3 => {
                        let o = if g < 0.5 { 2.0 * m * g } else { 1.0 - 2.0 * (1.0 - m) * (1.0 - g) };
                        m + (o - m) * dep
                    }
                    4 => (m / (1.0 - g * 0.9 * dep)).min(1.0),
                    5 => (1.0 - (1.0 - m) / (g * dep + (1.0 - dep)).max(0.05)).max(0.0),
                    6 => (m + g * dep - dep).max(0.0),
                    7..=9 => (((m + g) - 1.0) * (1.0 + 3.0 * dep) + 0.5 - 0.5 * (1.0 - dep)).clamp(0.0, 1.0),
                    10 => {
                        if g * dep > (1.0 - m) {
                            m
                        } else {
                            m * (1.0 - dep)
                        }
                    }
                    // Linear dodge adds the texture's light to the stroke.
                    11 => (m + g * dep).min(1.0),
                    // Hard mix, halfway back towards the stroke (Krita's Hard mix softer, reimplemented from its docs;
                    // the exact curve is not checked against Krita yet).
                    12 => {
                        let hard = (((m + g) - 1.0) * (1.0 + 3.0 * dep) + 0.5 - 0.5 * (1.0 - dep)).clamp(0.0, 1.0);
                        m + (hard - m) * 0.5
                    }
                    // These two only tint the colour (see `tone`); the stroke's shape stays as it is.
                    15 | 16 => m,
                    // Height (Photoshop): like Subtract, but the strength is stretched, so 0.1 is as strong as Subtract
                    // at 1 and the stroke can cover fully in one pass (Krita docs; the exact curve is unchecked).
                    13 => (m - (1.0 - g) * (dep * 10.0).min(1.0)).max(0.0),
                    // Linear height (Photoshop): the same, with Multiply for softer steps.
                    14 => (m - (1.0 - g) * (dep * 10.0).min(1.0)).max(0.0) * (1.0 - dep + g * dep),
                    _ => m * (1.0 - dep + g * dep),
                };
            }
            if let Some(range) = cut_brush {
                m = cut(m, range);
                if m <= 0.002 {
                    return SKIP;
                }
            }
            if let Some(p) = paper {
                m = p.catch(m, x as f32 + 0.5, y as f32 + 0.5);
                if m <= 0.0 {
                    return SKIP;
                }
            }
            m
        };
        let at = |x: usize, y: usize| -> f32 {
            let (px, py) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
            let part = if smooth_round { sure.at(px, py, (s, c)) } else { None };
            if part == Some(false) {
                return SKIP;
            }
            let whole = part == Some(true);
            let (dx, dy, lx, ly) = if whole { (px, py, 0.0, 0.0) } else { local(x, y) };
            if !smooth_round && (lx.abs() > 1.0 || ly.abs() > 1.0) {
                return SKIP;
            }
            let m = if whole {
                1.0
            } else if smooth_round {
                tip_cover(dx, dy, d.r.max(0.4), d.round, (s, c), hard)
            } else if round_tip && !d.dual {
                let rr = (lx * lx + ly * ly).sqrt() / spike_reach(lx, ly, spikes);
                let edge = 1.0 / d.r.max(0.5);
                if gauss && hard < 0.999 {
                    round_fall(rr, hard, true) * ((1.0 - rr) / edge + 0.5).clamp(0.0, 1.0)
                } else if hard >= 0.999 {
                    ((1.0 - rr) / edge + 0.5).clamp(0.0, 1.0)
                } else {
                    ((1.0 - rr) / (1.0 - hard).max(edge)).clamp(0.0, 1.0).powf(1.4)
                }
            } else if let (Some(t), true) = (&pics.tint, tip_mode > 0 && !d.dual) {
                // A coloured tip is as solid as its own alpha.
                t.a.sample(lx * 0.5 + 0.5, ly * 0.5 + 0.5, false, tip_texels)
            } else {
                tip_pic.sample(lx * 0.5 + 0.5, ly * 0.5 + 0.5, false)
            };
            if m <= 0.002 {
                return SKIP;
            }
            if d.dual || plain { m } else { textured(m, x, y) }
        };
        // The colour of the pixel the stamp covers by `m`: the brush colour, or what a coloured tip, a tinting texture
        // or a pattern colour source makes of it.
        let tone = |x: usize, y: usize, m: f32| -> [f32; 3] {
            let mut col = d.col;
            if !colourful {
                return col;
            }
            if tip_mode > 0 && !d.dual {
                let (_, _, lx, ly) = local(x, y);
                let (u, v) = (lx * 0.5 + 0.5, ly * 0.5 + 0.5);
                let (rgb, light) = match &pics.tint {
                    Some(t) => {
                        let s = |p: &Mips| p.sample(u, v, false, tip_texels);
                        let c = [s(&t.r), s(&t.g), s(&t.b)];
                        (Some(c), c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11)
                    }
                    // A tip without a picture of its own reads its soft edge as the lightness.
                    None => (None, m),
                };
                match (tip_mode, rgb) {
                    (1, Some(c)) => col = c,
                    (2, _) => col = lightened(col, light, strength),
                    (3, _) => col = mixed(col, mixed(d.col, d.col2, light), strength),
                    _ => {}
                }
            }
            if tex_tint || pattern {
                let g = grain.at(&grain_pic, x as f32, y as f32, d, turned);
                if pattern {
                    col = mixed(col, d.col2, g);
                }
                if tex_tint {
                    let dep = d.depth.min(1.0);
                    col = if tblend == settings::TEX_TINT { lightened(col, g, dep) } else { mixed(col, mixed(d.col, d.col2, g), dep) };
                }
            }
            col
        };
        if let Some((_, pic)) = lifted.as_mut().filter(|_| !d.dual) {
            // A tip that is a picture, or a big smooth round one, is worked out a row at a time.
            let pictured = !round_tip && rough <= 0.0 && !(pics.tint.is_some() && tip_mode > 0);
            let round = smooth_round && rough <= 0.0 && ry >= SAMPLED_RADIUS;
            let cover = |y: usize, line: &mut [f32]| {
                if round {
                    tip_cover_row((x0 as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y), d.r, d.round, (s, c), hard, line);
                } else if pictured {
                    let place = |x: usize| {
                        let (_, _, lx, ly) = local(x, y);
                        (lx * 0.5 + 0.5, ly * 0.5 + 0.5)
                    };
                    tip_pic.sample_row(place(x0), place(x1), line);
                } else {
                    (x0..).zip(line).for_each(|(x, v)| *v = at(x, y));
                    return;
                }
                for (x, v) in (x0..).zip(line) {
                    *v = if *v <= 0.002 {
                        SKIP
                    } else if plain {
                        *v
                    } else {
                        textured(*v, x, y)
                    };
                }
            };
            if let Some(df) = deform {
                df.stamp(pic, d, &cover, (x0, y0, x1, y1));
            } else {
                // Gradient smudge: the tip's colours are smeared in as well, at the Smear colour rate.
                smear_stamp(pic, d, &cover, (x0, y0, x1, y1), &smudge, (&tone, smear_colour));
            }
            continue;
        }
        let small = if smooth_round && rough <= 0.0 { SmallTip::of(d.r.max(0.4), d.round, (s, c), hard) } else { None };
        for y in y0..=y1 {
            let inside = small.as_ref().map(|tip| tip.row(d.x - x0 as f32, y as f32 + 0.5 - d.y));
            let (from, to) = if let Some(inside) = &inside {
                let on = inside.pixels();
                (x0 + on.start.max(0) as usize, (x1 + 1).min(x0 + on.end.max(0) as usize))
            } else if smooth_round {
                let half = sure.half_row(y as f32 + 0.5 - d.y);
                (x0.max((d.x - half - 0.5).max(0.0) as usize), (x1 + 1).min((d.x + half + 0.5).max(0.0) as usize))
            } else {
                (x0, x1 + 1)
            };
            for x in from..to {
                // Paint that already has the stamp's opacity takes no more: a bristle brush covers most pixels many times.
                let laid = if d.dual { 0.0 } else { buf.laid(x, y) };
                if laid > 0.0 && laid >= d.cap {
                    continue;
                }
                let m = match &inside {
                    Some(inside) => match inside.share((x - x0) as i32) {
                        0.0 => SKIP,
                        m if plain || d.dual => m,
                        m => textured(m, x, y),
                    },
                    None => at(x, y),
                };
                if m < 0.0 {
                    continue;
                }
                let Some(mut px) = buf.get(x, y) else { continue };
                if d.dual {
                    px.dual = px.dual.max(m);
                    buf.set(x, y, px);
                    continue;
                }
                let a = px.a;
                let ink = if colourful { tone(x, y, m) } else { d.col };
                // Flow: each stamp closes part of the gap to the stroke's strength, so a stroke darkens where it
                // crosses itself but never past its opacity; full flow paints straight at it.
                let flow = d.alpha.clamp(0.01, 1.0);
                let na = if flow >= 0.999 { a.max(m * d.cap) } else { a + m * flow * (d.cap - a).max(0.0) };
                // Flow only approaches the opacity: close enough counts as there, or a few percent of the colour
                // below would always show (and Pigment mixing makes even a few percent visible).
                let na = if m >= 0.999 && d.cap - na < NEARLY_COVERED { d.cap.max(na) } else { na };
                if na <= a {
                    continue;
                }
                let was = if a > 0.0 { px.c.map(|v| v / a) } else { ink };
                let t = (na - a) / na;
                px.c = [0, 1, 2].map(|k| (was[k] + (ink[k] - was[k]) * t) * na);
                px.a = na;
                buf.set(x, y, px);
            }
        }
    }
    if let Some((_, done)) = lifted {
        buf.put_back(&done);
    }
    touched
}

/// No pixel further than this from a stamp's middle is changed by it, whatever its shape and turn.
pub fn stamp_reach(b: &Brush) -> impl Fn(&Dab) -> f32 + use<> {
    let grow = std::f32::consts::SQRT_2 * (1.0 + b.num(key::ROUGH_EDGE) / 100.0 * ROUGH_REACH);
    move |d| d.r.max(d.r * d.round).max(0.4) * grow + 2.0
}

/// Whether the brush's stamps read the picture around a pixel (smearing and deforming ones), so the stroke cannot be
/// laid in separate parts.
pub fn moves_pixels(b: &Brush) -> bool {
    Smudge::of(b).amount > 0.0 || Deform::of(b).is_some()
}
