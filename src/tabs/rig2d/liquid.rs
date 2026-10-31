//! Liquid layers: a viscous ribbon of liquid along a path that grows from start to end, sags, and sends down drips.
//! Everything here is a pure, stateless function of the parameters and the time `t` (deterministic previews and exports): `prims` turns
//! the parameters into a handful of tapered capsules (target pixels, y down) that the GPU shader blends into a glossy metaball-like surface.
use crate::rig::V2;
use serde::{Deserialize, Serialize};

pub const MAX_DRIPS: u32 = 24;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Liquid {
    /// Path in layer-local pixels (y up, origin = layer centre). Two points = a straight stroke; more = a polyline.
    pub path: Vec<V2>,
    pub color: [f32; 3], pub opacity: f32, pub gloss: f32, pub edge_dark: f32,
    /// Ribbon radius in px, and how much it varies along the path (0..1).
    pub thickness: f32, pub thick_var: f32,
    /// Amount of liquid (scales ribbon, drip length and drop size), viscosity (slows and thickens everything), drip count / speed.
    pub amount: f32, pub viscosity: f32, pub drips: u32, pub drip_speed: f32,
    pub gravity: f32, pub sag: f32, pub wobble: f32,
    /// Seconds to grow from the first to the last path point, when the effect starts, and an optional seamless loop length (0 = free running).
    pub grow: f32, pub start: f32, pub loop_len: f32,
    /// How far (px) drops may fall below the lowest point of the path.
    pub fall: f32, pub seed: u32,
    /// Mode (Pour / Jet), gravity direction, look, jet and splatter settings (see liquid2.rs)
    #[serde(default)] pub v2: super::liquid2::LiquidV2,
}
impl Liquid {
    pub fn new(path: Vec<V2>, scale: f32) -> Self {
        let mut l = Liquid { path, color: [0.35, 0.78, 0.55], opacity: 0.85, gloss: 1.0, edge_dark: 0.45, thickness: 13.0 * scale, thick_var: 0.35, amount: 1.0, viscosity: 0.55, drips: 5, drip_speed: 1.0, gravity: 1.0, sag: 18.0 * scale, wobble: 0.5, grow: 1.5, start: 0.0, loop_len: 0.0, fall: 260.0 * scale, seed: 7, v2: super::liquid2::LiquidV2::scaled(scale) };
        super::liquid2::apply_preset(&mut l, "Classic"); l
    }
    fn amt(&self) -> f32 { 0.55 + 0.45 * self.amount.max(0.0) }
    /// Ribbon radius scale including the amount of liquid.
    pub fn radius(&self) -> f32 { self.thickness.max(1.0) * self.amt() }
    #[cfg(test)] pub fn path_len(&self) -> f32 { self.path.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum() }
    /// Bounding box (x0, y0, x1, y1; local y up) of everything the effect can draw, padded.
    pub fn bounds(&self) -> [f32; 4] { super::liquid2::bounds(self) }
    /// Pixel size of the layer texture.
    pub fn size(&self) -> (u32, u32) { let b = self.bounds(); (((b[2] - b[0]).ceil() as u32).clamp(8, 4096), ((b[3] - b[1]).ceil() as u32).clamp(8, 4096)) }
    /// Centre of the bounds in local coordinates; `recenter` moves the path so that this becomes the origin and returns the shift.
    pub fn centre(&self) -> V2 { let b = self.bounds(); [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0] }
    pub fn recenter(&mut self) -> V2 { let c = self.centre(); for p in &mut self.path { p[0] -= c[0]; p[1] -= c[1]; } c }
    /// A time at which the drips are well developed (used for the still preview in SETUP mode and as the baked frame of formats without animation).
    pub fn settled_t(&self) -> f32 { super::liquid2::settled_t(self) }
    /// Time (s) after `start` at which the front of the ribbon has reached fraction `u` of the path.
    pub fn arrive(&self, u: f32) -> f32 { self.start + self.grow.max(0.0) * (1.0 - (1.0 - u.clamp(0.0, 1.0)).sqrt()) }
}

pub fn pick_alpha(l: &Liquid, w: u32, h: u32) -> Vec<u8> {
    let pr = super::liquid2::prims(l, l.settled_t(), w as f32, h as f32); let (pw, ph) = ((w + 7) / 8, (h + 7) / 8);
    (0..pw * ph).map(|k| { let (i, j) = (k % pw, k / pw); if super::liquid2::sdf(&pr, [i as f32 * 8.0 + 4.0, j as f32 * 8.0 + 4.0]) < 4.0 { 255 } else { 0 } }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lq() -> Liquid { let mut l = Liquid::new(vec![[-200.0, 0.0], [200.0, 0.0]], 1.0); l.recenter(); l }
    fn w_(l: &Liquid) -> f32 { l.size().0 as f32 } fn h_(l: &Liquid) -> f32 { l.size().1 as f32 }
    #[test] fn recenter_moves_bbox_to_origin() { let mut l = Liquid::new(vec![[100.0, 500.0], [300.0, 520.0]], 1.0); let c = l.recenter(); assert!(c[0] > 150.0 && c[1] < 500.0); let b = l.bounds(); assert!(((b[0] + b[2]) / 2.0).abs() < 1e-3 && ((b[1] + b[3]) / 2.0).abs() < 1e-3); }
    #[test] fn old_json_roundtrip() { let l = lq(); let s = serde_json::to_string(&l).unwrap(); assert_eq!(serde_json::from_str::<Liquid>(&s).unwrap(), l); }
}
