use super::buf::{PixBuf, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Soft {
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub flow: f32,
    pub spacing: f32,
    pub steady: f32,
    pub pressure_size: bool,
    pub pressure_opacity: bool,
    /// The tip's width across its angle as a part of its size: 1 is round, lower is a flat, calligraphy tip.
    pub roundness: f32,
    /// The flat tip's angle in degrees.
    pub angle: f32,
}
impl Default for Soft {
    fn default() -> Self {
        ROUND
    }
}

const ROUND: Soft = Soft {
    size: 12.0,
    hardness: 0.85,
    opacity: 1.0,
    flow: 1.0,
    spacing: 0.08,
    steady: 0.3,
    pressure_size: true,
    pressure_opacity: false,
    roundness: 1.0,
    angle: 45.0,
};

/// Groups in the Brushes panel, in order.
pub const GROUPS: [&str; 5] = ["Ink", "Pencil", "Paint", "Airbrush and markers", "Calligraphy"];

pub struct Preset {
    pub name: &'static str,
    pub tip: &'static str,
    pub group: &'static str,
    pub brush: Soft,
}
const fn preset(name: &'static str, tip: &'static str, group: &'static str, brush: Soft) -> Preset {
    Preset { name, tip, group, brush }
}

pub const PRESETS: [Preset; 12] = [
    preset("Hard round", "Plain round brush with a crisp edge", "Ink", Soft { size: 12.0, hardness: 1.0, ..ROUND }),
    preset("Ink pen", "Crisp, smooth edge for line art", "Ink", Soft { size: 6.0, hardness: 0.95, spacing: 0.05, steady: 0.45, ..ROUND }),
    preset(
        "Fine liner",
        "Thin line that keeps its width",
        "Ink",
        Soft { size: 3.0, hardness: 1.0, spacing: 0.05, steady: 0.4, pressure_size: false, ..ROUND },
    ),
    preset(
        "Soft pencil",
        "Grainless sketching that darkens as you go over it",
        "Pencil",
        Soft { size: 4.0, hardness: 0.6, opacity: 0.85, flow: 0.35, steady: 0.15, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Hard pencil",
        "Light, thin sketch lines",
        "Pencil",
        Soft { size: 2.0, hardness: 0.9, opacity: 0.6, flow: 0.5, steady: 0.1, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Paint brush",
        "Round brush with a gentle edge",
        "Paint",
        Soft { size: 28.0, hardness: 0.7, flow: 0.6, steady: 0.2, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Soft round",
        "Round brush that fades out to its edge",
        "Paint",
        Soft { size: 40.0, hardness: 0.0, flow: 0.5, steady: 0.1, ..ROUND },
    ),
    preset(
        "Flat brush",
        "Wide, flat bristles: broad strokes one way, thin the other",
        "Paint",
        Soft { size: 30.0, hardness: 0.8, flow: 0.7, roundness: 0.35, angle: 30.0, steady: 0.2, ..ROUND },
    ),
    preset(
        "Airbrush",
        "Builds colour up slowly with a very soft edge",
        "Airbrush and markers",
        Soft { size: 80.0, hardness: 0.0, flow: 0.08, spacing: 0.06, steady: 0.1, pressure_size: false, pressure_opacity: true, ..ROUND },
    ),
    preset(
        "Marker",
        "Flat see-through colour that does not build up in one stroke",
        "Airbrush and markers",
        Soft { size: 18.0, hardness: 0.9, opacity: 0.55, spacing: 0.06, steady: 0.2, pressure_size: false, ..ROUND },
    ),
    preset(
        "Calligraphy pen",
        "A thin flat nib at 45°: thick and thin lines from the stroke's direction",
        "Calligraphy",
        Soft { size: 16.0, hardness: 1.0, roundness: 0.18, angle: 45.0, spacing: 0.04, steady: 0.35, pressure_size: false, ..ROUND },
    ),
    preset(
        "Chisel marker",
        "A broad flat tip, see-through like a marker",
        "Calligraphy",
        Soft { size: 24.0, hardness: 0.95, opacity: 0.6, roundness: 0.4, angle: 0.0, spacing: 0.05, pressure_size: false, ..ROUND },
    ),
];

/// Below this short radius, a dab's edge is worked out from 4 × 4 points per pixel instead of one: a one-point edge
/// on a brush a few pixels wide looks stepped (QA-0008).
const SAMPLED_RADIUS: f32 = 2.5;
const SAMPLES: usize = 4;

/// How much of the pixel whose centre is (dx, dy) from the dab's centre the tip covers, 0 to 1.
/// `radius` is half the tip's length; a flat tip is `roundness` times as wide.
pub fn tip_cover(dx: f32, dy: f32, radius: f32, brush: &Soft) -> f32 {
    let roundness = brush.roundness.clamp(0.05, 1.0);
    let minor = radius * roundness;
    if minor >= SAMPLED_RADIUS {
        return edge(signed_distance(dx, dy, radius, roundness, brush.angle), minor, brush.hardness);
    }
    // Small tips: the share of points inside, each weighed by the softness.
    let mut sum = 0.0;
    for j in 0..SAMPLES {
        for i in 0..SAMPLES {
            let (ox, oy) = ((i as f32 + 0.5) / SAMPLES as f32 - 0.5, (j as f32 + 0.5) / SAMPLES as f32 - 0.5);
            let s = signed_distance(dx + ox, dy + oy, radius, roundness, brush.angle);
            if s < 0.0 {
                sum += softness(-s, minor, brush.hardness);
            }
        }
    }
    sum / (SAMPLES * SAMPLES) as f32
}

/// The distance in pixels from the tip's edge, negative inside, for a round or flat (elliptic) tip.
fn signed_distance(dx: f32, dy: f32, radius: f32, roundness: f32, angle: f32) -> f32 {
    if roundness >= 0.999 {
        return (dx * dx + dy * dy).sqrt() - radius;
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
    // The distance on the ellipse scaled to a circle, brought back to pixels along the same ray (close enough
    // near the edge, which is all the anti-aliasing needs).
    let scaled = (u * u + (v / roundness) * (v / roundness)).sqrt();
    if scaled < 1e-4 {
        return -radius * roundness;
    }
    (scaled - radius) * (u * u + v * v).sqrt() / scaled
}

/// Coverage from the signed distance: a one-pixel anti-aliased edge, faded by the softness inside it.
fn edge(signed: f32, minor: f32, hardness: f32) -> f32 {
    let aa = (0.5 - signed).clamp(0.0, 1.0);
    if aa <= 0.0 { 0.0 } else { aa * softness((-signed).max(0.0), minor, hardness) }
}

/// 1 deep inside, fading to 0 at the edge over the soft band. The band is (1 - hardness)² of the radius, so high
/// hardness stays crisp on big brushes (85 % on a 130 px brush was a 10 px blur before, QA-0008) and low hardness
/// still fades all the way in.
fn softness(depth: f32, minor: f32, hardness: f32) -> f32 {
    let h = 1.0 - hardness.clamp(0.0, 1.0);
    let band = minor * h * h;
    if band <= 1.0 {
        return 1.0;
    }
    let t = (depth / band).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn over(under: [u8; 4], colour: [u8; 3], alpha: f32, keep_alpha: bool) -> [u8; 4] {
    let da = under[3] as f32 / 255.0;
    let sa = alpha.clamp(0.0, 1.0);
    if keep_alpha {
        let c: [u8; 3] = std::array::from_fn(|k| (under[k] as f32 + (colour[k] as f32 - under[k] as f32) * sa).round() as u8);
        return [c[0], c[1], c[2], under[3]];
    }
    let out = sa + da * (1.0 - sa);
    if out <= 0.0 {
        return [0; 4];
    }
    let c: [u8; 3] =
        std::array::from_fn(|k| ((colour[k] as f32 * sa + under[k] as f32 * da * (1.0 - sa)) / out).round().clamp(0.0, 255.0) as u8);
    [c[0], c[1], c[2], (out * 255.0).round() as u8]
}
pub fn erased(under: [u8; 4], amount: f32) -> [u8; 4] {
    let a = (under[3] as f32 * (1.0 - amount.clamp(0.0, 1.0))).round() as u8;
    if a == 0 { [0; 4] } else { [under[0], under[1], under[2], a] }
}

pub struct Stroke {
    base: HashMap<(i32, i32), [u8; 4]>,
    mask: HashMap<(i32, i32), f32>,
    pub erase: bool,
    pub colour: [u8; 3],
    pub keep_alpha: bool,
    last: (f32, f32),
    pub pen: (f32, f32),
    left: f32,
    force: f32,
}

impl Stroke {
    pub fn new(at: (f32, f32), colour: [u8; 3], erase: bool, keep_alpha: bool) -> Stroke {
        Stroke { base: HashMap::new(), mask: HashMap::new(), erase, colour, keep_alpha, last: at, pen: at, left: 0.0, force: 1.0 }
    }
    pub fn dab(&mut self, b: &mut PixBuf, brush: &Soft, at: (f32, f32), pressure: f32, clip: Option<Rect>) {
        let force = pressure.clamp(0.0, 1.0);
        self.force = force;
        let radius = (brush.size * if brush.pressure_size { 0.2 + 0.8 * force } else { 1.0 } * 0.5).max(0.4);
        let strength = brush.opacity.clamp(0.0, 1.0) * if brush.pressure_opacity { 0.15 + 0.85 * force } else { 1.0 };
        let r = radius.ceil() as i32 + 1;
        let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
        for y in (cy - r).max(0)..(cy + r + 1).min(b.h) {
            for x in (cx - r).max(0)..(cx + r + 1).min(b.w) {
                if clip.is_some_and(|c| !c.contains(x, y)) {
                    continue;
                }
                let cover = tip_cover(x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1, radius, brush);
                if cover <= 0.002 {
                    continue;
                }
                let under = *self.base.entry((x, y)).or_insert_with(|| b.get(x, y));
                let m = self.mask.entry((x, y)).or_insert(0.0);
                let flow = brush.flow.clamp(0.01, 1.0);
                let added = if flow >= 0.999 { cover * strength } else { *m + cover * flow * (strength - *m).max(0.0) };
                if added <= *m {
                    continue;
                }
                *m = added;
                let px = if self.erase { erased(under, *m) } else { over(under, self.colour, *m, self.keep_alpha) };
                b.put(x, y, px);
            }
        }
    }
    pub fn move_to(&mut self, b: &mut PixBuf, brush: &Soft, to: (f32, f32), pressure: f32, clip: Option<Rect>) {
        let follow = 1.0 - brush.steady.clamp(0.0, 0.95);
        let to = (self.pen.0 + (to.0 - self.pen.0) * follow, self.pen.1 + (to.1 - self.pen.1) * follow);
        self.pen = to;
        let (dx, dy) = (to.0 - self.last.0, to.1 - self.last.1);
        let length = (dx * dx + dy * dy).sqrt();
        let (from, goal) = (self.force, pressure.clamp(0.0, 1.0));
        let across = brush.size * if brush.pressure_size { 0.2 + 0.8 * from.min(goal) } else { 1.0 };
        let step = (across * brush.spacing.clamp(0.01, 1.0)).max(0.5);
        let mut at = (step - self.left).max(0.0);
        while at <= length {
            let t = at / length.max(1e-6);
            self.dab(b, brush, (self.last.0 + dx * t, self.last.1 + dy * t), from + (goal - from) * t, clip);
            at += step;
        }
        self.left = length - (at - step);
        self.last = to;
        self.force = goal;
    }
}

fn segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    crate::geom::segment_distance(p.into(), a.into(), b.into())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outline {
    Line,
    Rect,
    Ellipse,
}
/// Signed distance to a rectangle (centre, half sizes) whose corners are rounded by `radius`; 0 radius is square.
fn rect_distance(p: (f32, f32), c: (f32, f32), rx: f32, ry: f32, radius: f32) -> f32 {
    let radius = radius.min(rx).min(ry).max(0.0);
    let (qx, qy) = ((p.0 - c.0).abs() - (rx - radius), (p.1 - c.1).abs() - (ry - radius));
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius
}

/// A line, rectangle or ellipse as one smooth, anti-aliased shape. `round` is the round tip: rounded corners on a
/// rectangle and round ends on a line; otherwise corners and ends are square.
pub fn smooth_shape(
    b: &mut PixBuf,
    what: Outline,
    from: (f32, f32),
    to: (f32, f32),
    width: f32,
    filled: bool,
    round: bool,
    colour: [u8; 3],
    clip: Option<Rect>,
) {
    let half = (width * 0.5).max(0.5);
    let (lo, hi) = ((from.0.min(to.0), from.1.min(to.1)), (from.0.max(to.0), from.1.max(to.1)));
    let (cx, cy, rx, ry) = ((lo.0 + hi.0) * 0.5, (lo.1 + hi.1) * 0.5, ((hi.0 - lo.0) * 0.5).max(0.01), ((hi.1 - lo.1) * 0.5).max(0.01));
    let area = Rect::new(
        (lo.0 - half - 2.0).floor() as i32,
        (lo.1 - half - 2.0).floor() as i32,
        (hi.0 - lo.0 + width + 5.0).ceil() as i32,
        (hi.1 - lo.1 + width + 5.0).ceil() as i32,
    )
    .clip(b.w, b.h);
    for y in area.y..area.y + area.h {
        for x in area.x..area.x + area.w {
            if clip.is_some_and(|c| !c.contains(x, y)) {
                continue;
            }
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let signed = match what {
                Outline::Line if round => segment(p, from, to) - half,
                Outline::Line => {
                    // Flat ends that stop half a width past each end point.
                    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                    let length = dx.hypot(dy).max(0.01);
                    let (ux, uy) = (dx / length, dy / length);
                    let (qx, qy) = (p.0 - (from.0 + to.0) * 0.5, p.1 - (from.1 + to.1) * 0.5);
                    let (along, across) = ((qx * ux + qy * uy).abs() - (length * 0.5 + half), (qx * uy - qy * ux).abs() - half);
                    along.max(across)
                }
                Outline::Rect if filled => rect_distance(p, (cx, cy), rx, ry, if round { half } else { 0.0 }),
                // The stroke sits on the rectangle's edge: its outer and inner borders, with square or rounded corners.
                Outline::Rect => {
                    let outer = rect_distance(p, (cx, cy), rx + half, ry + half, if round { half } else { 0.0 });
                    let inner = rect_distance(p, (cx, cy), rx - half, ry - half, 0.0);
                    if rx <= half || ry <= half { outer } else { outer.max(-inner) }
                }
                Outline::Ellipse => {
                    let (ux, uy) = ((p.0 - cx) / rx, (p.1 - cy) / ry);
                    let k0 = (ux * ux + uy * uy).sqrt();
                    let k1 = (ux * ux / (rx * rx) + uy * uy / (ry * ry)).sqrt();
                    let d = if k1 < 1e-6 { -rx.min(ry) } else { k0 * (k0 - 1.0) / k1 };
                    if filled { d } else { d.abs() - half }
                }
            };
            let cover = (0.5 - signed).clamp(0.0, 1.0);
            if cover <= 0.003 {
                continue;
            }
            let px = over(b.get(x, y), colour, cover, false);
            b.put(x, y, px);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/soft/tests.rs"]
mod tests;
