use super::buf::{PixBuf, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Soft { pub size: f32, pub hardness: f32, pub opacity: f32, pub flow: f32, pub spacing: f32, pub steady: f32, pub pressure_size: bool, pub pressure_opacity: bool }
impl Default for Soft { fn default() -> Self { Soft { size: 12.0, hardness: 0.85, opacity: 1.0, flow: 1.0, spacing: 0.08, steady: 0.3, pressure_size: true, pressure_opacity: false } } }

pub const PRESETS: [(&str, &str, Soft); 5] = [
    ("Ink pen", "Crisp, smooth edge for line art", Soft { size: 6.0, hardness: 0.95, opacity: 1.0, flow: 1.0, spacing: 0.05, steady: 0.45, pressure_size: true, pressure_opacity: false }),
    ("Soft pencil", "Grainless sketching that darkens as you go over it", Soft { size: 4.0, hardness: 0.6, opacity: 0.85, flow: 0.35, spacing: 0.08, steady: 0.15, pressure_size: true, pressure_opacity: true }),
    ("Paint brush", "Round brush with a gentle edge", Soft { size: 28.0, hardness: 0.7, opacity: 1.0, flow: 0.6, spacing: 0.08, steady: 0.2, pressure_size: true, pressure_opacity: true }),
    ("Airbrush", "Builds colour up slowly with a very soft edge", Soft { size: 80.0, hardness: 0.0, opacity: 1.0, flow: 0.08, spacing: 0.06, steady: 0.1, pressure_size: false, pressure_opacity: true }),
    ("Marker", "Flat see-through colour that does not build up in one stroke", Soft { size: 18.0, hardness: 0.9, opacity: 0.55, flow: 1.0, spacing: 0.06, steady: 0.2, pressure_size: false, pressure_opacity: false }),
];

pub fn coverage(distance: f32, radius: f32, hardness: f32) -> f32 {
    let edge = (radius - distance + 0.5).clamp(0.0, 1.0);
    let core = radius * hardness.clamp(0.0, 1.0);
    if distance <= core || radius <= 1.0 { return edge; }
    let t = ((distance - core) / (radius - core).max(0.001)).clamp(0.0, 1.0);
    edge.min(1.0 - t * t * (3.0 - 2.0 * t)).max(0.0)
}

pub fn over(under: [u8; 4], colour: [u8; 3], alpha: f32, keep_alpha: bool) -> [u8; 4] {
    let da = under[3] as f32 / 255.0;
    let sa = alpha.clamp(0.0, 1.0);
    if keep_alpha { let c: [u8; 3] = std::array::from_fn(|k| (under[k] as f32 + (colour[k] as f32 - under[k] as f32) * sa).round() as u8); return [c[0], c[1], c[2], under[3]]; }
    let out = sa + da * (1.0 - sa);
    if out <= 0.0 { return [0; 4]; }
    let c: [u8; 3] = std::array::from_fn(|k| ((colour[k] as f32 * sa + under[k] as f32 * da * (1.0 - sa)) / out).round().clamp(0.0, 255.0) as u8);
    [c[0], c[1], c[2], (out * 255.0).round() as u8]
}
pub fn erased(under: [u8; 4], amount: f32) -> [u8; 4] { let a = (under[3] as f32 * (1.0 - amount.clamp(0.0, 1.0))).round() as u8; if a == 0 { [0; 4] } else { [under[0], under[1], under[2], a] } }

pub struct Stroke { base: HashMap<(i32, i32), [u8; 4]>, mask: HashMap<(i32, i32), f32>, pub erase: bool, pub colour: [u8; 3], pub keep_alpha: bool, last: (f32, f32), pub pen: (f32, f32), left: f32, force: f32 }

impl Stroke {
    pub fn new(at: (f32, f32), colour: [u8; 3], erase: bool, keep_alpha: bool) -> Stroke { Stroke { base: HashMap::new(), mask: HashMap::new(), erase, colour, keep_alpha, last: at, pen: at, left: 0.0, force: 1.0 } }
    pub fn dab(&mut self, b: &mut PixBuf, brush: &Soft, at: (f32, f32), pressure: f32, clip: Option<Rect>) {
        let force = pressure.clamp(0.0, 1.0);
        self.force = force;
        let radius = (brush.size * if brush.pressure_size { 0.2 + 0.8 * force } else { 1.0 } * 0.5).max(0.4);
        let strength = brush.opacity.clamp(0.0, 1.0) * if brush.pressure_opacity { 0.15 + 0.85 * force } else { 1.0 };
        let r = radius.ceil() as i32 + 1; let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
        for y in (cy - r).max(0)..(cy + r + 1).min(b.h) { for x in (cx - r).max(0)..(cx + r + 1).min(b.w) {
            if clip.is_some_and(|c| !c.contains(x, y)) { continue; }
            let d = ((x as f32 + 0.5 - at.0).powi(2) + (y as f32 + 0.5 - at.1).powi(2)).sqrt();
            let cover = coverage(d, radius, brush.hardness) * radius.min(1.0);
            if cover <= 0.002 { continue; }
            let under = *self.base.entry((x, y)).or_insert_with(|| b.get(x, y));
            let m = self.mask.entry((x, y)).or_insert(0.0);
            let flow = brush.flow.clamp(0.01, 1.0);
            let added = if flow >= 0.999 { cover * strength } else { *m + cover * flow * (strength - *m).max(0.0) };
            if added <= *m { continue; }
            *m = added;
            let px = if self.erase { erased(under, *m) } else { over(under, self.colour, *m, self.keep_alpha) };
            b.put(x, y, px);
        } }
    }
    pub fn move_to(&mut self, b: &mut PixBuf, brush: &Soft, to: (f32, f32), pressure: f32, clip: Option<Rect>) {
        let follow = 1.0 - brush.steady.clamp(0.0, 0.95);
        let to = (self.pen.0 + (to.0 - self.pen.0) * follow, self.pen.1 + (to.1 - self.pen.1) * follow);
        self.pen = to;
        let (dx, dy) = (to.0 - self.last.0, to.1 - self.last.1); let length = (dx * dx + dy * dy).sqrt();
        let (from, goal) = (self.force, pressure.clamp(0.0, 1.0));
        let across = brush.size * if brush.pressure_size { 0.2 + 0.8 * from.min(goal) } else { 1.0 };
        let step = (across * brush.spacing.clamp(0.01, 1.0)).max(0.5);
        let mut at = (step - self.left).max(0.0);
        while at <= length { let t = at / length.max(1e-6); self.dab(b, brush, (self.last.0 + dx * t, self.last.1 + dy * t), from + (goal - from) * t, clip); at += step; }
        self.left = length - (at - step); self.last = to; self.force = goal;
    }
}

fn segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 { crate::geom::segment_distance(p.into(), a.into(), b.into()) }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Outline { Line, Rect, Ellipse }
pub fn smooth_shape(b: &mut PixBuf, what: Outline, from: (f32, f32), to: (f32, f32), width: f32, filled: bool, colour: [u8; 3], clip: Option<Rect>) {
    let half = (width * 0.5).max(0.5);
    let (lo, hi) = ((from.0.min(to.0), from.1.min(to.1)), (from.0.max(to.0), from.1.max(to.1)));
    let (cx, cy, rx, ry) = ((lo.0 + hi.0) * 0.5, (lo.1 + hi.1) * 0.5, ((hi.0 - lo.0) * 0.5).max(0.01), ((hi.1 - lo.1) * 0.5).max(0.01));
    let area = Rect::new((lo.0 - half - 2.0).floor() as i32, (lo.1 - half - 2.0).floor() as i32, (hi.0 - lo.0 + width + 5.0).ceil() as i32, (hi.1 - lo.1 + width + 5.0).ceil() as i32).clip(b.w, b.h);
    for y in area.y..area.y + area.h { for x in area.x..area.x + area.w {
        if clip.is_some_and(|c| !c.contains(x, y)) { continue; }
        let p = (x as f32 + 0.5, y as f32 + 0.5);
        let signed = match what {
            Outline::Line => segment(p, from, to) - half,
            Outline::Rect => { let (qx, qy) = ((p.0 - cx).abs() - rx, (p.1 - cy).abs() - ry); let inside_out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0); if filled { inside_out } else { inside_out.abs() - half } }
            Outline::Ellipse => { let (ux, uy) = ((p.0 - cx) / rx, (p.1 - cy) / ry); let k0 = (ux * ux + uy * uy).sqrt(); let k1 = (ux * ux / (rx * rx) + uy * uy / (ry * ry)).sqrt(); let d = if k1 < 1e-6 { -rx.min(ry) } else { k0 * (k0 - 1.0) / k1 }; if filled { d } else { d.abs() - half } }
        };
        let cover = (0.5 - signed).clamp(0.0, 1.0); if cover <= 0.003 { continue; }
        let px = over(b.get(x, y), colour, cover, false); b.put(x, y, px);
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn buf() -> PixBuf { PixBuf::new(64, 64, vec![0; 64 * 64 * 4]) }
    fn alphas(b: &PixBuf) -> Vec<u8> { b.px.chunks(4).map(|p| p[3]).collect() }
    #[test] fn smooth_strokes_have_soft_edges_no_gaps_and_stay_under_their_opacity() {
        let brush = Soft { size: 9.0, hardness: 0.9, opacity: 0.5, steady: 0.0, pressure_size: false, ..Soft::default() };
        let mut b = buf(); b.begin(); let mut s = Stroke::new((8.0, 32.0), [255, 0, 0], false, false); s.dab(&mut b, &brush, (8.0, 32.0), 1.0, None);
        for x in [24.0, 56.0, 8.0, 56.0] { s.move_to(&mut b, &brush, (x, 32.0), 1.0, None); }
        for x in 10..54 { assert!(b.get(x, 31)[3] >= 120, "gap at {x}: {}", b.get(x, 31)[3]); }
        let a = alphas(&b); assert!(a.iter().all(|v| *v <= 128), "going back and forth in one stroke must not pass the opacity"); assert!(a.iter().any(|v| *v > 8 && *v < 100), "edges are anti-aliased");
        assert!(b.end() && b.undo()); assert!(alphas(&b).iter().all(|v| *v == 0));
    }
    #[test] fn easing_off_the_pen_thins_the_line_smoothly_with_no_blob_at_the_end() {
        let brush = Soft { size: 20.0, hardness: 1.0, steady: 0.0, ..Soft::default() };
        let mut b = buf(); b.begin(); let mut s = Stroke::new((6.0, 32.0), [255, 0, 0], false, false); s.dab(&mut b, &brush, (6.0, 32.0), 1.0, None);
        s.move_to(&mut b, &brush, (30.0, 32.0), 1.0, None); s.move_to(&mut b, &brush, (54.0, 32.0), 0.1, None); s.move_to(&mut b, &brush, (54.0, 32.0), 0.1, None);
        let thick = |x: i32| (0..64).filter(|y| b.get(x, *y)[3] > 128).count() as i32;
        let widths: Vec<i32> = (36..=54).map(thick).collect();
        assert!(widths.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] <= 3), "steps or a blob: {widths:?}");
        assert!(widths[widths.len() - 1] < widths[0], "{widths:?}");
    }
    #[test] fn flow_builds_up_pressure_thins_and_erasing_and_alpha_lock_work() {
        let soft = Soft { size: 20.0, hardness: 0.0, flow: 0.1, steady: 0.0, pressure_size: false, ..Soft::default() };
        let mut b = buf(); let mut s = Stroke::new((32.0, 32.0), [0, 0, 0], false, false); s.dab(&mut b, &soft, (32.0, 32.0), 1.0, None); let once = b.get(32, 32)[3]; for _ in 0..10 { s.dab(&mut b, &soft, (32.0, 32.0), 1.0, None); } assert!(b.get(32, 32)[3] > once + 80);
        let pen = Soft { size: 20.0, steady: 0.0, ..Soft::default() }; let width = |p: f32| { let mut b = buf(); Stroke::new((32.0, 32.0), [0; 3], false, false).dab(&mut b, &pen, (32.0, 32.0), p, None); (0..64).filter(|x| b.get(*x, 32)[3] > 0).count() }; assert!(width(0.1) * 2 < width(1.0));
        let mut b = PixBuf::new(16, 16, [10u8, 20, 30, 255].repeat(256)); Stroke::new((8.0, 8.0), [0; 3], true, false).dab(&mut b, &Soft { size: 6.0, ..Soft::default() }, (8.0, 8.0), 1.0, None); assert_eq!(b.get(8, 8), [0; 4]); assert_eq!(b.get(0, 0), [10, 20, 30, 255]);
        let mut half = buf(); half.put(5, 5, [0, 0, 0, 100]); Stroke::new((5.5, 5.5), [255, 255, 255], false, true).dab(&mut half, &Soft { size: 8.0, ..Soft::default() }, (5.5, 5.5), 1.0, None); assert_eq!(half.get(5, 5), [255, 255, 255, 100]); assert_eq!(half.get(6, 6)[3], 0);
    }
    #[test] fn smooth_shapes_are_filled_or_outlined_with_antialiasing() {
        for what in [Outline::Line, Outline::Rect, Outline::Ellipse] {
            let mut b = buf(); smooth_shape(&mut b, what, (10.3, 12.7), (50.1, 44.9), 3.0, false, [1, 2, 3], None);
            let a = alphas(&b); assert!(a.iter().any(|v| *v == 255), "{what:?}"); assert!(a.iter().any(|v| *v > 10 && *v < 245), "{what:?} has smooth edges");
            if what != Outline::Line { assert_eq!(b.get(30, 28)[3], 0, "{what:?} outline is hollow"); let mut f = buf(); smooth_shape(&mut f, what, (10.0, 12.0), (50.0, 44.0), 3.0, true, [1, 2, 3], None); assert_eq!(f.get(30, 28)[3], 255); }
        }
    }
}
