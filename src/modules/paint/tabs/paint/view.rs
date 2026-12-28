//! The canvas view: fitting, zooming, panning and rotating, and the maps between screen and texel positions.
use super::*;

/// How far, in points, the middle of the page may be from the middle of the view and still count as centred.
const CENTRED_WITHIN: f32 = 0.01;

impl Paint {
    pub(super) fn fit(&mut self, doc: &Doc) {
        if self.board.board_on && !self.board.board_rects.is_empty() {
            self.board.view_set = true;
            return self.fit_board();
        }
        let k = if self.opts.tile { 3.0 } else { 1.0 };
        let r = self.view.canvas_rect;
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let z = ((r.width() - 40.0) / (w * k)).min((r.height() - 40.0) / (h * k)).max(0.02);
        self.view.zoom = if z >= 1.0 { ((z * 2.0).floor() / 2.0).max(1.0) } else { z };
        self.view.pan = vec2((r.width() - w * self.view.zoom) / 2.0, (r.height() - h * self.view.zoom) / 2.0);
        self.view.fit_state = Some((self.view.pan, self.view.zoom));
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
    /// Half the canvas on screen. `rot` turns the page about this point; `turn_view_to` pans along to turn about the view.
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
        let page = self.view.canvas_rect.min + self.view.pan + self.board_offset() + self.half_page();
        let away = page - self.view.canvas_rect.center();
        // A page already in the middle stays exactly there, so a fitted view still counts as fitted (`fit_state`).
        if away.length() > CENTRED_WITHIN {
            self.view.pan += self.turn(away, rot - self.view.rot) - away;
        }
        self.view.rot = rot;
    }
    /// Zooms keeping the canvas point under `p` in place, also with the view turned (QA-0143): the screen point is
    /// o + half + turn(texel * zoom - half), so o is solved again for the new zoom.
    pub(super) fn zoom_at(&mut self, p: Pos2, f: f32) {
        let nz = (self.view.zoom * f).clamp(0.02, 128.0);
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
