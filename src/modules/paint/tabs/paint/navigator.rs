//! Paint's Navigator (QA-0173): a small view of the whole picture with the part on screen outlined. Drag inside it to
//! pan; the zoom and rotate sliders, Fit and Flip view sit under it. A tab beside Layers and History, which floats like any tab.

use super::*;
use crate::theme::size;

/// The most pixels across the Navigator's texture, whatever room it has (a popped-out Navigator on a big screen).
const NAV_PIXELS_MAX: usize = 2048;
/// The texture is rebuilt at sizes in steps of this many pixels, so dragging a window edge does not rebuild it every frame.
const NAV_PIXELS_STEP: usize = 128;
/// The least the picture is drawn at in a dock too small for it.
const NAV_LEAST: f32 = 40.0;
/// The height the two sliders and the Fit / Flip buttons under the picture take.
const NAV_CONTROLS_H: f32 = 3.0 * (size::CONTROL + size::GAP_S) + size::GAP_M;

/// The least height of the Navigator's body: a picture big enough to pan by, the controls under it and the gap above.
pub(super) fn least_body() -> f32 {
    NAV_LEAST + NAV_CONTROLS_H + size::GAP_M
}

impl Paint {
    /// The Navigator's picture, zoom and buttons, the picture as big as fits in `avail`, in the Navigator tab.
    pub(super) fn navigator_view(&mut self, ui: &mut egui::Ui, d: &Doc, tex: &egui::TextureHandle, avail: egui::Vec2) {
        let r = self.view.canvas_rect;
        let (dw, dh) = (d.buf.w as f32, d.buf.h as f32);
        let aspect = dh / dw;
        let (pw, ph) = if avail.x * aspect > avail.y { (avail.y / aspect, avail.y) } else { (avail.x, avail.x * aspect) };
        let (pic, resp) = ui.allocate_exact_size(egui::vec2(pw, ph), Sense::click_and_drag());
        let flip = self.view.flip_view;
        let uv =
            if flip { ERect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)) } else { ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)) };
        ui.painter().image(tex.id(), pic, uv, crate::theme::NO_TINT);
        // Picture (texture) pixel to a point on the navigator, and back; the flip is shown on the picture too.
        let to_pic = |x: f32, y: f32| {
            let fx = if flip { 1.0 - x / dw } else { x / dw };
            pic.min + egui::vec2(fx * pic.width(), y / dh * pic.height())
        };
        let to_texel = |p: Pos2| {
            let fx = ((p.x - pic.min.x) / pic.width()).clamp(0.0, 1.0);
            let fx = if flip { 1.0 - fx } else { fx };
            let fy = ((p.y - pic.min.y) / pic.height()).clamp(0.0, 1.0);
            (fx * dw, fy * dh)
        };
        // The part of the picture on screen: the canvas area's corners, mapped back to the picture.
        let corners = [r.min, pos2(r.max.x, r.min.y), r.max, pos2(r.min.x, r.max.y)];
        let outline: Vec<Pos2> = corners
            .iter()
            .map(|c| {
                let (x, y) = self.to_texel_f(*c);
                to_pic(x, y)
            })
            .collect();
        // Outline only, with a dark line under it to stay visible on any colour: a tinted fill changed how the picture looked.
        let painter = ui.painter().with_clip_rect(pic);
        painter.add(egui::Shape::closed_line(outline.clone(), egui::Stroke::new(3.0, crate::theme::a(crate::theme::SHADOW, 140))));
        painter.add(egui::Shape::closed_line(outline, egui::Stroke::new(1.5, crate::theme::ACCENT)));
        if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let (x, y) = to_texel(p);
                let target = self.to_screen(x, y);
                self.view.pan += r.center() - target;
            }
        }
        resp.on_hover_text("Drag to move the view over the picture").on_hover_cursor(egui::CursorIcon::Grab);
        let mut pct = self.view.zoom * 100.0;
        let before = pct;
        ui.add(
            crate::theme::BarSlider::new(&mut pct, 2.0..=1200.0, "Zoom")
                .icon("fit", crate::theme::GROUP_4)
                .suffix(" %")
                .logarithmic()
                .in_row(),
        )
        .on_hover_text("Zoom the picture about the middle of the canvas");
        if pct != before {
            let factor = (pct / 100.0) / self.view.zoom;
            self.zoom_at(r.center(), factor);
        }
        // -179 to 180 (half a turn is one value), so upright sits in the middle of the bar.
        let mut deg = super::view::shown_degrees(self.view.rot);
        let before = deg;
        ui.add(crate::theme::BarSlider::new(&mut deg, -179.0..=180.0, "Rotate").icon("rotate", crate::theme::GROUP_4).suffix("°").in_row())
            .on_hover_text(actions::with_both_keys(
                "Turn the view about the middle of the canvas",
                &actions::ROTATE_LEFT,
                &actions::ROTATE_RIGHT,
            ));
        if deg != before {
            self.turn_view_to(deg.to_radians());
        }
        ui.horizontal(|ui| {
            let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
            if crate::theme::btn_icon_wide(ui, "fit", "Fit", half).on_hover_text("Fit the whole picture on the canvas").clicked() {
                self.fit(d);
            }
            let tip = actions::with_keys("Mirror the view", &actions::FLIP);
            if crate::theme::btn_icon_wide(ui, "mirror", "Flip view", half).on_hover_text(tip).clicked() {
                self.mirror_view();
            }
        });
    }

    /// The Navigator's tab.
    pub(super) fn navigator_tab(&mut self, ui: &mut egui::Ui, cx: &TabCtx, d: &Doc) {
        ui.add_space(size::GAP_M);
        // The picture takes the room the dock has, less the controls under it, and its texture follows the shown size.
        let room = egui::vec2(ui.available_width() - 2.0 * size::INSET, ui.available_height() - NAV_CONTROLS_H);
        let room = room.max(egui::Vec2::splat(NAV_LEAST));
        let shown = room.x.max(room.y) * ui.ctx().pixels_per_point();
        let pixels = (((shown / NAV_PIXELS_STEP as f32).ceil() as usize) * NAV_PIXELS_STEP).clamp(NAV_PIXELS_STEP, NAV_PIXELS_MAX);
        let Some(tex) = self.nav_texture(ui.ctx(), cx, d, pixels) else { return };
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(size::INSET as i8, 0)).show(ui, |ui| {
            self.navigator_view(ui, d, &tex, room);
        });
    }

    /// The picture for the Navigator, `pixels` across at most, rebuilt only when the canvas changes, another canvas is shown or
    /// the shown size moves to another step.
    pub(super) fn nav_texture(&mut self, ctx: &egui::Context, cx: &TabCtx, d: &Doc, pixels: usize) -> Option<egui::TextureHandle> {
        let t = cx.shared.texture(d.id)?;
        if let Some((id, rev, at, h)) = &self.nav_tex
            && *id == d.id
            && *rev == t.rev
            && *at == pixels
        {
            return Some(h.clone());
        }
        let (tw, th, px) = ops::thumb(t.w as usize, t.h as usize, &t.rgba, pixels);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let h = ctx.load_texture(format!("paint_navigator_{}", d.id), img, egui::TextureOptions::LINEAR);
        self.nav_tex = Some((d.id, t.rev, pixels, h.clone()));
        Some(h)
    }
}
