//! Linked layers: a layer whose picture comes in over a wire of the board, from another canvas. The layer holds where
//! the wire comes from and where the picture lies; the wires into a canvas are read from its layers (`wires.rs`), so
//! whatever takes a layer away or brings it back, undo too, does the same to its wire. The pixels are kept like any
//! layer's, and stay when what they came from goes.
use super::super::buf::{PixBuf, Rect};
use super::super::dots::Dot;
use super::super::lasso;
use super::super::links::End;
use super::super::ops::Img;
use super::super::warp::quad_at;
use super::{Correction, Only, Stack};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Linked {
    pub from: End,
    #[serde(default)]
    pub out: Dot,
    /// The size of the picture `corners` was set for: one of another size lies at the same scale.
    size: [i32; 2],
    /// Where its corners lie on the canvas: top left, top right, bottom right, bottom left.
    corners: [[f32; 2]; 4],
    /// Smooth resampling; off keeps hard pixels.
    #[serde(default)]
    pub smooth: bool,
}

impl std::hash::Hash for Linked {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        let corners = self.corners.map(|c| c.map(f32::to_bits));
        (self.from, self.out, self.size, corners, self.smooth).hash(h);
    }
}

impl Linked {
    /// A picture `size` large in the middle of a canvas, as large as it is.
    pub fn new(from: End, out: Dot, size: (i32, i32), canvas: (i32, i32)) -> Linked {
        // A wait for a picture keeps the exact middle, so the picture lands where it would have without the wait.
        let mid = |canvas: i32, size: i32| if size == 0 { canvas as f32 / 2.0 } else { ((canvas - size) / 2) as f32 };
        let (x, y) = (mid(canvas.0, size.0), mid(canvas.1, size.1));
        let (w, h) = (size.0 as f32, size.1 as f32);
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        Linked { from, out, size: [size.0, size.1], corners, smooth: true }
    }
    /// No picture has come in yet (a node that has nothing to give): made 0 by 0, it lies at one point.
    pub fn waits(&self) -> bool {
        self.size == [0, 0]
    }
    /// Lays the first picture, `size` large, round the point where the wire has waited for it.
    fn settle(&mut self, size: (i32, i32)) {
        let [x, y] = self.corners[0];
        let (w, h) = (size.0 as f32, size.1 as f32);
        let (x, y) = ((x - w / 2.0).floor(), (y - h / 2.0).floor());
        self.corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        self.size = [size.0, size.1];
    }
    /// Puts each corner where `to` says.
    pub fn place(&mut self, to: impl Fn((f32, f32)) -> (f32, f32)) {
        self.corners = self.corners.map(|[x, y]| to((x, y)).into());
    }
    /// Where the corners of a picture `size` large lie.
    fn corners_for(&self, size: (i32, i32)) -> [(f32, f32); 4] {
        let at = self.corners.map(|[x, y]| (x, y));
        if self.size == [size.0, size.1] {
            return at;
        }
        let map = lasso::square_to_quad(at);
        let (u, v) = (size.0 as f32 / self.size[0].max(1) as f32, size.1 as f32 / self.size[1].max(1) as f32);
        [(0.0, 0.0), (u, 0.0), (u, v), (0.0, v)].map(|(u, v)| quad_at(map, at, u, v))
    }
    /// The layer's pixels on a canvas, from the picture `rgba`, `size` large.
    pub fn picture(&self, rgba: &[u8], size: (i32, i32), canvas: (i32, i32)) -> Vec<u8> {
        let mut out = PixBuf::new(canvas.0, canvas.1, vec![0; (canvas.0 * canvas.1 * 4) as usize]);
        let corners = self.corners_for(size);
        let (x, y) = corners[0];
        let (w, h) = (size.0 as f32, size.1 as f32);
        // Neither turned nor scaled: its pixels as they are.
        if corners == [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] && x.fract() == 0.0 && y.fract() == 0.0 {
            let (x, y) = (x as i32, y as i32);
            let on = Rect::new(x, y, size.0, size.1).clip(canvas.0, canvas.1);
            // Beside the canvas there may be rows left, but none with a pixel.
            let rows = if on.w > 0 { on.y..on.y + on.h } else { 0..0 };
            for row in rows {
                let n = (on.w * 4) as usize;
                let (from, to) = ((((row - y) * size.0 + on.x - x) * 4) as usize, ((row * canvas.0 + on.x) * 4) as usize);
                out.px[to..to + n].copy_from_slice(&rgba[from..from + n]);
            }
            return out.px;
        }
        let img = Img { w: size.0, h: size.1, d: rgba.to_vec() };
        let (made, x, y) = lasso::warp(&img, corners, self.smooth, canvas);
        for row in 0..made.h {
            let n = (made.w * 4) as usize;
            let (from, to) = ((row * made.w * 4) as usize, (((y + row) * canvas.0 + x) * 4) as usize);
            out.px[to..to + n].copy_from_slice(&made.d[from..from + n]);
        }
        out.px
    }
}

impl Stack {
    /// A new linked layer above the current one, made current, with its pixels made; undo removes it.
    pub fn add_linked(&mut self, live: &mut PixBuf, linked: Linked, name: &str, px: Vec<u8>) {
        self.track(true);
        self.add(live, Some(px), Some(name.to_string()));
        let l = &mut self.list[self.active];
        (l.linked, l.wired) = (Some(linked), true);
        self.track(true);
    }
    /// A new correction layer above the current one, made current, that follows the node its wire comes from.
    pub fn add_linked_correction(&mut self, live: &mut PixBuf, linked: Linked, name: &str, correction: Arc<Correction>) {
        self.track(true);
        self.add_correction(live, correction);
        let l = &mut self.list[self.active];
        (l.linked, l.wired, l.name) = (Some(linked), true, name.to_string());
        self.track(true);
    }
    /// Makes layer `k` do what the correction that came in does: no undo step, as undo goes by the node it came from.
    /// False when it does already.
    pub fn follow_correction(&mut self, k: usize, correction: &Arc<Correction>) -> bool {
        if self.list[k].correction.as_ref().is_none_or(|c| c.mark() == correction.mark()) {
            return false;
        }
        self.track(true);
        self.list[k].correction = Some(correction.clone());
        self.resync();
        true
    }
    /// Gives the wire of layer `k`, which waited for a picture, the size of the one that came in. No undo step.
    pub fn settle_linked(&mut self, k: usize, size: (i32, i32)) -> Option<Linked> {
        self.track(true);
        let linked = self.list[k].linked.as_mut()?;
        if linked.waits() {
            linked.settle(size);
        }
        let linked = linked.clone();
        self.resync();
        Some(linked)
    }
    /// Changes layer `uid`'s wire or place, as one undo step.
    pub fn relink(&mut self, uid: u32, f: impl FnOnce(&mut Option<Linked>)) {
        self.track(true);
        if let Some(l) = self.list.iter_mut().find(|l| l.uid == uid) {
            f(&mut l.linked);
        }
        self.track(true);
    }
    /// Makes the current layer only a guide, or no longer one, as one undo step.
    pub fn turn_guide(&mut self) {
        self.track(true);
        let l = &mut self.list[self.active];
        l.guide = !l.guide;
        self.track(true);
    }
    /// The current layer's wire settings, while its own pixels are worked on and not its mask.
    pub fn linked_here(&self) -> Option<&Linked> {
        let l = &self.list[self.active];
        l.linked.as_ref().filter(|_| l.wired && l.correction.is_none() && !self.mask_edit)
    }
    /// Ends the drag or box that moved the current linked layer: its place changes, as one undo step. Its pixels stay
    /// as the drag left them until the picture is laid there again.
    pub fn place_linked(&mut self, live: &mut PixBuf, f: impl FnOnce(&mut Linked)) {
        live.end_quiet();
        self.relink(self.list[self.active].uid, |l| {
            if let Some(l) = l {
                f(l);
            }
        });
    }
    /// Gives layer `k` the picture that came in: no undo step, as undo goes by the canvas it came from. The part of the
    /// canvas that may look different now, or None when it is the picture it had.
    pub fn fill_linked(&mut self, live: &mut PixBuf, k: usize, px: Vec<u8>) -> Option<Rect> {
        let mut img = Img { w: live.w, h: live.h, d: px };
        if let Some(c) = &self.colours {
            c.take_in(&mut img);
        }
        let here = k == self.active && !self.mask_edit;
        let buf = if here { live } else { self.list[k].buf.as_mut()? };
        // One that was never current has no colours lent, or those of a palette that is gone.
        buf.colours.clone_from(&self.colours);
        let (area, all) = (buf.replace_part_quiet(img.d)?, buf.full());
        // Effects reach past the pixels they are made from.
        Some(if self.list.iter().any(|l| l.effects.any()) { all } else { area })
    }
    pub fn has_guides(&self) -> bool {
        self.list.iter().any(|l| l.guide)
    }
    /// Layer `k` lost its wire and was painted on since: it is an ordinary layer now, and a wire that comes back would
    /// take what was painted. A guide stays one. No undo step.
    pub fn let_go(&mut self, k: usize) {
        self.track(true);
        self.list[k].linked = None;
        self.resync();
    }
    /// Takes the wire off layer `uid`, and the layer with it, as one undo step that brings back both. The current layer
    /// stays the current one. A canvas always has a layer, so an empty one takes the place of the only one.
    pub fn unplug(&mut self, live: &mut PixBuf, uid: u32) {
        let Some(k) = self.index_of(uid) else { return };
        self.track(true);
        let current = self.list[self.active].uid;
        self.switch(live, k);
        if !self.can_remove() {
            self.add(live, None, None);
        }
        self.remove_many(live, &[uid]);
        if let Some(k) = self.index_of(current) {
            self.switch(live, k);
        }
        self.track(true);
    }
    /// Gives layer `k` the name of the colour its wire brings now. No undo step, as the colour is changed elsewhere.
    pub fn follow_name(&mut self, k: usize, name: String) {
        self.track(true);
        self.list[k].name = name;
        self.resync();
    }
    /// What leaves the canvas: every layer but the guides; None when that is all of them.
    pub(super) fn but_guides(&self) -> Option<Only> {
        let keep = self.list.iter().map(|l| !l.guide).collect();
        self.has_guides().then_some(Only { keep, open_base: None })
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/linked/tests.rs"]
mod tests;
