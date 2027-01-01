//! What happens to a stroke as a whole: the second tip, pooled edges, thick paint in the light, and colour that runs out.

use rayon::prelude::*;

use crate::blurred::box_blur;
use crate::brush::Brush;
use crate::engines::lines;
use crate::lay::Paint;
use crate::settings::key;

/// How a stroke's coverage becomes what shows: the second tip and the blend mode. Read once per stroke.
pub struct Finish {
    pub blend: usize,
    dual_on: bool,
    dmode: usize,
}

impl Finish {
    /// What the brush does to the edges of its strokes.
    pub fn new(b: &Brush) -> Finish {
        Finish {
            blend: b.pick(key::BLEND),
            // An engine that replaces the stamps lays no second tip: Dual brush would erase its whole stroke.
            dual_on: b.on(key::DUAL_ON) && !lines::replaces_stamps(b),
            dmode: b.pick(key::DUAL_BLEND),
        }
    }
    /// The coverage once the second tip has cut into it.
    pub fn dual(&self, a: f32, d: f32) -> f32 {
        if !self.dual_on {
            return a;
        }
        match self.dmode {
            1 => a.min(d),
            6 => {
                if a + d > 1.0 {
                    a
                } else {
                    0.0
                }
            }
            7 => ((a + d - 1.0).max(0.0) * 2.0).min(1.0),
            _ => a * d,
        }
    }
}

/// The stroke's own colour at a pixel, darkened by a wet edge.
pub fn colour(px: &Paint, dark: f32) -> [f32; 3] {
    if px.a > 0.0 { [0, 1, 2].map(|k| (px.c[k] / px.a * (1.0 - dark)).clamp(0.0, 1.0)) } else { [0.0; 3] }
}

/// Whether the brush pools paint at its edges (watercolour edges), which needs the whole stroke at once.
pub fn has_edges(b: &Brush, done: bool) -> bool {
    b.on(key::POOL_ON) && (done || !b.on(key::POOL_AT_END))
}

/// Rows of a stroke's box that one core works out together: handing out fewer costs more than it saves.
pub const ROWS_A_CORE: usize = 32;

/// Watercolour edges over a `w` × `h` block of coverage (after `Finish::dual`): changes `a` and returns how
/// much darker each pixel gets.
pub fn edges(b: &Brush, a: &mut Vec<f32>, w: usize, h: usize) -> Vec<f32> {
    let mut dark = vec![0.0f32; a.len()];
    let (rad, blur) = edge_blurs(b);
    let bl = box_blur(a, w, h, rad);
    // Read once: a setting lookup goes through two string maps, far too slow for every pixel.
    let (wc_opacity, wc_dark) = (b.num(key::POOL_CLEAR) / 100.0, b.num(key::POOL_DARK) / 100.0 * 0.6);
    let rows = a.par_chunks_mut(w.max(1)).zip(bl.par_chunks(w.max(1))).zip(dark.par_chunks_mut(w.max(1)));
    rows.with_min_len(ROWS_A_CORE).for_each(|((a, bl), dark)| {
        for ((a, bl), dark) in a.iter_mut().zip(bl).zip(dark).filter(|((a, _), _)| **a > 0.0) {
            let edge = ((*a - bl) * 3.0).clamp(0.0, 1.0);
            *a *= 1.0 - wc_opacity * (1.0 - edge);
            *dark = edge * wc_dark;
        }
    });
    if blur > 0 {
        *a = box_blur(a, w, h, blur);
    }
    dark
}

/// The radius of the blur `edges` finds a stroke's edges with, and of the one that softens them.
fn edge_blurs(b: &Brush) -> (usize, usize) {
    (b.num(key::POOL_RANGE).max(1.0) as usize, b.num(key::POOL_BLUR) as usize)
}

/// How many pixels away paint changes what `edges` makes of a pixel, when painting.
pub fn edge_reach(b: &Brush) -> i32 {
    let (rad, blur) = edge_blurs(b);
    (rad + blur) as i32
}

/// Thick paint (impasto): the stroke's coverage is its height, and light from one side brightens the
/// slopes that face it and shades the others, so ridges, edges and bristle marks stand out. Each stroke is lit by its own
/// thickness (Paint keeps no height layer).
pub struct Relief {
    strength: f32,
    light: (f32, f32),
}

impl Relief {
    /// None when the brush has no impasto.
    pub fn new(b: &Brush) -> Option<Relief> {
        let strength = b.num(key::IMPASTO) / 100.0;
        if strength <= 0.0 {
            return None;
        }
        let (s, c) = b.num(key::IMPASTO_LIGHT).to_radians().sin_cos();
        // Screen y grows downwards, so a light from the top (90°) is towards -y.
        Some(Relief { strength, light: (c, -s) })
    }
    /// How much lighter (above 0) or darker (below 0) each pixel of a `w` × `h` block of coverage looks, -1 to 1.
    pub fn shade(&self, a: &[f32], w: usize, h: usize) -> Vec<f32> {
        // A one-pixel blur first: the anti-aliased edge alone would light as a hard one-pixel line.
        let hb = box_blur(a, w, h, 1);
        let at = |x: usize, y: usize| hb[y * w + x];
        let mut out = vec![0.0f32; w * h];
        out.par_chunks_mut(w.max(1)).enumerate().with_min_len(ROWS_A_CORE).for_each(|(y, out)| {
            for (x, out) in out.iter_mut().enumerate() {
                if a[y * w + x] <= 0.0 {
                    continue;
                }
                let gx = (at((x + 1).min(w - 1), y) - at(x.saturating_sub(1), y)) * 0.5;
                let gy = (at(x, (y + 1).min(h - 1)) - at(x, y.saturating_sub(1))) * 0.5;
                // A slope that falls towards the light (rises away from it) faces it.
                let facing = -(gx * self.light.0 + gy * self.light.1);
                *out = (facing * RELIEF_GAIN * self.strength).clamp(-1.0, 1.0);
            }
        });
        out
    }
}

/// How strongly a slope of the stroke's coverage catches light at full impasto.
const RELIEF_GAIN: f32 = 6.0;

/// `col` lit by `shade` (from `Relief::shade`): towards white on the lit side, towards black in the shade.
pub fn lit(col: [f32; 3], shade: f32) -> [f32; 3] {
    if shade >= 0.0 { col.map(|v| v + (1.0 - v) * shade * 0.7) } else { col.map(|v| v * (1.0 + shade * 0.6)) }
}

/// Watercolour granulation, 0 to 1.
pub fn granulation(b: &Brush) -> f32 {
    (b.num(key::GRANULATE) / 100.0).clamp(0.0, 1.0)
}

/// Opacity `al` where the paper is `height` high (0 valley to 1 peak), with granulation `g`: the pigment settles into
/// the valleys and thins on the peaks.
pub fn settle(al: f32, g: f32, height: f32) -> f32 {
    (al * (1.0 + g * (0.5 - height.clamp(0.0, 1.0)) * 1.2)).clamp(0.0, 1.0)
}

/// How far (pixels) a watercolour stroke runs out into dry paper when the pen lifts; 0 when it does not bleed.
pub fn bleed_reach(b: &Brush) -> f32 {
    b.num(key::BLEED) / 100.0 * b.num(key::SIZE) * 0.5
}

/// Paper that is fully wet lets a bleed run this many times further.
pub const WET_REACH: f32 = 2.5;

/// Watercolour bleed over a `w` × `h` block: the stroke's coverage `a` and premultiplied colour `c` run out
/// by about `reach` pixels, further where the paper is `wet` (0 to 1 per pixel), with an uneven edge that follows the
/// paper's `rough` height (0 to 1 per pixel). The stroke's own pixels keep their colour; the paint that runs out has
/// the colour around it. Returns whether anything changed.
pub fn bleed(a: &mut [f32], c: &mut [[f32; 3]], w: usize, h: usize, reach: f32, wet: &[f32], rough: &[f32]) -> bool {
    if reach < 0.5 || w == 0 || h == 0 {
        return false;
    }
    let top = a.iter().cloned().fold(0.0f32, f32::max);
    if top <= 0.0 {
        return false;
    }
    let near = box_blur(&box_blur(a, w, h, (reach * 0.5).ceil() as usize), w, h, (reach * 0.5).ceil() as usize);
    let far_r = (reach * WET_REACH).ceil() as usize;
    let far = box_blur(a, w, h, far_r);
    let tint: Vec<[f32; 3]> = {
        let ch: [Vec<f32>; 3] = [0, 1, 2].map(|k| box_blur(&c.iter().map(|v| v[k]).collect::<Vec<_>>(), w, h, far_r));
        (0..w * h).map(|i| if far[i] > 0.0 { [0, 1, 2].map(|k| (ch[k][i] / far[i]).clamp(0.0, 1.0)) } else { [0.0; 3] }).collect()
    };
    let mut any = false;
    for i in 0..w * h {
        let wet = wet[i].clamp(0.0, 1.0);
        let spread = near[i] + (far[i] - near[i]).max(0.0) * wet;
        // The paper's grain makes the edge creep further in some places than others.
        let na = (spread * (0.6 + 0.8 * rough[i].clamp(0.0, 1.0)) * 1.6).min(top);
        if na <= a[i] + 0.004 {
            continue;
        }
        let col = if a[i] > 0.0 { c[i].map(|v| v / a[i]) } else { tint[i] };
        c[i] = col.map(|v| v * na);
        a[i] = na;
        any = true;
    }
    any
}
