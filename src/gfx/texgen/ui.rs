use super::{
    anim::{self, Graph, QuickOpts},
    animenc::{self, Format},
    defs::{self, ColorDef, ParamDef},
    lab::{AnimDraw, Lab, LabTex},
};
use crate::modules::TabCtx;
use eframe::{egui, egui_wgpu::RenderState, wgpu};
use egui::{Color32, RichText, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

pub const SIZES: &[u32] = &[16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];
pub fn size_fits(dev: &wgpu::Device, s: u32) -> bool {
    let l = dev.limits();
    s <= l.max_texture_dimension_2d && (s as u64 * 4).div_ceil(256) * 256 * s as u64 <= l.max_buffer_size
}
pub fn fit_size(dev: &wgpu::Device, s: u32) -> u32 {
    SIZES.iter().copied().filter(|&k| k <= s.max(SIZES[0]) && size_fits(dev, k)).max().unwrap_or(SIZES[0])
}
pub fn size_combo(ui: &mut egui::Ui, dev: &wgpu::Device, id: &str, size: &mut u32, label: impl Fn(u32) -> String) -> bool {
    let before = *size;
    crate::theme::kit::ComboBox::from_id_salt(id).selected_text(label(*size)).show_ui(ui, |ui| {
        for &s in SIZES {
            if size_fits(dev, s) {
                crate::theme::kit::selectable_value(ui, size, s, label(s));
            } else {
                ui.add_enabled(false, crate::theme::kit::Button::selectable(false, label(s))).on_disabled_hover_text(format!(
                    "Too large for this GPU (max texture {} px, max buffer {} MiB)",
                    dev.limits().max_texture_dimension_2d,
                    dev.limits().max_buffer_size >> 20
                ));
            }
        }
    });
    *size != before
}

#[derive(Clone, Copy, Default)]
pub struct Change {
    pub changed: bool,
    pub released: bool,
}
impl Change {
    pub fn or(self, o: Change) -> Change {
        Change { changed: self.changed || o.changed, released: self.released || o.released }
    }
    pub fn of(r: &egui::Response) -> Change {
        Change { changed: r.changed(), released: r.drag_stopped() || (r.changed() && !r.dragged()) || r.lost_focus() && r.changed() }
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Vals {
    pub p: Vec<f32>,
    pub c: Vec<[u8; 3]>,
}
impl Vals {
    pub fn new(params: &[ParamDef], colors: &[ColorDef]) -> Self {
        Vals { p: params.iter().map(|d| d.def).collect(), c: colors.iter().map(|c| defs::hex_rgb(c.def)).collect() }
    }
    pub fn fit(&mut self, params: &[ParamDef], colors: &[ColorDef]) {
        let d = Vals::new(params, colors);
        self.p.resize(d.p.len(), 0.0);
        self.c.resize(d.c.len(), [0; 3]);
        for (i, x) in d.p.iter().enumerate() {
            if i >= self.p.len() {
                self.p[i] = *x;
            }
        }
    }
    pub fn randomize(&mut self, params: &[ParamDef], skip: &[&str], rng: &mut u64) {
        for (i, d) in params.iter().enumerate() {
            if skip.contains(&d.key) {
                continue;
            }
            let r = rand01(rng);
            let x = d.min + r * (d.max - d.min);
            self.p[i] = if d.step > 0.0 { (((x - d.min) / d.step).round() * d.step + d.min).clamp(d.min, d.max) } else { x };
        }
    }
}
pub fn rand01(s: &mut u64) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    ((*s >> 11) as f32) / ((1u64 << 53) as f32)
}
pub fn seed_from_time() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(88172645463325252) | 1
}

pub fn params_ui(ui: &mut egui::Ui, params: &[ParamDef], colors: &[ColorDef], v: &mut Vals) -> Change {
    let mut ch = Change::default();
    for (i, c) in colors.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let r = crate::theme::kit::color_edit_button_srgb(ui, &mut v.c[i]);
            ch = ch.or(Change { changed: r.changed(), released: r.changed() });
            ui.label(c.label);
        });
    }
    for (i, d) in params.iter().enumerate() {
        ch = ch.or(slider(ui, d.label, &mut v.p[i], d));
    }
    ch
}
pub fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, d: &ParamDef) -> Change {
    ui.label(RichText::new(label).small());
    ui.spacing_mut().slider_width = (ui.available_width() - 74.0).max(60.0);
    let mut s = crate::theme::slider(v, d.min..=d.max);
    if d.step > 0.0 {
        s = s.step_by(d.step as f64);
    }
    if d.step >= 1.0 {
        s = s.integer();
    }
    Change::of(&ui.add(s))
}
pub fn simple_slider(ui: &mut egui::Ui, label: &str, v: &mut f32, min: f32, max: f32, step: f32) -> Change {
    slider(ui, label, v, &ParamDef { key: "", label: "", min, max, step, def: 0.0 })
}

pub fn section(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).strong()).default_open(open).show(ui, body);
}
pub fn loupe(p: &egui::Painter, px: egui::Rect, clip: egui::Rect, primary: [u8; 3], c: [u8; 4]) {
    let (r, s) = (17.0, 8.0);
    let dx = if px.center().x + 26.0 + r > clip.right() { -26.0 } else { 26.0 };
    let dy = if px.center().y - 26.0 - r < clip.top() { 26.0 } else { -26.0 };
    let at = px.center() + vec2(dx, dy);
    p.circle_filled(at, r, Color32::from_rgb(primary[0], primary[1], primary[2]));
    p.circle_stroke(at, r, egui::Stroke::new(1.5, crate::theme::BACKGROUND));
    let sq = egui::Rect::from_center_size(at, vec2(2.0 * s, 2.0 * s));
    let h = s / 2.0;
    for j in 0..4 {
        for i in 0..4 {
            p.rect_filled(
                egui::Rect::from_min_size(sq.min + vec2(i as f32 * h, j as f32 * h), vec2(h, h)),
                0.0,
                if (i + j) & 1 == 0 { crate::theme::TEXT_SECONDARY } else { crate::theme::TEXT_MUTED },
            );
        }
    }
    p.rect_filled(sq, 0.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
    p.rect_stroke(sq, 0.0, egui::Stroke::new(1.0, crate::theme::TEXT), egui::StrokeKind::Outside);
}
pub fn hint(ui: &mut egui::Ui, s: &str) {
    ui.label(RichText::new(s).small().weak());
}

pub fn save_png(w: u32, h: u32, rgba: &[u8], name: &str) -> Option<String> {
    let (px, n) = (rgba.to_vec(), format!("{name}.png"));
    crate::ui::files::save(
        move || crate::ui::files::Dialog::new().add_filter("PNG", &["png"]).set_file_name(&n),
        move |p| {
            image::save_buffer(p, &px, w, h, image::ColorType::Rgba8)
                .map(|_| format!("Saved {}", p.display()))
                .map_err(|e| anyhow::anyhow!("Could not save: {e}"))
        },
    );
    None
}
pub fn save_text(name: &str, ext: &str, text: &str) -> Option<String> {
    let n = format!("{name}.{ext}");
    crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().set_file_name(&n), text.as_bytes().to_vec());
    None
}
pub fn slug(s: &str) -> String {
    let mut r = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            r.push(c);
        } else if !r.ends_with('_') {
            r.push('_');
        }
    }
    let r = r.trim_matches('_');
    if r.is_empty() { "texture".into() } else { r.into() }
}
#[cfg(test)]
#[path = "../../../tests/unit/gfx/texgen/ui/slug_tests.rs"]
mod slug_tests;

pub fn alpha_over(dst: &mut [u8], src: &[u8]) {
    use rayon::prelude::*;
    dst.par_chunks_mut(4).zip(src.par_chunks(4)).for_each(|(d, s)| {
        let sa = s[3] as f32 / 255.0;
        let da = d[3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 {
            return;
        }
        for k in 0..3 {
            d[k] = ((s[k] as f32 * sa + d[k] as f32 * da * (1.0 - sa)) / oa).round() as u8;
        }
        d[3] = (oa * 255.0).round() as u8;
    });
}

pub struct Thumbs {
    map: HashMap<String, (egui::TextureId, LabTex)>,
    budget: u32,
}
impl Default for Thumbs {
    fn default() -> Self {
        Self { map: HashMap::new(), budget: 0 }
    }
}
impl Thumbs {
    pub fn new_frame(&mut self) {
        self.budget = 6;
    }
    pub fn get(&mut self, rs: &RenderState, lab: &Lab, key: &str, render: impl FnOnce(&LabTex)) -> Option<egui::TextureId> {
        if let Some((id, _)) = self.map.get(key) {
            return Some(*id);
        }
        if self.budget == 0 {
            return None;
        }
        self.budget -= 1;
        let src = LabTex::new(&lab.gpu, 64, 64);
        render(&src);
        let out = LabTex::new(&lab.gpu, 48, 48);
        lab.draw_anim(
            &src,
            &out.view,
            &AnimDraw { rect: [0.0, 0.0, 48.0, 48.0], reps: 1.0, t: 0.0, layout: 0, rot: 0.0, raw: false, load: false },
            None,
        );
        let id = rs.renderer.write().register_native_texture(&lab.gpu.device, &out.view, wgpu::FilterMode::Nearest);
        self.map.insert(key.to_string(), (id, out));
        Some(id)
    }
}
pub fn thumb_row(ui: &mut egui::Ui, tex: Option<egui::TextureId>, label: &str, selected: bool) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 44.0), egui::Sense::click(), label);
    let vis = ui.style().visuals.clone();
    if selected {
        ui.painter().rect_filled(rect, 3.0, crate::theme::CONTROL);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, vis.widgets.hovered.weak_bg_fill);
    }
    let img = egui::Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(40.0, 40.0));
    crate::wallpaper::solid(ui, img, crate::wallpaper::Solid::Thumbnail);
    if let Some(t) = tex {
        ui.painter().image(t, img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), crate::theme::NO_TINT);
    } else {
        ui.painter().rect_filled(img, 2.0, crate::theme::DOCK);
    }
    ui.painter().rect_stroke(img, 2.0, egui::Stroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Inside);
    ui.painter().text(
        rect.min + vec2(50.0, 22.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(crate::theme::text::BODY),
        if selected { crate::theme::TEXT } else { vis.text_color() },
    );
    resp
}

#[derive(Clone, Copy)]
pub struct PrevOpts {
    pub reps: u32,
    pub t: f32,
    pub layout: u32,
    pub rot: f32,
    pub guides: bool,
}
impl Default for PrevOpts {
    fn default() -> Self {
        PrevOpts { reps: 1, t: 0.0, layout: 0, rot: 0.0, guides: true }
    }
}

#[derive(Default)]
pub struct Preview {
    tgt: Option<LabTex>,
    id: Option<egui::TextureId>,
}
impl Preview {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rs: &RenderState,
        lab: &Lab,
        src: &LabTex,
        o: &PrevOpts,
        graph: Option<&Graph>,
        side_pts: f32,
    ) -> egui::Response {
        let ppp = ui.ctx().pixels_per_point();
        let px = (side_pts * ppp).round().clamp(8.0, 4096.0) as u32;
        let side = px as f32 / ppp;
        let (rect, resp) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
        if self.tgt.as_ref().map_or(true, |t| t.w != px) {
            let t = LabTex::new(&lab.gpu, px, px);
            let mut r = rs.renderer.write();
            if let Some(old) = self.id.take() {
                r.free_texture(&old);
            }
            self.id = Some(r.register_native_texture(&lab.gpu.device, &t.view, wgpu::FilterMode::Nearest));
            self.tgt = Some(t);
        }
        let t = self.tgt.as_ref().unwrap();
        lab.draw_anim(
            src,
            &t.view,
            &AnimDraw {
                rect: [0.0, 0.0, px as f32, px as f32],
                reps: o.reps as f32,
                t: o.t,
                layout: o.layout,
                rot: o.rot,
                raw: false,
                load: false,
            },
            graph,
        );
        ui.painter().image(
            self.id.unwrap(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            crate::theme::NO_TINT,
        );
        if o.guides && o.reps > 1 && o.rot == 0.0 && o.layout == 0 {
            let st = egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 46));
            for i in 1..o.reps {
                let f = i as f32 / o.reps as f32;
                ui.painter().line_segment([rect.min + vec2(rect.width() * f, 0.0), rect.min + vec2(rect.width() * f, rect.height())], st);
                ui.painter().line_segment([rect.min + vec2(0.0, rect.height() * f), rect.min + vec2(rect.width(), rect.height() * f)], st);
            }
            let c = o.reps as f32 / 2.0 - 0.5;
            let _ = c;
        }
        ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Outside);
        resp
    }
    #[cfg(test)]
    pub fn free(&mut self, rs: &RenderState) {
        if let Some(id) = self.id.take() {
            rs.renderer.write().free_texture(&id);
        }
        self.tgt = None;
    }
}

#[derive(Default)]
pub struct SharedGpu {
    map: HashMap<u32, (u32, Arc<LabTex>)>,
}
impl SharedGpu {
    pub fn get(&mut self, lab: &Lab, cx: &TabCtx, id: u32) -> Option<Arc<LabTex>> {
        let t = cx.shared.texture(id)?;
        if let Some((rev, g)) = self.map.get(&id) {
            if *rev == t.rev && g.w == t.w && g.h == t.h {
                return Some(g.clone());
            }
        }
        let g = Arc::new(LabTex::from_rgba(&lab.gpu, t.w, t.h, &t.rgba));
        self.map.insert(id, (t.rev, g.clone()));
        Some(g)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct FlipSettings {
    pub cols: u32,
    pub rows: u32,
    pub frame_px: u32,
    pub duration: f32,
}
impl Default for FlipSettings {
    fn default() -> Self {
        FlipSettings { cols: 4, rows: 4, frame_px: 128, duration: 2.0 }
    }
}
pub struct AnimPanel {
    pub o: QuickOpts,
    pub graph: Option<Graph>,
    pub flip: FlipSettings,
    prev: Preview,
    pub t: f32,
    pub playing: bool,
    pub status: String,
    pub target: Option<u32>,
    pub out_fps: f32,
}
impl Default for AnimPanel {
    fn default() -> Self {
        AnimPanel {
            o: QuickOpts::default(),
            graph: None,
            flip: FlipSettings::default(),
            prev: Preview::default(),
            t: 0.0,
            playing: true,
            status: String::new(),
            target: None,
            out_fps: 12.0,
        }
    }
}
impl AnimPanel {
    pub fn rebuild(&mut self) {
        self.graph = anim::build_quick(&self.o);
        if let Some(id) = self.target {
            anim::store_set(id, self.graph.clone());
        }
    }
    pub fn set_target(&mut self, id: Option<u32>) {
        self.target = id;
        if let Some(g) = id.and_then(anim::store_get) {
            if let Some(q) = &g.quick {
                self.o = q.clone();
            } else {
                self.o = QuickOpts::default();
            }
            self.graph = Some(g);
        } else if id.is_some() {
            self.rebuild();
        }
    }
    pub fn apply_to(&mut self, id: u32) {
        self.target = Some(id);
        if self.graph.is_some() {
            anim::store_set(id, self.graph.clone());
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, lab: &Lab, rs: &RenderState, src: Option<&LabTex>, name: &str) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (k, label, desc) in anim::EFFECTS {
                if crate::theme::kit::selectable_label(ui, self.o.kind == *k, *label).on_hover_text(*desc).clicked() {
                    self.o.kind = (*k).into();
                    changed = true;
                }
            }
        });
        hint(ui, anim::EFFECTS.iter().find(|e| e.0 == self.o.kind).map_or("", |e| e.2));
        let k = self.o.kind.clone();
        if k != "none" {
            if k != "flipbook" {
                changed |= simple_slider(ui, "speed", &mut self.o.speed, 0.1, 4.0, 0.05).changed;
            }
            if ["water", "pulse", "flicker", "blink", "breathe"].contains(&k.as_str()) {
                changed |= simple_slider(ui, "strength", &mut self.o.strength, 0.05, 1.0, 0.05).changed;
            }
            if k == "scroll" {
                ui.label(RichText::new("direction").small());
                egui::Grid::new("qa_dir").spacing([2.0, 2.0]).show(ui, |ui| {
                    for (i, (dx, dy, ch)) in [
                        (-1, -1, "NW"),
                        (0, -1, "N"),
                        (1, -1, "NE"),
                        (-1, 0, "W"),
                        (0, 0, "."),
                        (1, 0, "E"),
                        (-1, 1, "SW"),
                        (0, 1, "S"),
                        (1, 1, "SE"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        if ui
                            .add(
                                crate::theme::kit::Button::new(*ch)
                                    .selected(self.o.dir_x == *dx && self.o.dir_y == *dy)
                                    .min_size(egui::vec2(30.0, 0.0)),
                            )
                            .clicked()
                            && (*dx != 0 || *dy != 0)
                        {
                            self.o.dir_x = *dx;
                            self.o.dir_y = *dy;
                            changed = true;
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            }
            if k == "spin" {
                ui.horizontal_wrapped(|ui| {
                    if crate::theme::kit::selectable_label(ui, self.o.spin >= 0.0, "clockwise").clicked() {
                        self.o.spin = 1.0;
                        changed = true;
                    }
                    if crate::theme::kit::selectable_label(ui, self.o.spin < 0.0, "counter").clicked() {
                        self.o.spin = -1.0;
                        changed = true;
                    }
                });
            }
            if k == "flipbook" {
                ui.horizontal_wrapped(|ui| {
                    ui.label("cols");
                    changed |= ui.add(crate::theme::drag_value(&mut self.o.cols).range(1..=16)).changed();
                    ui.label("rows");
                    changed |= ui.add(crate::theme::drag_value(&mut self.o.rows).range(1..=16)).changed();
                    ui.label("fps");
                    changed |= ui.add(crate::theme::drag_value(&mut self.o.fps).range(0.5..=60.0)).changed();
                });
                hint(ui, "Frames are read left-to-right, top-to-bottom from the texture (a sprite sheet).");
            }
        }
        if changed {
            self.rebuild();
        }
        if let Some(s) = src {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn_any(ui, if self.playing { "Pause" } else { "Play" }).clicked() {
                    self.playing = !self.playing;
                }
                if crate::theme::btn(ui, "Restart").clicked() {
                    self.t = 0.0;
                }
                ui.weak(format!("t = {:.2}s", self.t));
            });
            if self.playing {
                self.t += ui.input(|i| i.stable_dt).min(0.1);
                if self.graph.is_some() {
                    ui.ctx().request_repaint();
                }
            }
            let side = ui.available_width().min(230.0);
            self.prev.show(
                ui,
                rs,
                lab,
                s,
                &PrevOpts { reps: 2, t: self.t, guides: false, ..Default::default() },
                self.graph.as_ref(),
                side,
            );
        } else {
            hint(ui, "Create or select a texture to preview the animation.");
        }
        let nm = self.target.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        match (&self.graph, &nm) {
            (None, Some(n)) => hint(ui, &format!("\"{n}\" is static.")),
            (Some(_), Some(n)) => hint(ui, &format!("Applied to \"{n}\" - editable in the NODES tab.")),
            (Some(_), None) => hint(ui, "Not applied yet: create the texture and the effect is attached automatically."),
            _ => {}
        }
        if let (Some(g), Some(s)) = (self.graph.clone(), src) {
            ui.separator();
            ui.label(RichText::new("Export flipbook").strong());
            ui.horizontal_wrapped(|ui| {
                ui.label("grid");
                ui.add(crate::theme::drag_value(&mut self.flip.cols).range(1..=16));
                ui.label("x");
                ui.add(crate::theme::drag_value(&mut self.flip.rows).range(1..=16));
                ui.label("frame px");
                crate::theme::kit::ComboBox::from_id_salt("flip_px").selected_text(self.flip.frame_px.to_string()).show_ui(ui, |ui| {
                    for n in [32, 64, 128, 256, 512] {
                        crate::theme::kit::selectable_value(ui, &mut self.flip.frame_px, n, n.to_string());
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("loop seconds");
                ui.add(crate::theme::drag_value(&mut self.flip.duration).range(0.1..=30.0).speed(0.05));
            });
            if crate::theme::btn_any(ui, "Bake flipbook texture")
                .on_hover_text("Renders the animation on the GPU into a sprite sheet and publishes it as a shared texture")
                .clicked()
            {
                let t0 = std::time::Instant::now();
                let sheet = lab.bake_flipbook(s, &g, self.flip.cols, self.flip.rows, self.flip.frame_px, self.flip.duration);
                let px = sheet.read(&lab.gpu);
                let id = cx.shared.add_texture(&format!("{}_flipbook", if name.is_empty() { "anim" } else { name }), sheet.w, sheet.h, px);
                self.status = format!(
                    "Flipbook {}x{} frames ({}x{}) baked in {:.0} ms as shared texture #{id}",
                    self.flip.cols,
                    self.flip.rows,
                    sheet.w,
                    sheet.h,
                    t0.elapsed().as_secs_f64() * 1000.0
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("fps");
                ui.add(crate::theme::drag_value(&mut self.out_fps).range(1.0..=60.0));
            });
            ui.horizontal_wrapped(|ui| { for f in Format::ALL.into_iter().filter(|f| animenc::video_available(*f)) {
                if crate::theme::btn_any(ui, format!("Save {}…", f.label())).on_hover_text("Transparent animated image of one loop (frame px / loop seconds / fps from above); frames are baked on the GPU, quantised + compressed on all cores").clicked() {
                    if let Some(s) = animenc::save_texture_anim(&lab.gpu, s, &g, &slug(if name.is_empty() { "anim" } else { name }), self.flip.frame_px, self.out_fps, self.flip.duration, f) { self.status = s; } }
            } });
            if !self.status.is_empty() {
                hint(ui, &self.status);
            }
        }
    }
    #[cfg(test)]
    pub fn free(&mut self, rs: &RenderState) {
        self.prev.free(rs);
    }
}
