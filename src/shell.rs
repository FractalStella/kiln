//! The window: a rail of workspace tabs, project open/save, the shared texture library, and session handling (remembered window / tab /
//! last project, autosave + recovery, unsaved-changes prompt, Help overlay, scripted input for tests).
use crate::{gpu::Gpu, inject::Script, project, tabs::{self, library, *}};
use eframe::{egui, egui_wgpu};
use egui::{vec2, Color32};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::{Path, PathBuf}, time::{Duration, Instant}};

const AUTOSAVE_EVERY: Duration = Duration::from_secs(120);

/// Remembered between runs (`prefs.json` in the data dir).
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)] #[serde(default)]
pub struct Prefs { pub size: Option<[f32; 2]>, pub pos: Option<[f32; 2]>, pub tab: Option<String>, pub last_project: Option<String> }
impl Prefs {
    pub fn load(dir: &Path) -> Prefs { std::fs::read(dir.join("prefs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, dir: &Path) { let _ = std::fs::create_dir_all(dir); let _ = std::fs::write(dir.join("prefs.json"), serde_json::to_vec_pretty(self).unwrap_or_default()); }
}
/// Where session files live. `KILN_DATA_DIR` overrides; headless test runs (auto-shot / scripted input) persist nothing unless it is set.
pub fn data_dir(test_mode: bool) -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KILN_DATA_DIR") { return Some(PathBuf::from(d)); }
    if test_mode { return None; }
    std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share/kiln-native"))
}

/// Cheap content fingerprint (names + bytes) used to tell whether the project changed since the last save.
fn fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    let mut h = 0xcbf29ce484222325u64; let mut mix = |w: u64| { h = (h ^ w).wrapping_mul(0x100000001b3); h ^= h >> 29; };
    for (n, b) in entries { for c in n.bytes() { mix(c as u64); } mix(b.len() as u64); let mut ch = b.chunks_exact(8); for c in &mut ch { mix(u64::from_le_bytes(c.try_into().unwrap())); } for &c in ch.remainder() { mix(c as u64); } }
    h
}

pub struct Shell {
    gpu: Gpu, rs: egui_wgpu::RenderState, tabs: Vec<Box<dyn Tab>>, cur: usize, shared: Shared, status: String, project_path: Option<PathBuf>,
    auto_shot: Option<(PathBuf, u32)>, scenario_done: bool, last: Instant, frame: u64, asset_sig: HashMap<&'static str, String>,
    // session
    data_dir: Option<PathBuf>, prefs: Prefs, prefs_saved: Prefs, prefs_at: Instant, help: bool,
    autosave_at: Instant, baseline: Option<u64>, baseline_frame: u64, recover: Option<PathBuf>, close_prompt: bool, allow_close: bool,
    // scripted input
    script: Option<Script>, input_frame: u64, shot_frame: u64, ready: bool,
}

impl Shell {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, tab: Option<String>, auto_shot: Option<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        let rs = cc.wgpu_render_state.clone().expect("wgpu backend");
        let gpu = Gpu { device: rs.device.clone(), queue: rs.queue.clone() };
        crate::theme::apply(&cc.egui_ctx);
        let tabs: Vec<Box<dyn Tab>> = vec![
            Box::new(rig2d::Rig2d::new(&gpu, &rs)), build::new(&gpu, &rs), world::new(&gpu, &rs), animate::new(&gpu, &rs), paint::new(&gpu, &rs), generate::new(&gpu, &rs), patterns::new(&gpu, &rs),
            shaders::new(&gpu, &rs), nodes::new(&gpu, &rs), dialogue::new(&gpu, &rs), music::new(&gpu, &rs), library::new(&gpu, &rs),
        ];
        let prefs = data_dir.as_deref().map(Prefs::load).unwrap_or_default();
        let cur = tab.or(prefs.tab.clone()).and_then(|t| tabs.iter().position(|x| x.id() == t)).unwrap_or(0);
        let script = match std::env::var("KILN_INPUT") { Ok(p) => match Script::load(&p) { Ok(s) => Some(s), Err(e) => { eprintln!("KILN_INPUT: {e}"); std::process::exit(3) } }, Err(_) => None };
        let shot_frame = std::env::var("KILN_INPUT_END_FRAME").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| script.as_ref().map_or(0, |s| s.end_frame + 6));
        let mut s = Self { gpu, rs, tabs, cur, shared: Shared::default(), status: String::new(), project_path: None, auto_shot: auto_shot.map(|p| (p, 0)), scenario_done: false, last: Instant::now(), frame: 0, asset_sig: HashMap::new(),
            prefs_saved: prefs.clone(), prefs, prefs_at: Instant::now(), help: false, autosave_at: Instant::now(), baseline: None, baseline_frame: 0, recover: None, close_prompt: false, allow_close: false,
            script, input_frame: 0, shot_frame, ready: false, data_dir };
        let explicit = open.is_some();
        if let Some(p) = open { s.open_path(p); }
        else if let Some(p) = s.prefs.last_project.clone().map(PathBuf::from).filter(|p| p.exists() && s.data_dir.is_some()) { s.open_project(&p); }
        if !explicit { if let Some(dir) = &s.data_dir { let a = dir.join("autosave.kiln"); if a.exists() { s.recover = Some(a); } } }
        s.baseline_frame = 30; s
    }

    /// Every tab's entries plus the shared library. `with_png` = false skips PNG encoding of shared textures (fingerprinting).
    fn collect_entries(&mut self, with_png: bool) -> Vec<(String, Vec<u8>)> {
        let mut entries: Vec<(String, Vec<u8>)> = vec![];
        for i in 0..self.tabs.len() { let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; let id = self.tabs[i].id(); for (n, b) in self.tabs[i].save_entries(&mut cx) { entries.push((format!("{id}/{n}"), b)); } }
        let meta: Vec<serde_json::Value> = self.shared.textures.iter().map(|t| serde_json::json!({"id": t.id, "name": t.name, "w": t.w, "h": t.h})).collect();
        entries.push(("shared.json".into(), serde_json::to_vec(&serde_json::json!({"textures": meta, "next_id": self.shared.next_id})).unwrap_or_default()));
        for t in &self.shared.textures {
            if with_png { if let Ok(b) = project::png(t.w, t.h, &t.rgba, image::ExtendedColorType::Rgba8) { entries.push((format!("shared/{}.png", t.id), b)); } }
            else { entries.push((format!("shared/{}.rev", t.id), t.rev.to_le_bytes().to_vec())); }
        }
        entries
    }
    fn current_fp(&mut self) -> u64 { let e = self.collect_entries(false); fingerprint(&e) }
    fn dirty(&mut self) -> bool { let fp = self.current_fp(); self.baseline.is_some_and(|b| b != fp) }
    fn mark_clean_soon(&mut self) { self.baseline = None; self.baseline_frame = self.frame + 30; }
    fn autosave_path(&self) -> Option<PathBuf> { self.data_dir.as_ref().map(|d| d.join("autosave.kiln")) }
    fn remove_autosave(&self) { if let Some(p) = self.autosave_path() { let _ = std::fs::remove_file(p); } }
    fn autosave(&mut self) {
        let Some(path) = self.autosave_path() else { return }; if !self.dirty() { return; }
        if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
        let entries = self.collect_entries(true); let t = Instant::now();
        match project::write_zip(&path, &entries) { Ok(_) => self.status = format!("Autosaved ({:.0} ms)", t.elapsed().as_secs_f64() * 1000.0), Err(e) => self.status = format!("Autosave failed: {e}") }
    }

    pub fn open_path(&mut self, p: PathBuf) {
        if p.extension().is_some_and(|e| e == "kiln") { self.open_project(&p); return; }
        // the visible tab gets first refusal (it may claim e.g. images only while active), then every other tab
        { let i = self.cur; let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; if self.tabs[i].open_path_active(&p, &mut cx) { return; } }
        let order: Vec<usize> = (0..self.tabs.len()).filter(|i| *i != self.cur).collect();
        for i in order { let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; if self.tabs[i].open_path(&p, &mut cx) { self.cur = i; return; } }
        self.status = format!("No workspace can open {}", p.display());
    }
    fn open_dialog(&mut self) { if let Some(p) = rfd::FileDialog::new().add_filter("Kiln projects & assets", &["kiln", "clip", "psd", "psb", "png", "jpg", "jpeg", "json", "kdlg", "sf2", "wav", "ogg", "mp3", "flac"]).pick_file() { self.open_path(p); } }
    fn save_project(&mut self, as_new: bool) {
        let path = match (&self.project_path, as_new) { (Some(p), false) => Some(p.clone()), _ => rfd::FileDialog::new().add_filter("Kiln project", &["kiln"]).set_file_name("untitled.kiln").save_file().map(|p| if p.extension().is_some_and(|e| e == "kiln") { p } else { p.with_extension("kiln") }) };
        if let Some(p) = path { self.save_to(p); }
    }
    fn save_to(&mut self, path: PathBuf) -> bool {
        let t = Instant::now(); let entries = self.collect_entries(true);
        match project::write_zip(&path, &entries) {
            Ok(_) => { self.status = format!("Saved {} in {:.0} ms", path.display(), t.elapsed().as_secs_f64() * 1000.0); self.prefs.last_project = Some(path.display().to_string()); self.project_path = Some(path); self.mark_clean_soon(); self.remove_autosave(); true }
            Err(e) => { self.status = format!("Save failed: {e}"); false }
        }
    }
    fn open_project(&mut self, p: &PathBuf) {
        let t = Instant::now();
        let all = match project::read_zip(p) { Ok(a) => a, Err(e) => { self.status = format!("Could not open project: {e}"); return; } };
        if let Some(m) = all.get("shared.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) {
            self.shared.reset(); self.shared.next_id = m["next_id"].as_u64().unwrap_or(0) as u32;
            for t in m["textures"].as_array().cloned().unwrap_or_default() { let id = t["id"].as_u64().unwrap_or(0) as u32; if let Some((w, h, px)) = all.get(&format!("shared/{id}.png")).and_then(|b| project::decode_rgba(b)) { self.shared.textures.push(SharedTex { id, name: t["name"].as_str().unwrap_or("tex").into(), w, h, rgba: std::sync::Arc::new(px), rev: 1 }); } }
            self.shared.sync_events();
        }
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id(); let prefix = format!("{id}/");
            let mine: HashMap<String, Vec<u8>> = all.iter().filter_map(|(k, v)| k.strip_prefix(&prefix).map(|r| (r.to_string(), v.clone()))).collect();
            if !mine.is_empty() { let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; self.tabs[i].load_entries(&mine, &mut cx); }
        }
        self.status = format!("Opened {} in {:.0} ms", p.display(), t.elapsed().as_secs_f64() * 1000.0); self.project_path = Some(p.clone()); self.prefs.last_project = Some(p.display().to_string()); self.mark_clean_soon();
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.help;
        egui::Window::new("Help - shortcuts").open(&mut open).default_width(560.0).default_height(520.0).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Everywhere"); ui.monospace("Ctrl+O - open project / file      Ctrl+S - save (Shift: save as)\nF1 - this help      Drop files onto the window to import them (all of them)");
                ui.label("Projects autosave every 2 minutes; unsaved work is offered back after a crash.");
                let order: Vec<usize> = std::iter::once(self.cur).chain((0..self.tabs.len()).filter(|i| *i != self.cur)).collect();
                for i in order { ui.separator(); let h = self.tabs[i].help(); ui.strong(format!("{}{}", self.tabs[i].title(), if i == self.cur { "  (current)" } else { "" }));
                    if h.is_empty() { ui.weak("no shortcuts listed"); } else { ui.monospace(h); } }
            });
        });
        self.help = open;
    }
    fn session_windows(&mut self, ctx: &egui::Context) {
        if let Some(a) = self.recover.clone() {
            egui::Window::new("Recover unsaved work?").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                let age = std::fs::metadata(&a).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(String::new(), |d| format!(" from {} min ago", d.as_secs() / 60));
                ui.label(format!("Kiln found an autosave{age}. Restore it?"));
                ui.horizontal(|ui| {
                    if ui.button("Recover").clicked() { self.open_project(&a); self.project_path = None; self.baseline = Some(0); self.baseline_frame = u64::MAX; self.recover = None; }
                    if ui.button("Discard").clicked() { let _ = std::fs::remove_file(&a); self.recover = None; }
                });
            });
        }
        if self.close_prompt {
            egui::Window::new("Unsaved changes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label("The project has changes that are not saved.");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() { let p = self.project_path.clone().or_else(|| rfd::FileDialog::new().add_filter("Kiln project", &["kiln"]).set_file_name("untitled.kiln").save_file().map(|p| p.with_extension("kiln"))); if let Some(p) = p { if self.save_to(p) { self.allow_close = true; self.close_prompt = false; ctx.send_viewport_cmd(egui::ViewportCommand::Close); } } }
                    if ui.button("Discard").clicked() { self.allow_close = true; self.close_prompt = false; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                    if ui.button("Cancel").clicked() { self.close_prompt = false; }
                });
            });
        }
    }
    fn remember_window(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.data_dir.clone() else { return };
        ctx.input(|i| { let v = i.viewport(); if let Some(r) = v.inner_rect { if !v.maximized.unwrap_or(false) && !v.fullscreen.unwrap_or(false) { self.prefs.size = Some([r.width(), r.height()]); } } if let Some(r) = v.outer_rect { self.prefs.pos = Some([r.min.x, r.min.y]); } });
        self.prefs.tab = Some(self.tabs[self.cur].id().to_string());
        if self.prefs != self.prefs_saved && self.prefs_at.elapsed() > Duration::from_secs(2) { self.prefs.save(&dir); self.prefs_saved = self.prefs.clone(); self.prefs_at = Instant::now(); }
    }
}

impl eframe::App for Shell {
    /// Scripted input (`KILN_INPUT`): events scheduled for the current frame enter egui exactly like window-system events. The script clock
    /// only runs once the current tab reports `ready()`, so frame numbers are relative to "the tab is up".
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let screen = raw.screen_rect.map(|r| r.size()).unwrap_or_else(|| ctx.content_rect().size());
        if std::env::var("KILN_DEBUG").is_ok() { eprintln!("hook ready={} f={}", self.ready, self.input_frame); } if self.ready { self.input_frame += 1; if let Some(s) = &mut self.script { s.inject(self.input_frame, raw, screen); } }
    }
    fn on_exit(&mut self) {
        if let Some(dir) = &self.data_dir { self.prefs.save(dir); }
        if self.allow_close { self.remove_autosave(); }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); let ctx = &ctx;
        // Tab/click can leave keyboard focus on a button, which makes `egui_wants_keyboard_input()` true and silences every tab's hotkeys: only text fields keep focus.
        if let Some(id) = ctx.memory(|m| m.focused()) { if !ctx.text_edit_focused() { ctx.memory_mut(|m| m.surrender_focus(id)); } }
        let now = Instant::now(); let dt = (now - self.last).as_secs_f32().min(0.1); self.last = now;
        self.ready = self.tabs[self.cur].ready();
        // ---- files (every dropped file, in order)
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in dropped { self.open_path(p); }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) { self.open_dialog(); }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) { let shift = ctx.input(|i| i.modifiers.shift); self.save_project(shift); }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) { self.help = !self.help; }
        // ---- close with unsaved changes
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.data_dir.is_some() && self.baseline.is_some() && self.dirty() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.close_prompt = true; } else { self.allow_close = true; }
        }
        egui::Panel::left("rail").exact_size(138.0).frame(egui::Frame::NONE.fill(crate::theme::INK0).stroke(egui::Stroke::new(1.0, crate::theme::LINE))).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
            crate::theme::logo(ui);
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), egui::Sense::hover()); crate::theme::ember_line(ui, line);
            ui.add_space(8.0);
            for i in 0..self.tabs.len() { let (id, t) = (self.tabs[i].id(), self.tabs[i].title()); if crate::theme::rail_button(ui, id, t, self.cur == i).clicked() { self.cur = i; } }
            ui.add_space(14.0);
            ui.vertical_centered(|ui| { ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (label, tip) in [("Open", "Ctrl+O"), ("Save", "Ctrl+S"), ("Help", "F1")] {
                    let b = ui.add_sized([112.0, 26.0], egui::Button::new(label).selected(label == "Help" && self.help)).on_hover_text(tip);
                    if b.clicked() { match label { "Open" => self.open_dialog(), "Save" => self.save_project(false), _ => self.help = !self.help } }
                } });
            ui.add_space(10.0); ui.vertical_centered(|ui| { ui.label(egui::RichText::new(self.rs.adapter.get_info().name).small().color(crate::theme::BONE3)); });
        });
        if !self.status.is_empty() { egui::Panel::bottom("shell_status").show(ui, |ui| { ui.label(&self.status); }); }
        self.frame += 1;
        if self.frame % 60 == 0 { for i in 0..self.tabs.len() { let list = self.tabs[i].assets(); let id = self.tabs[i].id();
            let sig = list.iter().map(|a| format!("{}|{}|{:?}", a.name, a.detail, a.kind as u8)).collect::<Vec<_>>().join(";");
            if self.asset_sig.get(id).map_or(!list.is_empty(), |s| *s != sig) { self.asset_sig.insert(id, sig); library::provide(id, list); } } }
        self.shared.sync_events();
        let cur = self.cur; let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt };
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| { self.tabs[cur].ui(ui, &mut cx); });
        self.shared.sync_events();
        if let Some(t) = tabs::take_tab_request() { if let Some(i) = self.tabs.iter().position(|x| x.id() == t) { self.cur = i; } }
        self.help_window(ctx); self.session_windows(ctx); self.remember_window(ctx);
        // ---- project baseline + autosave
        if self.baseline.is_none() && self.frame >= self.baseline_frame && self.recover.is_none() { self.baseline = Some(self.current_fp()); self.autosave_at = Instant::now(); }
        if self.data_dir.is_some() && self.baseline.is_some() && self.autosave_at.elapsed() >= AUTOSAVE_EVERY { self.autosave(); self.autosave_at = Instant::now(); }
        // ---- headless testing
        let shoot = |p: PathBuf, exit: bool| screenshot(ctx, p, exit);
        if let Some(s) = &self.script { for p in s.shots_at(self.input_frame) { shoot(p, false); } }
        if self.script.is_some() {
            if let Some((path, _)) = &self.auto_shot {
                if self.input_frame == 2 && !self.scenario_done && std::env::var("KILN_SCENARIO").is_ok() { self.scenario_done = true; let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; self.tabs[self.cur].test_scenario(&mut cx); }
                if self.input_frame == self.shot_frame && self.ready { shoot(path.clone(), true); }
                if self.input_frame > self.shot_frame + 120 { std::process::exit(2); }
            }
            ctx.request_repaint();
        } else if let Some((path, frames)) = &mut self.auto_shot {
            if self.tabs[self.cur].ready() { *frames += 1; }
            if *frames == 2 && !self.scenario_done && std::env::var("KILN_SCENARIO").is_ok() { self.scenario_done = true; let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 }; self.tabs[self.cur].test_scenario(&mut cx); }
            if *frames == 10 { shoot(path.clone(), true); }
            if *frames > 90 { std::process::exit(2); }
            ctx.request_repaint();
        }
    }
}

/// Saves the next rendered frame to `path`, optionally exiting the process afterwards (headless runs).
fn screenshot(ctx: &egui::Context, p: PathBuf, exit: bool) {
    ctx.request_screenshot(move |image| {
        let px: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
        let _ = image::save_buffer(&p, &px, image.width() as u32, image.height() as u32, image::ColorType::Rgba8); if exit { std::process::exit(0); } });
}
