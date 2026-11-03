//! The window: a rail of workspace tabs, project new/open/save (+ recent projects), the shared texture library, and session handling (remembered
//! window / tab / last project, per-instance autosave + recovery, unsaved-changes prompt, toasts, Help overlay, scripted input for tests).
use crate::{gpu::Gpu, inject::Script, project, theme, tabs::{self, library, *}};
use eframe::{egui, egui_wgpu};
use egui::vec2;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{mpsc, Arc}, time::{Duration, Instant}};

const AUTOSAVE_EVERY: Duration = Duration::from_secs(120);
const RECENT_MAX: usize = 8;
pub(crate) const N_TABS: usize = 14;

/// Tab constructors in rail order; also used to rebuild a tab that cannot `reset` itself.
pub(crate) fn make_tab(i: usize, g: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    match i {
        0 => Box::new(rig2d::Rig2d::new(g, rs)), 1 => build::new(g, rs), 2 => world::new(g, rs), 3 => animate::new(g, rs), 4 => paint::new(g, rs), 5 => generate::new(g, rs),
        6 => patterns::new(g, rs), 7 => shaders::new(g, rs), 8 => nodes::new(g, rs), 9 => dialogue::new(g, rs), 10 => studio::new(g, rs), 11 => music::new(g, rs), 12 => music::new_daw(g, rs), _ => library::new(g, rs),
    }
}

/// Remembered between runs (`prefs.json` in the data dir). Window geometry is ours alone (eframe's window persistence is off).
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)] #[serde(default)]
pub struct Prefs { pub size: Option<[f32; 2]>, pub pos: Option<[f32; 2]>, pub maximized: bool, pub monitor: Option<[f32; 2]>, pub tab: Option<String>, pub last_project: Option<String>, pub recent: Vec<String>, /** 0 Godot, 1 Unity (URP), 2 Unity (Built-in): what exports target */ pub engine: u8, /** interface size, 1 = normal */ pub ui_scale: f32, /** icons only in the rail */ pub rail_small: bool }
impl Prefs {
    pub fn load(dir: &Path) -> Prefs { std::fs::read(dir.join("prefs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, dir: &Path) -> anyhow::Result<()> { project::write_bytes_atomic(&dir.join("prefs.json"), &serde_json::to_vec_pretty(self)?) }
    fn add_recent(&mut self, p: &Path) { let s = p.display().to_string(); self.recent.retain(|x| *x != s); self.recent.insert(0, s.clone()); self.recent.truncate(RECENT_MAX); self.last_project = Some(s); }
}
/// Initial inner size + outer position from the prefs, kept reachable: at least 640x400, no bigger than the last known monitor, the title bar
/// on screen vertically and at least 160 px of the window visible horizontally (positions right of the monitor are kept: a second screen).
pub fn restore_geometry(p: &Prefs) -> ([f32; 2], Option<[f32; 2]>) {
    let mut size = p.size.unwrap_or([1600.0, 900.0]); size = [size[0].max(640.0), size[1].max(400.0)];
    if let Some(m) = p.monitor { size = [size[0].min(m[0].max(640.0)), size[1].min(m[1].max(400.0))]; }
    let pos = p.pos.filter(|q| q[0].is_finite() && q[1].is_finite()).map(|q| { let x = q[0].max(160.0 - size[0]); let y = match p.monitor { Some(m) => q[1].clamp(0.0, (m[1] - 80.0).max(0.0)), None => q[1].max(0.0) }; [x, y] });
    (size, pos)
}
/// Where session files live. `KILN_DATA_DIR` overrides; headless test runs (auto-shot / scripted input) persist nothing unless it is set.
pub fn data_dir(test_mode: bool) -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KILN_DATA_DIR") { return Some(PathBuf::from(d)); }
    if test_mode { return None; }
    #[cfg(windows)] { return std::env::var("APPDATA").ok().map(|h| PathBuf::from(h).join("Kiln")); }
    #[cfg(not(windows))] { std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share/kiln-native")) }
}

/// Cheap content fingerprint (names + bytes) used to tell whether the project changed since the last save.
fn fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    let mut h = 0xcbf29ce484222325u64; let mut mix = |w: u64| { h = (h ^ w).wrapping_mul(0x100000001b3); h ^= h >> 29; };
    for (n, b) in entries { for c in n.bytes() { mix(c as u64); } mix(b.len() as u64); let mut ch = b.chunks_exact(8); for c in &mut ch { mix(u64::from_le_bytes(c.try_into().unwrap_or_default())); } for &c in ch.remainder() { mix(c as u64); } }
    h
}
fn mix64(h: u64, w: u64) -> u64 { let h = (h ^ w).wrapping_mul(0x100000001b3); h ^ (h >> 29) }

/// Shared textures still to be PNG-encoded (done off the UI thread for autosaves).
type PendingPng = Vec<(u32, u32, u32, Arc<Vec<u8>>)>;
fn encode_shared(texs: PendingPng) -> Vec<(String, Vec<u8>)> {
    use rayon::prelude::*;
    texs.into_par_iter().filter_map(|(id, w, h, px)| project::png(w, h, &px, image::ExtendedColorType::Rgba8).ok().map(|b| (format!("shared/{id}.png"), b))).collect()
}

/// Something that replaces / ends the current project: runs right away, or after the Save / Don't save / Cancel prompt when there are unsaved changes.
#[derive(Clone, Debug)]
enum Act { New, Open(PathBuf), Recover(PathBuf), Close }
/// A native file dialog running on its own thread: open a file, or choose where to save (then continue with `Act`).
enum Dlg { Open, SaveAs(Option<Act>) }

struct Toast { level: Level, msg: String, until: Instant }
struct AutosaveJob { rx: mpsc::Receiver<Result<(), String>>, handle: Option<std::thread::JoinHandle<()>> }

/// Per-instance autosave: `<data>/autosave/<pid>.kiln`, guarded by `<pid>.lock` which this process keeps exclusively locked while it runs,
/// so a second Kiln never touches it and a crashed instance's file is recognisable (its lock is free) and offered for recovery.
struct Session { dir: PathBuf, own: PathBuf, lock_path: PathBuf, _lock: Option<std::fs::File> }
impl Session {
    fn start(data: &Path) -> (Option<Session>, Vec<PathBuf>) {
        let dir = data.join("autosave"); if std::fs::create_dir_all(&dir).is_err() { return (None, vec![]); }
        let pid = std::process::id(); let own = dir.join(format!("{pid}.kiln")); let lock_path = dir.join(format!("{pid}.lock"));
        let lock = std::fs::File::create(&lock_path).ok().filter(|f| f.try_lock().is_ok());
        // recovery candidates: autosaves whose owner is gone (lock free or missing), plus the pre-instance `autosave.kiln`
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = vec![];
        let legacy = data.join("autosave.kiln"); if legacy.exists() { found.push((mtime(&legacy), legacy)); }
        if let Ok(rd) = std::fs::read_dir(&dir) { for e in rd.flatten() { let p = e.path(); let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
            match p.extension().and_then(|x| x.to_str()) {
                Some("kiln") if stem != pid.to_string() => { if !lock_held(&dir.join(format!("{stem}.lock"))) { found.push((mtime(&p), p)); } }
                // stale lock without an autosave: its instance exited cleanly or never saved
                Some("lock") if stem != pid.to_string() => { if !dir.join(format!("{stem}.kiln")).exists() && !lock_held(&p) { let _ = std::fs::remove_file(&p); } }
                _ => {}
            } } }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        (Some(Session { dir, own, lock_path, _lock: lock }), found.into_iter().map(|x| x.1).collect())
    }
    /// Remove a handled autosave (and the lock of the instance that wrote it).
    fn forget(&self, p: &Path) { let _ = std::fs::remove_file(p); if p.parent() == Some(self.dir.as_path()) { if let Some(stem) = p.file_stem() { let l = self.dir.join(format!("{}.lock", stem.to_string_lossy())); if l != self.lock_path { let _ = std::fs::remove_file(l); } } } }
}
fn mtime(p: &Path) -> std::time::SystemTime { std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH) }
/// True while another live process holds the lock file.
fn lock_held(p: &Path) -> bool { match std::fs::OpenOptions::new().write(true).open(p) { Ok(f) => matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)), Err(_) => false } }

pub struct Shell {
    gpu: Gpu, rs: egui_wgpu::RenderState, tabs: Vec<Box<dyn Tab>>, cur: usize, shared: Shared, project_path: Option<PathBuf>,
    auto_shot: Option<(PathBuf, u32)>, scenario_done: bool, last: Instant, frame: u64, asset_sig: HashMap<&'static str, String>,
    // session
    show_prefs: bool, about: Option<Vec<String>>, palette: Option<Palette>, data_dir: Option<PathBuf>, session: Option<Session>, prefs: Prefs, prefs_saved: Prefs, prefs_at: Instant, prefs_warned: bool, help: bool,
    autosave_at: Instant, autosave_job: Option<AutosaveJob>, baseline: Option<u64>, baseline_frame: u64, tab_fp: Vec<u64>, dirty_shown: bool, dirty_at: Instant, title: String,
    /// a workspace whose ui() panicked: (tab index, crash details); it shows a recovery card until "Try again"
    crashed: Option<(usize, String)>,
    /// generic undo for tabs that opt in (`Tab::shell_undo`): per tab (current snapshot + hash, undo stack, redo stack)
    sundo: HashMap<usize, ShellUndo>,
    dlg: Option<(Dlg, std::sync::mpsc::Receiver<Option<PathBuf>>)>, recover: Vec<PathBuf>, unsaved: Option<Act>, allow_close: bool, toasts: Vec<Toast>, last_focus: Option<egui::Id>, focus_by_key: bool,
    // scripted input
    script: Option<Script>, input_frame: u64, shot_frame: u64, ready: bool,
}

macro_rules! cx { ($s:ident, $dt:expr) => { TabCtx { gpu: &$s.gpu, rs: &$s.rs, shared: &mut $s.shared, dt: $dt } }; }

/// The rail: workspaces grouped by what you are making.
const RAIL_GROUPS: &[(&str, &[&str])] = &[("3D Level", &["build", "world", "animate"]), ("Character", &["rig2d"]), ("Texture", &["paint", "generate", "patterns", "shaders", "nodes"]), ("Story", &["dialogue"]), ("Audio", &["studio", "music", "daw"]), ("Assets", &["library"])];
/// One line per workspace, shown when hovering its rail button.
fn tab_blurb(id: &str) -> &'static str { match id {
    "build" => "3D level and model editor: blocks, meshes, colliders, export to Godot / Unity. Not for 2D rigs",
    "world" => "3D world / terrain layout", "animate" => "Animate 3D models (keyframes on 3D bones). 2D characters are animated in Rig 2D",
    "rig2d" => "2D character rigging and animation (PSD / CLIP layers, bones, meshes, timeline), Moho / Spine style",
    "paint" => "Paint textures", "generate" => "Generate textures procedurally", "patterns" => "Tileable patterns", "shaders" => "Shaders and screen effects", "nodes" => "Animation node graphs",
    "dialogue" => "Branching dialogue", "studio" => "Record and clean up voice lines", "music" => "Tracker: compose music and sounds", "daw" => "Arrange audio tracks and mix", "library" => "Every asset made in Kiln, ready to export",
    _ => "" } }
fn nice_title(t: &str) -> String { match t { "DAW" => "DAW".into(), "RIG 2D" => "Rig 2D".into(), "BUILD" => "3D Build".into(), "ANIMATE" => "3D Animate".into(), _ => { let l = t.to_lowercase(); let mut c = l.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) } } }
#[derive(Default)] struct Palette { query: String, sel: usize }
#[derive(Clone, Copy)] enum Cmd { Tab(usize), New, Open, Save, SaveAs, Help, Engine(u8), Prefs, About, Here(usize) }

impl Shell {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, tab: Option<String>, auto_shot: Option<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        let rs = cc.wgpu_render_state.clone().expect("wgpu backend");
        let gpu = Gpu { device: rs.device.clone(), queue: rs.queue.clone() };
        theme::apply(&cc.egui_ctx);
        let tabs: Vec<Box<dyn Tab>> = (0..N_TABS).map(|i| make_tab(i, &gpu, &rs)).collect();
        let prefs = data_dir.as_deref().map(Prefs::load).unwrap_or_default();
        let cur = tab.or(prefs.tab.clone()).and_then(|t| tabs.iter().position(|x| x.id() == t)).unwrap_or(0);
        let script = match crate::dev_env("KILN_INPUT") { Ok(p) => match Script::load(&p) { Ok(s) => Some(s), Err(e) => { eprintln!("KILN_INPUT: {e}"); std::process::exit(3) } }, Err(_) => None };
        let shot_frame = crate::dev_env("KILN_INPUT_END_FRAME").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| script.as_ref().map_or(0, |s| s.end_frame + 6));
        let (session, recover) = match data_dir.as_deref() { Some(d) => Session::start(d), None => (None, vec![]) };
        let mut s = Self { gpu, rs, tabs, cur, shared: Shared::default(), project_path: None, auto_shot: auto_shot.map(|p| (p, 0)), scenario_done: false, last: Instant::now(), frame: 0, asset_sig: HashMap::new(),
            prefs_saved: { crate::unity::set_engine(prefs.engine); if prefs.ui_scale > 0.1 { cc.egui_ctx.set_zoom_factor(prefs.ui_scale); } prefs.clone() }, prefs, prefs_at: Instant::now(), prefs_warned: false, help: false, autosave_at: Instant::now(), autosave_job: None, baseline: None, baseline_frame: 0, tab_fp: vec![0; N_TABS],
            dirty_shown: false, dirty_at: Instant::now(), title: String::new(), recover, unsaved: None, allow_close: false, toasts: vec![], last_focus: None, focus_by_key: false,
            show_prefs: false, about: None, palette: None, script, input_frame: 0, shot_frame, ready: false, data_dir, session, dlg: None, crashed: None, sundo: HashMap::new() };
        crate::tabs::fd::init(&cc.egui_ctx); crate::update::cleanup(); if s.data_dir.is_some() && !crate::update::is_dev_build() { crate::update::check(&cc.egui_ctx); }
        // tabs are fresh here: no reset needed before loading. Recovery is offered either way (B3: also when launched with a file).
        if let Some(p) = open { if p.extension().is_some_and(|e| e == "kiln") { s.open_project(&p, false); } else { s.open_path(p); } }
        else if let Some(p) = s.prefs.last_project.clone().map(PathBuf::from).filter(|p| p.exists() && s.data_dir.is_some()) { s.open_project(&p, false); }
        s.baseline_frame = 30; s
    }

    // ------------------------------------------------------------------ project content
    /// Every tab's entries plus the shared library metadata; the shared textures' PNGs are returned separately so they can be encoded off-thread.
    fn collect_entries(&mut self) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        let mut entries: Vec<(String, Vec<u8>)> = vec![];
        for i in 0..self.tabs.len() { let mut cx = cx!(self, 0.0); let id = self.tabs[i].id(); let tab = &mut self.tabs[i];
            // a workspace that fails while saving must not take the others (or the app) down with it
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.save_entries(&mut cx))) { Ok(list) => for (n, b) in list { entries.push((format!("{id}/{n}"), b)); }, Err(_) => notify(Level::Error, format!("{} could not be saved (internal error) - the other workspaces were", tab.title())) } }
        let meta: Vec<serde_json::Value> = self.shared.textures.iter().map(|t| serde_json::json!({"id": t.id, "name": t.name, "w": t.w, "h": t.h})).collect();
        entries.push(("shared.json".into(), serde_json::to_vec(&serde_json::json!({"textures": meta, "next_id": self.shared.next_id})).unwrap_or_default()));
        entries.extend(crate::sfx::bank().save_entries());   // the project's sound bank (sounds.json + sounds/*)
        (entries, self.shared.textures.iter().map(|t| (t.id, t.w, t.h, t.rgba.clone())).collect())
    }
    /// Project fingerprint. Tabs with a cheap `revision()` are always current; the others are re-hashed from `save_entries` only when `full`
    /// (autosave tick, close, before replacing the project), so the title-bar dot can be refreshed often without stalling.
    fn current_fp(&mut self, full: bool) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for i in 0..self.tabs.len() {
            if let Some(r) = self.tabs[i].revision() { self.tab_fp[i] = mix64(1, r); }
            else if full { let mut cx = cx!(self, 0.0); let e = self.tabs[i].save_entries(&mut cx); self.tab_fp[i] = canon_fingerprint(&e); }
            h = mix64(h, self.tab_fp[i]);
        }
        h = mix64(h, self.shared.next_id as u64); h = mix64(h, crate::sfx::bank().rev);
        for t in &self.shared.textures { h = mix64(h, t.id as u64); h = mix64(h, t.rev as u64); for c in t.name.bytes() { h = mix64(h, c as u64); } }
        h
    }
    /// Unsaved changes? Headless test runs (no data dir) never prompt.
    fn dirty(&mut self, full: bool) -> bool { if self.data_dir.is_none() { return false; } let Some(b) = self.baseline else { return false }; self.current_fp(full) != b }
    fn mark_clean_soon(&mut self) { self.baseline = None; self.baseline_frame = self.frame + 30; }
    fn remove_own_autosave(&self) { if let Some(s) = &self.session { let _ = std::fs::remove_file(&s.own); } }
    fn autosave(&mut self) { self.autosave_now(false); }
    /// `force`: after a crash, save even when nothing looks changed (waits for a running autosave first).
    fn autosave_now(&mut self, force: bool) {
        let Some(path) = self.session.as_ref().map(|s| s.own.clone()) else { return };
        if force { self.poll_autosave(true); }
        if self.autosave_job.is_some() || (!force && !self.dirty(true)) { return; }
        // tabs serialise on the UI thread (they own their data); PNG encoding of shared textures, zipping and the disk write run on a worker
        let (mut entries, texs) = self.collect_entries(); let (tx, rx) = mpsc::channel();
        let handle = std::thread::Builder::new().name("kiln-autosave".into()).spawn(move || { entries.extend(encode_shared(texs)); let _ = tx.send(project::write_zip(&path, &entries).map_err(|e| e.to_string())); }).ok();
        if handle.is_none() { notify(Level::Error, "Autosave failed: could not start the worker thread"); return; }
        self.autosave_job = Some(AutosaveJob { rx, handle });
    }
    fn poll_autosave(&mut self, wait: bool) {
        let Some(j) = &mut self.autosave_job else { return };
        let r = if wait { j.rx.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { j.rx.try_recv() };
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => notify(Level::Error, format!("Autosave failed: {e}")),
            Err(mpsc::TryRecvError::Disconnected) => notify(Level::Error, "Autosave failed: the worker stopped unexpectedly"),
            Err(mpsc::TryRecvError::Empty) => return,
        }
        if let Some(h) = j.handle.take() { let _ = h.join(); } self.autosave_job = None;
    }

    // ------------------------------------------------------------------ project actions
    /// Run `a` now, or ask about unsaved changes first.
    fn request(&mut self, a: Act, ctx: &egui::Context) {
        if self.unsaved.is_some() { return; }
        if self.dirty(true) { self.unsaved = Some(a); } else { self.perform(a, ctx); }
    }
    fn perform(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::New => { self.poll_autosave(true); self.reset_all(); self.project_path = None; self.prefs.last_project = None; self.remove_own_autosave(); self.mark_clean_soon(); notify(Level::Info, "New project"); }
            Act::Open(p) => { self.poll_autosave(true); if self.open_project(&p, true) { self.remove_own_autosave(); } }
            Act::Recover(p) => {
                self.poll_autosave(true);
                if self.open_project(&p, true) {
                    // keep the recovered work on disk as this instance's autosave until it is saved (a crash now must not lose it again)
                    self.project_path = None; self.prefs.last_project = None; self.baseline = Some(0); self.baseline_frame = u64::MAX;
                    if let Some(s) = &self.session { if std::fs::rename(&p, &s.own).is_err() { let _ = std::fs::copy(&p, &s.own); } s.forget(&p); }
                    notify(Level::Success, "Recovered unsaved work - save it to keep it");
                }
            }
            Act::Close => { self.allow_close = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        }
    }
    /// Forget the current project in every tab and the shared library. Tabs that cannot reset themselves are rebuilt.
    fn reset_all(&mut self) {
        self.shared.reset(); self.shared.sync_events(); crate::sfx::bank().reset();
        for i in 0..self.tabs.len() { let mut cx = cx!(self, 0.0); if !self.tabs[i].reset(&mut cx) { self.tabs[i] = make_tab(i, &self.gpu, &self.rs); } }
        self.shared.sync_events();
    }

    pub fn open_path(&mut self, p: PathBuf) {
        // the visible tab gets first refusal (it may claim e.g. images only while active), then every other tab
        { let i = self.cur; let mut cx = cx!(self, 0.0); if self.tabs[i].open_path_active(&p, &mut cx) { return; } }
        let order: Vec<usize> = (0..self.tabs.len()).filter(|i| *i != self.cur).collect();
        for i in order { let mut cx = cx!(self, 0.0); if self.tabs[i].open_path(&p, &mut cx) { self.cur = i; return; } }
        notify(Level::Warn, format!("No workspace can open {}", p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string())));
    }
    /// Folder the dialogs start in: the current project's, else the most recent one's.
    fn dialog_dir(&self) -> Option<PathBuf> { self.project_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())).or_else(|| self.prefs.recent.first().and_then(|r| Path::new(r).parent().map(|d| d.to_path_buf()))).filter(|d| d.is_dir()) }
    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.dlg.is_some() { return; } let start = self.dialog_dir();
        let rx = crate::tabs::dialog_thread(ctx, move || {
            let all = ["kiln", "clip", "psd", "psb", "png", "jpg", "jpeg", "glb", "gltf", "json", "kdlg", "gdshader", "mid", "midi", "sf2", "wav", "ogg", "mp3", "flac"];
            let mut d = rfd::FileDialog::new().add_filter("Kiln project", &["kiln"]).add_filter("All supported", &all).add_filter("Layered images (.clip .psd .psb)", &["clip", "psd", "psb"]).add_filter("Images", &["png", "jpg", "jpeg"])
                .add_filter("3D models and rigs (.glb .gltf)", &["glb", "gltf"]).add_filter("Audio, MIDI, SoundFonts, songs (.kmus.json)", &["wav", "ogg", "mp3", "flac", "mid", "midi", "sf2", "json"]).add_filter("Dialogue (.kdlg)", &["kdlg", "json"])
                .add_filter("Godot shaders", &["gdshader"]);
            if let Some(dir) = start { d = d.set_directory(dir); } d.pick_file() });
        self.dlg = Some((Dlg::Open, rx));
    }
    fn begin_save_dialog(&mut self, ctx: &egui::Context, after: Option<Act>) {
        if self.dlg.is_some() { return; } let start = self.dialog_dir();
        let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or("untitled.kiln".to_string(), |n| n.to_string_lossy().to_string());
        let rx = crate::tabs::dialog_thread(ctx, move || { let mut d = rfd::FileDialog::new().add_filter("Kiln project", &["kiln"]).set_file_name(name); if let Some(dir) = start { d = d.set_directory(dir); } d.save_file() });
        self.dlg = Some((Dlg::SaveAs(after), rx));
    }
    /// Collect the result of a dialog that finished since the last frame.
    fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some((_, rx)) = &self.dlg else { return };
        let res = match rx.try_recv() { Ok(r) => r, Err(std::sync::mpsc::TryRecvError::Empty) => { ctx.request_repaint_after(std::time::Duration::from_millis(120)); return } Err(_) => None };
        let Some((kind, _)) = self.dlg.take() else { return };
        let Some(p) = res else { return };
        match kind {
            Dlg::Open => { if p.extension().is_some_and(|e| e == "kiln") { self.request(Act::Open(p), ctx); } else { self.open_path(p); } }
            Dlg::SaveAs(after) => { let p = if p.extension().is_some_and(|e| e == "kiln") { p } else { p.with_extension("kiln") }; if self.save_to(p) { if let Some(a) = after { self.perform(a, ctx); } } }
        }
    }
    /// Save to the known path now, or ask where first (the dialog is asynchronous: returns false until the file is written).
    fn save_project(&mut self, ctx: &egui::Context, as_new: bool) -> bool {
        match (&self.project_path, as_new) { (Some(p), false) => { let p = p.clone(); self.save_to(p) } _ => { self.begin_save_dialog(ctx, None); false } }
    }
    fn save_to(&mut self, path: PathBuf) -> bool {
        let t = Instant::now(); let (mut entries, texs) = self.collect_entries(); entries.extend(encode_shared(texs));
        entries.push(("kiln.json".into(), serde_json::to_vec(&serde_json::json!({"version": crate::update::VERSION})).unwrap_or_default()));
        project::keep_backup(&path);
        match project::write_zip(&path, &entries) {
            Ok(_) => { notify(Level::Success, format!("Saved {} ({:.0} ms)", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), t.elapsed().as_secs_f64() * 1000.0)); self.prefs.add_recent(&path); self.project_path = Some(path); self.mark_clean_soon(); self.poll_autosave(true); self.remove_own_autosave();
                for i in 0..self.tabs.len() { let mut cx = cx!(self, 0.0); let tab = &mut self.tabs[i]; if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.after_save(&mut cx))).is_err() { notify(Level::Error, format!("{}: post-save step failed (internal error) - the project itself was saved", tab.title())); } }
                true }
            Err(e) => { notify(Level::Error, format!("Save failed: {e}")); false }
        }
    }
    /// Open a `.kiln`. The file is read first: an unreadable file leaves the current project untouched. `reset` clears every tab first so
    /// tabs without entries in the file do not keep the previous project's data. Returns true on success.
    fn open_project(&mut self, p: &Path, reset: bool) -> bool {
        let t = Instant::now();
        let all = match project::read_zip(p) { Ok(a) => a, Err(e) => { notify(Level::Error, format!("Could not open {}: {e}", p.display())); return false; } };
        let _ = project::take_damage();
        for (k, b) in &all { if k.ends_with(".json") && serde_json::from_slice::<serde::de::IgnoredAny>(b).is_err() { project::note_damage(k.clone()); } }
        if let Some(v) = all.get("kiln.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()).and_then(|v| v["version"].as_str().map(String::from)) { if crate::update::newer(&v, crate::update::VERSION) { notify(Level::Warn, format!("{} was saved by Kiln {v}, this is {}. Update Kiln: parts of it may not load", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), crate::update::VERSION)); } }
        if reset { self.reset_all(); }
        if reset || all.contains_key("sounds.json") { crate::sfx::bank().load_entries(&all); }   // before the tabs, so their sound events find their sounds
        if let Some(m) = all.get("shared.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) {
            self.shared.reset(); self.shared.next_id = m["next_id"].as_u64().unwrap_or(0) as u32;
            for t in m["textures"].as_array().cloned().unwrap_or_default() { let id = t["id"].as_u64().unwrap_or(0) as u32; if !all.get(&format!("shared/{id}.png")).is_some_and(|b| project::decode_rgba(b).is_some()) { project::note_damage(format!("shared/{id}.png")); } if let Some((w, h, px)) = all.get(&format!("shared/{id}.png")).and_then(|b| project::decode_rgba(b)) { self.shared.textures.push(SharedTex { id, name: t["name"].as_str().unwrap_or("tex").into(), w, h, rgba: Arc::new(px), rev: 1 }); } }
            self.shared.next_id = self.shared.next_id.max(self.shared.textures.iter().map(|t| t.id).max().unwrap_or(0));
            self.shared.sync_events();
        }
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id(); let prefix = format!("{id}/");
            let mine: HashMap<String, Vec<u8>> = all.iter().filter_map(|(k, v)| k.strip_prefix(&prefix).map(|r| (r.to_string(), v.clone()))).collect();
            if !mine.is_empty() { let mut cx = cx!(self, 0.0); let tab = &mut self.tabs[i]; if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.load_entries(&mine, &mut cx))).is_err() { notify(Level::Error, format!("{id}: this part of the project is damaged and could not be loaded")); self.tabs[i] = make_tab(i, &self.gpu, &self.rs); } }
        }
        self.shared.sync_events();
        notify(Level::Info, format!("Opened {} ({:.0} ms)", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), t.elapsed().as_secs_f64() * 1000.0));
        let damage = project::take_damage();
        if !damage.is_empty() { notify(Level::Error, crate::pl(format!("{} is damaged: {} part(s) could not be read and were left out. To keep the original safe, Save will ask for a new file name", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), damage.len()))); self.project_path = None; self.prefs.add_recent(p); return true; }
        self.project_path = Some(p.to_path_buf()); self.prefs.add_recent(p); self.mark_clean_soon(); true
    }

    // ------------------------------------------------------------------ windows
    fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.help;
        egui::Window::new("Help - shortcuts").open(&mut open).default_width(580.0).default_height(540.0).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Project (everywhere)");
                ui.monospace("Ctrl+K - go to a workspace, tool or command        Ctrl + / Ctrl - - interface size");
                ui.monospace("Ctrl+N - new project            Ctrl+O - open project / import a file\nCtrl+S - save                   Ctrl+Shift+S - save as\nF1 - this help                  Esc - release keyboard focus from a button / field\nDrop files onto the window - import them (a .kiln opens as the project)");
                ui.label("Undo / redo belong to each workspace: Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z redoes, in the tab you are looking at. Opening or creating a project clears undo history.");
                ui.label("Projects autosave every 2 minutes while there are unsaved changes; after a crash the work is offered back on the next start. A dot in the window title means unsaved changes.");
                let order: Vec<usize> = std::iter::once(self.cur).chain((0..self.tabs.len()).filter(|i| *i != self.cur)).collect();
                for i in order { ui.separator(); let h = self.tabs[i].help(); ui.strong(format!("{}{}", self.tabs[i].title(), if i == self.cur { "  (current)" } else { "" }));
                    if h.is_empty() { ui.weak("no shortcuts listed"); } else { ui.monospace(h); } }
            });
        });
        self.help = open;
    }
    fn session_windows(&mut self, ctx: &egui::Context) {
        if self.unsaved.is_none() { if let Some(a) = self.recover.first().cloned() {
            let mut choice = None;
            egui::Modal::new(egui::Id::unique("kiln_recover")).show(ctx, |ui| {
                ui.set_max_width(420.0); ui.heading("Recover unsaved work?");
                let age = mtime(&a).elapsed().ok().map_or(String::new(), |d| { let m = d.as_secs() / 60; if m < 120 { format!(" from {m} min ago") } else { format!(" from {} h ago", m / 60) } });
                ui.label(format!("Kiln found work that was not saved when it last closed{age}."));
                if self.recover.len() > 1 { ui.weak(crate::pl(format!("{} more autosave(s) will be offered after this one.", self.recover.len() - 1))); }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(egui::RichText::new("Recover").strong()).on_hover_text("Open it as an unsaved project (your current project is asked about first)").clicked() { choice = Some(0); }
                    if ui.button(egui::RichText::new("Discard").color(theme::DANGER)).on_hover_text("Delete this autosave permanently").clicked() { choice = Some(1); }
                    if ui.button("Later").on_hover_text("Keep the file and ask again next time Kiln starts").clicked() { choice = Some(2); }
                });
            });
            match choice {
                Some(0) => { self.recover.remove(0); self.request(Act::Recover(a), ctx); }
                Some(1) => { self.recover.remove(0); if let Some(s) = &self.session { s.forget(&a); } else { let _ = std::fs::remove_file(&a); } }
                Some(2) => { self.recover.remove(0); }
                _ => {}
            }
        } }
        if let Some(act) = self.unsaved.clone() {
            let mut choice = None;
            let m = egui::Modal::new(egui::Id::unique("kiln_unsaved")).show(ctx, |ui| {
                ui.set_max_width(420.0); ui.heading("Save changes?");
                let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or("The untitled project".to_string(), |n| format!("\"{}\"", n.to_string_lossy()));
                let what = match act { Act::Close => "before closing", Act::New => "before starting a new project", Act::Open(_) => "before opening another project", Act::Recover(_) => "before recovering the autosave" };
                ui.label(format!("{name} has changes that are not saved. Save them {what}?")); ui.add_space(8.0);
                ui.horizontal(|ui| { if ui.button(egui::RichText::new("Save").strong()).clicked() { choice = Some(0); } if ui.button(egui::RichText::new("Don't save").color(theme::DANGER)).clicked() { choice = Some(1); } if ui.button("Cancel").clicked() { choice = Some(2); } });
            });
            if choice.is_none() && m.should_close() { choice = Some(2); }
            match choice {
                Some(0) => { if self.project_path.is_some() { if self.save_project(ctx, false) { self.unsaved = None; self.perform(act, ctx); } } else { self.unsaved = None; self.begin_save_dialog(ctx, Some(act)); } }
                Some(1) => { self.unsaved = None; self.perform(act, ctx); }
                Some(2) => { if let Act::Recover(p) = act { self.recover.insert(0, p); } self.unsaved = None; }
                _ => {}
            }
        }
    }
    fn toasts(&mut self, ctx: &egui::Context) {
        for (level, msg) in tabs::take_notes() {
            let secs = match level { Level::Error => 10, Level::Warn => 7, _ => 4 };
            if let Some(t) = self.toasts.iter_mut().find(|t| t.msg == msg) { t.until = Instant::now() + Duration::from_secs(secs); continue; }
            self.toasts.push(Toast { level, msg, until: Instant::now() + Duration::from_secs(secs) });
        }
        let now = Instant::now(); self.toasts.retain(|t| t.until > now); if self.toasts.len() > 5 { let k = self.toasts.len() - 5; self.toasts.drain(..k); }
        if self.toasts.is_empty() { return; }
        let mut dismiss = None;
        egui::Area::new(egui::Id::unique("kiln_toasts")).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0)).order(egui::Order::Foreground).interactable(true).show(ctx, |ui| {
            ui.set_max_width(420.0);
            for (i, t) in self.toasts.iter().enumerate() {
                let (accent, label) = match t.level { Level::Error => (theme::DANGER, "Error"), Level::Warn => (theme::WARN, "Warning"), Level::Success => (theme::MOSS, ""), Level::Info => (theme::BONE3, "") };
                let r = egui::Frame::new().fill(theme::INK2).stroke(egui::Stroke::new(1.0, if t.level == Level::Error { accent } else { theme::LINE })).corner_radius(4.0).inner_margin(egui::Margin { left: 12, right: 10, top: 7, bottom: 7 }).show(ui, |ui| {
                    ui.horizontal(|ui| { if !label.is_empty() { ui.label(egui::RichText::new(label).strong().color(accent)); } ui.add(egui::Label::new(egui::RichText::new(&t.msg).color(theme::BONE)).wrap()); });
                }).response;
                ui.painter().rect_filled(egui::Rect::from_min_size(r.rect.min, vec2(3.0, r.rect.height())), 2.0, accent);
                if r.interact(egui::Sense::click()).on_hover_text("Click to dismiss").clicked() { dismiss = Some(i); }
                ui.add_space(6.0);
            }
        });
        if let Some(i) = dismiss { self.toasts.remove(i); }
        if let Some(next) = self.toasts.iter().map(|t| t.until).min() { ctx.request_repaint_after(next.saturating_duration_since(now) + Duration::from_millis(20)); }
    }
    fn remember_window(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.data_dir.clone() else { return };
        ctx.input(|i| { let v = i.viewport(); let maxed = v.maximized.unwrap_or(false); let full = v.fullscreen.unwrap_or(false); self.prefs.maximized = maxed;
            if !maxed && !full { if let Some(r) = v.inner_rect { self.prefs.size = Some([r.width(), r.height()]); } if let Some(r) = v.outer_rect { self.prefs.pos = Some([r.min.x, r.min.y]); } }
            if let Some(m) = v.monitor_size { self.prefs.monitor = Some([m.x, m.y]); } });
        self.prefs.tab = Some(self.tabs[self.cur].id().to_string());
        if self.prefs != self.prefs_saved && self.prefs_at.elapsed() > Duration::from_secs(2) {
            match self.prefs.save(&dir) { Ok(_) => self.prefs_saved = self.prefs.clone(), Err(e) => if !self.prefs_warned { self.prefs_warned = true; notify(Level::Warn, format!("Could not save preferences: {e}")); } }
            self.prefs_at = Instant::now();
        }
    }
    fn update_title(&mut self, ctx: &egui::Context) {
        if self.dirty_at.elapsed() > Duration::from_millis(700) { self.dirty_at = Instant::now(); self.dirty_shown = self.dirty(false); }
        let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
        let t = format!("{name}{} \u{2014} Kiln", if self.dirty_shown { " \u{2022}" } else { "" });
        if t != self.title { ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone())); self.title = t; }
    }
    /// A click leaves keyboard focus on the clicked button, which makes `egui_wants_keyboard_input()` true and silences every tab's hotkeys
    /// (Space would also re-press the button). Drop such focus, but keep it for text fields, for widgets that edit with the keyboard
    /// ([`tabs::keyboard_owner`]: tracker, piano roll) and when it arrived by keyboard navigation (Tab / arrows). Esc releases any non-text focus.
    fn manage_focus(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.focused());
        if focused != self.last_focus {
            self.focus_by_key = ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab | egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight, pressed: true, .. })));
            self.last_focus = focused;
        }
        let Some(id) = focused else { return };
        if ctx.text_edit_focused() || tabs::is_keyboard_owner(id) { return; }
        if !self.focus_by_key || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { ctx.memory_mut(|m| m.surrender_focus(id)); }
    }
    fn rail(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let small = self.prefs.rail_small;
        egui::Panel::left("rail").exact_size(if small { 44.0 } else { 132.0 }).frame(egui::Frame::NONE.fill(theme::INK0)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
            let busy = self.unsaved.is_some() || !self.recover.is_empty();
            egui::Panel::bottom("rail_foot").frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 8))).show_separator_line(true).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 5.0);
                if ui.small_button(if small { ">" } else { "<  Collapse" }).on_hover_text(if small { "Show names" } else { "Icons only, for more room" }).clicked() { self.prefs.rail_small = !small; }
                if small { crate::unity::set_engine(self.prefs.engine); return; }
                ui.label(egui::RichText::new("Export for").small().color(theme::BONE3));
                let cur = crate::unity::ENGINES.iter().find(|e| e.0 == self.prefs.engine).map_or("Godot", |e| e.1);
                egui::ComboBox::from_id_salt("engine").width(ui.available_width()).selected_text(cur).show_ui(ui, |ui| { for (k, l) in crate::unity::ENGINES { ui.selectable_value(&mut self.prefs.engine, k, l); } }).response.on_hover_text("The game engine exports are made for. Saved on this computer, so two people can share a project and use different engines");
                crate::unity::set_engine(self.prefs.engine);
                update_ui(ui);
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                if small { ui.add_space(8.0); ui.vertical_centered(|ui| { ui.menu_button("≡", |ui| { self.file_menu(ui, ctx, busy); }); }); ui.add_space(4.0); } else {
                theme::logo(ui);
                // the project: name and state, one click from saving; everything else about files is in the File menu
                { let name = self.project_path.as_ref().and_then(|p| p.file_stem()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string()); let dirty = self.dirty_shown;
                  ui.horizontal(|ui| { ui.add_space(10.0); let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), egui::Sense::hover()); if dirty { ui.painter().circle_filled(r.center(), 3.0, theme::EMBER_HI); }
                      let tip = match &self.project_path { Some(p) => format!("{}\n{}", p.display(), if dirty { "Unsaved changes - click to save (Ctrl+S)" } else { "All changes saved" }), None => "Not saved yet - click to choose where (Ctrl+S)".to_string() };
                      if ui.add_sized([ui.available_width() - 6.0, 16.0], egui::Label::new(egui::RichText::new(name).size(12.0).color(if dirty { theme::BONE } else { theme::BONE2 })).truncate().sense(egui::Sense::click())).on_hover_text(tip).clicked() && !busy { self.save_project(ctx, false); } }); }
                ui.add_space(5.0);
                ui.horizontal(|ui| { ui.add_space(6.0); ui.spacing_mut().item_spacing = vec2(4.0, 0.0); ui.add_enabled_ui(!busy, |ui| { ui.menu_button("File", |ui| { self.file_menu(ui, ctx, busy); }); });
                    if ui.button("Help").on_hover_text("Shortcuts and tips (F1)").clicked() { self.help = !self.help; } });
                ui.add_space(4.0);
                ui.horizontal(|ui| { ui.add_space(6.0); if ui.add_sized([ui.available_width() - 6.0, 22.0], egui::Button::new(egui::RichText::new("Go to…   Ctrl+K").small().color(theme::BONE2))).on_hover_text("Jump to any workspace or command").clicked() { self.palette = Some(Palette::default()); } });
                ui.add_space(4.0); }
                let tight = ui.available_height() < 620.0; // short window: every workspace stays visible, group titles give way
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (group, ids) in RAIL_GROUPS { ui.add_space(if tight { 2.0 } else { 8.0 }); if !small && !tight { ui.horizontal(|ui| { ui.add_space(12.0); ui.label(egui::RichText::new(*group).size(10.5).color(theme::BONE3)); }); }
                        for id in *ids { let Some(i) = self.tabs.iter().position(|t| t.id() == *id) else { continue }; let label = nice_title(self.tabs[i].title()); let r = theme::rail_button(ui, id, if small { "" } else { &label }, self.cur == i); let r = if small { r.on_hover_text(format!("{label}\n{}", tab_blurb(id))) } else { r.on_hover_text(tab_blurb(id)) }; if r.clicked() { self.cur = i; } } }
                    ui.add_space(6.0);
                });
            });
        });
    }
    fn file_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, _busy: bool) {
        ui.set_min_width(190.0);
                        let row = |ui: &mut egui::Ui, l: &str, k: &str| ui.add(egui::Button::new(l).shortcut_text(k)).clicked();
                        if row(ui, "New project", "Ctrl+N") { self.request(Act::New, ctx); ui.close(); }
                        if row(ui, "Open…", "Ctrl+O") { self.open_dialog(ctx); ui.close(); }
                        ui.add_enabled_ui(!self.prefs.recent.is_empty(), |ui| { ui.menu_button("Open recent", |ui| {
                            let recent: Vec<String> = self.prefs.recent.clone(); let mut pick = None;
                            for r in &recent { let p = Path::new(r); let n = p.file_name().map_or(r.clone(), |n| n.to_string_lossy().to_string()); if ui.button(n).on_hover_text(r).clicked() { pick = Some(PathBuf::from(r)); ui.close(); } }
                            ui.separator(); if ui.button("Clear list").clicked() { self.prefs.recent.clear(); ui.close(); }
                            if let Some(p) = pick { if p.exists() { self.request(Act::Open(p), ctx); } else { let s = p.display().to_string(); self.prefs.recent.retain(|x| *x != s); notify(Level::Warn, format!("{s} was not found (moved or deleted)")); } } }); });
                        ui.separator();
                        if row(ui, "Save", "Ctrl+S") { self.save_project(ctx, false); ui.close(); }
                        if row(ui, "Save as…", "Ctrl+Shift+S") { self.save_project(ctx, true); ui.close(); }
        ui.separator(); if ui.button("Preferences").clicked() { self.show_prefs = true; ui.close(); } if ui.add(egui::Button::new("Help").shortcut_text("F1")).clicked() { self.help = true; ui.close(); } if ui.button("About Kiln").clicked() { self.open_about(); ui.close(); }
    }
    fn open_about(&mut self) {
        use std::io::Read; let mut text = String::new(); let _ = flate2::read::GzDecoder::new(&include_bytes!("../assets/third_party.txt.gz")[..]).read_to_string(&mut text);
        self.about = Some(text.lines().map(String::from).collect());
    }
    fn about_window(&mut self, ctx: &egui::Context) {
        let Some(lines) = &self.about else { return }; let mut open = true;
        egui::Window::new("About Kiln").open(&mut open).collapsible(false).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.heading(format!("Kiln {}", crate::update::VERSION)); ui.label("Game asset tools for 2D rigs, 3D models, worlds, textures, shaders, dialogue and audio.");
            ui.add_space(8.0); ui.strong("Third-party software"); ui.small("Kiln is built with these open source components and fonts. Their licenses are reproduced below. Symphonia (MPL-2.0) source is available from its repository, listed below.");
            ui.add_space(4.0); let h = ui.text_style_height(&egui::TextStyle::Small);
            egui::ScrollArea::both().auto_shrink(false).show_rows(ui, h, lines.len(), |ui, rows| { for l in &lines[rows] { ui.add(egui::Label::new(egui::RichText::new(l).small().monospace()).wrap_mode(egui::TextWrapMode::Extend)); } });
        });
        if !open { self.about = None; }
    }
    fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.show_prefs { return; } let mut open = true;
        egui::Window::new("Preferences").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::Grid::new("prefs").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Interface size"); let mut z = ctx.zoom_factor(); if ui.add(crate::theme::slider(&mut z, 0.7..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed() { ctx.set_zoom_factor(z); } ui.end_row();
                ui.label("Workspace rail"); ui.checkbox(&mut self.prefs.rail_small, "Icons only"); ui.end_row();
                ui.label("Export for"); ui.horizontal(|ui| { for (k, l) in crate::unity::ENGINES { ui.selectable_value(&mut self.prefs.engine, k, l); } }); ui.end_row();
            });
            ui.small("Ctrl + and Ctrl - also change the interface size. Saved on this computer.");
        });
        self.show_prefs = open;
    }
    /// Ctrl+K: type to jump to a workspace or run a project command.
    fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut pal) = self.palette.take() else { return };
        let mut cmds: Vec<(String, &'static str, Cmd)> = self.tabs.iter().enumerate().map(|(i, t)| (nice_title(t.title()), "Workspace", Cmd::Tab(i))).collect();
        for (l, c) in [("New project", Cmd::New), ("Open…", Cmd::Open), ("Save", Cmd::Save), ("Save as…", Cmd::SaveAs), ("Help and shortcuts", Cmd::Help)] { cmds.push((l.to_string(), "Project", c)); }
        for (k, l) in crate::unity::ENGINES { cmds.push((format!("Export for {l}"), "Engine", Cmd::Engine(k))); }
        cmds.push(("Preferences".to_string(), "Project", Cmd::Prefs)); cmds.push(("About Kiln".to_string(), "Project", Cmd::About));
        let here = self.tabs[self.cur].commands(); let names: Vec<String> = here.iter().map(|c| c.1.clone()).collect(); for (n, (l, _)) in here.into_iter().enumerate() { cmds.push((l, "Here", Cmd::Here(n))); }
        let q = pal.query.to_lowercase(); let fits = |t: &str| { let mut it = t.to_lowercase().chars().collect::<Vec<_>>().into_iter(); q.chars().all(|c| it.any(|x| x == c)) }; let list: Vec<&(String, &str, Cmd)> = cmds.iter().filter(|c| fits(&c.0)).collect();
        let (down, up, enter, esc) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
        if down { pal.sel = (pal.sel + 1).min(list.len().saturating_sub(1)); } if up { pal.sel = pal.sel.saturating_sub(1); } pal.sel = pal.sel.min(list.len().saturating_sub(1));
        let mut run = if enter { list.get(pal.sel).map(|c| c.2) } else { None };
        let win = egui::Window::new("palette").title_bar(false).resizable(false).collapsible(false).fixed_size(vec2(440.0, 340.0)).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 90.0)).show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut pal.query).hint_text("Go to a workspace or run a command…").desired_width(f32::INFINITY)); r.request_focus(); if r.changed() { pal.sel = 0; }
            ui.separator();
            egui::ScrollArea::vertical().max_height(290.0).show(ui, |ui| { if list.is_empty() { ui.weak("Nothing matches"); }
                for (i, c) in list.iter().enumerate() { ui.horizontal(|ui| { let w = ui.available_width(); let resp = ui.add_sized([w - 70.0, 22.0], egui::Button::selectable(i == pal.sel, c.0.as_str())); if i == pal.sel { resp.scroll_to_me(None); } if resp.clicked() { run = Some(c.2); } ui.weak(c.1); }); } });
        });
        // a click outside the palette closes it (as Esc does)
        let esc = esc || win.is_some_and(|w| ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !w.response.rect.contains(p))));
        match run { Some(Cmd::Tab(i)) => self.cur = i, Some(Cmd::New) => self.request(Act::New, ctx), Some(Cmd::Open) => self.open_dialog(ctx), Some(Cmd::Save) => { self.save_project(ctx, false); } Some(Cmd::SaveAs) => { self.save_project(ctx, true); } Some(Cmd::Help) => self.help = true, Some(Cmd::Engine(k)) => self.prefs.engine = k, Some(Cmd::Prefs) => self.show_prefs = true, Some(Cmd::About) => self.open_about(), Some(Cmd::Here(n)) => { if let Some(id) = names.get(n) { self.tabs[self.cur].run_command(id); } } None => { if !esc { self.palette = Some(pal); } } }
    }

}

impl eframe::App for Shell {
    /// Scripted input (`KILN_INPUT`): events scheduled for the current frame enter egui exactly like window-system events. The script clock
    /// only runs once the current tab reports `ready()`, so frame numbers are relative to "the tab is up".
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let screen = raw.screen_rect.map(|r| r.size()).unwrap_or_else(|| ctx.content_rect().size());
        if crate::dev_env("KILN_DEBUG").is_ok() { eprintln!("hook ready={} f={}", self.ready, self.input_frame); } if self.ready { self.input_frame += 1; if let Some(s) = &mut self.script { s.inject(self.input_frame, raw, screen); } }
    }
    fn on_exit(&mut self) {
        crate::update::relaunch_if_requested();
        if let Some(dir) = &self.data_dir { if let Err(e) = self.prefs.save(dir) { eprintln!("prefs: {e}"); } }
        self.poll_autosave(true);
        // a clean close (saved, discarded or nothing changed) drops this instance's autosave; otherwise it stays for recovery
        if self.allow_close { self.remove_own_autosave(); }
        if let Some(s) = &self.session { if !s.own.exists() { let _ = std::fs::remove_file(&s.lock_path); } }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); let ctx = &ctx;
        self.manage_focus(ctx); self.prefs.ui_scale = ctx.zoom_factor();
        let now = Instant::now(); let dt = (now - self.last).as_secs_f32().min(0.1); self.last = now;
        self.ready = self.tabs[self.cur].ready();
        let modal = self.unsaved.is_some() || !self.recover.is_empty();
        // ---- files: every dropped file, in order; a .kiln replaces the project (with the unsaved-changes prompt)
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !modal { for p in dropped { if p.extension().is_some_and(|e| e == "kiln") { self.request(Act::Open(p), ctx); } else { self.open_path(p); } } }
        // ---- project shortcuts: consumed so tabs never see them as well
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::D)) { notify(Level::Info, if theme::toggle_dev() { "Developer overlay on (timings and counters) - Ctrl+Shift+D hides it" } else { "Developer overlay off" }); }
        let (kn, ko, kss, ks, kf1) = ctx.input_mut(|i| { let m = egui::Modifiers::COMMAND; (i.consume_key(m, egui::Key::N), i.consume_key(m, egui::Key::O), i.consume_key(m | egui::Modifiers::SHIFT, egui::Key::S), i.consume_key(m, egui::Key::S), i.consume_key(egui::Modifiers::NONE, egui::Key::F1)) });
        if !modal && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) { self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) }; }
        if !modal {
            if kn { self.request(Act::New, ctx); } if ko { self.open_dialog(ctx); }
            if kss { self.save_project(ctx, true); } else if ks { self.save_project(ctx, false); }
        }
        if kf1 { self.help = !self.help; }
        // ---- close with unsaved changes
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.unsaved.is_some() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); }
            else if self.dirty(true) { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.unsaved = Some(Act::Close); } else { self.allow_close = true; }
        }
        self.rail(ui, ctx);
        self.frame += 1;
        if self.frame % 60 == 0 { for i in 0..self.tabs.len() { let tab = &self.tabs[i]; let Ok(list) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.assets())) else { continue }; let id = self.tabs[i].id();
            let sig = list.iter().map(|a| format!("{}|{}|{:?}", a.name, a.detail, a.kind as u8)).collect::<Vec<_>>().join(";");
            if self.asset_sig.get(id).map_or(!list.is_empty(), |s| *s != sig) { self.asset_sig.insert(id, sig); library::provide(id, list); } } }
        self.shared.sync_events();
        let cur = self.cur; let mut cx = cx!(self, dt);
        let crashed = self.crashed.as_ref().filter(|c| c.0 == cur).map(|c| c.1.clone()); let (mut crash_now, mut card) = (false, 0u8);
        // Forge 2 stage: the darkest surface behind every workspace; workspace panels float on it as cards
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK0)).show(ui, |ui| match &crashed {
            Some(msg) => card = crash_card(ui, self.tabs[cur].title(), msg),
            None => { let tab = &mut self.tabs[cur]; tabs::set_current_tab(tab.id()); crash_now = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.ui(ui, &mut cx))).is_err(); }
        });
        if self.crashed.is_none() { self.shell_undo_tick(ctx); }
        if crash_now { let msg = LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_else(|| "unknown error".into()); self.crashed = Some((cur, msg)); self.autosave_now(true);
            notify(Level::Error, format!("{} hit a problem. Your project was saved for recovery; the other workspaces keep working.", self.tabs[cur].title())); }
        if self.crashed.is_some() && self.auto_shot.is_some() { ctx.request_repaint(); }   // scripted screenshots count frames
        match card { 1 => self.crashed = None, 2 => { self.tabs[cur] = make_tab(cur, &self.gpu, &self.rs); self.crashed = None; } _ => {} }
        self.shared.sync_events(); tabs::set_current_tab("");
        if let Some(t) = tabs::take_tab_request() { if let Some(i) = self.tabs.iter().position(|x| x.id() == t) { self.cur = i; } }
        self.palette_window(ctx); self.prefs_window(ctx); self.about_window(ctx); self.help_window(ctx); self.session_windows(ctx); self.toasts(ctx); self.remember_window(ctx);
        // ---- project baseline + autosave (off the UI thread)
        if self.baseline.is_none() && self.frame >= self.baseline_frame { self.baseline = Some(self.current_fp(true)); self.autosave_at = Instant::now(); }
        self.poll_autosave(false);
        if self.session.is_some() && self.baseline.is_some() && self.autosave_at.elapsed() >= AUTOSAVE_EVERY { self.autosave(); self.autosave_at = Instant::now(); }
        self.poll_dialog(ctx);
        if self.data_dir.is_some() { self.update_title(ctx); }
        // ---- headless testing
        let shoot = |p: PathBuf, exit: bool| screenshot(ctx, p, exit);
        if let Some(s) = &self.script { for p in s.shots_at(self.input_frame) { shoot(p, false); } }
        if self.script.is_some() {
            if let Some((path, _)) = &self.auto_shot {
                if self.input_frame == 2 && !self.scenario_done && crate::dev_env("KILN_SCENARIO").is_ok() { self.scenario_done = true; let mut cx = cx!(self, 0.0); self.tabs[self.cur].test_scenario(&mut cx); }
                if self.input_frame == self.shot_frame && self.ready { shoot(path.clone(), true); }
                if self.input_frame > self.shot_frame + 120 { std::process::exit(2); }
            }
            ctx.request_repaint();
        } else if let Some((path, frames)) = &mut self.auto_shot {
            if self.tabs[self.cur].ready() || self.crashed.is_some() { *frames += 1; }
            if *frames == 2 && !self.scenario_done && crate::dev_env("KILN_SCENARIO").is_ok() { self.scenario_done = true; let mut cx = cx!(self, 0.0); self.tabs[self.cur].test_scenario(&mut cx); }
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

    /// Version + updates under the rail: a quiet version label (click to check), an ember button when a new version exists.
fn update_ui(ui: &mut egui::Ui) {
        use crate::update::{self, State};
        let ctx = ui.ctx().clone();
        match update::state() {
            State::Available { ver, notes, .. } => { if ui.add_sized([112.0, 26.0], egui::Button::new(egui::RichText::new(format!("Update to {ver}")).strong()).fill(theme::ACTION_FILL)).on_hover_text(if notes.is_empty() { "Download and install the new version".to_string() } else { notes }).clicked() { update::install(&ctx); } }
            State::Downloading { .. } => { ui.add(egui::ProgressBar::new(update::progress()).desired_width(112.0).text("downloading")); }
            State::Ready { ver } => { if ui.add_sized([112.0, 26.0], egui::Button::new(egui::RichText::new("Restart to update").strong()).fill(theme::ACTION_FILL)).on_hover_text(format!("{ver} is installed; it starts after a restart (you will be asked to save first)")).clicked() { update::request_relaunch(); ctx.send_viewport_cmd(egui::ViewportCommand::Close); } }
            st => { let (txt, tip) = match &st { State::Checking => ("checking…".to_string(), "Looking for a newer version".to_string()), State::UpToDate => (format!("v{} · up to date", update::VERSION), "Click to check again".into()), State::Failed(e) => (format!("v{}", update::VERSION), format!("Update check failed: {e}\nClick to retry")), _ => (format!("v{}", update::VERSION), "Click to check for updates".into()) };
                if ui.add(egui::Label::new(egui::RichText::new(txt).small().color(theme::BONE3)).sense(egui::Sense::click())).on_hover_text(tip).clicked() { update::check(&ctx); } }
        }
    }

// ------------------------------------------------------------------ crash containment
/// The last panic's message + backtrace (set by the panic hook, read by the workspace that caught it).
static LAST_PANIC: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Panic hook: keeps the details for the crash card and writes `crashes/crash-<time>.txt` in the data folder (then the default hook prints).
pub fn install_panic_hook(dir: Option<PathBuf>) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("Kiln {} - {}\n{info}\n\n{}", crate::update::VERSION, std::env::consts::OS, std::backtrace::Backtrace::force_capture());
        if let Ok(mut g) = LAST_PANIC.lock() { *g = Some(msg.clone()); }
        if let Some(d) = &dir { let c = d.join("crashes"); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); if std::fs::create_dir_all(&c).is_ok() { let _ = std::fs::write(c.join(format!("crash-{t}.txt")), &msg); } }
        default(info);
    }));
}
/// Quiet hook for the audit tests: keeps the message for the report, prints nothing.
#[cfg(test)] pub fn audit_hook() { std::panic::set_hook(Box::new(|info| { if let Ok(mut g) = LAST_PANIC.lock() { *g = Some(info.to_string()); } })); }
/// Shown instead of a workspace that crashed. Returns 1 = try again, 2 = reset the workspace.
fn crash_card(ui: &mut egui::Ui, title: &str, msg: &str) -> u8 {
    let mut out = 0;
    ui.vertical_centered(|ui| { ui.add_space(ui.available_height() * 0.25);
        ui.label(egui::RichText::new(format!("{title} hit a problem")).size(22.0).color(theme::BONE));
        ui.add_space(6.0); ui.label(egui::RichText::new("Your project was saved for recovery and the other workspaces keep working.").color(theme::BONE2));
        ui.add_space(14.0);
        ui.horizontal(|ui| { ui.add_space((ui.available_width() - 420.0).max(0.0) / 2.0);
            if ui.add(egui::Button::new(egui::RichText::new("Try again").strong()).fill(theme::ACTION_FILL).min_size(vec2(110.0, 30.0))).clicked() { out = 1; }
            if ui.add(egui::Button::new("Reset this workspace").min_size(vec2(160.0, 30.0))).on_hover_text("Start this workspace fresh (its unsaved changes are lost; the recovery file keeps them)").clicked() { out = 2; }
            if ui.add(egui::Button::new("Copy details").min_size(vec2(110.0, 30.0))).on_hover_text("For a bug report").clicked() { ui.ctx().copy_text(msg.to_string()); notify(Level::Info, "Crash details copied"); } });
        ui.add_space(10.0); ui.label(egui::RichText::new(msg.lines().nth(1).unwrap_or("")).small().color(theme::BONE3));
    });
    out
}

// ------------------------------------------------------------------ generic undo for tabs without their own
#[derive(Default)]
struct ShellUndo { cur: Option<(u64, Vec<(String, Vec<u8>)>)>, undo: Vec<Vec<(String, Vec<u8>)>>, redo: Vec<Vec<(String, Vec<u8>)>> }
impl Shell {
    /// After each interaction (pointer / key released) snapshot the tab when it changed; Ctrl+Z / Ctrl+Shift+Z (or Ctrl+Y) step through them.
    fn shell_undo_tick(&mut self, ctx: &egui::Context) {
        let i = self.cur; if !self.tabs[i].shell_undo() { return; }
        let typing = ctx.text_edit_focused();
        let (z, y) = if typing { (false, false) } else { ctx.input_mut(|inp| (inp.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), inp.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || inp.consume_key(egui::Modifiers::COMMAND, egui::Key::Y))) };
        // an interaction just ended (button or key released), or a periodic check while nothing is held (typing, wheel)
        let settled = ctx.input(|inp| inp.pointer.any_released() || inp.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: false, .. })) || (self.frame % 30 == 0 && !inp.pointer.any_down()));
        let first = self.sundo.get(&i).is_none_or(|s| s.cur.is_none());   // baseline as soon as the tab shows
        if settled || z || y || first { let mut cx = cx!(self, 0.0); let e = self.tabs[i].save_entries(&mut cx); let h = canon_fingerprint(&e); let st = self.sundo.entry(i).or_default();
            match &st.cur { None => st.cur = Some((h, e)), Some((ch, _)) if *ch != h => { let old = st.cur.replace((h, e)).unwrap().1; st.undo.push(old); st.redo.clear(); let mut b: usize = st.undo.iter().map(|s| s.iter().map(|x| x.1.len()).sum::<usize>()).sum(); while st.undo.len() > 1 && (st.undo.len() > 100 || b > 64 << 20) { b -= st.undo.remove(0).iter().map(|x| x.1.len()).sum::<usize>(); } } _ => {} } }
        let step = if z { -1 } else if y { 1 } else { 0 }; if step == 0 { return; }
        let st = self.sundo.entry(i).or_default(); let next = if step < 0 { st.undo.pop() } else { st.redo.pop() };
        let Some(next) = next else { notify(Level::Info, if step < 0 { "Nothing to undo" } else { "Nothing to redo" }); return };
        if let Some((_, cur)) = st.cur.take() { if step < 0 { st.redo.push(cur); } else { st.undo.push(cur); } }
        st.cur = Some((canon_fingerprint(&next), next.clone()));
        let map: HashMap<String, Vec<u8>> = next.into_iter().collect(); let mut cx = cx!(self, 0.0); self.tabs[i].load_entries(&map, &mut cx);
    }
}

/// Like `fingerprint`, but JSON entries are compared by content with object keys sorted: tabs serialise HashMaps, whose key order changes
/// between calls, so raw bytes would differ although nothing changed.
fn canon_fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    fn canon(v: &serde_json::Value, out: &mut String) {
        match v { serde_json::Value::Object(m) => { let mut ks: Vec<&String> = m.keys().collect(); ks.sort(); out.push('{'); for k in ks { out.push_str(k); out.push(':'); canon(&m[k], out); out.push(','); } out.push('}'); }
            serde_json::Value::Array(a) => { out.push('['); for x in a { canon(x, out); out.push(','); } out.push(']'); }
            x => out.push_str(&x.to_string()) }
    }
    let norm: Vec<(String, Vec<u8>)> = entries.iter().map(|(n, b)| { let c = if n.ends_with(".json") { serde_json::from_slice::<serde_json::Value>(b).ok().map(|v| { let mut s = String::new(); canon(&v, &mut s); s.into_bytes() }) } else { None }; (n.clone(), c.unwrap_or_else(|| b.clone())) }).collect();
    fingerprint(&norm)
}

#[cfg(test)]
mod shots {
    use super::*;
    use eframe::{wgpu, App};
    /// `KILN_SHOTS=dir cargo test --release ui_shots -- --ignored`: the whole app drawn with no window, one PNG per workspace.
    #[test] #[ignore] fn ui_shots() {
        let Ok(dir) = crate::dev_env("KILN_SHOTS") else { return }; std::fs::create_dir_all(&dir).unwrap();
        let (w, h): (u32, u32) = (crate::dev_env("KILN_SHOT_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1600), crate::dev_env("KILN_SHOT_H").ok().and_then(|v| v.parse().ok()).unwrap_or(900));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
                let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue: queue.clone(), target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, format, Default::default()))) };
        let ctx = egui::Context::default(); let mut cc = eframe::CreationContext::_new_kittest(ctx.clone()); cc.wgpu_render_state = Some(rs.clone());
        let mut app = Shell::new(&cc, None, None, None, None); let mut frame = eframe::Frame::_new_kittest();
        let only = crate::dev_env("KILN_SHOT_TABS").ok();
        let sample = crate::dev_env("KILN_SHOT_SAMPLE").is_ok();
        for i in 0..app.tabs.len() { let id = app.tabs[i].id(); if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) { continue; }
            app.cur = i; if sample { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let t = &mut app.tabs[i]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.test_scenario(&mut cx))); }
            let mut out = None;
            for f in 0..8 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))), time: Some(f as f64 * 0.033), ..Default::default() }; out = Some(ctx.run_ui(input, |ui| app.ui(ui, &mut frame))); if f < 7 { let o = out.as_ref().unwrap(); let mut r = rs.renderer.write(); for (tid, ds) in &o.textures_delta.set { for d in ds.iter() { r.update_texture(&device, &queue, *tid, d); } } } }
            let o = out.unwrap(); let prims = ctx.tessellate(o.shapes, 1.0); let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
            let view = tex.create_view(&Default::default()); let mut enc = device.create_command_encoder(&Default::default());
            { let mut r = rs.renderer.write(); for (tid, ds) in &o.textures_delta.set { for d in ds.iter() { r.update_texture(&device, &queue, *tid, d); } } r.update_buffers(&device, &queue, &mut enc, &prims, &sd);
              let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
              r.render(&mut pass.forget_lifetime(), &prims, &sd); }
            let stride = (w * 4 + 255) & !255; let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            queue.submit([enc.finish()]); let slice = buf.slice(..); slice.map_async(wgpu::MapMode::Read, |_| {}); let _ = device.poll(wgpu::PollType::wait_indefinitely());
            let data = slice.get_mapped_range().unwrap(); let mut px = Vec::with_capacity((w * h * 4) as usize); for y in 0..h { let row = &data[(y * stride) as usize..(y * stride + w * 4) as usize]; for c in row.chunks(4) { px.extend_from_slice(&[c[2], c[1], c[0], 255]); } }
            image::save_buffer(format!("{dir}/{id}.png"), &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
        }
    }
}

#[cfg(test)]
mod audit {
    use super::*;
    use eframe::{wgpu, App};
    fn setup() -> (egui::Context, egui_wgpu::RenderState, Shell, eframe::Frame) {
        // SAFETY: set before any audio thread starts; the audit runs alone with --test-threads=1
        unsafe { std::env::set_var("KILN_AUDIO", "off"); }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()); let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let f = wgpu::TextureFormat::Bgra8Unorm; let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue, target_format: f, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, f, Default::default()))) };
        let ctx = egui::Context::default(); let mut cc = eframe::CreationContext::_new_kittest(ctx.clone()); cc.wgpu_render_state = Some(rs.clone()); crate::shell::audit_hook(); let app = Shell::new(&cc, None, None, None, None); (ctx, rs, app, eframe::Frame::_new_kittest())
    }
    struct Rng(u64); impl Rng { fn n(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn r(&mut self, k: u64) -> u64 { self.n() % k.max(1) } fn f(&mut self, k: f32) -> f32 { (self.n() % 100000) as f32 / 100000.0 * k } }
    const KEYS: &[egui::Key] = { use egui::Key::*; &[A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z, Num0, Num1, Num2, Num3, Num4, Num7, Escape, Enter, Tab, Space, Delete, Backspace, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Home, End, PageUp, PageDown, F1, F2, Slash, Equals, Minus, Plus] };
    /// `KILN_MONKEY_FRAMES=3000 cargo test --release monkey -- --ignored --nocapture --test-threads=1`: random mouse and keyboard through every workspace with no window. Prints every crash once.
    #[test] #[ignore] fn monkey() {
        let frames: u64 = crate::dev_env("KILN_MONKEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(1500); let seed0: u64 = crate::dev_env("KILN_MONKEY_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1); let only = crate::dev_env("KILN_SHOT_TABS").ok();
        let (ctx, rs, mut app, mut frame) = setup(); let mut seen = std::collections::HashSet::new(); let mut total = 0; let sizes = [(1600.0f32, 900.0f32), (1280.0, 720.0), (800.0, 500.0), (320.0, 240.0)];
        for t in 0..app.tabs.len() { let id = app.tabs[t].id(); if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) { continue; } println!("MONKEY {id}"); app.cur = t;
            { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tb = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.test_scenario(&mut cx))); }
            if id == "rig2d" { // an open rig with a few layers, or the monkey only ever sees the welcome card
                let dir = std::env::temp_dir().join(format!("kiln_monkey_{}", std::process::id())); let _ = std::fs::create_dir_all(&dir);
                let mut idle = |app: &mut Shell, n: usize| { for k in 0..n { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))), time: Some(k as f64 * 0.03), ..Default::default() }; let _ = ctx.run_ui(input, |ui| app.ui(ui, &mut frame)); std::thread::sleep(std::time::Duration::from_millis(5)); } };
                for n in 0..3u8 { let p = dir.join(format!("layer{n}.png")); let px: Vec<u8> = (0..128 * 128).flat_map(|i: u32| [(i % 251) as u8, n * 90, 120, if (i % 128) > 20 && (i / 128) > 20 { 255 } else { 0 }]).collect(); image::save_buffer(&p, &px, 128, 128, image::ExtendedColorType::Rgba8).unwrap(); app.open_path(p); idle(&mut app, 80); }
                let _ = std::fs::remove_dir_all(&dir); println!("rig open: {}", app.tabs[t].ready()); }
            let mut rng = Rng(seed0.wrapping_mul(0x9E3779B97F4A7C15) ^ (t as u64 + 1)); let (mut pos, mut down) = (egui::pos2(800.0, 450.0), false); let mut when = 0.0f64; let mut queue: std::collections::VecDeque<Vec<egui::Event>> = Default::default(); let mut last = String::new();
            for f in 0..frames { let size = sizes[((f / 400) % 4) as usize]; let mut ev = vec![]; let mods = egui::Modifiers { shift: rng.r(6) == 0, ctrl: rng.r(8) == 0, command: false, alt: rng.r(12) == 0, mac_cmd: false };
                if let Some(q) = queue.pop_front() { ev = q; } else { match rng.r(16) {
                    12..=15 => { let rects: Vec<(egui::Rect, egui::Id)> = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).filter(|w| w.sense.senses_click() || w.sense.senses_drag()).map(|w| (w.interact_rect, w.id)).collect()); if !rects.is_empty() { let (r, wid) = rects[rng.r(rects.len() as u64) as usize]; last = ctx.viewport(|v| v.prev_pass.widgets.info(wid).map(|i| format!("{:?}", i.label))).unwrap_or_default(); pos = r.center(); let button = if rng.r(9) == 0 { egui::PointerButton::Secondary } else { egui::PointerButton::Primary }; ev.push(egui::Event::PointerMoved(pos)); ev.push(egui::Event::PointerButton { pos, button, pressed: true, modifiers: mods }); if rng.r(3) == 0 { let to = pos + egui::vec2(rng.f(200.0) - 100.0, rng.f(200.0) - 100.0); queue.push_back(vec![egui::Event::PointerMoved(pos + (to - pos) * 0.5)]); queue.push_back(vec![egui::Event::PointerMoved(to)]); queue.push_back(vec![egui::Event::PointerButton { pos: to, button, pressed: false, modifiers: mods }]); pos = to; } else { queue.push_back(vec![egui::Event::PointerButton { pos, button, pressed: false, modifiers: mods }]); } down = false; } }
                    0..=3 => { pos = egui::pos2(rng.f(size.0), rng.f(size.1)); ev.push(egui::Event::PointerMoved(pos)); }
                    4 | 5 => { pos += egui::vec2(rng.f(80.0) - 40.0, rng.f(80.0) - 40.0); ev.push(egui::Event::PointerMoved(pos)); }
                    6 | 7 => { down = !down; let button = match rng.r(10) { 0 => egui::PointerButton::Secondary, 1 => egui::PointerButton::Middle, _ => egui::PointerButton::Primary }; ev.push(egui::Event::PointerButton { pos, button, pressed: down, modifiers: mods }); }
                    8 => ev.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, source: egui::MouseWheelSource::Unknown, delta: egui::vec2(0.0, rng.f(6.0) - 3.0), phase: egui::TouchPhase::Move, modifiers: mods }),
                    9 | 10 => { let key = KEYS[rng.r(KEYS.len() as u64) as usize]; ev.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }); ev.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }); }
                    _ => ev.push(egui::Event::Text(["a", "0", "-1", "9999999", "é", "🔥", "\\", "\"", "1e9", "NaN"][rng.r(10) as usize].to_string())),
                } }
                when += 0.033; app.cur = if rng.r(40) == 0 { app.cur } else { t }; app.unsaved = None; let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1))), time: Some(when), events: ev, ..Default::default() };
                let evs = format!("{:?}", input.events); let t0 = Instant::now(); let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = ctx.run_ui(input, |ui| app.ui(ui, &mut frame)); })); let ms = t0.elapsed().as_millis(); if ms > 400 { println!("SLOW {id} frame {f}: {ms} ms after {last} / {evs}"); }
                let msg = if run.is_err() { Some(("SHELL".to_string(), LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default())) } else { app.crashed.take().map(|c| (app.tabs[c.0].id().to_string(), c.1)) };
                if let Some((who, m)) = msg { total += 1; let key = m.lines().take(7).collect::<Vec<_>>().join(" | "); if seen.insert(key.clone()) { println!("CRASH {who} frame {f} after {last}: {key}"); } let i = app.tabs.iter().position(|x| x.id() == who).unwrap_or(t); app.tabs[i] = make_tab(i, &app.gpu, &rs); }
                if crate::dev_env("KILN_MONKEY_STRICT").is_ok() && total > 0 { break; }
            } }
        println!("MONKEY DONE crashes {total} unique {}", seen.len());
    }
    /// Whatever is on disk must never take the app down: a damaged project, wrong files, empty files.
    #[test] #[ignore] fn hostile_files() {
        let (ctx, rs, mut app, mut frame) = setup(); let dir = std::env::temp_dir().join(format!("kiln_hostile_{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        for t in 0..app.tabs.len() { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tb = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.test_scenario(&mut cx))); }
        let mut good = None; { let mut cx_entries = app.collect_entries(); cx_entries.0.extend(encode_shared(cx_entries.1)); let p = dir.join("good.kiln"); project::write_zip(&p, &cx_entries.0).unwrap(); good = std::fs::read(&p).ok().or(good); }
        let good = good.unwrap(); let mut cases: Vec<(String, Vec<u8>)> = vec![("empty.kiln".into(), vec![]), ("junk.kiln".into(), vec![0x55; 4096]), ("half.kiln".into(), good[..good.len() / 2].to_vec()), ("x.png".into(), vec![0x89, b'P', b'N', b'G', 0, 0, 0]), ("x.psd".into(), b"8BPS\0\0junk".to_vec()), ("x.clip".into(), b"CSFCHUNKjunk".to_vec()), ("x.glb".into(), b"glTF\x02\0\0\0junkjunk".to_vec()), ("x.gltf".into(), b"{not json".to_vec()), ("x.wav".into(), b"RIFFjunk".to_vec()), ("x.mp3".into(), vec![0xff; 100]), ("x.kdlg".into(), b"{}".to_vec()), ("x.mid".into(), b"MThd".to_vec()), ("x.gdshader".into(), vec![0xff, 0xfe, 0x00]), ("x.tres".into(), vec![0; 10])];
        // a project whose JSON entries are garbage, entry by entry
        { let entries = project::read_zip(&dir.join("good.kiln")).unwrap(); let names: Vec<String> = entries.keys().cloned().collect(); for n in names.iter().take(400) { for mode in 0..3 { let mut e: Vec<(String, Vec<u8>)> = entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect(); for x in e.iter_mut() { if x.0 == *n { x.1 = match mode { 0 => b"{\"nonsense\": [1, 2".to_vec(), 1 => x.1[..x.1.len() / 2].to_vec(), _ => { let mut v = x.1.clone(); let l = v.len(); for i in (0..l).step_by(l / 40 + 1) { v[i] ^= 0x5a; } v } }; } } let p = dir.join(format!("bad{mode}_{}.kiln", n.replace('/', "_"))); project::write_zip(&p, &e).unwrap(); cases.push((p.file_name().unwrap().to_string_lossy().to_string(), std::fs::read(&p).unwrap())); } } }
        println!("HOSTILE {} cases", cases.len());
        for (n, b) in cases { let p = dir.join(&n); std::fs::write(&p, &b).unwrap(); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { if n.ends_with(".kiln") { app.open_project(&p, true); } else { app.open_path(p.clone()); } for f in 0..3 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(f as f64 * 0.03), ..Default::default() }; let _ = ctx.run_ui(input, |ui| app.ui(ui, &mut frame)); } })); if r.is_err() { println!("HOSTILE CRASH {n}: {}", LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default().lines().next().unwrap_or("")); } if n.starts_with("bad") && !n.contains("kiln.json") && app.project_path.is_some() { println!("HOSTILE SILENT {n}"); } if let Some(m) = LAST_PANIC.lock().ok().and_then(|mut g| g.take()) { println!("HOSTILE PANIC {}: {}", n.split('_').next().unwrap_or(""), m.lines().take(2).collect::<Vec<_>>().join(" | ")); } if let Some(c) = app.crashed.take() { println!("HOSTILE TAB CRASH {n} in {}: {}", app.tabs[c.0].id(), c.1.lines().next().unwrap_or("")); app.tabs[c.0] = make_tab(c.0, &app.gpu, &app.rs); } }
        let _ = std::fs::remove_dir_all(&dir); println!("HOSTILE DONE");
    }
    /// Save, load, save again: every workspace must come back with what it had.
    #[test] #[ignore] fn project_round_trip() {
        let (ctx, rs, mut app, mut frame) = setup(); let dir = std::env::temp_dir().join(format!("kiln_rt_{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        for t in 0..app.tabs.len() { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tb = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.test_scenario(&mut cx))); }
        for f in 0..3 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(f as f64 * 0.03), ..Default::default() }; let _ = ctx.run_ui(input, |ui| app.ui(ui, &mut frame)); }
        let snapshot = |app: &mut Shell| -> Vec<(String, Vec<u8>)> { let (mut e, t) = app.collect_entries(); e.extend(encode_shared(t)); e.sort_by(|a, b| a.0.cmp(&b.0)); e };
        let a = snapshot(&mut app); let p = dir.join("rt.kiln"); project::write_zip(&p, &a).unwrap(); assert!(app.open_project(&p, true)); for f in 0..3 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(f as f64 * 0.03), ..Default::default() }; let _ = ctx.run_ui(input, |ui| app.ui(ui, &mut frame)); } let b = snapshot(&mut app);
        let (ma, mb): (HashMap<_, _>, HashMap<_, _>) = (a.iter().cloned().collect(), b.iter().cloned().collect()); println!("ROUNDTRIP {} entries", a.len()); for k in ma.keys() { match mb.get(k) { None => println!("LOST {k}"), Some(v) if *v != ma[k] && serde_json::from_slice::<serde_json::Value>(v).ok().is_some_and(|x| serde_json::from_slice::<serde_json::Value>(&ma[k]).ok().is_some_and(|y| x == y)) => {}
                Some(v) if *v != ma[k] => { let i = v.iter().zip(ma[k].iter()).position(|(x, y)| x != y).unwrap_or(0); let w = |b: &[u8]| String::from_utf8_lossy(&b[i.saturating_sub(60)..(i + 60).min(b.len())]).to_string(); println!("CHANGED {k} ({} -> {} bytes)\n  A {}\n  B {}", ma[k].len(), v.len(), w(&ma[k]), w(v)); } _ => {} } } for k in mb.keys() { if !ma.contains_key(k) { println!("NEW {k}"); } } println!("ROUNDTRIP DONE"); let _ = std::fs::remove_dir_all(&dir);
    }
}
