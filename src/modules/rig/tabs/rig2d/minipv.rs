use super::*;
use crate::theme::{self, kit, size};

/// The two rows under the picture.
const CONTROLS_H: f32 = 2.0 * (size::CONTROL + size::GAP_M);
/// The time beside the preview's slider ("0.42 / 1.00 s").
const TIME_W: f32 = 110.0;

pub struct Mini {
    pub play: bool,
    pub cam: bool,
    pub follow: bool,
    t: f32,
    comp: Option<Compositor>,
    tex: Option<egui::TextureId>,
    size: (u32, u32),
    last: Option<std::time::Instant>,
    shown: Option<(u64, u32, (u32, u32), bool, Option<u32>, bool)>,
}
impl Default for Mini {
    fn default() -> Self {
        Mini { play: false, cam: true, follow: true, t: 0.0, comp: None, tex: None, size: (0, 0), last: None, shown: None }
    }
}

impl Rig2d {
    /// Frees the preview's pictures while its panel is hidden.
    pub(super) fn preview_free(&mut self) {
        if let Some(id) = self.mini.tex.take() {
            self.rs.renderer.write().free_texture(&id);
        }
        self.mini.comp = None;
        self.mini.size = (0, 0);
        self.mini.shown = None;
        self.mini.last = None;
    }

    /// The Preview panel: the clip without helpers, on its own loop or at the playhead.
    pub(super) fn preview_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(doc) = &self.doc else {
            theme::empty_note(ui, "play", "No rig open", "Open a file first");
            return;
        };
        let anim = self.cur_anim().cloned();
        let len = anim.as_ref().map_or(0.0, |a| a.length.max(1e-3));
        let now = std::time::Instant::now();
        let dt = self.mini.last.map_or(0.0, |l| now.duration_since(l).as_secs_f32()).min(0.1);
        self.mini.last = Some(now);
        if self.mini.follow {
            self.mini.t = self.t;
        } else if self.mini.play && len > 0.0 {
            self.mini.t = (self.mini.t + dt) % len;
            ctx.request_repaint();
        }
        if len > 0.0 {
            self.mini.t = self.mini.t.clamp(0.0, len);
        }
        let t = if anim.is_some() { self.mini.t.max(1e-5) } else { 1e-5 };
        let has_cam = doc.active_camera().is_some();
        let camv = if self.mini.cam { doc.active_camera().and_then(|c| doc.camera_view(c, anim.as_ref(), t)) } else { None };
        let aspect = match &camv {
            Some(v) => v.w / v.h.max(1e-3),
            None => doc.width as f32 / doc.height.max(1) as f32,
        };
        let d = vec2(ui.available_width(), (ui.available_height() - CONTROLS_H).max(size::ROW));
        let (dw_, dh_) = if d.x / d.y.max(1.0) > aspect { (d.y * aspect, d.y) } else { (d.x, d.x / aspect) };
        let ppp = ctx.pixels_per_point();
        let (w, h) = (((dw_ * ppp) as u32).clamp(8, 2048), ((dh_ * ppp) as u32).clamp(8, 2048));
        let g = self.gpu.clone();
        let comp = self.mini.comp.get_or_insert_with(|| Compositor::new(&g));
        let mut fresh = false;
        if comp.resize(w, h) || self.mini.size != (w, h) || self.mini.tex.is_none() {
            let mut r = self.rs.renderer.write();
            if let Some(id) = self.mini.tex.take() {
                r.free_texture(&id);
            }
            self.mini.tex = Some(r.register_native_texture(&g.device, comp.display_view.as_ref().unwrap(), wgpu::FilterMode::Linear));
            self.mini.size = (w, h);
            fresh = true;
        }
        let key = (crate::gfx::rig2d::doc::draw_generation(), t.to_bits(), (w, h), camv.is_some(), anim.as_ref().map(|a| a.id), self.fx_on);
        if fresh || self.mini.shown != Some(key) {
            let (dw, dh, k) = (doc.width as f32, doc.height as f32, w as f32 / doc.width.max(1) as f32);
            let to_px: Box<dyn Fn(V2) -> V2> = match camv {
                Some(v) => {
                    let ow = w as f32;
                    Box::new(move |p: V2| v.to_px(p, ow))
                }
                None => Box::new(move |p: V2| [(p[0] + dw / 2.0) * k, (dh / 2.0 - p[1]) * k]),
            };
            let fz = doc.ext.frozen.swap(true, std::sync::atomic::Ordering::Relaxed);
            {
                let (list, _) = doc.draw_list(anim.as_ref(), t, self.fx_on, &*to_px);
                comp.compose(&list, backdrop(), false);
            }
            doc.ext.frozen.store(fz, std::sync::atomic::Ordering::Relaxed);
            crate::screenfx::set_clock(None);
            self.mini.shown = Some(key);
        }
        let Some(tex) = self.mini.tex else { return };
        let (well, _) = ui.allocate_exact_size(d, egui::Sense::hover());
        let shown = Rect::from_center_size(well.center(), vec2(dw_, dh_));
        ui.painter().rect_filled(well, 0.0, theme::BACKGROUND);
        ui.painter().image(tex, shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        let m = &mut self.mini;
        ui.horizontal(|ui| {
            let playing = m.play && !m.follow;
            let (glyph, name) = if playing { ("pause", "Pause") } else { ("play", "Play") };
            if theme::icon_btn_if(ui, anim.is_some(), glyph, name).on_disabled_hover_text("There is no clip to play").clicked() {
                m.play = !playing;
                m.follow = false;
            }
            let tip = "Show the frame at the timeline's playhead instead of the preview's own loop";
            if kit::checkbox(ui, &mut m.follow, "Follow the playhead").on_hover_text(tip).changed() && m.follow {
                m.play = false;
            }
            if has_cam {
                kit::checkbox(ui, &mut m.cam, "Camera").on_hover_text("Through the active camera, as exports show it");
            }
        });
        if let Some(a) = &anim {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = (d.x - TIME_W).max(size::NUMBER_W);
                let slider = theme::slider(&mut m.t, 0.0..=a.length.max(1e-3)).show_value(false);
                if ui.add(slider).on_hover_text("The preview's own time").changed() {
                    m.follow = false;
                    m.play = false;
                }
                ui.monospace(format!("{:.2} / {:.2} s", m.t, a.length)).on_hover_text(&a.name);
            });
        }
    }
}
