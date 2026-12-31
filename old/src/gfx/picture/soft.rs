use super::buf::{PixBuf, Rect};
use crate::gfx::brush::live;
use crate::gfx::brush::model::Brush;

pub use crate::gfx::brush::kiln::Soft;
pub use crate::gfx::brush::live::{Group, Paints, Source, erased, over};

/// A smooth-brush stroke on Paint's picture, drawn by the shared brush engine (`gfx::brush::live`).
pub struct Stroke(live::Stroke);

fn clip(r: Option<Rect>) -> live::Clip {
    r.map(|r| [r.x, r.y, r.w, r.h])
}

impl Stroke {
    /// The mirrored copies of one stroke share a `Group`, so they match and paint as one.
    pub fn new(brush: &Brush, at: (f32, f32), colour: [u8; 3], second: [u8; 3], erase: bool, keep_alpha: bool, group: &Group) -> Stroke {
        Stroke(live::Stroke::new(brush, at, colour, second, erase, keep_alpha, group))
    }
    /// Blends in `space` (the canvas's setting, card 238).
    pub fn blend_in(&mut self, space: crate::util::color::BlendSpace) {
        self.0.blend_in(space);
    }
    /// How the pen leans (`platform::tablet::Lean`), for the next stamps.
    pub fn lean(&mut self, lean: crate::platform::tablet::Lean) {
        self.0.lean(lean.tilt, lean.az);
    }
    /// The pen's barrel rotation and wheel (`platform::tablet::barrel`), for the next stamps.
    pub fn barrel(&mut self, barrel: crate::platform::tablet::Barrel) {
        self.0.barrel(barrel.rot, barrel.tang);
    }
    /// How fast the hand moves (logical pixels per second), for the next stamps.
    pub fn pace(&mut self, on_screen: f32) {
        self.0.pace(on_screen);
    }
    pub fn dab(&mut self, b: &mut PixBuf, at: (f32, f32), pressure: f32, sel: Option<Rect>) {
        self.0.dab(b, at, pressure, clip(sel));
    }
    /// A still pen: an airbrush brush adds paint where it is. Returns whether the brush airbrushes.
    pub fn rest(&mut self, b: &mut PixBuf, pressure: f32, sel: Option<Rect>) -> bool {
        self.0.rest(b, pressure, clip(sel))
    }
    /// `follow`, and the picture shows it.
    #[cfg(test)]
    pub fn move_to(&mut self, b: &mut PixBuf, to: (f32, f32), pressure: f32, sel: Option<Rect>, steady: bool) {
        self.0.move_to(b, to, pressure, clip(sel), steady);
    }
    /// The pen moved: `show_together` shows every point a frame got at once. `steady` false skips the steadying, for the
    /// first and last points of a stroke.
    pub fn follow(&mut self, b: &mut PixBuf, to: (f32, f32), pressure: f32, sel: Option<Rect>, steady: bool) {
        self.0.follow(b, to, pressure, clip(sel), steady);
    }
    /// Shows the frame's paint, up to the pointer. `copies` are the mirrored copies of one stroke.
    pub fn show_together<'a>(copies: impl Iterator<Item = &'a mut Stroke>, b: &mut PixBuf, sel: Option<Rect>) {
        let mut copies: Vec<&mut live::Stroke> = copies.map(|s| &mut s.0).collect();
        live::Stroke::show_together(&mut copies, b, clip(sel));
    }
    /// The stroke turns sharply here: the curve between pen points does not round the corner.
    pub fn corner(&mut self, b: &mut PixBuf, sel: Option<Rect>) {
        self.0.corner(b, clip(sel));
    }
    /// Whether the brush wants every layer flattened for it to look at (a wet brush set to sample all layers).
    pub fn wants_flat(brush: &Brush) -> bool {
        live::Stroke::wants_flat(brush)
    }
    /// Whether the brush needs the paint that is there already: it moves, mixes or copies it.
    pub fn works_on_paint(brush: &Brush) -> bool {
        use crate::gfx::brush::{engine, settings::key};
        brush.on(key::WET_ON) || engine::carries_no_paint(brush) || !matches!(Paints::of(brush), Paints::Colour | Paints::Dither)
    }
    /// Whether the brush's paint goes on to the next stroke (a wet brush that is not cleaned).
    pub fn keeps_paint(brush: &Brush) -> bool {
        live::Stroke::keeps_paint(brush)
    }
    /// The canvas's paper texture, which the stamps catch on (QA-0206).
    pub fn on_paper(&mut self, paper: crate::gfx::brush::engine::Paper) {
        self.0.on_paper(paper);
    }
    pub fn sample_from(&mut self, flat: std::sync::Arc<crate::gfx::brush::wet::Flat>) {
        self.0.sample_from(flat);
    }
    /// Where a Clone or Heal brush copies from.
    pub fn copy_from(&mut self, source: Source) {
        self.0.copy_from(source);
    }
    /// Which of the brush and second colours are transparent (Dither erases where the pattern puts one).
    pub fn clear_colours(&mut self, main: bool, second: bool) {
        self.0.clear_colours(main, second);
    }
    pub fn resume(&mut self, c: crate::gfx::brush::wet::Carry) {
        self.0.resume(c);
    }
    pub fn carried(&self) -> Option<crate::gfx::brush::wet::Carry> {
        self.0.carried()
    }
    /// `finish_together` for one stroke on dry paper.
    pub fn finish(&mut self, b: &mut PixBuf, sel: Option<Rect>) {
        self.0.finish(b, clip(sel));
    }
    /// The pen lifted (taper end, wet edges), on paper earlier strokes may have left wet (`now` in seconds), for watercolour bleed (QA-0208).
    /// `copies` are the mirrored copies of one stroke.
    pub fn finish_together<'a>(
        copies: impl Iterator<Item = &'a mut Stroke>,
        b: &mut PixBuf,
        sel: Option<Rect>,
        damp: &mut crate::gfx::brush::wet::Damp,
        now: f64,
    ) {
        let mut copies: Vec<&mut live::Stroke> = copies.map(|s| &mut s.0).collect();
        live::Stroke::finish_together(&mut copies, b, clip(sel), damp, now);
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
/// rectangle and round ends on a line; otherwise corners and ends are square. `colour` None erases the shape
/// (the transparent colour, QA-0045).
pub fn smooth_shape(
    b: &mut PixBuf,
    what: Outline,
    from: (f32, f32),
    to: (f32, f32),
    width: f32,
    filled: bool,
    round: bool,
    colour: Option<[u8; 3]>,
    clip: Option<Rect>,
    space: crate::util::color::BlendSpace,
) {
    smooth_shape_with(b, what, from, to, width, filled, round, colour, clip, true, space);
}

/// `cull` off scans the whole bounding box: the reference the tests compare the culled spans with.
pub(crate) fn smooth_shape_with(
    b: &mut PixBuf,
    what: Outline,
    from: (f32, f32),
    to: (f32, f32),
    width: f32,
    filled: bool,
    round: bool,
    colour: Option<[u8; 3]>,
    clip: Option<Rect>,
    cull: bool,
    space: crate::util::color::BlendSpace,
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
    // Flat line ends stick out at the corners of the stroke's rectangle, up to half a width times root two.
    let reach = half * if round { 1.0 } else { std::f32::consts::SQRT_2 } + 2.0;
    for y in area.y..area.y + area.h {
        // Only the pixels near the outline are worked out: a long diagonal line or a big hollow box would otherwise
        // test every pixel of its bounding box on each pointer move.
        let py = y as f32 + 0.5;
        let spans: [(i32, i32); 2] = match what {
            _ if !cull => [(area.x, area.x + area.w), (0, 0)],
            Outline::Line => {
                let dy = to.1 - from.1;
                let (t0, t1) = if dy.abs() < 1e-4 {
                    (0.0, 1.0)
                } else {
                    let (u, v) = ((py - reach - from.1) / dy, (py + reach - from.1) / dy);
                    (u.min(v).clamp(0.0, 1.0), u.max(v).clamp(0.0, 1.0))
                };
                let (xa, xb) = (from.0 + (to.0 - from.0) * t0, from.0 + (to.0 - from.0) * t1);
                [((xa.min(xb) - reach).floor() as i32, (xa.max(xb) + reach).ceil() as i32), (0, 0)]
            }
            Outline::Rect if !filled && (py - cy).abs() < ry - reach && rx > reach * 1.5 => [
                ((lo.0 - reach).floor() as i32, (lo.0 + reach).ceil() as i32),
                ((hi.0 - reach).floor() as i32, (hi.0 + reach).ceil() as i32),
            ],
            _ => [(area.x, area.x + area.w), (0, 0)],
        };
        for (x0, x1) in spans {
            let (x0, x1) = (x0.max(area.x), x1.min(area.x + area.w));
            if x0 >= x1 {
                continue;
            }
            for x in x0..x1 {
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
                let px = match colour {
                    Some(c) => over(b.get(x, y), c, cover, false, space),
                    None => erased(b.get(x, y), cover),
                };
                b.put(x, y, px);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/soft/tests.rs"]
mod tests;
