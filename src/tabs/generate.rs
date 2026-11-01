//! GENERATE: procedural textures (noise, foliage cards, surfaces) rendered by WGSL fragment shaders; sliders re-render the full-size texture on the GPU every frame.
//! The shared texture lab / UI toolkit used by GENERATE, PATTERNS and NODES lives in `src/texgen/` (mounted here because `main.rs` is not ours to edit).
use super::*;
use serde::{Deserialize, Serialize};
use crate::texgen::{anim::QuickOpts, defs::{self, Group}, post::PostFx, cube::{CubeOpts, CubePreview}, ui::{self, AnimPanel, FlipSettings, PrevOpts, Preview, Thumbs, Vals}, Family, Lab, LabTex};

#[derive(Serialize, Deserialize, Default)]
struct State { gen_id: String, size: u32, seed: u32, vals: HashMap<String, Vals>, post: Option<PostFx>, tile: bool, name: String, linked: Option<u32>, auto_update: bool, quick: Option<QuickOpts>, flip: Option<FlipSettings> }

pub struct GenerateTab {
    gpu: Gpu, rs: egui_wgpu::RenderState, lab: Arc<Lab>,
    sel: usize, size: u32, seed: u32, vals: Vec<Vals>, post: PostFx, tile: bool, cube: CubePreview, cube_on: bool, cube_o: CubeOpts,
    bufs: Option<[LabTex; 3]>, cur: usize, dirty: bool, preview: Preview, thumbs: Thumbs,
    name: String, auto_name: String, linked: Option<u32>, auto_update: bool, anim: AnimPanel, status: String, render_ms: f32, rng: u64, target: Option<u32>, show_post: bool,
}
pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { Box::new(GenerateTab::new(gpu, rs)) }

impl GenerateTab {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let sel = 0;
        Self { gpu: gpu.clone(), rs: rs.clone(), lab: Lab::global(gpu), sel, size: 512, seed: 1, vals: defs::GENS.iter().map(|d| Vals::new(d.params, d.colors)).collect(), post: PostFx::default(), tile: true, cube: CubePreview::default(), cube_on: false, cube_o: CubeOpts::default(),
            bufs: None, cur: 0, dirty: true, preview: Preview::default(), thumbs: Thumbs::default(), name: ui::slug(defs::GENS[sel].name), auto_name: ui::slug(defs::GENS[sel].name), linked: None, auto_update: true, anim: AnimPanel::default(), status: String::new(), render_ms: 0.0, rng: ui::seed_from_time(), target: None, show_post: false }
    }
    fn def(&self) -> &'static defs::Def { &defs::GENS[self.sel] }

    /// Re-render the current generator + post stack at full size (GPU only, no readback).
    fn render(&mut self) {
        let t0 = std::time::Instant::now();
        if self.bufs.as_ref().map_or(true, |b| b[0].w != self.size) { self.bufs = Some([LabTex::new(&self.gpu, self.size, self.size), LabTex::new(&self.gpu, self.size, self.size), LabTex::new(&self.gpu, self.size, self.size)]); }
        let b = self.bufs.as_ref().unwrap(); let v = &self.vals[self.sel];
        self.lab.render_gen(Family::Gen, self.sel as u32, self.seed, &v.p, &v.c, &b[0]);
        self.cur = self.post.apply(&self.lab, [&b[0], &b[1], &b[2]]);
        self.lab.sync(); self.render_ms = t0.elapsed().as_secs_f32() * 1000.0; self.dirty = false;
    }
    /// Render at an arbitrary size into CPU memory (used for Replace / Overlay at the target's resolution).
    fn render_cpu(&self, w: u32, h: u32) -> Vec<u8> {
        let b = [LabTex::new(&self.gpu, w, h), LabTex::new(&self.gpu, w, h), LabTex::new(&self.gpu, w, h)]; let v = &self.vals[self.sel];
        self.lab.render_gen(Family::Gen, self.sel as u32, self.seed, &v.p, &v.c, &b[0]);
        let c = self.post.apply(&self.lab, [&b[0], &b[1], &b[2]]); b[c].read(&self.gpu)
    }
    fn result(&self) -> Option<&LabTex> { self.bufs.as_ref().map(|b| &b[self.cur]) }
    fn publish(&mut self, cx: &mut TabCtx, create: bool) {
        let Some(t) = self.result() else { return }; let (w, h) = (t.w, t.h); let t0 = std::time::Instant::now(); let rgba = t.read(&self.gpu);
        match (create, self.linked.filter(|id| cx.shared.texture(*id).is_some())) {
            (false, Some(id)) => { cx.shared.update_texture(id, w, h, rgba); self.status = format!("Updated shared texture #{id} ({w}x{h}) - readback {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0); }
            _ => {
                let nm = if self.name.trim().is_empty() { ui::slug(self.def().name) } else { self.name.trim().to_string() };
                let id = cx.shared.add_texture(&nm, w, h, rgba); self.linked = Some(id); self.anim.apply_to(id); self.status = format!("Created \"{}\" ({w}x{h}) - readback {:.0} ms", cx.shared.texture(id).map_or("", |t| t.name.as_str()), t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }
    fn apply_target(&mut self, cx: &mut TabCtx, overlay: bool) {
        let Some(tid) = self.target else { self.status = "Choose a target texture first".into(); return };
        let Some((w, h, base)) = cx.shared.texture(tid).map(|t| (t.w, t.h, (*t.rgba).clone())) else { return };
        let px = self.render_cpu(w, h);
        let out = if overlay { let mut d = base; ui::alpha_over(&mut d, &px); d } else { px };
        cx.shared.update_texture(tid, w, h, out); self.status = format!("{} \"{}\"", if overlay { "Overlaid onto" } else { "Replaced" }, cx.shared.texture(tid).map_or("", |t| t.name.as_str()));
    }
    fn select(&mut self, i: usize) { self.sel = i; let n = ui::slug(defs::GENS[i].name); if self.name == self.auto_name { self.name = n.clone(); } self.auto_name = n; self.dirty = true; }

    fn draw(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        for (kind, payload) in mailbox::take("generate") {
            if kind != "texture" { continue; }
            if let Some(id) = payload.trim().parse::<u32>().ok().filter(|id| cx.shared.texture(*id).is_some()) {
                // the texture sent from PAINT becomes the Replace/Overlay target
                // (not `linked`: auto-update would overwrite the painting as soon as a slider is released)
                self.target = Some(id); self.status = format!("Texture \"{}\" selected as target - pick a generator, then Replace / Overlay", cx.shared.texture(id).map_or("", |t| t.name.as_str()));
            }
        }
        self.thumbs.new_frame();
        if self.linked.is_some_and(|id| cx.shared.texture(id).is_none()) { self.linked = None; self.anim.target = None; }
        let mut released = false;
        egui::Panel::left("gen_list").default_size(250.0).size_range(180.0..=320.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| {
            ui.heading("Pick a generator");
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (g, title, sub) in [(Group::Noise, "NOISE", "tweak scale, octaves, contrast"), (Group::Foliage, "FOLIAGE", "alpha cutout cards, bark"), (Group::Surfaces, "SURFACES", "brick, stone, planks, metal, tiles")] {
                    ui.add_space(4.0); ui.label(egui::RichText::new(title).strong()); ui::hint(ui, sub);
                    for (i, d) in defs::GENS.iter().enumerate().filter(|(_, d)| d.group == g) {
                        let vals = Vals::new(d.params, d.colors);
                        let tex = self.thumbs.get(&self.rs, &self.lab, d.id, |t| self.lab.render_gen(Family::Gen, i as u32, 1, &vals.p, &vals.c, t));
                        if ui::thumb_row(ui, tex, d.name, i == self.sel).clicked() { self.select(i); }
                    }
                }
            });
        }));
        egui::Panel::right("gen_right").default_size(310.0).size_range(230.0..=380.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let d = self.def();
                ui::section(ui, &format!("Tweak - {}", d.name), true, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("New seed").clicked() { self.seed = 1 + (ui::rand01(&mut self.rng) * 9998.0) as u32; self.dirty = true; released = true; }
                        if ui.button("Randomize").clicked() { let sel = self.sel; let mut rng = self.rng; self.vals[sel].randomize(d.params, &[], &mut rng); self.rng = rng; self.dirty = true; released = true; }
                        if ui.button("Reset").clicked() { self.vals[self.sel] = Vals::new(d.params, d.colors); self.dirty = true; released = true; }
                    });
                    let ch = ui::params_ui(ui, d.params, d.colors, &mut self.vals[self.sel]); self.dirty |= ch.changed; released |= ch.released;
                    if d.alpha { ui::hint(ui, "Has transparent areas (cutout card): previewed over a checker."); }
                    if d.overlay { ui::hint(ui, "Overlay: composites over the target texture instead of replacing it."); }
                });
                ui::section(ui, "Post effects (GPU)", self.show_post, |ui| { let ch = self.post.ui(ui); self.dirty |= ch.changed; released |= ch.released; });
                ui::section(ui, "1. Create it", true, |ui| {
                    let linked = self.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
                    let (c, u) = ui::create_block(ui, &mut self.name, linked.as_deref(), &mut self.auto_update);
                    if self.dirty { self.render(); }
                    if c { self.publish(cx, true); } if u { self.publish(cx, false); }
                    ui.separator();
                    let names: Vec<(u32, String)> = cx.shared.textures.iter().map(|t| (t.id, format!("{} ({}px)", t.name, t.w))).collect();
                    ui.horizontal_wrapped(|ui| { ui.label("target"); egui::ComboBox::from_id_salt("gen_target").selected_text(names.iter().find(|n| Some(n.0) == self.target).map_or("- choose texture -", |n| n.1.as_str())).show_ui(ui, |ui| { for (id, n) in &names { ui.selectable_value(&mut self.target, Some(*id), n); } }); });
                    ui.horizontal_wrapped(|ui| { if ui.button(if self.def().overlay { "Overlay" } else { "Replace" }).clicked() { let ov = self.def().overlay; self.apply_target(cx, ov); } if self.def().overlay && ui.button("Replace").clicked() { self.apply_target(cx, false); } });
                    if !self.status.is_empty() { ui::hint(ui, &self.status); }
                });
                ui::section(ui, "2. Animate it (optional)", false, |ui| {
                    let name = self.linked.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone())).unwrap_or_else(|| self.name.clone());
                    if self.dirty { self.render(); }
                    let src = self.bufs.as_ref().map(|b| &b[self.cur]);
                    self.anim.ui(ui, cx, &self.lab, &self.rs, src, &name);
                });
            });
        }));
        egui::Panel::top("gen_top").frame(crate::theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            ui.label("size"); if ui::size_combo(ui, &self.gpu.device, "gen_size", &mut self.size, |s| format!("{s} x {s}")) { self.dirty = true; }
            ui.label("seed"); if ui.add(egui::DragValue::new(&mut self.seed).range(1..=99999)).changed() { self.dirty = true; released = true; }
            ui.checkbox(&mut self.tile, "Tile 3x3 preview"); ui.checkbox(&mut self.cube_on, "3D cube");
            ui.separator(); let s = self.size; ui.weak(if crate::theme::dev() { format!("{} - {s}x{s} - seed {} - {:.1} ms GPU", self.def().name, self.seed, self.render_ms) } else { format!("{} · {s}x{s} · seed {}", self.def().name, self.seed) });
        }); });
        if self.dirty { self.render(); }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(20, 17, 14))).show(ui, |ui| {
            let cw = 280.0f32; let mut side = ui::fit_side(ui, 8.0); if self.cube_on { side = side.min(ui.available_width() - cw - 24.0).max(96.0); }
            let (cube, rs, lab, o) = (&mut self.cube, &self.rs, &self.lab, &mut self.cube_o); let (graph, at) = (self.anim.graph.as_ref(), self.anim.t); let on = self.cube_on;
            ui.horizontal_top(|ui| {
                ui.add_space(((ui.available_width() - side - if on { cw + 16.0 } else { 0.0 }) / 2.0).max(0.0));
                ui.vertical(|ui| { ui.add_space(((ui.available_height() - side) / 2.0).max(0.0)); if let Some(b) = &self.bufs { let t = &b[self.cur]; self.preview.show(ui, rs, lab, t, &PrevOpts { reps: if self.tile { 3 } else { 1 }, ..Default::default() }, None, side); } });
                if on { ui.add_space(8.0); if let Some(b) = &self.bufs { let t = &b[self.cur]; ui.vertical(|ui| { ui.add_space(((ui.available_height() - 240.0) / 2.0).max(0.0)); cube.column(ui, rs, lab, t, graph, at, o, cw); }); } }
            });
        });
        if released && self.auto_update && self.linked.is_some() { if self.dirty { self.render(); } self.publish(cx, false); }
    }
}

impl Tab for GenerateTab {
    fn id(&self) -> &'static str { "generate" }
    fn shell_undo(&self) -> bool { true }
    // ---- help overlay text (QA) ----
    fn help(&self) -> &'static str { "Click a generator - pick it\nDrag a slider - live re-render (release updates the linked texture)\nDouble-click a slider value - type a number\nDrag inside the 3D cube - rotate it" }
    fn title(&self) -> &'static str { "GENERATE" }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) { self.draw(ui, cx); }
    fn ready(&self) -> bool { self.bufs.is_some() }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let st = State { gen_id: self.def().id.into(), size: self.size, seed: self.seed, vals: defs::GENS.iter().enumerate().map(|(i, d)| (d.id.to_string(), self.vals[i].clone())).collect(), post: Some(self.post.clone()), tile: self.tile, name: self.name.clone(), linked: self.linked, auto_update: self.auto_update, quick: Some(self.anim.o.clone()), flip: Some(self.anim.flip.clone()) };
        serde_json::to_vec_pretty(&st).map(|b| vec![("state.json".to_string(), b)]).unwrap_or_default()
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let Some(st) = entries.get("state.json").and_then(|b| serde_json::from_slice::<State>(b).ok()) else { return };
        if let Some(i) = defs::GENS.iter().position(|d| d.id == st.gen_id) { self.sel = i; }
        self.size = if st.size >= 16 { ui::fit_size(&self.gpu.device, st.size) } else { 512 }; self.seed = st.seed.max(1); self.tile = st.tile; self.name = st.name; self.linked = st.linked; self.auto_update = st.auto_update;
        for (i, d) in defs::GENS.iter().enumerate() { if let Some(v) = st.vals.get(d.id) { let mut v = v.clone(); v.fit(d.params, d.colors); self.vals[i] = v; } }
        if let Some(mut p) = st.post { p.fix(); self.post = p; }
        if let Some(q) = st.quick { self.anim.o = q; } if let Some(f) = st.flip { self.anim.flip = f; }
        self.anim.set_target(self.linked); self.auto_name = String::new(); self.dirty = true; self.bufs = None;
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        // GPU timing at 2048^2 for every generator (3 renders each, sync'd)
        let bench = LabTex::new(&self.gpu, 2048, 2048); let mut worst = (0.0f32, "");
        for (i, d) in defs::GENS.iter().enumerate() {
            let v = Vals::new(d.params, d.colors); let t0 = std::time::Instant::now();
            for _ in 0..3 { self.lab.render_gen(Family::Gen, i as u32, 1, &v.p, &v.c, &bench); self.lab.sync(); }
            let ms = t0.elapsed().as_secs_f32() * 1000.0 / 3.0; if ms > worst.0 { worst = (ms, d.name); }
            println!("bench 2048x2048 {:<28} {:>7.2} ms", d.name, ms);
        }
        println!("bench worst: {} {:.2} ms", worst.1, worst.0);
        self.size = 1024; self.sel = defs::GENS.iter().position(|d| d.id == "n_marble").unwrap(); self.seed = 7; self.vals[self.sel].p[1] = 4.0;
        self.post.steps.iter_mut().find(|s| s.id == "hsb").unwrap().on = true; self.post.steps.iter_mut().find(|s| s.id == "hsb").unwrap().vals.p[1] = 25.0;
        self.render(); self.publish(cx, true);
        self.o_quick("water");
        self.sel = defs::GENS.iter().position(|d| d.id == "brick").unwrap(); self.name = "brick".into(); self.dirty = true; self.render(); self.publish(cx, true);
        self.o_quick("scroll");
        let g = self.anim.graph.clone().unwrap(); let src = self.result().unwrap(); let t0 = std::time::Instant::now();
        let sheet = self.lab.bake_flipbook(src, &g, 4, 4, 256, 2.0); let px = sheet.read(&self.gpu);
        if let Ok(dir) = std::env::var("KILN_OUT") { for f in [crate::texgen::animenc::Format::Gif, crate::texgen::animenc::Format::Apng] { let t0 = std::time::Instant::now();
            match crate::texgen::animenc::texture_anim_tex(&self.gpu, src, &g, 128, 12.0, 2.0, f) { Ok(b) => { let _ = std::fs::write(format!("{dir}/brick_scroll.{}", f.ext().replace("png", "apng.png")), &b); println!("{} export: {} bytes in {:.0} ms", f.label(), b.len(), t0.elapsed().as_secs_f32() * 1000.0); } Err(e) => println!("{} export failed: {e}", f.label()) } } }
        println!("flipbook 1024x1024 sheet baked + read in {:.1} ms ({} bytes)", t0.elapsed().as_secs_f32() * 1000.0, px.len());
        let id = cx.shared.add_texture("brick_scroll_flipbook", sheet.w, sheet.h, px); println!("flipbook shared id {id}");
        self.sel = defs::GENS.iter().position(|d| d.id == "f_leaves").unwrap(); self.size = 512; self.dirty = true; self.tile = true;
        self.post.steps.iter_mut().find(|s| s.id == "hsb").unwrap().on = false; self.render();
        self.sel = defs::GENS.iter().position(|d| d.id == "n_lava").unwrap(); self.dirty = true;
        self.cube_on = true; self.cube.yaw = 0.9;
        println!("scenario: shared textures = {}", cx.shared.textures.len());
    }
}
impl GenerateTab {
    fn o_quick(&mut self, kind: &str) { self.anim.o.kind = kind.into(); self.anim.rebuild(); if let Some(id) = self.linked { self.anim.apply_to(id); } }
}
