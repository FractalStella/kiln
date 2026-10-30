//! Mini preview: a small floating window that plays the current animation on its own loop, rendered clean (no bones, meshes or handles)
//! through a second, small compositor, so you can see the result while editing.
use super::*;

#[derive(Default)]
pub struct Mini { pub on: bool, pub play: bool, t: f32, comp: Option<Compositor>, tex: Option<egui::TextureId>, size: (u32, u32), last: Option<std::time::Instant> }

impl Rig2d {
    pub(super) fn mini_preview(&mut self, ctx: &egui::Context, canvas: Rect) {
        if !self.mini.on { return; } let Some(doc) = &self.doc else { return };
        let anim = self.cur_anim().cloned(); let len = anim.as_ref().map_or(0.0, |a| a.length.max(1e-3));
        let now = std::time::Instant::now(); let dt = self.mini.last.map_or(0.0, |l| now.duration_since(l).as_secs_f32()).min(0.1); self.mini.last = Some(now);
        if self.mini.play && len > 0.0 { self.mini.t = (self.mini.t + dt) % len; ctx.request_repaint(); } else if !self.mini.play { self.mini.t = self.t; }
        let k = (300.0 / doc.width.max(1) as f32).min(260.0 / doc.height.max(1) as f32).min(1.0); let (w, h) = (((doc.width as f32 * k) as u32).max(8), ((doc.height as f32 * k) as u32).max(8));
        let g = self.gpu.clone(); let comp = self.mini.comp.get_or_insert_with(|| Compositor::new(&g));
        if comp.resize(w, h) || self.mini.size != (w, h) || self.mini.tex.is_none() {
            let mut r = self.rs.renderer.write(); if let Some(id) = self.mini.tex.take() { r.free_texture(&id); }
            self.mini.tex = Some(r.register_native_texture(&g.device, comp.display_view.as_ref().unwrap(), wgpu::FilterMode::Linear)); self.mini.size = (w, h);
        }
        let (dw, dh) = (doc.width as f32, doc.height as f32); let to_px = move |p: V2| [(p[0] + dw / 2.0) * k, (dh / 2.0 - p[1]) * k];
        let t = if anim.is_some() { self.mini.t.max(1e-5) } else { 1e-5 };
        { let (list, _) = doc.draw_list(anim.as_ref(), t, self.fx_on, &to_px); comp.compose(&list, BG, false); }
        let Some(tex) = self.mini.tex else { return }; let mut open = true; let mut play = self.mini.play;
        egui::Window::new("Preview").id(egui::Id::new("rig2d_minipv")).open(&mut open).resizable(false).collapsible(true).default_pos(canvas.right_bottom() - vec2(w as f32 + 30.0, h as f32 + 70.0)).show(ctx, |ui| {
            ui.image(egui::load::SizedTexture::new(tex, vec2(w as f32, h as f32)));
            ui.horizontal(|ui| { if ui.button(if play { "Pause" } else { "Play" }).on_hover_text("Plays the current clip on its own loop; paused it follows the playhead").clicked() { play = !play; }
                ui.weak(match &anim { Some(a) => format!("{} {:.2}s / {:.2}s", a.name, t, a.length), None => "no clip yet".into() }); });
        });
        self.mini.play = play; if !open { self.mini.on = false; }
    }
}
