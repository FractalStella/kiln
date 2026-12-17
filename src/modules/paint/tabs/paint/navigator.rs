//! Paint's Navigator (QA-0173): a small view of the whole picture with the part on screen outlined. Drag inside it to
//! pan; the zoom slider, Fit and Flip view sit under it. A floating card, shown from the Docks menu.

use super::*;

/// The Navigator's picture is at most this many points across or tall.
const NAV_MAX: f32 = 220.0;
/// The picture's size in pixels, the most it is shrunk to for the Navigator.
const NAV_PIXELS: usize = 440;
const CARD_W: f32 = 272.0;

impl Paint {
    pub(super) fn navigator_card(&mut self, ctx: &egui::Context, cx: &TabCtx, doc: &Option<Doc>) {
        let (Some(d), true) = (doc.as_ref(), self.navigator) else { return };
        let r = self.canvas_rect;
        let w = CARD_W.min(r.width() - 16.0);
        if w < 120.0 {
            return;
        }
        let Some(tex) = self.nav_texture(ctx, cx, d) else { return };
        let avail = w - 20.0;
        egui::Area::new(egui::Id::unique("paint_navigator_card"))
            .order(egui::Order::Middle)
            .fixed_pos(pos2(r.left() + 8.0, r.top() + 8.0))
            .show(ctx, |ui| {
                crate::theme::card().outer_margin(egui::Margin::ZERO).show(ui, |ui| {
                    ui.set_width(avail);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Navigator")
                                .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                                .color(crate::theme::TEXT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::icon_btn(ui, "close", "Hide the Navigator card").clicked() {
                                self.navigator = false;
                            }
                        });
                    });
                    self.navigator_view(ui, d, &tex, avail);
                });
            });
    }

    /// The Navigator's picture, zoom and buttons, `avail` wide: in its floating card and in the Navigator tab.
    pub(super) fn navigator_view(&mut self, ui: &mut egui::Ui, d: &Doc, tex: &egui::TextureHandle, avail: f32) {
        let r = self.canvas_rect;
        let (dw, dh) = (d.buf.w as f32, d.buf.h as f32);
        let aspect = dh / dw;
        let (pw, ph) = if avail * aspect > NAV_MAX { (NAV_MAX / aspect, NAV_MAX) } else { (avail, avail * aspect) };
        let (pic, resp) = ui.allocate_exact_size(egui::vec2(pw, ph), Sense::click_and_drag());
        let flip = self.flip_view;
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
        ui.painter().with_clip_rect(pic).add(egui::Shape::convex_polygon(
            outline,
            crate::theme::a(crate::theme::ACCENT, 40),
            egui::Stroke::new(1.5, crate::theme::ACCENT),
        ));
        if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let (x, y) = to_texel(p);
                let target = self.to_screen(x, y);
                self.pan += r.center() - target;
            }
        }
        resp.on_hover_text("Drag to move the view over the picture").on_hover_cursor(egui::CursorIcon::Grab);
        let mut pct = self.zoom * 100.0;
        let before = pct;
        ui.add(
            crate::theme::BarSlider::new(&mut pct, 2.0..=1200.0, "Zoom")
                .icon("fit", crate::theme::GROUP_4)
                .suffix(" %")
                .logarithmic()
                .thin(),
        )
        .on_hover_text("Zoom the picture about the middle of the canvas");
        if pct != before {
            let factor = (pct / 100.0) / self.zoom;
            self.zoom_at(r.center(), factor);
        }
        ui.horizontal(|ui| {
            let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
            if crate::theme::btn_icon_wide(ui, "fit", crate::theme::GROUP_4, "Fit", half)
                .on_hover_text("Fit the whole picture on the canvas")
                .clicked()
            {
                self.fit(d);
            }
            if crate::theme::btn_icon_wide(ui, "mirror", crate::theme::GROUP_5, "Flip view", half)
                .on_hover_text("Mirror the view (F)")
                .clicked()
            {
                self.flip_view = !self.flip_view;
            }
        });
    }

    /// The Navigator as a tab of the Game preview dock.
    pub(super) fn navigator_tab(&mut self, ui: &mut egui::Ui, cx: &TabCtx, d: &Doc) {
        let Some(tex) = self.nav_texture(ui.ctx(), cx, d) else { return };
        ui.add_space(crate::theme::size::GAP_M);
        let avail = ui.available_width() - 2.0 * crate::theme::size::INSET;
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(crate::theme::size::INSET as i8, 0)).show(ui, |ui| {
            self.navigator_view(ui, d, &tex, avail.max(40.0));
        });
    }

    /// The picture for the Navigator, rebuilt only when the canvas changes (or another canvas is shown).
    pub(super) fn nav_texture(&mut self, ctx: &egui::Context, cx: &TabCtx, d: &Doc) -> Option<egui::TextureHandle> {
        let t = cx.shared.texture(d.id)?;
        if let Some((id, rev, h)) = &self.nav_tex
            && *id == d.id
            && *rev == t.rev
        {
            return Some(h.clone());
        }
        let (tw, th, px) = ops::thumb(t.w as usize, t.h as usize, &t.rgba, NAV_PIXELS);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let h = ctx.load_texture(format!("paint_navigator_{}", d.id), img, egui::TextureOptions::LINEAR);
        self.nav_tex = Some((d.id, t.rev, h.clone()));
        Some(h)
    }
}
