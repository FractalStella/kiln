//! The window: a rail of workspace tabs, project open/save, and the shared texture library.
use crate::{gpu::Gpu, project, tabs::{self, library, *}};
use eframe::{egui, egui_wgpu};
use egui::{vec2, Color32};
use std::{collections::HashMap, path::PathBuf};

pub struct Shell {
    gpu: Gpu, rs: egui_wgpu::RenderState, tabs: Vec<Box<dyn Tab>>, cur: usize, shared: Shared, status: String, project_path: Option<PathBuf>,
    auto_shot: Option<(PathBuf, u32)>, scenario_done: bool, last: std::time::Instant, frame: u64, asset_sig: HashMap<&'static str, String>,
}

impl Shell {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, tab: Option<String>, auto_shot: Option<PathBuf>) -> Self {
        let rs = cc.wgpu_render_state.clone().expect("wgpu backend");
        let gpu = Gpu { device: rs.device.clone(), queue: rs.queue.clone() };
        let mut style = (*cc.egui_ctx.global_style()).clone(); style.visuals = egui::Visuals::dark(); style.spacing.item_spacing = vec2(6.0, 4.0); cc.egui_ctx.set_global_style(style);
        let tabs: Vec<Box<dyn Tab>> = vec![
            Box::new(rig2d::Rig2d::new(&gpu, &rs)), build::new(&gpu, &rs), world::new(&gpu, &rs), animate::new(&gpu, &rs), paint::new(&gpu, &rs), generate::new(&gpu, &rs), patterns::new(&gpu, &rs),
            shaders::new(&gpu, &rs), nodes::new(&gpu, &rs), dialogue::new(&gpu, &rs), music::new(&gpu, &rs), library::new(&gpu, &rs),
        ];
        let cur = tab.and_then(|t| tabs.iter().position(|x| x.id() == t)).unwrap_or(0);
        let mut s = Self { gpu, rs, tabs, cur, shared: Shared::default(), status: String::new(), project_path: None, auto_shot: auto_shot.map(|p| (p, 0)), scenario_done: false, last: std::time::Instant::now(), frame: 0, asset_sig: HashMap::new() };
        if let Some(p) = open { s.open_path(p); }
        s
    }
    fn cx_parts(&mut self) -> (usize, TabCtx<'_>) { let cur = self.cur; (cur, TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 }) }
    pub fn open_path(&mut self, p: PathBuf) {
        if p.extension().is_some_and(|e| e == "kiln") { self.open_project(&p); return; }
        let order: Vec<usize> = std::iter::once(self.cur).chain((0..self.tabs.len()).filter(|i| *i != self.cur)).collect();
        for i in order { let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; if self.tabs[i].open_path(&p, &mut cx) { self.cur = i; return; } }
        self.status = format!("No workspace can open {}", p.display());
    }
    fn open_dialog(&mut self) { if let Some(p) = rfd::FileDialog::new().add_filter("Kiln projects & images", &["kiln", "clip", "psd", "psb", "png", "jpg", "jpeg"]).pick_file() { self.open_path(p); } }
    fn save_project(&mut self, as_new: bool) {
        let path = match (&self.project_path, as_new) { (Some(p), false) => Some(p.clone()), _ => rfd::FileDialog::new().add_filter("Kiln project", &["kiln"]).set_file_name("untitled.kiln").save_file().map(|p| if p.extension().is_some_and(|e| e == "kiln") { p } else { p.with_extension("kiln") }) };
        let Some(path) = path else { return }; let t = std::time::Instant::now();
        let mut entries: Vec<(String, Vec<u8>)> = vec![];
        for i in 0..self.tabs.len() { let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; let id = self.tabs[i].id(); for (n, b) in self.tabs[i].save_entries(&mut cx) { entries.push((format!("{id}/{n}"), b)); } }
        let meta: Vec<serde_json::Value> = self.shared.textures.iter().map(|t| serde_json::json!({"id": t.id, "name": t.name, "w": t.w, "h": t.h})).collect();
        entries.push(("shared.json".into(), serde_json::to_vec(&serde_json::json!({"textures": meta, "next_id": self.shared.next_id})).unwrap_or_default()));
        for t in &self.shared.textures { if let Ok(b) = project::png(t.w, t.h, &t.rgba, image::ExtendedColorType::Rgba8) { entries.push((format!("shared/{}.png", t.id), b)); } }
        match project::write_zip(&path, &entries) { Ok(_) => { self.status = format!("Saved {} in {:.0} ms", path.display(), t.elapsed().as_secs_f64() * 1000.0); self.project_path = Some(path); } Err(e) => self.status = format!("Save failed: {e}") }
    }
    fn open_project(&mut self, p: &PathBuf) {
        let t = std::time::Instant::now();
        let all = match project::read_zip(p) { Ok(a) => a, Err(e) => { self.status = format!("Could not open project: {e}"); return; } };
        if let Some(m) = all.get("shared.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) {
            self.shared = Shared::default(); self.shared.next_id = m["next_id"].as_u64().unwrap_or(0) as u32;
            for t in m["textures"].as_array().cloned().unwrap_or_default() { let id = t["id"].as_u64().unwrap_or(0) as u32; if let Some((w, h, px)) = all.get(&format!("shared/{id}.png")).and_then(|b| project::decode_rgba(b)) { self.shared.textures.push(SharedTex { id, name: t["name"].as_str().unwrap_or("tex").into(), w, h, rgba: std::sync::Arc::new(px), rev: 1 }); } }
        }
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id(); let prefix = format!("{id}/");
            let mine: HashMap<String, Vec<u8>> = all.iter().filter_map(|(k, v)| k.strip_prefix(&prefix).map(|r| (r.to_string(), v.clone()))).collect();
            if !mine.is_empty() { let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; self.tabs[i].load_entries(&mine, &mut cx); }
        }
        self.status = format!("Opened {} in {:.0} ms", p.display(), t.elapsed().as_secs_f64() * 1000.0); self.project_path = Some(p.clone());
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); let ctx = &ctx;
        let now = std::time::Instant::now(); let dt = (now - self.last).as_secs_f32().min(0.1); self.last = now;
        ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())).map(|p| self.open_path(p));
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) { self.open_dialog(); }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) { let shift = ctx.input(|i| i.modifiers.shift); self.save_project(shift); }
        egui::Panel::left("rail").exact_size(104.0).show(ui, |ui| {
            ui.add_space(4.0); ui.heading("KILN");
            for i in 0..self.tabs.len() { let t = self.tabs[i].title(); if ui.add_sized([92.0, 26.0], egui::Button::new(t).selected(self.cur == i)).clicked() { self.cur = i; } }
            ui.add_space(8.0); ui.separator();
            if ui.add_sized([92.0, 24.0], egui::Button::new("Open")).clicked() { self.open_dialog(); }
            if ui.add_sized([92.0, 24.0], egui::Button::new("Save")).clicked() { self.save_project(false); }
            ui.add_space(8.0); ui.small(egui::RichText::new(self.rs.adapter.get_info().name).color(Color32::GRAY));
        });
        if !self.status.is_empty() { egui::Panel::bottom("shell_status").show(ui, |ui| { ui.label(&self.status); }); }
        self.frame += 1;
        if let Some(t) = library::take_nav_request() { if let Some(i) = self.tabs.iter().position(|x| x.id() == t) { self.cur = i; } }
        if self.frame % 60 == 0 { for i in 0..self.tabs.len() { let list = self.tabs[i].assets(); let id = self.tabs[i].id();
            let sig = list.iter().map(|a| format!("{}|{}|{:?}", a.name, a.detail, a.kind as u8)).collect::<Vec<_>>().join(";");
            if self.asset_sig.get(id).map_or(!list.is_empty(), |s| *s != sig) { self.asset_sig.insert(id, sig); library::provide(id, list); } } }
        let cur = self.cur; let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt };
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| { self.tabs[cur].ui(ui, &mut cx); });
        let _ = self.cx_parts_unused();
        if let Some((path, frames)) = &mut self.auto_shot {
            if self.tabs[self.cur].ready() { *frames += 1; }
            if *frames == 2 && !self.scenario_done && std::env::var("KILN_SCENARIO").is_ok() { self.scenario_done = true; let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; self.tabs[self.cur].test_scenario(&mut cx); }
            if *frames == 10 { let p = path.clone(); ctx.request_screenshot(move |image| {
                let px: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ = image::save_buffer(&p, &px, image.width() as u32, image.height() as u32, image::ColorType::Rgba8); std::process::exit(0); }); }
            if *frames > 90 { std::process::exit(2); }
            ctx.request_repaint();
        }
    }
}
impl Shell { fn cx_parts_unused(&mut self) -> usize { let _ = tabs::Placeholder { id: "", title: "" }; 0 } }
