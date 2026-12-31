//! One stroke on a model. It is drawn over the view with any brush, as on a canvas, and from there laid on the pictures
//! of the surface under it: the colour and, with the same shape, how rough, metal and high it is.
use super::buf::PixBuf;
use super::maps::{Map, Painting};
use crate::gfx::brush::live::{erased, over};
use crate::gfx::gfx3d::cast::{Look, Sheet, Texel};
use glam::Vec2;

/// What a stroke lays down.
#[derive(Clone, Default)]
pub struct Inks {
    /// The brush's own colours go on the colour.
    pub colour: bool,
    /// The grey for each map, in `Map::ALL`'s order; None leaves the map as it is.
    pub greys: [Option<u8>; 3],
    /// It takes away from all of these instead.
    pub erase: bool,
}

pub struct Coat {
    /// The stroke so far, over the view: always drawn as paint, also when it takes away (`Inks::erase`).
    pub over: PixBuf,
    /// The strongest paint each texel that several places share got: one place's paint must not go when another place of
    /// the same texel is looked at.
    strongest: std::collections::HashMap<u32, f32>,
}

impl Coat {
    /// Begins a stroke over a view of `size`.
    pub fn new(size: (i32, i32)) -> Coat {
        let mut over = PixBuf::new(size.0, size.1, vec![0; (size.0 * size.1 * 4) as usize]);
        over.dirty = None;
        over.begin();
        Coat { over, strongest: Default::default() }
    }
    /// Lays what was drawn since the last call on the current layer of `painting`. Each of `looks` is a view of
    /// `sheet`: more than one paints with symmetry. Every texel is made again from what it was before the stroke, so
    /// going over it twice in one stroke is as on a canvas.
    pub fn lay(&mut self, looks: &[Look], sheet: &Sheet, painting: &mut Painting, inks: &Inks) {
        let Some(drawn) = self.over.dirty.take() else { return };
        // Texels between the pixels at its edge take a share of them.
        let lo = Vec2::new(drawn.x as f32, drawn.y as f32) - 1.0;
        let hi = Vec2::new((drawn.x + drawn.w) as f32, (drawn.y + drawn.h) as f32) + 1.0;
        let mut paint: Vec<(u32, [f32; 4])> = vec![];
        for look in looks {
            for t in look.texels(sheet, lo, hi) {
                let p = self.under(&t);
                // With symmetry, a texel near the middle lies under both sides of the stroke.
                if looks.len() > 1 || sheet.is_shared(t.i) {
                    let most = self.strongest.entry(t.i).or_default();
                    if p[3] < *most {
                        continue;
                    }
                    *most = p[3];
                }
                paint.push((t.i, p));
            }
        }
        let w = painting.size().0;
        let mask = painting.stack.editing_mask();
        let layer = &painting.stack.list[painting.stack.active];
        let (space, keep) = (painting.stack.blend, layer.keep_alpha && !mask);
        let place = |i: u32| (i as i32 % w, i as i32 / w);
        if inks.colour || mask {
            for (i, [r, g, b, a]) in &paint {
                let (x, y) = place(*i);
                let was = painting.live.before(x, y);
                let c = [*r, *g, *b].map(|v| v.round() as u8);
                painting.live.put(x, y, if inks.erase { erased(was, *a) } else { over(was, c, *a, keep, space) });
            }
        }
        if mask {
            return;
        }
        for (map, grey) in Map::ALL.into_iter().zip(inks.greys) {
            let Some(grey) = grey else { continue };
            let buf = painting.open(map);
            for (i, [.., a]) in &paint {
                let (x, y) = place(*i);
                let was = buf.before(x, y);
                // The greys are amounts, not light: they mix as plain numbers.
                let plain = crate::util::color::BlendSpace::Gamma;
                buf.put(x, y, if inks.erase { erased(was, *a) } else { over(was, [grey; 3], *a, false, plain) });
            }
        }
    }
    /// The stroke's colour (0 to 255) and strength where a texel lies in the view, between the four pixels around it.
    fn under(&self, t: &Texel) -> [f32; 4] {
        let at = t.at - 0.5;
        let (corner, part) = (at.floor(), at - at.floor());
        let (mut sum, mut strength) = ([0.0; 3], 0.0);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, y) = (corner.x as i32 + dx, corner.y as i32 + dy);
            if x < 0 || y < 0 || x >= self.over.w || y >= self.over.h {
                continue;
            }
            let share = (if dx == 1 { part.x } else { 1.0 - part.x }) * (if dy == 1 { part.y } else { 1.0 - part.y });
            let px = self.over.get(x, y);
            let a = px[3] as f32 / 255.0 * share;
            strength += a;
            for k in 0..3 {
                sum[k] += px[k] as f32 * a;
            }
        }
        if strength <= 0.0 {
            return [0.0; 4];
        }
        let c = sum.map(|v| v / strength);
        [c[0], c[1], c[2], strength * t.takes]
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/coat/tests.rs"]
mod tests;
