pub mod assist;
mod draw;
mod tool;
mod zoom;

pub use draw::{
    checker, checker_with, guide_pos, guides, handle_box, marquee, nice_step, resize_cursor, ruler_h, ruler_h_at, ruler_ticks, ruler_v,
    ruler_v_at, source_mark, unit_grid,
};
pub use tool::{Tool, ToolEvent, UndoHook};
pub use zoom::{ZOOM_STEP, Zoom, zoom_about, zoom_buttons, zoom_row};

use eframe::egui::{self, Pos2, Rect, Response, Ui, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    Center,
    TopLeft,
}

#[derive(Clone, Debug)]
pub struct View2D {
    pub zoom: f32,
    pub pan: Vec2,
    pub min: f32,
    pub max: f32,
    pub rate: f32,
    pub anchor: Anchor,
    pub fit_pending: bool,
    pub snap_zoom: bool,
    pub rect: Rect,
}

impl View2D {
    pub fn new(anchor: Anchor, zoom: f32, min: f32, max: f32) -> Self {
        Self { zoom, pan: Vec2::ZERO, min, max, rate: 0.002, anchor, fit_pending: false, snap_zoom: false, rect: Rect::NOTHING }
    }
    pub fn rate(mut self, rate: f32) -> Self {
        self.rate = rate;
        self
    }
    pub fn reference(&self, rect: Rect) -> Pos2 {
        match self.anchor {
            Anchor::Center => rect.center(),
            Anchor::TopLeft => rect.min,
        }
    }
    pub fn origin(&self, rect: Rect, size: Vec2) -> Pos2 {
        match self.anchor {
            Anchor::Center => rect.center() + self.pan - size * self.zoom * 0.5,
            Anchor::TopLeft => rect.min + self.pan,
        }
    }
    pub fn content_rect(&self, rect: Rect, size: Vec2) -> Rect {
        Rect::from_min_size(self.origin(rect, size), size * self.zoom)
    }
    pub fn to_screen(&self, rect: Rect, size: Vec2, image: Vec2) -> Pos2 {
        self.origin(rect, size) + image * self.zoom
    }
    pub fn to_image(&self, rect: Rect, size: Vec2, screen: Pos2) -> Vec2 {
        (screen - self.origin(rect, size)) / self.zoom
    }
    pub fn to_texel(&self, rect: Rect, size: Vec2, screen: Pos2) -> (i32, i32) {
        let v = self.to_image(rect, size, screen);
        (v.x.floor() as i32, v.y.floor() as i32)
    }
    pub fn set_zoom(&mut self, rect: Rect, at: Pos2, new: f32) {
        let nz = self.clamp(new);
        if (nz - self.zoom).abs() < f32::EPSILON {
            return;
        }
        self.pan = zoom_about(self.pan, at - self.reference(rect), self.zoom, nz);
        self.zoom = nz;
    }
    pub fn zoom_by(&mut self, rect: Rect, at: Pos2, factor: f32) {
        self.set_zoom(rect, at, self.zoom * factor);
    }
    fn clamp(&self, z: f32) -> f32 {
        z.clamp(self.min, self.max)
    }
    pub fn fit(&mut self, rect: Rect, size: Vec2, margin: f32) {
        self.fit_frac(rect, size, margin, 1.0);
    }
    pub fn fit_frac(&mut self, rect: Rect, size: Vec2, margin: f32, frac: f32) {
        let z = ((rect.width() - margin * 2.0) / size.x).min((rect.height() - margin * 2.0) / size.y) * frac;
        if z.is_finite() {
            self.zoom = self.clamp(if self.snap_zoom && z >= 1.0 { z.floor() } else { z });
        }
        self.pan = match self.anchor {
            Anchor::Center => Vec2::ZERO,
            Anchor::TopLeft => (rect.size() - size * self.zoom) / 2.0,
        };
        self.fit_pending = false;
    }
    /// Shows all of `part`, a piece of the content or an area that runs past it, in the middle of `rect`.
    pub fn fit_part(&mut self, rect: Rect, size: Vec2, part: Rect, margin: f32) {
        self.fit(rect, part.size(), margin);
        self.pan = match self.anchor {
            Anchor::Center => (size / 2.0 - part.center().to_vec2()) * self.zoom,
            Anchor::TopLeft => rect.size() / 2.0 - part.center().to_vec2() * self.zoom,
        };
    }
    pub fn request_fit(&mut self) {
        self.fit_pending = true;
    }
    pub fn actual_size(&mut self, rect: Rect) {
        let c = rect.center();
        self.set_zoom(rect, c, 1.0);
    }
    /// Does what a `zoom_buttons` button asks for, about the middle of the view.
    pub fn press(&mut self, zoom: Zoom) {
        let (rect, at) = (self.rect, self.rect.center());
        match zoom {
            Zoom::In => self.zoom_by(rect, at, ZOOM_STEP),
            Zoom::Out => self.zoom_by(rect, at, 1.0 / ZOOM_STEP),
            Zoom::Actual => self.actual_size(rect),
            Zoom::Fit => self.request_fit(),
        }
    }
    pub fn input(&mut self, ui: &Ui, resp: &Response, rect: Rect) -> bool {
        self.rect = rect;
        let panning = Self::panning(ui);
        if !resp.hovered() && !resp.dragged() {
            return false;
        }
        let (scroll, pinch, at) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
        let factor = (1.0 + scroll * self.rate) * pinch;
        if (factor - 1.0).abs() > 1e-4
            && let Some(at) = at
        {
            self.zoom_by(rect, at, factor);
        }
        if panning && (resp.hovered() || resp.dragged()) {
            self.pan += ui.input(|i| i.pointer.delta());
        }
        panning
    }
    pub fn panning(ui: &Ui) -> bool {
        let typing = ui.ctx().text_edit_focused();
        ui.input(|i| i.pointer.middle_down() || (!typing && i.key_down(egui::Key::Space) && i.pointer.primary_down()))
    }
    pub fn apply_fit(&mut self, rect: Rect, size: Vec2, margin: f32) {
        if self.fit_pending {
            self.fit(rect, size, margin);
        }
    }
    pub fn visible_image_rect(&self, rect: Rect, size: Vec2) -> Rect {
        let a = self.to_image(rect, size, rect.min);
        let b = self.to_image(rect, size, rect.max);
        Rect::from_min_max(pos2(a.x.max(0.0), a.y.max(0.0)), pos2(b.x.min(size.x), b.y.min(size.y)))
    }
    pub fn size_of(w: f32, h: f32) -> Vec2 {
        vec2(w, h)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/canvas2d/view.rs"]
mod view_tests;
