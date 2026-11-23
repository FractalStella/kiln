use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, Color32};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};
mod host;
mod panels;
mod view;
use host::Host;

const HOST_SCRIPT: &str = include_str!("../../assets/engine/kiln_host.gd");

#[derive(Clone, Debug)]
enum Rk { Open(String), Tree, Props(String, Vec<String>), Info, Mut, Classes, ResClasses(String), Anims, Groups, Saved(bool), Play, Picked, Focus, RTree, RProps, Quiet, Settings }

#[derive(Default)] struct Scene { path: String, tree: Value, dirty: bool, can_undo: bool, can_redo: bool, is3d: bool }
#[derive(Clone, Default)] struct PropItem { n: String, t: i64, h: i64, hs: String, s: String, res: String, cat: String, group: String }
struct OpenFile { path: PathBuf, text: String, saved: String }
#[derive(Clone, Copy, PartialEq)] enum Bottom { Output, Anim, Debug }
#[derive(Clone, Copy, PartialEq)] enum InspTab { Props, Node }
enum Dlg { AddNode { parent: String, q: String, name: String }, Instance { parent: String, q: String, list: Vec<String> }, NewScene { dir: PathBuf, name: String, root: usize }, NewScript { dir: PathBuf, name: String, attach: Option<(String, String)> }, NewFolder { dir: PathBuf, name: String }, RenameFile { path: PathBuf, name: String }, DeleteFile(PathBuf), Unsaved(String), Settings(Vec<(String, String)>) }
enum Act { Select(String), Call(&'static str, Value, Rk), OpenScene(String), OpenFile(PathBuf), Toggle(String), StartRename(String), Reparent(String, String), SetProp(String, String), PushSub(String), PopSub(usize), Dlg(Dlg), RefreshFiles, Reimport, ToggleDir(PathBuf), FileSel(PathBuf), EndRename }

const SETTINGS: &[(&str, &str)] = &[("application/config/name", "Game name"), ("application/run/main_scene", "Main scene"), ("display/window/size/viewport_width", "Viewport width"), ("display/window/size/viewport_height", "Viewport height"), ("display/window/stretch/mode", "Stretch mode"), ("rendering/renderer/rendering_method", "Renderer")];

pub struct Engine {
    bin: Option<PathBuf>, projects: Vec<PathBuf>, proj: Option<PathBuf>, host: Option<Host>, starting: Option<mpsc::Receiver<Result<Host, String>>>, status: String,
    tex: Option<egui::TextureHandle>, frame_size: (usize, usize), want: (u32, u32), want_since: Instant, sent_size: (u32, u32), fps: (Instant, u32, u32),
    pending: Vec<(mpsc::Receiver<String>, Rk)>, scene: Option<Scene>, sel: String, props: Vec<PropItem>, props_for: (String, Vec<String>), props_cls: String, sub: Vec<String>, info: Value, info_inflight: bool, need_refresh: bool, groups: Value,
    expanded: HashSet<String>, rename: Option<String>, classes: Vec<(String, i64)>, resclasses: HashMap<String, Vec<String>>, dlg: Option<Dlg>, insp_tab: InspTab, prop_filter: String,
    cam2: [f32; 3], cam3: [f32; 6], view_drag: Option<view::Drag>, buttons: i32, last_pos: Option<(f32, f32)>,
    files: Vec<(PathBuf, usize, bool)>, files_at: Instant, collapsed: HashSet<PathBuf>, file_sel: Option<PathBuf>,
    open_files: Vec<OpenFile>, center: usize, bottom: Bottom, show_bottom: bool,
    anims: Value, anim_cur: String, anim_time: f32, anim_play: bool, anim_sent: Instant, anim_for: String, anim_prop: String, anim_new: String, anim_target: String,
    boot: bool, playing: bool, remote: Value, remote_sel: String, remote_props: Vec<(String, String)>, remote_at: Instant, connect_form: (String, String, String),
}

fn bin_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|p| p.is_file()) { return Some(p); }
    crate::shell::data_dir(false).map(|d| d.join("engine").join(if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" })).filter(|p| p.is_file())
}

pub fn new() -> Box<dyn Tab> {
    #[cfg(test)] let shot = crate::dev_env("KILN_ENGINE_SHOT").ok().map(PathBuf::from);
    #[cfg(not(test))] let shot: Option<PathBuf> = None;
    let projects = super::projects::godot_projects(); let now = Instant::now();
    let booting = shot.is_some(); let projects = if let Some(p) = &shot { vec![p.clone()] } else { projects };
    Box::new(Engine { bin: bin_path(), proj: projects.first().cloned(), projects, host: None, starting: None, status: String::new(), tex: None, frame_size: (0, 0), want: (1280, 720), want_since: now, sent_size: (0, 0), fps: (now, 0, 0),
        pending: vec![], scene: None, sel: String::new(), props: vec![], props_for: (String::new(), vec![]), props_cls: String::new(), sub: vec![], info: Value::Null, info_inflight: false, need_refresh: false, groups: Value::Null,
        expanded: HashSet::new(), rename: None, classes: vec![], resclasses: HashMap::new(), dlg: None, insp_tab: InspTab::Props, prop_filter: String::new(),
        cam2: [1.0, 0.0, 0.0], cam3: [0.6, 0.5, 8.0, 0.0, 0.0, 0.0], view_drag: None, buttons: 0, last_pos: None,
        files: vec![], files_at: now - Duration::from_secs(60), collapsed: HashSet::new(), file_sel: None, open_files: vec![], center: 0, bottom: Bottom::Output, show_bottom: true,
        anims: Value::Null, anim_cur: String::new(), anim_time: 0.0, anim_play: false, anim_sent: now, anim_for: String::new(), anim_prop: "position".into(), anim_new: String::new(), anim_target: String::new(),
        boot: booting, playing: false, remote: Value::Null, remote_sel: ".".into(), remote_props: vec![], remote_at: now, connect_form: (String::new(), String::new(), String::new()) })
}

fn parse_props(v: &Value) -> Vec<PropItem> {
    let all: Vec<PropItem> = v["props"].as_array().map(|a| a.iter().map(|p| PropItem { n: p["n"].as_str().unwrap_or("").into(), t: p["t"].as_i64().unwrap_or(0), h: p["h"].as_i64().unwrap_or(0), hs: p["hs"].as_str().unwrap_or("").into(), s: p["s"].as_str().unwrap_or("").into(), res: p["res"].as_str().unwrap_or("").into(), cat: p["cat"].as_str().unwrap_or("").into(), group: p["group"].as_str().unwrap_or("").into() }).collect()).unwrap_or_default();
    let mut blocks: Vec<Vec<PropItem>> = vec![]; for it in all { if !it.cat.is_empty() || blocks.is_empty() { blocks.push(vec![]); } if let Some(b) = blocks.last_mut() { b.push(it); } }
    blocks.reverse(); blocks.into_iter().flatten().collect()
}

fn find<'a>(n: &'a Value, path: &str) -> Option<&'a Value> {
    if n["p"].as_str() == Some(path) { return Some(n); }
    n["k"].as_array()?.iter().find_map(|c| find(c, path))
}

pub(super) fn res_path(project: &Path, p: &Path) -> String { format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/")) }

impl Engine {
    fn scan_files(&mut self) {
        self.files_at = Instant::now(); self.files.clear(); let Some(root) = self.host.as_ref().map(|h| h.project.clone()).or_else(|| self.proj.clone()) else { return };
        fn walk(d: &Path, depth: usize, out: &mut Vec<(PathBuf, usize, bool)>, collapsed: &HashSet<PathBuf>) {
            let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
            v.sort_by_key(|p| (!p.is_dir(), p.file_name().map(|n| n.to_string_lossy().to_lowercase())));
            for p in v { if out.len() > 4000 { return; } let dir = p.is_dir(); out.push((p.clone(), depth, dir)); if dir && !collapsed.contains(&p) { walk(&p, depth + 1, out, collapsed); } }
        }
        walk(&root, 0, &mut self.files, &self.collapsed);
    }
    fn call(&mut self, m: &str, args: Value, k: Rk) { if let Some(h) = &mut self.host { let rx = h.api(m, &args.to_string()); self.pending.push((rx, k)); } }
    fn project(&self) -> Option<PathBuf> { self.host.as_ref().map(|h| h.project.clone()) }
    fn start(&mut self, ctx: &egui::Context) {
        let (Some(bin), Some(p)) = (self.bin.clone(), self.proj.clone()) else { return };
        let Some(dir) = crate::shell::data_dir(false).map(|d| d.join("engine")) else { return };
        let _ = std::fs::create_dir_all(&dir); let script = dir.join("kiln_host.gd"); let _ = std::fs::write(&script, HOST_SCRIPT);
        let (tx, rx) = mpsc::channel(); let c = ctx.clone(); self.starting = Some(rx); self.status = "Importing the project and starting Godot…".into(); self.sent_size = (0, 0);
        std::thread::spawn(move || { let r = host::import_project(&bin, &p, false).and_then(|_| Host::start(&bin, &p, &script, Some(c.clone()))); let _ = tx.send(r); c.request_repaint(); });
    }
    fn stop(&mut self) { self.host = None; self.starting = None; self.tex = None; self.playing = false; self.scene = None; self.pending.clear(); self.status.clear(); self.frame_size = (0, 0); self.sel.clear(); self.props.clear(); self.info = Value::Null; self.info_inflight = false; }
    fn select(&mut self, p: String) { let cls = self.scene.as_ref().and_then(|s| find(&s.tree, &p)).and_then(|n| n["c"].as_str()).unwrap_or("").to_string(); if cls != "AnimationPlayer" && !p.is_empty() { self.anim_target = p.clone(); } self.sel = p; self.sub.clear(); self.need_refresh = true; self.info = Value::Null; self.anim_for.clear(); }
    fn main_scene(&self) -> Option<String> {
        #[cfg(test)] if let Ok(s) = crate::dev_env("KILN_ENGINE_SHOT_SCENE") { return Some(s); }
        let t = std::fs::read_to_string(self.project()?.join("project.godot")).ok()?;
        t.lines().find_map(|l| l.strip_prefix("run/main_scene=\"").and_then(|v| v.strip_suffix('"')).map(String::from))
    }
    fn open_scene(&mut self, res: String) {
        if self.scene.as_ref().is_some_and(|s| s.dirty) { self.dlg = Some(Dlg::Unsaved(res)); return; }
        self.call("open", json!([res.clone()]), Rk::Open(res)); self.center = 0;
    }
    fn play(&mut self, path: Option<String>) {
        let Some(p) = path.or_else(|| self.main_scene()) else { notify(Level::Warn, "This project has no main scene yet: set one in Project settings"); return };
        self.call("play", json!([p]), Rk::Play);
    }

    fn pump(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.starting { if let Ok(r) = rx.try_recv() { self.starting = None; match r { Ok(h) => { self.host = Some(h); self.status = "Starting…".into(); self.files_at = Instant::now() - Duration::from_secs(60); } Err(e) => { self.status = e.clone(); notify(Level::Error, e); } } } else { ctx.request_repaint_after(Duration::from_millis(200)); } }
        if let Some(h) = &mut self.host { if !h.alive() { let tail = h.log.lock().map(|l| l.iter().rev().take(3).cloned().collect::<Vec<_>>().join(" | ")).unwrap_or_default(); self.stop(); self.status = format!("The engine stopped. {tail}"); } }
        if let Some(h) = &self.host { if h.is_ready() && self.sent_size == (0, 0) { self.sent_size = (1, 1); self.status = "Running".into(); self.call("classes", Value::Null, Rk::Classes); let main = self.main_scene(); if let Some(m) = main { self.open_scene(m); } } }
        let mut done = vec![]; let mut i = 0; while i < self.pending.len() { if let Ok(r) = self.pending[i].0.try_recv() { let (_, k) = self.pending.remove(i); done.push((k, r)); } else { i += 1; } }
        for (k, r) in done { let v: Value = serde_json::from_str(&r).unwrap_or(Value::Null); self.handle(k, v); }
    }

    fn handle(&mut self, k: Rk, v: Value) {
        if v["ok"] == Value::Bool(false) { if let Some(e) = v["err"].as_str() { if !matches!(k, Rk::Quiet) { notify(Level::Error, e); } } }
        if let Some(s) = &mut self.scene { if let Some(d) = v["dirty"].as_bool() { s.dirty = d; } if let Some(b) = v["can_undo"].as_bool() { s.can_undo = b; } if let Some(b) = v["can_redo"].as_bool() { s.can_redo = b; } }
        match k {
            Rk::Open(path) => if v["ok"] == Value::Bool(true) { self.scene = Some(Scene { path, is3d: v["is3d"].as_bool().unwrap_or(false), ..Default::default() }); self.sel = ".".into(); #[cfg(test)] { if let Ok(x) = crate::dev_env("KILN_ENGINE_SHOT_SEL") { self.sel = x; } if let Ok(x) = crate::dev_env("KILN_ENGINE_SHOT_BOTTOM") { self.bottom = if x == "anim" { Bottom::Anim } else { Bottom::Debug }; } } self.sub.clear(); self.need_refresh = true; self.expanded.insert(".".into()); self.cam2 = [1.0, 0.0, 0.0]; self.cam3 = [0.6, 0.5, 8.0, 0.0, 0.0, 0.0]; self.send_cams(); self.last_pos = None; },
            Rk::Tree => if let Some(s) = &mut self.scene { s.tree = v["tree"].clone(); },
            Rk::Props(p, sub) => if (p.clone(), sub.clone()) == self.props_for { self.props = parse_props(&v); self.props_cls = v["cls"].as_str().unwrap_or("").into(); },
            Rk::Info => { self.info = v; self.info_inflight = false; }
            Rk::Mut => { self.need_refresh = true; if let Some(p) = v["path"].as_str() { if self.rename.is_some() || v["path"].is_string() { let p = p.to_string(); self.select(p); } } }
            Rk::Classes => self.classes = v["classes"].as_array().map(|a| a.iter().map(|c| (c["c"].as_str().unwrap_or("").to_string(), c["k"].as_i64().unwrap_or(0))).collect()).unwrap_or_default(),
            Rk::ResClasses(b) => { let l = v["classes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(); self.resclasses.insert(b, l); }
            Rk::Anims => self.anims = v["anims"].clone(),
            Rk::Groups => self.groups = v,
            Rk::Saved(then_play) => if v["ok"] == Value::Bool(true) { notify(Level::Success, "Scene saved"); if then_play { let p = self.scene.as_ref().map(|s| s.path.clone()); self.play(p); } },
            Rk::Play => if v["ok"] == Value::Bool(true) { self.playing = true; self.remote_at = Instant::now() - Duration::from_secs(5); },
            Rk::Picked => { let p = v["path"].as_str().unwrap_or("").to_string(); if !p.is_empty() { let mut cur = p.clone(); loop { if let Some(i) = cur.rfind('/') { cur.truncate(i); self.expanded.insert(cur.clone()); } else { break; } } self.expanded.insert(".".into()); self.select(p); } else { self.select(".".into()); } }
            Rk::Focus => { if let Some(c) = v["cam3"].as_object() { for (i, key) in ["yaw", "pitch", "dist", "tx", "ty", "tz"].iter().enumerate() { if let Some(x) = c.get(*key).and_then(|x| x.as_f64()) { self.cam3[i] = x as f32; } } } if let Some(c) = v["cam2"].as_object() { for (i, key) in ["zoom", "ox", "oy"].iter().enumerate() { if let Some(x) = c.get(*key).and_then(|x| x.as_f64()) { self.cam2[i] = x as f32; } } } }
            Rk::RTree => self.remote = v["tree"].clone(),
            Rk::RProps => self.remote_props = v["props"].as_array().map(|a| a.iter().map(|p| (p["n"].as_str().unwrap_or("").to_string(), p["s"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default(),
            Rk::Settings => if let Some(Dlg::Settings(rows)) = &mut self.dlg { for r in rows.iter_mut() { if let Some(s) = v["values"][&r.0].as_str() { r.1 = s.to_string(); } } },
            Rk::Quiet => {}
        }
    }

    fn send_cams(&mut self) { let (c2, c3) = (self.cam2, self.cam3); self.call("cam2", json!([c2[0], c2[1], c2[2]]), Rk::Quiet); if self.scene.as_ref().is_some_and(|s| s.is3d) { self.call("cam3", json!([c3[0], c3[1], c3[2], c3[3], c3[4], c3[5]]), Rk::Quiet); } }

    fn housekeeping(&mut self, ctx: &egui::Context) {
        if self.need_refresh && self.scene.is_some() {
            self.need_refresh = false; let sel = self.sel.clone(); self.call("tree", Value::Null, Rk::Tree);
            if !sel.is_empty() { self.props_for = (sel.clone(), self.sub.clone()); let sub = self.sub.clone(); self.call("props", json!([sel.clone(), sub.clone()]), Rk::Props(sel.clone(), sub)); self.call("groups", json!([sel]), Rk::Groups); }
        }
        if !self.playing && !self.info_inflight && !self.sel.is_empty() && self.scene.is_some() && self.center == 0 { self.info_inflight = true; let s = self.sel.clone(); self.call("info", json!([s]), Rk::Info); }
        if self.playing && self.remote_at.elapsed() > Duration::from_millis(700) { self.remote_at = Instant::now(); self.call("play_tree", Value::Null, Rk::RTree); if self.bottom == Bottom::Debug { let s = self.remote_sel.clone(); self.call("play_props", json!([s]), Rk::RProps); } }
        if self.files_at.elapsed() > Duration::from_secs(4) { self.scan_files(); }
        if self.anim_play { let dt = ctx.input(|i| i.stable_dt); self.anim_time += dt; let len = self.anims.as_array().and_then(|a| a.iter().find(|x| x["n"].as_str() == Some(&self.anim_cur))).and_then(|x| x["len"].as_f64()).unwrap_or(1.0) as f32; if self.anim_time > len { self.anim_time = 0.0; } if self.anim_sent.elapsed() > Duration::from_millis(30) { self.anim_sent = Instant::now(); let (s, c, t) = (self.sel.clone(), self.anim_cur.clone(), self.anim_time); self.call("anim_seek", json!([s, c, t]), Rk::Quiet); } ctx.request_repaint(); }
    }

    fn run(&mut self, a: Act) {
        match a {
            Act::Select(p) => self.select(p),
            Act::Call(m, args, rk) => { self.call(m, args, rk); if !matches!(m, "undo" | "redo" | "save" | "play" | "stop" | "focus" | "cam2" | "cam3" | "xbegin" | "anim_seek") { self.need_refresh = true; } if matches!(m, "undo" | "redo" | "anim_new" | "anim_key" | "anim_len") { self.anim_for.clear(); } }
            Act::OpenScene(p) => self.open_scene(p),
            Act::OpenFile(p) => { if let Some(i) = self.open_files.iter().position(|f| f.path == p) { self.center = i + 1; } else if let Ok(t) = std::fs::read_to_string(&p) { self.open_files.push(OpenFile { path: p, saved: t.clone(), text: t }); self.center = self.open_files.len(); } else { notify(Level::Warn, "That file is not text"); } }
            Act::Toggle(p) => { if !self.expanded.remove(&p) { self.expanded.insert(p); } }
            Act::StartRename(p) => self.rename = Some(p),
            Act::Reparent(p, np) => { self.call("reparent", json!([p, np]), Rk::Mut); }
            Act::SetProp(n, text) => { let (sel, sub) = (self.sel.clone(), self.sub.clone()); if let Some(it) = self.props.iter_mut().find(|x| x.n == n) { it.s = text.clone(); } self.call("set", json!([sel, sub, n, text]), Rk::Mut); }
            Act::PushSub(n) => { self.sub.push(n); self.need_refresh = true; }
            Act::PopSub(i) => { self.sub.truncate(i); self.need_refresh = true; }
            Act::Dlg(d) => { if let Dlg::Settings(rows) = &d { let keys: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect(); self.call("setting_get", json!([keys]), Rk::Settings); } if let Dlg::AddNode { .. } = &d { } self.dlg = Some(d); }
            Act::RefreshFiles => self.scan_files(),
            Act::ToggleDir(p) => { if !self.collapsed.remove(&p) { self.collapsed.insert(p); } self.scan_files(); }
            Act::FileSel(p) => self.file_sel = Some(p),
            Act::EndRename => self.rename = None,
            Act::Reimport => { if let (Some(bin), Some(p)) = (self.bin.clone(), self.project()) { notify(Level::Info, "Importing the project's assets…"); let c = fd::ctx(); std::thread::spawn(move || { let r = host::import_project(&bin, &p, true); notify(if r.is_ok() { Level::Success } else { Level::Error }, match r { Ok(_) => "Imported".to_string(), Err(e) => e }); if let Some(c) = c { c.request_repaint(); } }); } }
        }
    }
}

impl Tab for Engine {
    fn id(&self) -> &'static str { "engine" }
    fn title(&self) -> &'static str { "Engine" }
    fn help(&self) -> &'static str { "Edit and play Godot projects inside Kiln: scene tree, inspector, viewport, files, scripts, animation" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        #[cfg(test)] if self.boot { self.boot = false; self.boot_for_shot(&ctx); }
        self.pump(&ctx);
        let (mut want_start, mut want_stop, mut want_pick, mut want_refresh) = (false, false, false, false);
        let mut acts: Vec<Act> = vec![];
        let running = self.host.is_some(); let ready = self.host.as_ref().is_some_and(|h| h.is_ready()); let starting = self.starting.is_some(); let has_bin = self.bin.is_some(); let playing = self.playing;
        let (dirty, can_undo, can_redo, has_scene) = self.scene.as_ref().map_or((false, false, false, false), |s| (s.dirty, s.can_undo, s.can_redo, true));
        let mut stop_play = false; let mut play_main = false; let mut play_scene = false; let mut do_save = false; let mut sel_proj: Option<PathBuf> = None;
        theme::top_bar(ui, "engine", |ui| {
            let cur = self.proj.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "No Godot project".into());
            ui.add_enabled_ui(!running && !starting, |ui| { egui::ComboBox::from_id_salt("engine_proj").selected_text(cur).width(180.0).show_ui(ui, |ui| { for p in self.projects.clone() { let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); if ui.selectable_label(self.proj.as_ref() == Some(&p), n).clicked() { sel_proj = Some(p); } } }); if theme::quiet_button(ui, "Other…", "Pick a folder with a project.godot").clicked() { want_pick = true; } if theme::quiet_button(ui, "Refresh", "Look for Godot projects again").clicked() { want_refresh = true; } });
            if running && ready {
                ui.separator();
                ui.add_enabled_ui(has_scene && dirty, |ui| { if theme::quiet_button(ui, "Save", "Save the scene (Ctrl+S)").clicked() { do_save = true; } });
                ui.add_enabled_ui(can_undo, |ui| { if theme::quiet_button(ui, "Undo", "Ctrl+Z").clicked() { acts.push(Act::Call("undo", Value::Null, Rk::Quiet)); } });
                ui.add_enabled_ui(can_redo, |ui| { if theme::quiet_button(ui, "Redo", "Ctrl+Shift+Z").clicked() { acts.push(Act::Call("redo", Value::Null, Rk::Quiet)); } });
                if theme::quiet_button(ui, "Project settings", "Name, main scene, window size, renderer").clicked() { acts.push(Act::Dlg(Dlg::Settings(SETTINGS.iter().map(|(k, _)| (k.to_string(), String::new())).collect()))); }
            }
            if !self.status.is_empty() && !(running && ready) { ui.label(egui::RichText::new(&self.status).color(theme::BONE3)); }
            if let Some(s) = &self.scene { ui.label(egui::RichText::new(format!("{}{}", s.path.trim_start_matches("res://"), if s.dirty { " •" } else { "" })).color(theme::BONE3)); }
        }, |ui| {
            if running { ui.add_enabled_ui(ready, |ui| { if playing { if theme::primary_button(ui, "", "Stop", "Stop the game (Esc)").clicked() { stop_play = true; } } else { if theme::primary_button(ui, "", "Play", "Run the project's main scene (F5)").clicked() { play_main = true; } if theme::quiet_button(ui, "Play scene", "Run the open scene (F6)").clicked() { play_scene = true; } } }); if theme::quiet_button(ui, "Shut down", "Close the engine").clicked() { want_stop = true; } }
            else { ui.add_enabled_ui(has_bin && self.proj.is_some() && !starting, |ui| { if theme::primary_button(ui, "", "Start engine", "Open the project in Godot, drawn inside Kiln").clicked() { want_start = true; } }); }
            if ui.selectable_label(self.show_bottom, "Panels").on_hover_text("Output, Animation and Debugger").clicked() { self.show_bottom = !self.show_bottom; }
        });
        if let Some(p) = sel_proj { self.proj = Some(p); }
        if want_pick { fd::pick_folder("engine_pick", || rfd::FileDialog::new()); }
        if let Some(mut v) = fd::take_many("engine_pick") { if let Some(p) = v.pop() { if p.join("project.godot").exists() { if !self.projects.contains(&p) { self.projects.push(p.clone()); } self.proj = Some(p); } else { notify(Level::Warn, "That folder has no project.godot"); } } }
        if want_refresh { self.projects = super::projects::godot_projects(); if self.proj.is_none() { self.proj = self.projects.first().cloned(); } }
        if want_start { self.start(&ctx); }
        if want_stop { self.stop(); }
        if stop_play { acts.push(Act::Call("stop", Value::Null, Rk::Quiet)); self.playing = false; self.remote = Value::Null; }
        if play_main { if has_scene && dirty { self.call("save", json!([]), Rk::Saved(false)); } self.play(None); }
        if play_scene { if let Some(s) = &self.scene { let p = s.path.clone(); if s.dirty { self.call("save", json!([]), Rk::Saved(true)); } else { self.play(Some(p)); } } }
        if do_save { self.call("save", json!([]), Rk::Saved(false)); }
        let avail = ui.available_rect_before_wrap();
        if !has_bin { ui.painter().text(avail.center(), egui::Align2::CENTER_CENTER, "The engine is not installed yet.\nRun ./install.sh in kiln-rs after building Kiln's Godot (vault: Modules/Engine).", egui::FontId::proportional(14.0), theme::BONE3); return; }
        if !running { ui.painter().text(avail.center(), egui::Align2::CENTER_CENTER, if starting { "Starting Godot…" } else { "Pick a project and press Start engine." }, egui::FontId::proportional(14.0), theme::BONE3); return; }
        if !ready { ui.painter().text(avail.center(), egui::Align2::CENTER_CENTER, "Godot is starting…", egui::FontId::proportional(14.0), theme::BONE3); ctx.request_repaint_after(Duration::from_millis(100)); return; }
        self.shortcuts(&ctx, &mut acts);
        self.draw_left(ui, &mut acts);
        self.draw_right(ui, &mut acts);
        if self.show_bottom { self.draw_bottom(ui, &mut acts); }
        self.draw_center(ui, &mut acts);
        self.dialogs(&ctx, &mut acts);
        for a in acts { self.run(a); }
        self.housekeeping(&ctx);
    }
}

#[cfg(test)]
impl Engine {
    fn boot_for_shot(&mut self, ctx: &egui::Context) {
        self.start(ctx); let t0 = Instant::now(); let mut ready_at: Option<Instant> = None;
        while t0.elapsed() < Duration::from_secs(60) {
            self.pump(ctx); self.housekeeping(ctx);
            if ready_at.is_none() && self.scene.as_ref().is_some_and(|s| !s.tree.is_null()) && !self.props.is_empty() && !self.info.is_null() { ready_at = Some(Instant::now()); }
            if ready_at.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) { break; }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

impl Engine {
    fn shortcuts(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if ctx.memory(|m| m.focused().is_some()) && !self.playing { return; }
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        if self.playing { if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { acts.push(Act::Call("stop", Value::Null, Rk::Quiet)); self.playing = false; self.remote = Value::Null; } return; }
        if ctx.input(|i| i.key_pressed(egui::Key::S)) && ctrl { if self.center == 0 { if self.scene.is_some() { self.call("save", json!([]), Rk::Saved(false)); } } else if let Some(f) = self.open_files.get_mut(self.center - 1) { if std::fs::write(&f.path, &f.text).is_ok() { f.saved = f.text.clone(); } } }
        if ctx.input(|i| i.key_pressed(egui::Key::Z)) && ctrl && self.center == 0 { acts.push(Act::Call(if shift { "redo" } else { "undo" }, Value::Null, Rk::Quiet)); }
        if ctx.input(|i| i.key_pressed(egui::Key::Y)) && ctrl && self.center == 0 { acts.push(Act::Call("redo", Value::Null, Rk::Quiet)); }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) { self.play(None); }
        if ctx.input(|i| i.key_pressed(egui::Key::F6)) { if let Some(s) = &self.scene { let p = s.path.clone(); self.play(Some(p)); } }
        if self.center == 0 && !self.sel.is_empty() && self.sel != "." {
            if ctx.input(|i| i.key_pressed(egui::Key::Delete)) { acts.push(Act::Call("delete", json!([self.sel.clone()]), Rk::Mut)); self.select(".".into()); }
            if ctx.input(|i| i.key_pressed(egui::Key::D)) && ctrl { acts.push(Act::Call("dup", json!([self.sel.clone()]), Rk::Mut)); }
        }
    }
}

pub(super) fn color_for(class: &str) -> Color32 {
    if class.ends_with("2D") || class == "Node2D" || class == "CanvasItem" || class == "CanvasLayer" { Color32::from_rgb(110, 150, 232) }
    else if class.ends_with("3D") { Color32::from_rgb(232, 110, 110) }
    else if matches!(class, "Control" | "Label" | "Button" | "Panel" | "TextureRect" | "ColorRect" | "RichTextLabel" | "LineEdit" | "TextEdit" | "HBoxContainer" | "VBoxContainer" | "GridContainer" | "MarginContainer" | "CenterContainer" | "PanelContainer" | "ScrollContainer" | "TabContainer" | "HSlider" | "VSlider" | "ProgressBar" | "CheckBox" | "OptionButton" | "ItemList" | "Tree" | "SpinBox") || class.ends_with("Container") || class.ends_with("Button") { Color32::from_rgb(130, 200, 120) }
    else { Color32::from_rgb(190, 190, 200) }
}
