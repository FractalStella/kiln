use super::*;
use crate::ui::window;

/// The title and the two rows under the picture.
const CONTROLS_H: f32 = 4.0 * crate::theme::ROW_H;
/// Least width for those rows: the picture may be dragged smaller than its buttons.
const CONTROLS_W: f32 = 300.0;

pub struct Mini {
    pub on: bool,
    pub play: bool,
    pub cam: bool,
    pub follow: bool,
    t: f32,
    comp: Option<Compositor>,
    tex: Option<egui::TextureId>,
    size: (u32, u32),
    disp: egui::Vec2,
    last: Option<std::time::Instant>,
    shown: Option<(u64, u32, (u32, u32), bool, Option<u32>, bool)>,
}
impl Default for Mini {
    fn default() -> Self {
        Mini {
            on: false,
            play: false,
            cam: true,
            follow: true,
            t: 0.0,
            comp: None,
            tex: None,
            size: (0, 0),
            disp: vec2(320.0, 200.0),
            last: None,
            shown: None,
        }
    }
}

impl Rig2d {
    pub(super) fn mini_preview(&mut self, ctx: &egui::Context, canvas: Rect) {
        if !self.mini.on {
            if let Some(id) = self.mini.tex.take() {
                self.rs.renderer.write().free_texture(&id);
            }
            self.mini.comp = None;
            self.mini.size = (0, 0);
            self.mini.shown = None;
            self.mini.last = None;
            return;
        }
        let Some(doc) = &self.doc else { return };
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
        let d = self.mini.disp;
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
                comp.compose(&list, BG, false);
            }
            doc.ext.frozen.store(fz, std::sync::atomic::Ordering::Relaxed);
            crate::screenfx::set_clock(None);
            self.mini.shown = Some(key);
        }
        let Some(tex) = self.mini.tex else { return };
        let (mut open, mut play, mut cam, mut follow, mut mt) = (true, self.mini.play, self.mini.cam, self.mini.follow, self.mini.t);
        let mut disp = self.mini.disp;
        let margin = ctx.global_style().spacing.window_margin.sum() + egui::Vec2::splat(2.0 * crate::theme::BORDER_WIDTH);
        window::Window::new("Preview (P)")
            .id(egui::Id::unique("rig2d_minipv"))
            .open(&mut open)
            .esc_closes(false)
            .resizable(false)
            .collapsible(true)
            .fixed_size(vec2(disp.x.max(CONTROLS_W), disp.y + CONTROLS_H) + margin)
            .default_pos(canvas.right_bottom() - vec2(370.0, 346.0))
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(disp, egui::Sense::hover());
                let r = Rect::from_center_size(rect.center(), vec2(dw_, dh_));
                ui.painter().rect_filled(rect, 0.0, crate::theme::BACKGROUND);
                ui.painter().image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                let grip = Rect::from_min_size(rect.right_bottom() - vec2(16.0, 16.0), vec2(16.0, 16.0));
                let g = ui.interact(grip, egui::Id::unique("rig2d_minipv_grip"), egui::Sense::drag());
                if g.dragged() {
                    disp = (disp + g.drag_delta()).clamp(vec2(160.0, 80.0), vec2(1600.0, 1200.0));
                }
                if g.hovered() || g.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                let gc = if g.hovered() || g.dragged() { crate::theme::TEXT } else { crate::theme::TEXT_MUTED };
                for k in 0..3 {
                    let o = 4.0 + k as f32 * 4.0;
                    ui.painter()
                        .line_segment([rect.right_bottom() - vec2(o, 2.0), rect.right_bottom() - vec2(2.0, o)], Stroke::new(1.5, gc));
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(anim.is_some(), crate::theme::kit::Button::new(if play && !follow { "Pause" } else { "Play" }))
                        .on_disabled_hover_text("There is no clip to play")
                        .on_hover_text("Play the current clip on the preview's own loop")
                        .clicked()
                    {
                        if follow {
                            follow = false;
                            play = true;
                        } else {
                            play = !play;
                        }
                    }
                    if crate::forge_ui::toggle(
                        ui,
                        &mut follow,
                        "Follow playhead",
                        "Show the frame at the timeline's playhead instead of the preview's own loop",
                    ) && follow
                    {
                        play = false;
                    }
                    if has_cam {
                        crate::forge_ui::toggle(
                            ui,
                            &mut cam,
                            "camera",
                            "Show it through the active camera (what video / GIF / sprite exports render)",
                        );
                    }
                });
                ui.horizontal(|ui| match &anim {
                    Some(a) => {
                        ui.spacing_mut().slider_width = (disp.x - 120.0).max(60.0);
                        if ui
                            .add(crate::theme::slider(&mut mt, 0.0..=a.length.max(1e-3)).show_value(false))
                            .on_hover_text("Scrub the preview's own loop")
                            .changed()
                        {
                            follow = false;
                            play = false;
                        }
                        ui.monospace(format!("{:.2} / {:.2}s", mt, a.length)).on_hover_text(a.name.clone());
                    }
                    None => {
                        ui.weak("no clip yet");
                    }
                });
            });
        if (mt - self.mini.t).abs() > 1e-6 {
            self.mini.t = mt;
        }
        self.mini.play = play;
        self.mini.cam = cam;
        self.mini.follow = follow;
        self.mini.disp = disp;
        if !open {
            self.mini.on = false;
        }
    }
}
