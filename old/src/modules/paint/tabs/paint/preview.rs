//! The Game preview dock (redesign, Main.png): the picture as the game shows it, pixels unsmoothed, fitted or at 1x
//! or 2x, alone or tiled, with its size.
use super::*;
use crate::theme::size;

/// The largest side the preview keeps, in pixels; a bigger canvas is shrunk to it.
const MAX_SIDE: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Scale {
    #[default]
    Fit,
    One,
    Two,
}

#[derive(Default)]
pub(super) struct GamePreview {
    pub scale: Scale,
    pub tiled: bool,
    tex: Option<(u32, u32, egui::TextureHandle)>,
}

impl GamePreview {
    /// Drops the picture drawn: another project's canvas can have the same number and revision.
    pub(super) fn forget(&mut self) {
        self.tex = None;
    }
}

/// Where the picture goes in `area`: one copy fitted or at `scale` screen pixels per pixel, centred. `tiles` is how many
/// copies fit across and down when tiled, at least one. `ppp` is how many screen pixels a point has.
pub(super) fn place(area: ERect, w: f32, h: f32, scale: Scale, tiled: bool, ppp: f32) -> (ERect, egui::Vec2) {
    let k = match scale {
        Scale::Fit => {
            let fit = (area.width() / w).min(area.height() / h);
            if tiled { fit / 3.0 } else { fit }
        }
        Scale::One => 1.0 / ppp,
        Scale::Two => 2.0 / ppp,
    };
    let one = vec2(w * k, h * k).max(vec2(1.0, 1.0));
    if tiled {
        (area, vec2(area.width() / one.x, area.height() / one.y))
    } else {
        (ERect::from_center_size(area.center(), one), vec2(1.0, 1.0))
    }
}

impl Paint {
    fn preview_texture(&mut self, ctx: &egui::Context, cx: &TabCtx, d: &Doc) -> Option<egui::TextureHandle> {
        let t = cx.shared.texture(d.id)?;
        if let Some((id, rev, h)) = &self.game.tex
            && *id == d.id
            && *rev == t.rev
        {
            return Some(h.clone());
        }
        let (tw, th, px) = ops::thumb(t.w as usize, t.h as usize, &t.rgba, MAX_SIDE);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let h = ctx.load_texture(format!("paint_game_preview_{}", d.id), img, egui::TextureOptions::NEAREST_REPEAT);
        self.game.tex = Some((d.id, t.rev, h.clone()));
        Some(h)
    }

    pub(super) fn game_preview(&mut self, ui: &mut egui::Ui, cx: &TabCtx, d: &Doc) {
        let (w, h) = (d.buf.w as f32, d.buf.h as f32);
        ui.add_space(size::GAP_M);
        ui.horizontal(|ui| {
            ui.add_space(size::INSET);
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            crate::theme::segmented(
                ui,
                &mut self.game.scale,
                &[
                    (Scale::Fit, "Fit", "The whole picture in the panel, pixels unsmoothed"),
                    (Scale::One, "1×", "One picture pixel per screen pixel, as the game shows it"),
                    (Scale::Two, "2×", "Two screen pixels per picture pixel"),
                ],
            );
            crate::theme::kit::switch(ui, &mut self.game.tiled, "Tiled", "")
                .on_hover_text("Repeat the picture to check that its edges meet, like a tiling background");
        });
        ui.add_space(size::GAP_M);
        let foot = size::ROW;
        let room = ui.available_rect_before_wrap();
        let area = ERect::from_min_max(
            room.min + vec2(size::INSET, 0.0),
            pos2(room.max.x - size::INSET, (room.max.y - foot).max(room.min.y + size::ROW)),
        );
        let (_, resp) = ui.allocate_exact_size(area.size(), Sense::hover());
        let Some(tex) = self.preview_texture(ui.ctx(), cx, d) else { return };
        crate::app::wallpaper::solid(ui, area, crate::app::wallpaper::Solid::Preview);
        let (rect, tiles) = place(area, w, h, self.game.scale, self.game.tiled, ui.ctx().pixels_per_point());
        let uv = ERect::from_min_size(Pos2::ZERO, tiles);
        ui.painter().with_clip_rect(area).image(tex.id(), rect, uv, crate::theme::NO_TINT);
        resp.on_hover_text("The picture as the game draws it: pixels are never smoothed here");
        ui.horizontal(|ui| {
            ui.add_space(size::INSET);
            let (r, _) = ui.allocate_exact_size(vec2(size::ICON, size::ROW), Sense::hover());
            crate::theme::glyph(ui.painter(), "fit", r.center(), crate::theme::GROUP_4);
            ui.label(egui::RichText::new(format!("{} × {} px", d.buf.w, d.buf.h)).color(crate::theme::TEXT_SECONDARY));
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/preview/tests.rs"]
mod tests;
