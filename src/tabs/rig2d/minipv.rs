//! Mini preview: a resizable floating window that plays the current animation on its own loop, rendered clean (no bones, meshes or handles)
//! through a second compositor, through the active camera when there is one (exactly what exports see).
use super::*;

pub struct Mini { pub on: bool, pub play: bool, pub cam: bool, t: f32, comp: Option<Compositor>, tex: Option<egui::TextureId>, size: (u32, u32), disp: egui::Vec2, last: Option<std::time::Instant> }
impl Default for Mini { fn default() -> Self { Mini { on: false, play: false, cam: true, t: 0.0, comp: None, tex: None, size: (0, 0), disp: vec2(320.0, 200.0), last: None } } }

impl Rig2d {
    pub(super) fn mini_preview(&mut self, ctx: &egui::Context, canvas: Rect) {
        if !self.mini.on { return; } let Some(doc) = &self.doc else { return };
        let anim = self.cur_anim().cloned(); let len = anim.as_ref().map_or(0.0, |a| a.length.max(1e-3));
        let now = std::time::Instant::now(); let dt = self.mini.last.map_or(0.0, |l| now.duration_since(l).as_secs_f32()).min(0.1); self.mini.last = Some(now);
        if self.mini.play && len > 0.0 { self.mini.t = (self.mini.t + dt) % len; ctx.request_repaint(); } else if !self.mini.play { self.mini.t = self.t; }
        let t = if anim.is_some() { self.mini.t.max(1e-5) } else { 1e-5 };
        let has_cam = doc.active_camera().is_some(); let camv = if self.mini.cam { doc.active_camera().and_then(|c| doc.camera_view(c, anim.as_ref(), t)) } else { None };
        let aspect = match &camv { Some(v) => v.w / v.h.max(1e-3), None => doc.width as f32 / doc.height.max(1) as f32 };
        // fit the picture into the space the window gave last frame, rendered at that size (sharp at any window size)
        let d = self.mini.disp; let (dw_, dh_) = if d.x / d.y.max(1.0) > aspect { (d.y * aspect, d.y) } else { (d.x, d.x / aspect) };
        let ppp = ctx.pixels_per_point(); let (w, h) = (((dw_ * ppp) as u32).clamp(8, 2048), ((dh_ * ppp) as u32).clamp(8, 2048));
        let g = self.gpu.clone(); let comp = self.mini.comp.get_or_insert_with(|| Compositor::new(&g));
        if comp.resize(w, h) || self.mini.size != (w, h) || self.mini.tex.is_none() {
            let mut r = self.rs.renderer.write(); if let Some(id) = self.mini.tex.take() { r.free_texture(&id); }
            self.mini.tex = Some(r.register_native_texture(&g.device, comp.display_view.as_ref().unwrap(), wgpu::FilterMode::Linear)); self.mini.size = (w, h);
        }
        let (dw, dh, k) = (doc.width as f32, doc.height as f32, w as f32 / doc.width.max(1) as f32);
        let to_px: Box<dyn Fn(V2) -> V2> = match camv { Some(v) => { let ow = w as f32; Box::new(move |p: V2| v.to_px(p, ow)) } None => Box::new(move |p: V2| [(p[0] + dw / 2.0) * k, (dh / 2.0 - p[1]) * k]) };
        { let (list, _) = doc.draw_list(anim.as_ref(), t, self.fx_on, &*to_px); comp.compose(&list, BG, false); }
        let Some(tex) = self.mini.tex else { return }; let (mut open, mut play, mut cam) = (true, self.mini.play, self.mini.cam); let mut disp = self.mini.disp;
        egui::Window::new("Preview").id(egui::Id::new("rig2d_minipv")).open(&mut open).resizable(false).collapsible(true).fixed_size(vec2(disp.x, disp.y + 30.0))
            .default_pos(canvas.right_bottom() - vec2(370.0, 320.0)).show(ctx, |ui| {
            // fixed size we own (a window that sizes itself from its content grows every frame); the corner grip resizes it
            let (rect, _) = ui.allocate_exact_size(disp, egui::Sense::hover()); let r = Rect::from_center_size(rect.center(), vec2(dw_, dh_));
            ui.painter().rect_filled(rect, 0.0, Color32::from_gray(12)); ui.painter().image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let grip = Rect::from_min_size(rect.right_bottom() - vec2(16.0, 16.0), vec2(16.0, 16.0)); let g = ui.interact(grip, egui::Id::new("rig2d_minipv_grip"), egui::Sense::drag());
            if g.dragged() { disp = (disp + g.drag_delta()).clamp(vec2(120.0, 80.0), vec2(1600.0, 1200.0)); }
            if g.hovered() || g.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe); }
            let gc = if g.hovered() || g.dragged() { Color32::WHITE } else { Color32::from_gray(150) }; for k in 0..3 { let o = 4.0 + k as f32 * 4.0; ui.painter().line_segment([rect.right_bottom() - vec2(o, 2.0), rect.right_bottom() - vec2(2.0, o)], Stroke::new(1.5, gc)); }
            ui.horizontal(|ui| { if ui.button(if play { "Pause" } else { "Play" }).on_hover_text("Plays the current clip on its own loop; paused it follows the playhead").clicked() { play = !play; }
                if has_cam { ui.checkbox(&mut cam, "camera").on_hover_text("Show it through the active camera (what video / GIF / sprite exports render)"); }
                ui.weak(match &anim { Some(a) => format!("{} {:.2}s", a.name, t), None => "no clip yet".into() }); });
        });
        self.mini.play = play; self.mini.cam = cam; self.mini.disp = disp; if !open { self.mini.on = false; }
    }
}
