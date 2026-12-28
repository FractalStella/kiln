//! Lasso fill: paints the loop, and shows it in the layer itself while the loop is still open, so it lies under the
//! layers above and keeps to alpha lock, clipping and blend mode from the first point on (QA-0272).
use super::lasso::{self, Shape};
use super::strokes::BRUSH_FULL;
use super::*;
use crate::gfx::brush::settings::key;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Whether the triangle `t` may reach into `r`: false only when one of its sides, or of `r`'s, has all of the other
/// beyond it.
fn reaches(t: [(f32, f32); 3], r: Rect) -> bool {
    let (x0, y0, x1, y1) = (r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32);
    let all = |beyond: &dyn Fn((f32, f32)) -> bool| t.iter().all(|p| beyond(*p));
    if all(&|p| p.0 < x0) || all(&|p| p.0 > x1) || all(&|p| p.1 < y0) || all(&|p| p.1 > y1) {
        return false;
    }
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    (0..3).all(|i| {
        let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
        let side = |p: (f32, f32)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let inner = side(c);
        // A flat triangle has no inner side: its box alone decides.
        inner == 0.0 || corners.iter().any(|p| side(*p) * inner >= 0.0)
    })
}

/// The tiles of `buf` where the closed loop through `line` differs from the one through its first `from` points. Each
/// new point adds or takes away the triangle it makes with the point before it and the first one, and nothing else.
pub(super) fn changed_tiles(buf: &PixBuf, line: &[(f32, f32)], from: usize) -> Vec<Rect> {
    let mut tiles = BTreeMap::new();
    for i in from.max(2)..line.len() {
        let t = [line[0], line[i - 1], line[i]];
        let low = t.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let high = t.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        let (x, y) = (low.0.floor() as i32, low.1.floor() as i32);
        let around = Rect::new(x, y, high.0.ceil() as i32 - x, high.1.ceil() as i32 - y);
        tiles.extend(buf.tiles_in(around).into_iter().filter(|r| reaches(t, *r)).map(|r| ((r.y, r.x), r)));
    }
    tiles.into_values().collect()
}

impl Paint {
    /// What Lasso fill paints with: the main colour at the brush's Opacity.
    fn loop_colour(&self) -> [u8; 4] {
        let mut c = self.paint_colour(1);
        c[3] = (c[3] as f32 * (self.kit.brush().vals.num(key::OPACITY) / BRUSH_FULL).clamp(0.0, 1.0)).round() as u8;
        c
    }

    /// Lasso fill (QA-0190): paints the loop, inside the selection when there is one, and leaves the selection as it was.
    pub(super) fn lasso_fill(&mut self, doc: &mut Doc, loop_shape: Option<Shape>) {
        let held = self.base_shape();
        let Some(shape) = loop_shape.and_then(|s| s.kept_inside(held.as_ref())) else { return };
        self.fill_shape_in(doc, shape.area, Some(shape), self.loop_colour());
    }

    /// Fills the open loop of a freehand Lasso fill as far as the pointer has come, in the drag's open stroke.
    /// `end_draw` takes it out again for the finished loop.
    pub(super) fn fill_loop_on(&mut self, doc: &mut Doc) {
        let Some(Drag::Draw(d)) = &mut self.drag else { return };
        if d.tool != Tool::Lasso || !d.eo.lasso_fill || d.eo.lasso_poly || d.mv.is_some() || d.sel_from.is_some() {
            return;
        }
        let points = self.pick.outline.len();
        let mut from = std::mem::replace(&mut d.filled, points);
        let smooth = d.eo.smooth;
        if points < from {
            // Esc dropped the loop.
            doc.buf.revert();
            from = 0;
        }
        self.fill_open_loop(doc, from, smooth);
    }

    /// Shows the canvas, with the fill of a polygon being clicked out in its layer (`Doc::show_peek`): between two clicks
    /// anything may read or change the layer, so the fill never stays in it.
    pub(super) fn show_canvas(&self, doc: &mut Doc) -> (eframe::wgpu::TextureView, bool) {
        let on_gpu = self.opts.gpu_drawing;
        // Another tool, borrowed while the polygon waits, may be in the middle of a stroke.
        if !self.opts.lasso_fill || !self.opts.lasso_poly || self.pick.outline.len() < 3 || !doc.buf.untouched() {
            return doc.show(&self.gpu, on_gpu);
        }
        doc.show_peek(&self.gpu, on_gpu, self.polygon_key(), |doc| self.fill_open_loop(doc, 0, self.opts.smooth))
    }

    /// Everything the fill of the open polygon is made from, but the layers.
    fn polygon_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (x, y) in &self.pick.outline {
            (x.to_bits(), y.to_bits()).hash(&mut h);
        }
        (self.loop_colour(), self.opts.smooth).hash(&mut h);
        self.pick.sel.map(|r| (r.x, r.y, r.w, r.h)).hash(&mut h);
        self.active_shape().map(|s| std::sync::Arc::as_ptr(&s.bits) as usize).hash(&mut h);
        h.finish()
    }

    /// Brings the fill of the open loop up to date in the open stroke, where the points after the first `from` changed it.
    fn fill_open_loop(&self, doc: &mut Doc, from: usize, smooth: bool) {
        // A layer that takes no paint shows only the line; letting go says why.
        if doc.stack.why_not(layers::Edit::Paint).is_some() {
            return;
        }
        let line = &self.pick.outline[..];
        let tiles = changed_tiles(&doc.buf, line, from);
        if tiles.is_empty() {
            return;
        }
        let (held, room) = (self.active_shape(), self.pick.sel.unwrap_or(doc.buf.full()));
        let parts: Vec<Shape> = tiles
            .par_iter()
            .filter_map(|t| Shape::outline_in(line, t.meet(&room), smooth).and_then(|s| s.kept_inside(held.as_ref())))
            .collect();
        let (colour, keep_alpha) = (self.loop_colour(), doc.stack.keeps_alpha());
        doc.buf.begin();
        doc.buf.revert_tiles(&tiles);
        for part in &parts {
            lasso::fill(&mut doc.buf, part.area, Some(part), colour, keep_alpha);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/loop_fill/tests.rs"]
mod tests;
