//! The canvas view: fitting, zooming, panning and rotating, and the maps between screen and texel positions.
use super::*;

/// A canvas area smaller than this (in points) is the empty one from before the first frame.
const HAD_AREA: f32 = 1.0;
/// The least change of the canvas area's size that counts as a resize.
const AREA_CHANGED: f32 = 0.5;
/// How far the view zooms out and in: screen points for one pixel of the canvas.
pub(super) const ZOOMS: [f32; 2] = [0.02, 128.0];

impl Paint {
    pub(super) fn fit(&mut self, doc: &Doc) {
        if self.board.board_on && (self.board.bare || !self.board.board_rects.is_empty()) {
            self.board.view_set = true;
            return self.fit_seen(false);
        }
        let k = if self.opts.tile { 3.0 } else { 1.0 };
        let r = self.view.canvas_rect;
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let z = ((r.width() - 40.0) / (w * k)).min((r.height() - 40.0) / (h * k)).max(ZOOMS[0]);
        self.view.zoom = if z >= 1.0 { ((z * 2.0).floor() / 2.0).max(1.0) } else { z };
        self.view.pan = vec2((r.width() - w * self.view.zoom) / 2.0, (r.height() - h * self.view.zoom) / 2.0);
        self.view.fit_state = Some((self.view.pan, self.view.zoom));
    }
    /// How far the view pans to keep its middle, when its area was `before` and has another size now.
    pub(super) fn view_resized(&self, before: ERect) -> Option<egui::Vec2> {
        let by = self.view.canvas_rect.size() - before.size();
        (before.width() > HAD_AREA && before.height() > HAD_AREA && by.abs().max_elem() > AREA_CHANGED).then_some(by * 0.5)
    }
    pub(super) fn to_texel(&self, p: Pos2) -> (i32, i32) {
        let (x, y) = self.to_texel_f(p);
        (x.floor() as i32, y.floor() as i32)
    }
    pub(super) fn to_texel_f(&self, p: Pos2) -> (f32, f32) {
        let o = self.view.canvas_rect.min + self.view.pan + self.board_offset();
        let v = self.turn(p - o - self.half_page(), -self.view.rot) + self.half_page();
        let x = v.x / self.view.zoom;
        (self.view.flip_w.map_or(x, |w| w - x), v.y / self.view.zoom)
    }
    /// Where a canvas point is on screen: the other way round from `to_texel_f`.
    pub(super) fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        let o = self.view.canvas_rect.min + self.view.pan + self.board_offset();
        let v = vec2(self.view.flip_w.map_or(x, |w| w - x) * self.view.zoom, y * self.view.zoom) - self.half_page();
        o + self.half_page() + self.turn(v, self.view.rot)
    }
    /// Half the canvas on screen. `rot` and the flip leave this point of the page in place.
    pub(super) fn half_page(&self) -> egui::Vec2 {
        self.view.page_px * 0.5 * self.view.zoom
    }
    pub(super) fn turn(&self, v: egui::Vec2, angle: f32) -> egui::Vec2 {
        let (s, c) = angle.sin_cos();
        vec2(v.x * c - v.y * s, v.x * s + v.y * c)
    }
    pub(super) fn rotate_view(&mut self, by: f32) {
        self.turn_view_to(self.view.rot + by);
    }
    /// Turns the view to `rot` about the middle of the canvas area, so what is looked at stays in sight (QA-0276).
    pub(super) fn turn_view_to(&mut self, rot: f32) {
        let rot = rot.rem_euclid(std::f32::consts::TAU);
        let middle = self.view.canvas_rect.center();
        let to = middle + self.turn(self.page_middle() - middle, rot - self.view.rot);
        self.view.rot = rot;
        self.move_page_middle(to);
    }
    /// Flips what is on screen left to right about the middle of the canvas area, like a mirror held to the screen
    /// (owner, 2026-12-28: as in other painting programs). The mirror image of a turned page leans the other way.
    pub(super) fn mirror_view(&mut self) {
        let page = self.page_middle();
        self.view.flip_view = !self.view.flip_view;
        self.view.flip_w = self.view.flip_view.then_some(self.view.page_px.x);
        // Taken from 0.0: negating an upright 0.0 gives -0.0, which the angle label writes as "-0°".
        self.view.rot = (0.0 - self.view.rot).rem_euclid(std::f32::consts::TAU);
        self.move_page_middle(pos2(2.0 * self.view.canvas_rect.center().x - page.x, page.y));
        // A turn under way measures from the angle before the flip.
        if matches!(self.drag, Some(Drag::Turn { .. })) {
            self.drag = None;
        }
    }
    /// Where the middle of the page is on screen: the one point a turn and a flip of the page leave in place.
    fn page_middle(&self) -> Pos2 {
        self.view.canvas_rect.min + self.view.pan + self.board_offset() + self.half_page()
    }
    /// Pans until the page's middle is at `to`. A fitted view stays one: it is centred, so it turns and flips in place.
    fn move_page_middle(&mut self, to: Pos2) {
        let fitted = self.view.fit_state == Some((self.view.pan, self.view.zoom));
        self.view.pan += to - self.page_middle();
        if fitted {
            self.view.fit_state = Some((self.view.pan, self.view.zoom));
        }
    }
    /// A direction on the page (or the board) as it is on screen: flipped, then turned. `from_view` is the way back.
    pub(super) fn to_view(&self, v: egui::Vec2) -> egui::Vec2 {
        self.turn(self.flipped(v), self.view.rot)
    }
    pub(super) fn from_view(&self, v: egui::Vec2) -> egui::Vec2 {
        self.flipped(self.turn(v, -self.view.rot))
    }
    fn flipped(&self, v: egui::Vec2) -> egui::Vec2 {
        if self.view.flip_view { vec2(-v.x, v.y) } else { v }
    }
    /// A wheel zooms at the pointer, a touchpad's two-finger slide pans and its pinch zooms (QA-0268).
    pub(super) fn scroll_view(&mut self, ctx: &egui::Context, pointer: Option<Pos2>) {
        let scroll = crate::ui::touchpad::Scroll::of(ctx);
        let zd = ctx.input(|i| i.zoom_delta());
        self.view.pan += scroll.pan;
        let Some(p) = pointer else { return };
        if scroll.wheel != 0.0 {
            self.zoom_at(p, (scroll.wheel * 0.004).exp());
        }
        if zd != 1.0 {
            self.zoom_at(p, zd);
        }
    }
    /// Zooms keeping the canvas point under `p` in place, also with the view turned (QA-0143): the screen point is
    /// o + half + turn(texel * zoom - half), so o is solved again for the new zoom.
    pub(super) fn zoom_at(&mut self, p: Pos2, f: f32) {
        let nz = (self.view.zoom * f).clamp(ZOOMS[0], ZOOMS[1]);
        let o = self.view.canvas_rect.min + self.view.pan + self.board_offset();
        let t = (self.turn(p - o - self.half_page(), -self.view.rot) + self.half_page()) / self.view.zoom;
        self.view.zoom = nz;
        let half = self.half_page();
        let o2 = p - self.turn(t * nz - half, self.view.rot) - half;
        self.view.pan = o2 - self.view.canvas_rect.min - self.board_offset();
    }
    /// The pen's lean in canvas directions: the view's turn and flip undone (QA-0145 with QA-0143).
    pub(super) fn canvas_lean(&self) -> crate::platform::tablet::Lean {
        let l = pen_lean();
        let l = crate::platform::tablet::Lean { az: l.az - self.view.rot, ..l };
        if self.view.flip_w.is_some() { leaned(l, symmetry::Aff::FLIP_X) } else { l }
    }
}

/// Half the size of the largest upright rectangle, with the same middle and shape, that lies inside a rectangle of
/// half size `half` turned by `rot`. Where the picture behind the canvas is left out, only this part may be, so a turned
/// canvas never leaves a hole in the background beside its corners.
pub(super) fn inscribed(half: egui::Vec2, rot: f32) -> egui::Vec2 {
    let (s, c) = (rot.sin().abs(), rot.cos().abs());
    let k = (half.x / (half.x * c + half.y * s).max(f32::EPSILON)).min(half.y / (half.x * s + half.y * c).max(f32::EPSILON));
    half * k.min(1.0)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/view/tests.rs"]
mod tests;

/// A view's turn in whole degrees as it is shown: -179 to 180, 0 upright, clockwise positive.
pub(super) fn shown_degrees(rot: f32) -> f32 {
    let d = rot.to_degrees().round().rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}
