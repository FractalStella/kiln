use crate::{gpu::Gpu, hearth, home, inject::Script, project, suite::{self, Module}, theme, tabs::{self, library, *}};
use eframe::{egui, egui_wgpu};
use egui::vec2;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}, sync::{mpsc, Arc}, time::{Duration, Instant}};

const AUTOSAVE_EVERY: Duration = Duration::from_secs(120);
const TAB_H: f32 = 46.0;
fn tab_shape(p: &egui::Painter, r: egui::Rect, on: bool, hot: bool, accent: egui::Color32) {
    let r = r.shrink2(vec2(0.0, 1.0));
    if on { p.rect_filled(r, 8.0, theme::INK2); p.rect_stroke(r, 8.0, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(14)), egui::StrokeKind::Inside);
        p.rect_filled(egui::Rect::from_center_size(egui::pos2(r.center().x, r.bottom() - 1.5), vec2((r.width() * 0.5).min(56.0), 2.0)), 1.0, accent); }
    else if hot { p.rect_filled(r, 8.0, egui::Color32::from_white_alpha(10)); }
}
const HEADER: egui::Color32 = egui::Color32::from_rgb(16, 12, 11);
const RECENT_MAX: usize = 8;
const AUTOSAVE_PROJECT: &str = "kiln-project.json";
pub(crate) fn n_tabs() -> usize { crate::suite::tab_ids().len() }
pub(crate) fn make_tab(i: usize, g: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { make_tab_id(crate::suite::tab_ids()[i], g, rs) }
pub(crate) fn make_tab_id(id: &str, g: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    use crate::suite::built as on;
    let unbuilt = || -> Box<dyn Tab> { Box::new(Unbuilt(suite::ALL_TABS.iter().copied().find(|t| *t == id).unwrap_or("unknown"))) };
    match id {
        "rig2d" if on("rig") => Box::new(rig2d::Rig2d::new(g, rs)), "model" if on("model") || on("animate") => build::new_model(g, rs), "level" if on("level") => build::new_level(g, rs), "world" if on("level") => world::new(g, rs), "animate" if on("animate") => animate::new(g, rs),
        "paint" if on("paint") => paint::new(g, rs), "generate" if on("texture") => generate::new(g, rs), "patterns" if on("texture") => patterns::new(g, rs), "shaders" if on("texture") => shaders::new(g, rs), "nodes" if on("texture") => nodes::new(g, rs),
        "dialogue" if on("story") => dialogue::new(g, rs), "studio" if on("audio") => studio::new(g, rs), "music" if on("audio") => music::new(g, rs), "daw" if on("audio") => music::new_daw(g, rs),
        "library" if on("assets") => library::new(g, rs),
        "particles" => particles::new(), "brushes" => brushes::new(), "ref" => refboard::new(), "customize" => customize::new(), "tiles" => tiles::new(), "rooms" => rooms::new(), "pose" => pose::new(), "foley" => foley::new(), "playtest" => playtest::new(), "jams" => jams::new(), "projects" => projects::new(), "engine" => { #[cfg(feature = "m-engine")] { engine::new() } #[cfg(not(feature = "m-engine"))] { unbuilt() } }, "uidesign" => uidesign::new(), "scenes" => scenes::new(), "team" => crate::tabs::teamtab::new(), "photo" => crate::tabs::photo::new(), "texmix" => crate::tabs::texmix::new(), "vector" => crate::tabs::vector::new(), "wavedit" => crate::tabs::wavedit::new(),
        "soundfx" => { #[cfg(feature = "m-audio")] { crate::tabs::soundfx::new() } #[cfg(not(feature = "m-audio"))] { unbuilt() } }
        #[cfg(not(feature = "plugins"))] "font" => font::new(g, rs),
        #[cfg(not(feature = "plugins"))] "scribe" => office::scribe::new(),
        #[cfg(not(feature = "plugins"))] "present" => office::present::new(),
        #[cfg(not(feature = "plugins"))] "database" => office::database::new(),
        #[cfg(not(feature = "plugins"))] "board" => desk::board::new(),
        #[cfg(not(feature = "plugins"))] "notes" => desk::notes::new(),
        #[cfg(not(feature = "plugins"))] "mind" => desk::mind::new(),
        #[cfg(not(feature = "plugins"))] "pixel" => pixel::new(),
        #[cfg(not(feature = "plugins"))] "cut" => cut::new(),
        _ => match crate::plugins::maker(id) { Some(make) => make(g, rs), None => unbuilt() },
    }
}
struct Unbuilt(&'static str);
impl Tab for Unbuilt { fn id(&self) -> &'static str { self.0 } fn title(&self) -> &'static str { self.0 } fn ui(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {} fn revision(&self) -> Option<u64> { Some(0) } fn reset(&mut self, _cx: &mut TabCtx) -> bool { true } fn placeholder(&self) -> bool { true } }

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)] #[serde(default)]
pub struct Prefs {  pub open_tabs: Vec<String>,  pub still: bool,  pub no_heat: bool, pub size: Option<[f32; 2]>, pub pos: Option<[f32; 2]>, pub maximized: bool, pub monitor: Option<[f32; 2]>, pub tab: Option<String>, pub last_project: Option<String>, pub recent: Vec<String>,  pub engine: u8,  pub ui_scale: f32, pub rail_small: bool,
     pub wall: Vec<String>,  pub recent_by: BTreeMap<String, Vec<String>>,  pub last_by: BTreeMap<String, String>,
     pub examples_asked: bool,  pub popped: Vec<String>,  pub popped_size: BTreeMap<String, [f32; 2]>,  pub collections: Vec<String>,  pub collection: usize,  pub pins: Option<Vec<String>> }
impl Prefs {
    pub fn load(dir: &Path) -> Prefs { std::fs::read(dir.join("prefs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, dir: &Path) -> anyhow::Result<()> { project::write_bytes_atomic(&dir.join("prefs.json"), &serde_json::to_vec_pretty(self)?) }
    fn add_recent(&mut self, module: &str, p: &Path) { let s = p.display().to_string(); let r = self.recent_by.entry(module.to_string()).or_default(); r.retain(|x| *x != s); r.insert(0, s.clone()); r.truncate(RECENT_MAX); self.last_by.insert(module.to_string(), s); }
    pub fn recent(&self, module: &str) -> Vec<PathBuf> { self.recent_by.get(module).map(|r| r.iter().map(PathBuf::from).filter(|p| p.exists()).collect()).unwrap_or_default() }
}
pub fn restore_geometry(p: &Prefs) -> ([f32; 2], Option<[f32; 2]>) {
    let mut size = p.size.unwrap_or([1600.0, 900.0]); size = [size[0].max(640.0), size[1].max(400.0)];
    if let Some(m) = p.monitor { size = [size[0].min(m[0].max(640.0)), size[1].min(m[1].max(400.0))]; }
    let pos = p.pos.filter(|q| q[0].is_finite() && q[1].is_finite()).map(|q| { let x = q[0].max(160.0 - size[0]); let y = match p.monitor { Some(m) => q[1].clamp(0.0, (m[1] - 80.0).max(0.0)), None => q[1].max(0.0) }; [x, y] });
    (size, pos)
}
pub fn data_dir(test_mode: bool) -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KILN_DATA_DIR") { return Some(PathBuf::from(d)); }
    if test_mode { return None; }
    #[cfg(windows)] { return std::env::var("APPDATA").ok().map(|h| PathBuf::from(h).join("Kiln")); }
    #[cfg(not(windows))] { std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share/kiln-native")) }
}

fn fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    let mut h = 0xcbf29ce484222325u64; let mut mix = |w: u64| { h = (h ^ w).wrapping_mul(0x100000001b3); h ^= h >> 29; };
    for (n, b) in entries { for c in n.bytes() { mix(c as u64); } mix(b.len() as u64); let mut ch = b.chunks_exact(8); for c in &mut ch { mix(u64::from_le_bytes(c.try_into().unwrap_or_default())); } for &c in ch.remainder() { mix(c as u64); } }
    h
}
fn mix64(h: u64, w: u64) -> u64 { let h = (h ^ w).wrapping_mul(0x100000001b3); h ^ (h >> 29) }

type PendingPng = Vec<(u32, u32, u32, Arc<Vec<u8>>)>;
fn encode_shared(texs: PendingPng) -> Vec<(String, Vec<u8>)> {
    use rayon::prelude::*;
    texs.into_par_iter().filter_map(|(id, w, h, px)| project::png(w, h, &px, image::ExtendedColorType::Rgba8).ok().map(|b| (format!("shared/{id}.png"), b))).collect()
}

#[derive(Clone, Debug)]
enum Act { New, Example, Project(Option<PathBuf>), Open(PathBuf), Recover(PathBuf), Close,  CloseTab(&'static str) }
enum Dlg { Open,  SaveAs(Option<Act>, Option<&'static Module>) }

struct Toast { level: Level, msg: String, until: Instant }
struct AutosaveJob { rx: mpsc::Receiver<Result<(), String>>, handle: Option<std::thread::JoinHandle<()>> }

struct Session { dir: PathBuf, own: PathBuf, lock_path: PathBuf, _lock: Option<std::fs::File> }
impl Session {
    fn start(data: &Path) -> (Option<Session>, Vec<PathBuf>) {
        let dir = data.join("autosave"); if std::fs::create_dir_all(&dir).is_err() { return (None, vec![]); }
        let pid = std::process::id(); let own = dir.join(format!("{pid}.kiln")); let lock_path = dir.join(format!("{pid}.lock"));
        let lock = std::fs::File::create(&lock_path).ok().filter(|f| f.try_lock().is_ok());
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = vec![];
        let legacy = data.join("autosave.kiln"); if legacy.exists() { found.push((mtime(&legacy), legacy)); }
        if let Ok(rd) = std::fs::read_dir(&dir) { for e in rd.flatten() { let p = e.path(); let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
            match p.extension().and_then(|x| x.to_str()) {
                Some("kiln") if stem != pid.to_string() => { if !lock_held(&dir.join(format!("{stem}.lock"))) { found.push((mtime(&p), p)); } }
                Some("lock") if stem != pid.to_string() => { if !dir.join(format!("{stem}.kiln")).exists() && !lock_held(&p) { let _ = std::fs::remove_file(&p); } }
                _ => {}
            } } }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        (Some(Session { dir, own, lock_path, _lock: lock }), found.into_iter().map(|x| x.1).collect())
    }
    fn forget(&self, p: &Path) { let _ = std::fs::remove_file(p); if p.parent() == Some(self.dir.as_path()) { if let Some(stem) = p.file_stem() { let l = self.dir.join(format!("{}.lock", stem.to_string_lossy())); if l != self.lock_path { let _ = std::fs::remove_file(l); } } } }
}
fn legacy_owner(p: &Path, wall: &[String]) -> Option<&'static Module> {
    let keys: Vec<String> = project::read_zip(p).ok()?.into_keys().collect(); let has = |m: &Module| m.tabs.iter().any(|t| keys.iter().any(|k| k.starts_with(&format!("{t}/"))));
    wall.iter().filter_map(|w| suite::module(w)).chain(suite::MODULES.iter()).find(|m| suite::built(m.id) && has(m))
}
fn migrate_separate_programs(root: &Path, prefs: &mut Prefs) {
    let old = root.join("modules"); let Ok(rd) = std::fs::read_dir(&old) else { return };
    for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if let Some(m) = n.strip_prefix("kiln-").map(|x| x.trim_end_matches(".exe")).and_then(suite::module) { if !prefs.wall.iter().any(|w| w == m.id) { prefs.wall.push(m.id.to_string()); } } }
    for m in suite::MODULES { let p = Prefs::load(&root.join(m.id)); if !p.recent.is_empty() && !prefs.recent_by.contains_key(m.id) { prefs.recent_by.insert(m.id.to_string(), p.recent); } }
    let _ = std::fs::remove_dir_all(&old);
}
fn mtime(p: &Path) -> std::time::SystemTime { std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH) }
fn lock_held(p: &Path) -> bool { match std::fs::OpenOptions::new().write(true).open(p) { Ok(f) => matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)), Err(_) => false } }

struct Popped { m: &'static Module, crashed: Option<String>, dirty_shown: bool, dirty_at: Instant, last_focus: Option<egui::Id>, focus_by_key: bool, size: [f32; 2] }
fn pop_vid(id: &str) -> egui::ViewportId { egui::ViewportId::from_hash_of(("kiln_pop", id)) }
#[derive(Default)]
struct ModDoc { path: Option<PathBuf>, baseline: Option<u64>, baseline_frame: u64, cur: usize,  touched: bool, unsaved: bool }

#[path = "shell/projects_ui.rs"] mod projects_ui;
#[path = "shell/renumber.rs"] mod renumber;


fn drop_targets(ext: &str) -> &'static [&'static str] {
    match ext {
        e if crate::imgfmt::is_ext(e) => &["paint", "photo", "pixel", "ref", "notes", "mind", "cut"],
        "psd" | "psb" | "clip" => &["paint", "rig"],
        "wav" | "mp3" | "ogg" | "flac" | "m4a" => &["audio", "cut"],
        "mp4" | "mov" | "mkv" | "webm" | "avi" => &["cut"],
        "md" | "markdown" | "txt" => &["notes", "scribe", "mind"],
        "glb" | "gltf" | "fbx" | "vrm" | "obj" => &["model", "rig"],
        _ => &[],
    }
}
pub struct Shell {
    gpu: Gpu, rs: egui_wgpu::RenderState, tabs: Vec<Box<dyn Tab>>, cur: usize, shared: Shared, project_path: Option<PathBuf>,
    module: Option<&'static Module>, docs: HashMap<&'static str, ModDoc>, home: home::Home,
    open: Vec<&'static Module>, touched: bool,
    content_rect: Option<egui::Rect>, thumb_at: u64, thumb_last: Instant,
    fetching: HashMap<&'static str, mpsc::Receiver<Result<(), String>>>, fetch_tried: bool,
    auto_shot: Option<(PathBuf, u32)>, scenario_done: bool, last: Instant, frame: u64, asset_sig: HashMap<&'static str, String>, asset_rev: HashMap<&'static str, u64>,
    switching: Option<(Option<PathBuf>, u8)>,
    show_prefs: bool, about: Option<Vec<String>>, palette: Option<Palette>, data_dir: Option<PathBuf>, session: Option<Session>, prefs: Prefs, prefs_saved: Prefs, prefs_at: Instant, prefs_warned: bool, help: bool,
    autosave_at: Instant, autosave_job: Option<AutosaveJob>, baseline: Option<u64>, baseline_frame: u64, tab_fp: Vec<u64>, dirty_shown: bool, dirty_at: Instant, title: String,
    crashed: Option<(usize, String)>,
    popped: Vec<Popped>,
    quiet_save: bool, live_mtime: Option<std::time::SystemTime>, live_poll: Instant,
    inst_tabs: HashMap<&'static str, Vec<usize>>, inst_free: Vec<&'static Module>,
    sundo: HashMap<usize, ShellUndo>,
    saving_work: Option<(Act, Instant)>,
    unsavable: Vec<String>,
    dlg: Option<(Dlg, std::sync::mpsc::Receiver<Option<PathBuf>>)>, ws: crate::workspace::Workspace, ws_files: Option<(Instant, PathBuf, Vec<(std::time::SystemTime, PathBuf, &'static Module)>)>, projects_ui: projects_ui::ProjectUi, drop_choice: Option<PathBuf>, recover: Vec<PathBuf>, unsaved: Option<Act>, allow_close: bool, toasts: Vec<Toast>, last_focus: Option<egui::Id>, focus_by_key: bool, last_shown: Option<usize>,
    script: Option<Script>, input_frame: u64, shot_frame: u64, ready: bool,
}

macro_rules! cx { ($s:ident, $dt:expr) => { TabCtx { gpu: &$s.gpu, rs: &$s.rs, shared: &mut $s.shared, dt: $dt } }; }

fn tab_blurb(id: &str) -> &'static str { match id {
    "model" => "3D modelling: meshes, edit modes, UVs, bones, painting", "team" => "Your teammates", "photo" => "Edit pictures and screenshots", "texmix" => "Build your own textures from layers", "vector" => "SVG drawing", "wavedit" => "Edit sounds like in Audacity", "soundfx" => "Retro game sound maker", "particles" => "2D particle effects", "brushes" => "Brush maker for Clip Studio, Photoshop and Procreate", "ref" => "Reference pictures on a board", "tiles" => "2D tile maps", "pose" => "Posing stage with a mannequin", "rooms" => "Room backgrounds for visual novels", "foley" => "A library of short sounds", "playtest" => "Tester feedback and bugs", "uidesign" => "Game menus and HUDs, exported as Godot Control scenes", "scenes" => "Click-through scene viewers: menu, Rig characters, clips, dialogue, sounds", "level" => "Brush level editor: blocks, rooms, face textures, colliders, fog, lights",
    "world" => "3D world / terrain layout", "animate" => "Animate 3D models (keyframes on 3D bones). 2D characters are animated in Rig 2D",
    "rig2d" => "2D character rigging and animation (PSD / CLIP layers, bones, meshes, timeline), Moho / Spine style",
    "paint" => "Paint textures", "generate" => "Generate textures procedurally", "patterns" => "Tileable patterns", "shaders" => "Shaders and screen effects", "nodes" => "Animation node graphs",
    "scribe" => "Write documents in Markdown with a page header and footer", "present" => "Slides and a presenter view", "database" => "Tables with formulas, sorting and CSV",
    "board" => "Task board: cards, labels, due dates", "jams" => "Game jams: deadlines, themes, rules and your entries", "projects" => "Your projects: git status, commits, history, new projects", "engine" => "A game engine for 2D and 3D: scenes, scripts, play and export", "notes" => "Linked notes and a project wiki", "mind" => "Mind maps and idea boards", "pixel" => "Pixel art and sprite animation", "cut" => "Video editor for trailers and cutscenes",
    "dialogue" => "Branching dialogue", "font" => "Make a font: draw each character here, or print a template, fill it in and scan it. Exports .ttf", "studio" => "Record and clean up voice lines", "music" => "Tracker: compose music and sounds", "daw" => "Arrange audio tracks and mix", "library" => "Every asset made in Kiln, ready to export",
    _ => "" } }
fn nice_title(t: &str) -> String { match t { "DAW" => "DAW".into(), "RIG 2D" => "Rig 2D".into(), "ANIMATE" => "Animate".into(), _ => { let l = t.to_lowercase(); let mut c = l.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) } } }
#[derive(Default)] struct Palette { query: String, sel: usize }
#[derive(Clone, Copy)] enum Cmd { Tab(usize), Module(usize), Wall, New, Open, Save, SaveAs, Help, Engine(u8), Prefs, About, Here(usize), File(usize) }

impl Shell {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, tab: Option<String>, module: Option<String>, auto_shot: Option<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        let rs = cc.wgpu_render_state.clone().expect("wgpu backend");
        let gpu = Gpu { device: rs.device.clone(), queue: rs.queue.clone() };
        theme::apply(&cc.egui_ctx); crate::wallpaper::apply_look(&cc.egui_ctx);
        let eager = cfg!(test) || auto_shot.is_some() || crate::dev_env("KILN_INPUT").is_ok();
        let tabs: Vec<Box<dyn Tab>> = (0..n_tabs()).map(|i| if eager { make_tab(i, &gpu, &rs) } else { Box::new(Unbuilt(suite::tab_ids()[i])) as Box<dyn Tab> }).collect();
        let mut prefs = data_dir.as_deref().map(Prefs::load).unwrap_or_default();
        if let Some(d) = &data_dir { migrate_separate_programs(d, &mut prefs); }
        for list in [&mut prefs.wall, &mut prefs.open_tabs] { if let Some(k) = list.iter().position(|w| w == "build") { list.splice(k..=k, ["model".to_string(), "level".to_string()]); } }
        for list in [&mut prefs.wall, &mut prefs.open_tabs] { let mut seen = std::collections::HashSet::new(); for id in list.iter_mut() { if id == "foley" { *id = "audio".to_string(); } } list.retain(|id| seen.insert(id.clone())); }
        if let Some(r) = prefs.recent_by.remove("foley") { prefs.recent_by.entry("audio".into()).or_default().extend(r); }
        if let Some(r) = prefs.recent_by.remove("build") { prefs.recent_by.entry("level".into()).or_insert(r); } if let Some(l) = prefs.last_by.remove("build") { prefs.last_by.entry("level".into()).or_insert(l); }
        let cur = tab.clone().and_then(|t| tabs.iter().position(|x| x.id() == t)).unwrap_or(0);
        let script = match crate::dev_env("KILN_INPUT") { Ok(p) => match Script::load(&p) { Ok(s) => Some(s), Err(e) => { eprintln!("KILN_INPUT: {e}"); std::process::exit(3) } }, Err(_) => None };
        let shot_frame = crate::dev_env("KILN_INPUT_END_FRAME").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| script.as_ref().map_or(0, |s| s.end_frame + 6));
        let (session, recover) = match data_dir.as_deref() { Some(d) => Session::start(d), None => (None, vec![]) };
        let mut s = Self { gpu, rs, tabs, cur, shared: Shared::default(), project_path: None, module: None, docs: HashMap::new(), home: home::Home::default(), open: vec![], touched: false, content_rect: None, thumb_at: u64::MAX, thumb_last: Instant::now(), fetching: HashMap::new(), fetch_tried: false, auto_shot: auto_shot.map(|p| (p, 0)), scenario_done: false, last: Instant::now(), frame: 0, asset_sig: HashMap::new(), asset_rev: HashMap::new(),
            prefs_saved: { crate::unity::set_engine(prefs.engine); if prefs.ui_scale > 0.1 { cc.egui_ctx.set_zoom_factor(prefs.ui_scale); } prefs.clone() }, prefs, prefs_at: Instant::now(), prefs_warned: false, help: false, autosave_at: Instant::now(), autosave_job: None, baseline: None, baseline_frame: 0, tab_fp: vec![0; n_tabs()],
            saving_work: None, unsavable: vec![], dirty_shown: false, dirty_at: Instant::now(), title: String::new(), recover, unsaved: None, allow_close: false, toasts: vec![], last_focus: None, focus_by_key: false, last_shown: None,
            show_prefs: false, about: None, palette: None, script, input_frame: 0, shot_frame, ready: false, ws: data_dir.as_deref().map(crate::workspace::Workspace::load).unwrap_or_default(), data_dir, session, dlg: None, projects_ui: Default::default(), ws_files: None, drop_choice: None, crashed: None, popped: vec![], switching: None, quiet_save: false, live_mtime: None, live_poll: Instant::now(), inst_tabs: HashMap::new(), inst_free: vec![], sundo: HashMap::new() };
        crate::tabs::fd::init(&cc.egui_ctx); crate::update::cleanup(); if s.data_dir.is_some() && !crate::update::is_dev_build() { crate::update::check(&cc.egui_ctx); }
        s.open = s.prefs.open_tabs.iter().filter_map(|t| suite::module(t)).filter(|m| suite::built(m.id)).collect();
        let start = module.as_deref().and_then(suite::module).or_else(|| tab.as_deref().and_then(|t| suite::MODULES.iter().find(|m| m.tabs.contains(&t)))).or_else(|| crate::dev_env("KILN_MODULE").ok().and_then(|m| suite::module(&m)));
        if let Some(m) = start { s.switch_to(Some(m)); if let Some(i) = tab.and_then(|t| s.tabs.iter().position(|x| x.id() == t)) { s.cur = i; } }
        if let Some(p) = open { s.open_file(p, &cc.egui_ctx); }
        for id in s.prefs.popped.clone() { if let Some(m) = s.open.iter().copied().find(|m| m.id == id) { s.pop_out(m, &cc.egui_ctx); } }
        s
    }

    fn publish_assets(&mut self) {
        for i in 0..self.tabs.len() { let tab = &self.tabs[i]; let id = self.tabs[i].id(); let rev = tab.revision();
        if rev.is_some_and(|r| self.asset_rev.get(id) == Some(&r)) { continue; }
        let Ok(list) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.assets())) else { continue };
        let sig = list.iter().map(|a| format!("{}|{}|{:?}", a.name, a.detail, a.kind as u8)).collect::<Vec<_>>().join(";");
        let changed = rev.is_some_and(|r| self.asset_rev.get(id) != Some(&r)) && (!list.is_empty() || self.asset_sig.contains_key(id));
        if let Some(r) = rev { self.asset_rev.insert(id, r); }
        if changed || self.asset_sig.get(id).map_or(!list.is_empty(), |s| *s != sig) { self.asset_sig.insert(id, sig); library::provide(id, list); } }
    }
    /// Every Kiln document (any module) inside a collection folder, newest first.
    fn shelf_docs(&self, folder: &std::path::Path) -> Vec<(std::time::SystemTime, PathBuf, &'static Module)> {
        fn walk(d: &std::path::Path, out: &mut Vec<PathBuf>, depth: u8) { if depth > 5 || out.len() > 400 { return; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); let n = e.file_name().to_string_lossy().to_string(); if n.starts_with('.') || n == "builds" { continue; } if p.is_dir() { walk(&p, out, depth + 1); } else { out.push(p); } } }
        let mut files = vec![]; walk(folder, &mut files, 0);
        let mut docs: Vec<(std::time::SystemTime, PathBuf, &'static Module)> = files.into_iter().filter_map(|p| { let ext = p.extension()?.to_str()?.to_ascii_lowercase(); let m = suite::MODULES.iter().find(|m| m.ext == ext && suite::built(m.id))?; Some((mtime(&p), p, m)) }).collect();
        docs.sort_by(|a, b| b.0.cmp(&a.0)); docs.truncate(60); docs
    }
    fn tabs_of(&self, m: &Module) -> Vec<usize> { if let Some(v) = self.inst_tabs.get(m.id) { return v.clone(); } m.tabs.iter().filter_map(|t| self.tabs.iter().position(|x| x.id() == *t)).collect() }
    fn new_instance(&mut self, m: &'static Module) {
        let base = suite::module(suite::base_id(m.id)).unwrap_or(m);
        let inst = match self.inst_free.pop() { Some(i) if suite::base_id(i.id) == base.id => i, other => { if let Some(o) = other { self.inst_free.push(o); }
            let n = (2..).find(|k| suite::module(&format!("{}:{k}", base.id)).is_none()).unwrap_or(2);
            let id: &'static str = Box::leak(format!("{}:{n}", base.id).into_boxed_str()); let title: &'static str = Box::leak(format!("{} {n}", base.title).into_boxed_str());
            let inst: &'static Module = Box::leak(Box::new(Module { id, title, group: base.group, tagline: base.tagline, blurb: base.blurb, tabs: base.tabs, ext: base.ext }));
            suite::register_instance(inst);
            let idx: Vec<usize> = base.tabs.iter().map(|t| { self.tabs.push(make_tab_id(t, &self.gpu, &self.rs)); self.tab_fp.push(0); self.tabs.len() - 1 }).collect();
            self.inst_tabs.insert(id, idx); inst } };
        let at = self.open.iter().rposition(|o| suite::base_id(o.id) == base.id).map_or(self.open.len(), |k| k + 1); if !self.open.iter().any(|o| o.id == inst.id) { self.open.insert(at, inst); }
        self.switch_to(Some(inst));
    }
    fn scope(&self) -> Vec<usize> { self.module.map(|m| self.tabs_of(m)).unwrap_or_default() }
    fn fresh_tab(&self, i: usize) -> Box<dyn Tab> { make_tab_id(self.tabs[i].id(), &self.gpu, &self.rs) }
    fn ensure_built(&mut self, m: &Module) { for i in self.tabs_of(m) { if self.tabs[i].placeholder() { self.tabs[i] = self.fresh_tab(i); } } }
    fn switch_to(&mut self, m: Option<&'static Module>) {
        if self.module.map(|x| x.id) == m.map(|x| x.id) { return; }
        if let Some(old) = self.module { let unsaved = self.dirty(true); self.docs.insert(old.id, ModDoc { path: self.project_path.take(), baseline: self.baseline, baseline_frame: self.baseline_frame, cur: self.cur, touched: self.touched, unsaved }); }
        self.module = m; suite::set_current(m); self.crashed = None; self.palette = None; self.dirty_shown = false;
        let Some(m) = m else { self.project_path = None; self.baseline = None; self.baseline_frame = u64::MAX; return };
        if !suite::is_instance(m.id) && !self.prefs.wall.iter().any(|w| w == m.id) { self.prefs.wall.push(m.id.to_string()); }
        if !self.open.iter().any(|o| o.id == m.id) { self.open.push(m); }
        self.ensure_built(m);
        match self.docs.remove(m.id) {
            Some(d) => { self.project_path = d.path; self.baseline = d.baseline; self.baseline_frame = d.baseline_frame; self.cur = d.cur; self.touched = d.touched; }
            None => { self.project_path = None; self.cur = self.tabs_of(m).first().copied().unwrap_or(0); self.mark_clean_soon();
                if let Some(p) = self.file_to_resume(m).filter(|_| self.data_dir.is_some()) { self.open_project(&p, false); } }
        }
    }
    fn stash(&mut self) -> ModDoc { let unsaved = self.dirty_shown; ModDoc { path: self.project_path.take(), baseline: self.baseline, baseline_frame: self.baseline_frame, cur: self.cur, touched: self.touched, unsaved } }
    fn unstash(&mut self, d: ModDoc) { self.project_path = d.path; self.baseline = d.baseline; self.baseline_frame = d.baseline_frame; self.cur = d.cur; self.touched = d.touched; }
    fn with_module<R>(&mut self, m: &'static Module, f: impl FnOnce(&mut Self) -> R) -> R {
        if self.module.is_some_and(|x| x.id == m.id) { return f(self); }
        let (back, thumb) = (self.module, self.thumb_at); let mine = self.stash();
        let wall = match back { Some(b) => { self.docs.insert(b.id, mine); None } None => Some(mine) };
        let d = self.docs.remove(m.id).unwrap_or_else(|| ModDoc { cur: self.tabs_of(m).first().copied().unwrap_or(0), baseline_frame: self.frame + 30, ..Default::default() });
        self.unstash(d); self.module = Some(m); suite::set_current(Some(m));
        let r = f(self);
        let d = self.stash(); self.docs.insert(m.id, d);
        self.module = back; suite::set_current(back); self.thumb_at = thumb;
        let d = match (back, wall) { (Some(b), _) => self.docs.remove(b.id).unwrap_or_default(), (None, w) => w.unwrap_or_default() }; self.unstash(d);
        r
    }
    fn is_popped(&self, id: &str) -> bool { self.popped.iter().any(|p| p.m.id == id) }
    fn pop_out(&mut self, m: &'static Module, ctx: &egui::Context) {
        if self.is_popped(m.id) { ctx.send_viewport_cmd_to(pop_vid(m.id), egui::ViewportCommand::Focus); return; }
        if !self.open.iter().any(|o| o.id == m.id) || m.tabs.is_empty() { return; }
        if !self.docs.contains_key(m.id) && self.module.map(|x| x.id) != Some(m.id) { let back = self.module; self.switch_to(Some(m)); self.switch_to(back); }
        self.ensure_built(m);
        let size = self.prefs.popped_size.get(m.id).copied().filter(|s| s[0] >= 320.0 && s[1] >= 240.0).unwrap_or([1200.0, 800.0]);
        self.popped.push(Popped { m, crashed: None, dirty_shown: false, dirty_at: Instant::now(), last_focus: None, focus_by_key: false, size });
        if self.module.is_some_and(|x| x.id == m.id) {
            let k = self.open.iter().position(|o| o.id == m.id).unwrap_or(0);
            let next = self.open.iter().enumerate().filter(|(_, o)| !self.is_popped(o.id)).min_by_key(|(i, _)| i.abs_diff(k)).map(|(_, o)| *o);
            self.switch_to(next);
        }
    }
    fn dock(&mut self, id: &str, show: bool) {
        self.popped.retain(|p| p.m.id != id);
        if show && self.unsaved.is_none() { if let Some(m) = suite::module(id) { self.switch_to(Some(m)); } }
    }
    fn live_board(&mut self, ctx: &egui::Context) {
        if !self.module.is_some_and(|m| m.id == "board") || self.unsaved.is_some() || !self.recover.is_empty() { return; }
        let Some(path) = self.project_path.clone() else { return };
        if path.extension().and_then(|e| e.to_str()) != Some("kboard") { return; }
        let every = Duration::from_millis(700); ctx.request_repaint_after(every);
        if self.live_poll.elapsed() < every { return; } self.live_poll = Instant::now();
        let stat = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let now = stat(&path);
        let Some(known) = self.live_mtime else { self.live_mtime = now; return };
        let outside = now.is_some() && now != Some(known);
        if self.dirty(false) { self.quiet_save = true; self.save_to(path.clone()); self.quiet_save = false; self.live_mtime = stat(&path); }
        else if outside { self.quiet_save = true; self.open_project(&path, true); self.quiet_save = false; self.live_mtime = stat(&path); }
    }
    fn open_file(&mut self, p: PathBuf, ctx: &egui::Context) {
        if !suite::is_project(&p) { self.open_path(p); return; }
        let target = suite::module_for(&p).map(|m| match self.module { Some(c) if suite::base_id(c.id) == m.id => c, _ => m }).or(self.module).or_else(|| legacy_owner(&p, &self.prefs.wall));
        match target { Some(m) => { self.switch_to(Some(m)); self.request(Act::Open(p), ctx); } None => notify(Level::Warn, format!("Nothing in {} belongs to a module Kiln knows", p.display())) }
    }
    fn fetch_module(&mut self, m: &'static Module, ctx: &egui::Context) {
        if suite::built(m.id) || !crate::plugins::separate(m.id) || self.fetching.contains_key(m.id) { return; }
        let Some(d) = self.data_dir.clone() else { notify(Level::Warn, format!("Kiln {} is not part of this build", m.title)); return };
        self.fetching.insert(m.id, crate::plugins::fetch(m.id, d, ctx.clone()));
    }
    fn poll_fetches(&mut self, ctx: &egui::Context) {
        if !self.fetch_tried { self.fetch_tried = true; let want: Vec<&'static Module> = self.prefs.wall.iter().filter_map(|w| suite::module(w)).filter(|m| crate::plugins::separate(m.id) && !suite::built(m.id)).collect(); for m in want { self.fetch_module(m, ctx); } }
        let done: Vec<(&'static str, Result<(), String>)> = self.fetching.iter().filter_map(|(id, rx)| rx.try_recv().ok().map(|r| (*id, r))).collect();
        for (id, r) in done { self.fetching.remove(id); let t = suite::module(id).map_or(id, |m| m.title);
            match r { Ok(()) => { if !self.prefs.wall.iter().any(|w| w == id) { self.prefs.wall.push(id.to_string()); } notify(Level::Success, format!("Kiln {t} is downloaded and on your wall")); }
                Err(e) => notify(Level::Warn, format!("Kiln {t} could not be downloaded: {e}")) } }
        if !self.fetching.is_empty() { ctx.request_repaint_after(Duration::from_millis(250)); }
    }
    fn capture_thumb(&mut self, ctx: &egui::Context) {
        let (Some(file), Some(rect), Some(dir)) = (self.project_path.clone(), self.content_rect, self.data_dir.as_ref().map(|d| d.join("thumbs"))) else { return };
        self.thumb_last = Instant::now(); let ppp = ctx.pixels_per_point(); let out = home::thumb_path(&dir, &file);
        ctx.request_screenshot(move |img| { std::thread::spawn(move || {
            let part = img.region(&rect, Some(ppp)); let (w, h) = (part.size[0] as u32, part.size[1] as u32); if w < 8 || h < 8 { return; }
            let px: Vec<u8> = part.pixels.iter().flat_map(|c| c.to_array()).collect(); let Some(full) = image::RgbaImage::from_raw(w, h, px) else { return };
            let small = image::imageops::resize(&full, 360, (360 * h / w).max(1), image::imageops::FilterType::Triangle);
            if let Ok(b) = project::png(small.width(), small.height(), small.as_raw(), image::ExtendedColorType::Rgba8) { let _ = std::fs::create_dir_all(&dir); let _ = project::write_bytes_atomic(&out, &b); }
        }); });
    }
    fn dirty_modules(&mut self) -> Vec<&'static Module> {
        let mut out = vec![]; if self.data_dir.is_none() { return out; }
        if let Some(m) = self.module { if self.dirty(true) { out.push(m); } }
        let ids: Vec<&'static str> = self.docs.keys().copied().collect();
        for id in ids { if self.module_dirty(id) { if let Some(m) = suite::module(id) { out.push(m); } } }
        out
    }

    fn collect_entries(&mut self) -> (Vec<(String, Vec<u8>)>, PendingPng) { let scope = self.scope(); self.collect_for(&scope) }
    fn collect_for(&mut self, scope: &[usize]) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        self.unsavable.clear();
        let mut entries: Vec<(String, Vec<u8>)> = vec![];
        for &i in scope { let mut cx = cx!(self, 0.0); let id = self.tabs[i].id(); let tab = &mut self.tabs[i];
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.save_entries(&mut cx))) { Ok(list) => for (n, b) in list { entries.push((format!("{id}/{n}"), b)); }, Err(_) => self.unsavable.push(tab.title().to_string()) } }
        let meta: Vec<serde_json::Value> = self.shared.textures.iter().map(|t| serde_json::json!({"id": t.id, "name": t.name, "w": t.w, "h": t.h})).collect();
        entries.push(("shared.json".into(), serde_json::to_vec(&serde_json::json!({"textures": meta, "next_id": self.shared.next_id})).unwrap_or_default()));
        entries.extend(crate::sfx::bank().save_entries());
        (entries, self.shared.textures.iter().map(|t| (t.id, t.w, t.h, t.rgba.clone())).collect())
    }
    fn current_fp(&mut self, full: bool) -> u64 { let scope = self.scope(); self.fp_of(&scope, full) }
    fn fp_of(&mut self, scope: &[usize], full: bool) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for &i in scope {
            if let Some(r) = self.tabs[i].revision() { self.tab_fp[i] = mix64(1, r); }
            else if full { let mut cx = cx!(self, 0.0); let e = self.tabs[i].save_entries(&mut cx); self.tab_fp[i] = canon_fingerprint(&e); }
            h = mix64(h, self.tab_fp[i]);
        }
        h
    }
    fn tab_work(&self, m: &'static Module) -> bool { self.tabs_of(m).iter().any(|i| self.tabs[*i].unsaved_work()) }
    fn finish_saving_work(&mut self, ctx: &egui::Context) {
        let Some((act, since)) = self.saving_work.clone() else { return };
        let left = suite::MODULES.iter().filter(|m| match act { Act::CloseTab(id) => m.id == id, Act::Close | Act::Recover(_) | Act::Project(_) => true, _ => self.module.is_some_and(|c| c.id == m.id) }).any(|m| self.tab_work(m));
        if !left { self.saving_work = None; if !matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) || self.dirty_modules().is_empty() { self.perform(act, ctx); } }
        else if since.elapsed().as_secs() >= 10 { self.saving_work = None; notify(Level::Error, "Could not save everything, so nothing was closed"); }
        else { ctx.request_repaint_after(std::time::Duration::from_millis(100)); }
    }
    fn dirty(&mut self, full: bool) -> bool { if self.data_dir.is_some() && self.module.is_some_and(|m| self.tab_work(m)) { return true; } if self.data_dir.is_none() || !self.touched || self.module.is_none() { return false; } let Some(b) = self.baseline else { return false }; self.current_fp(full) != b }
    fn mark_clean_soon(&mut self) { self.baseline = None; self.baseline_frame = self.frame + 30; self.touched = false; }
    fn module_dirty(&mut self, id: &str) -> bool {
        if self.module.is_some_and(|m| m.id == id) { return self.dirty(true); } if self.data_dir.is_none() { return false; }
        if suite::module(id).is_some_and(|m| self.tab_work(m)) { return true; }
        let Some(m) = suite::module(id) else { return false }; let Some(b) = self.docs.get(id).filter(|d| d.touched).and_then(|d| d.baseline) else { return false };
        let idx = self.tabs_of(m); self.fp_of(&idx, true) != b
    }
    fn remove_own_autosave(&self) { if let Some(s) = &self.session { let _ = std::fs::remove_file(&s.own); } }
    fn autosave(&mut self) { self.autosave_now(false); }
    fn autosave_now(&mut self, force: bool) {
        let Some(path) = self.session.as_ref().map(|s| s.own.clone()) else { return };
        if force { self.poll_autosave(true); }
        if self.autosave_job.is_some() || (!force && self.dirty_modules().is_empty()) { return; }
        let (mut entries, texs) = self.autosave_entries(); if !self.unsavable.is_empty() { notify(Level::Error, format!("Autosave skipped: {} hit an internal error. The last autosave is kept", self.unsavable.join(", "))); return; } let (tx, rx) = mpsc::channel();
        let handle = std::thread::Builder::new().name("kiln-autosave".into()).spawn(move || { entries.extend(encode_shared(texs)); let _ = tx.send(project::write_zip(&path, &entries).map_err(|e| e.to_string())); }).ok();
        if handle.is_none() { notify(Level::Error, "Autosave failed: could not start the worker thread"); return; }
        self.autosave_job = Some(AutosaveJob { rx, handle });
    }
    fn autosave_entries(&mut self) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        let mut copies: Vec<(&'static str, Vec<usize>)> = self.inst_tabs.iter().filter(|(id, _)| self.open.iter().any(|m| m.id == **id)).map(|(id, idx)| (*id, idx.clone())).collect();
        copies.sort_by_key(|c| c.0);
        let (mut extra, mut failed): (Vec<(String, Vec<u8>)>, Vec<String>) = (vec![], vec![]);
        for (id, idx) in copies {
            let prefixes: Vec<String> = idx.iter().map(|i| format!("{}/", self.tabs[*i].id())).collect();
            let (more, _) = self.collect_for(&idx); failed.append(&mut self.unsavable);
            extra.extend(more.into_iter().filter(|(name, _)| prefixes.iter().any(|p| name.starts_with(p.as_str()))).map(|(name, bytes)| (format!("copy/{id}/{name}"), bytes)));
        }
        let main: Vec<usize> = (0..n_tabs()).filter(|i| !self.tabs[*i].placeholder()).collect();
        let (mut entries, textures) = self.collect_for(&main); self.unsavable.append(&mut failed);
        entries.append(&mut extra); entries.push((AUTOSAVE_PROJECT.into(), self.autosave_project()));
        (entries, textures)
    }
    fn recover_copies(&mut self, all: &HashMap<String, Vec<u8>>) {
        let mut copies: std::collections::BTreeMap<&str, HashMap<String, Vec<u8>>> = Default::default();
        for (name, bytes) in all { if let Some((id, rest)) = name.strip_prefix("copy/").and_then(|n| n.split_once('/')) { copies.entry(id).or_default().insert(rest.to_string(), bytes.clone()); } }
        for (id, mine) in copies {
            let Some(base) = suite::module(suite::base_id(id)).filter(|m| suite::built(m.id)) else { continue };
            self.new_instance(base);
            let Some(copy) = self.module else { continue };
            let idx = self.tabs_of(copy); self.reset_tabs(&idx); self.load_tabs(&idx, &mine);
            self.switch_to(None);
            self.docs.insert(copy.id, ModDoc { path: None, baseline: Some(0), baseline_frame: u64::MAX, cur: idx.first().copied().unwrap_or(0), touched: true, unsaved: true });
        }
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

    fn request(&mut self, a: Act, ctx: &egui::Context) {
        if self.unsaved.is_some() { return; }
        let dirty = match a { Act::Close | Act::Recover(_) | Act::Project(_) => !self.dirty_modules().is_empty(), Act::CloseTab(id) => self.module_dirty(id), _ => self.dirty(true) };
        if dirty { self.unsaved = Some(a); } else { self.perform(a, ctx); }
    }
    fn perform(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::New => { self.poll_autosave(true); self.reset_scope(); self.project_path = None; if let Some(m) = self.module { self.forget_last_file(m.id); } self.mark_clean_soon(); }
            Act::Example => { self.open_example(); }
            Act::Open(p) => { self.poll_autosave(true); if self.open_project(&p, true) { self.remove_own_autosave(); } }
            Act::Recover(p) => {
                self.poll_autosave(true);
                if self.recover_all(&p, ctx) {
                    if let Some(s) = &self.session { if std::fs::rename(&p, &s.own).is_err() { let _ = std::fs::copy(&p, &s.own); } s.forget(&p); }
                    notify(Level::Success, "Recovered unsaved work. Each module it touched shows Unsaved until you save it");
                }
            }
            Act::Close => { self.allow_close = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            Act::Project(to) => { if cfg!(test) { self.switch_project(to, ctx); } else { self.switching = Some((to, 0)); ctx.request_repaint(); } }
            Act::CloseTab(id) => {
                crate::wallpaper::module_closed(id);
                let k = self.open.iter().position(|o| o.id == id);
                if self.module.is_some_and(|m| m.id == id) { let next = k.and_then(|k| if k > 0 { self.open.get(k - 1) } else { self.open.get(k + 1) }).copied(); self.switch_to(next); }
                self.open.retain(|o| o.id != id); self.docs.remove(id); self.popped.retain(|p| p.m.id != id);
                if let Some(m) = suite::module(id) { let idx = self.tabs_of(m); self.reset_tabs(&idx); if suite::is_instance(id) && !self.inst_free.iter().any(|x| x.id == id) { self.inst_free.push(m); } }
            }
        }
    }
    fn example_ids(&self) -> Vec<&'static str> {
        match &self.data_dir { Some(d) => crate::examples::present_cached(&crate::examples::dir(d)), None => crate::examples::ALL.iter().map(|e| e.0).collect() }
    }
    fn open_example(&mut self) {
        let Some(m) = self.module else { return };
        self.poll_autosave(true);
        let file = self.data_dir.as_ref().and_then(|d| crate::examples::file_in(&crate::examples::dir(d), m.id));
        match file {
            Some(file) => {
                let recent = self.prefs.recent_by.get(m.id).cloned();
                self.quiet_save = true; let opened = self.open_project(&file, true); self.quiet_save = false;
                if !opened { return; }
                match recent { Some(r) => { self.prefs.recent_by.insert(m.id.to_string(), r); } None => { self.prefs.recent_by.remove(m.id); } }
                self.forget_last_file(m.id);
                self.thumb_at = u64::MAX;
            }
            None => { self.reset_scope(); self.forget_last_file(m.id); let i = self.cur; let mut cx = cx!(self, 0.0); self.tabs[i].load_example(&mut cx); }
        }
        self.project_path = None; self.mark_clean_soon(); notify(Level::Info, "This is an example: change anything you like, and save it only if you want to keep it");
    }
    fn examples_window(&mut self, ctx: &egui::Context) {
        let Some(data) = self.data_dir.clone() else { return };
        if self.prefs.examples_asked || self.unsaved.is_some() || !self.recover.is_empty() || self.script.is_some() || self.auto_shot.is_some() { return; }
        let dir = crate::examples::dir(&data); let mut choice = None;
        egui::Modal::new(egui::Id::unique("kiln_first_examples")).show(ctx, |ui| { theme::window_heat(ui);
            ui.set_max_width(440.0); ui.heading("Include example files?");
            ui.add(egui::Label::new(format!("Kiln can put one small example for each module that saves its own files in {}. They take about {:.1} MB.", dir.display(), crate::examples::total_bytes() as f32 / 1e6)).wrap());
            ui.add(egui::Label::new(egui::RichText::new("Open one from a module menu. Erase or restore them in Settings, Storage.").color(theme::BONE2)).wrap());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(egui::RichText::new("Include the examples").strong()).clicked() { choice = Some(true); }
                if ui.button("No thanks").clicked() { choice = Some(false); }
            });
        });
        match choice {
            Some(true) => { self.prefs.examples_asked = true; if let Err(e) = crate::examples::write_all(&dir) { notify(Level::Error, e); } }
            Some(false) => { self.prefs.examples_asked = true; }
            None => {}
        }
    }
    fn switching_screen(&mut self, ctx: &egui::Context) {
        let Some((to, shown)) = self.switching.clone() else { return };
        let name = to.as_ref().and_then(|f| self.ws.projects.iter().find(|p| &p.folder == f)).map(|p| p.about.name.clone());
        let title = name.map_or_else(|| "Leaving the project…".to_string(), |n| format!("Opening {n}…"));
        egui::Area::new(egui::Id::new("kiln_switching")).order(egui::Order::Foreground).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.allocate_rect(screen, egui::Sense::click_and_drag());
            ui.painter().rect_filled(screen, 0.0, theme::INK0);
            crate::loader::paint(ui, screen, &title, "Putting its tools back where you left them");
        });
        if shown < 2 { self.switching = Some((to, shown + 1)); ctx.request_repaint(); } else { self.switching = None; self.switch_project(to, ctx); }
    }
    fn reset_scope(&mut self) { let scope = self.scope(); self.reset_tabs(&scope); }
    fn reset_tabs(&mut self, scope: &[usize]) {
        for &i in scope { let mut cx = cx!(self, 0.0); if !self.tabs[i].reset(&mut cx) { self.tabs[i] = self.fresh_tab(i); } }
        self.shared.sync_events();
    }
    fn recover_all(&mut self, p: &Path, ctx: &egui::Context) -> bool {
        let all = match project::read_zip(p) { Ok(a) => a, Err(e) => { notify(Level::Error, format!("Could not read the autosave: {e}")); return false; } };
        if let Some(folder) = self.autosaved_in(&all).filter(|folder| *folder != self.ws.current) { self.enter_project(folder, ctx); self.save_workspace(); }
        let back = self.module; self.switch_to(None);
        let owners: Vec<&'static Module> = suite::MODULES.iter().filter(|m| suite::built(m.id) && m.tabs.iter().any(|t| all.keys().any(|k| k.starts_with(&format!("{t}/"))))).collect();
        self.shared.reset(); crate::sfx::bank().reset(); crate::sfx::bank().load_entries(&all); self.load_shared(&all, true);
        for m in &owners { self.ensure_built(m); let idx = self.tabs_of(m); self.reset_tabs(&idx); self.load_tabs(&idx, &all);
            if !suite::is_instance(m.id) && !self.prefs.wall.iter().any(|w| w == m.id) { self.prefs.wall.push(m.id.to_string()); } if !self.open.iter().any(|o| o.id == m.id) { self.open.push(m); }
            self.docs.insert(m.id, ModDoc { path: None, baseline: Some(0), baseline_frame: u64::MAX, cur: idx.first().copied().unwrap_or(0), touched: true, unsaved: true }); }
        self.switch_to(None); self.recover_copies(&all);
        self.switch_to(back); true
    }

    fn drop_file(&mut self, p: PathBuf, ctx: &egui::Context) {
        if suite::is_project(&p) { return self.open_file(p, ctx); }
        if self.module.is_some() {
            let i = self.cur; if self.tabs[i].takes_drop(&p) { return; }
            let taken = { let mut cx = cx!(self, 0.0); self.tabs[i].open_path_active(&p, &mut cx) }; if taken { return; }
            for k in self.scope() { if k == i { continue; } let mut cx = cx!(self, 0.0); if self.tabs[k].open_path(&p, &mut cx) { self.cur = k; return; } }
        }
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        let here = self.module.map(|m| m.id);
        if drop_targets(&ext).iter().any(|id| Some(*id) != here && suite::module(id).is_some_and(|m| suite::built(m.id))) { self.drop_choice = Some(p); } else { self.open_file(p, ctx); }
    }
    fn drop_popped(&mut self, m: &'static Module, p: PathBuf) {
        let i = self.cur; if self.tabs[i].takes_drop(&p) { return; }
        if { let mut cx = cx!(self, 0.0); self.tabs[i].open_path_active(&p, &mut cx) } { return; }
        for k in self.scope() { if k == i { continue; } let mut cx = cx!(self, 0.0); if self.tabs[k].open_path(&p, &mut cx) { self.cur = k; return; } }
        notify(Level::Warn, format!("{} can't use that file. Drop it on the main window to pick another module", m.title));
    }
    fn drop_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.drop_choice.clone() else { return };
        let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        let (mut picked, mut close) = (None, false);
        let m = egui::Modal::new(egui::Id::new("drop_choice")).show(ctx, |ui| { ui.set_width(360.0);
            ui.heading("Open it where?"); ui.add(egui::Label::new(egui::RichText::new(path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string())).color(theme::BONE2)).truncate()); ui.add_space(8.0);
            for id in drop_targets(&ext) { let Some(module) = suite::module(id).filter(|m| suite::built(m.id)) else { continue }; if Some(module.id) == self.module.map(|m| m.id) { continue; }
                if ui.add(egui::Button::new(format!("{}  ·  {}", module.title, module.tagline)).min_size(egui::vec2(ui.available_width(), 30.0))).clicked() { picked = Some(module); } }
            ui.add_space(6.0); if ui.button("Cancel").clicked() { close = true; } });
        if let Some(module) = picked {
            self.drop_choice = None; self.switch_to(Some(module)); self.ensure_built(module);
            for i in self.tabs_of(module) { let mut cx = cx!(self, 0.0); if self.tabs[i].open_path_active(&path, &mut cx) { self.cur = i; return; } }
            notify(Level::Warn, format!("{} could not open that file", module.title));
        } else if close || m.should_close() { self.drop_choice = None; }
    }

    pub fn open_path(&mut self, p: PathBuf) {
        if self.module.is_some() {
            { let i = self.cur; let mut cx = cx!(self, 0.0); if self.tabs[i].open_path_active(&p, &mut cx) { return; } }
            let order: Vec<usize> = self.scope().into_iter().filter(|i| *i != self.cur).collect();
            for i in order { let mut cx = cx!(self, 0.0); if self.tabs[i].open_path(&p, &mut cx) { self.cur = i; return; } }
        }
        let mut order: Vec<&'static Module> = self.prefs.wall.iter().filter_map(|w| suite::module(w)).collect();
        for m in suite::MODULES.iter().filter(|m| suite::built(m.id)) { if !order.iter().any(|o| o.id == m.id) { order.push(m); } }
        for m in order { if Some(m.id) == self.module.map(|x| x.id) { continue; } let built = self.tabs_of(m).iter().all(|i| !self.tabs[*i].placeholder()); if !built { self.ensure_built(m); }
            for i in self.tabs_of(m) { let mut cx = cx!(self, 0.0); if self.tabs[i].open_path(&p, &mut cx) { self.switch_to(Some(m)); self.cur = i; return; } } }
        notify(Level::Warn, format!("No workspace can open {}", p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string())));
    }
    fn dialog_dir(&self) -> Option<PathBuf> {
        let inside = self.ws.active().map(|p| p.folder.clone());
        if let Some(beside) = self.project_path.as_ref().and_then(|p| p.parent()).filter(|d| d.is_dir() && inside.as_ref().is_none_or(|f| d.starts_with(f))) { return Some(beside.to_path_buf()); }
        let dir = self.ws.save_dir(self.module.map_or("Files", |m| m.title));
        if self.data_dir.is_some() { let _ = std::fs::create_dir_all(&dir); }
        dir.is_dir().then_some(dir)
    }
    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.dlg.is_some() { return; } let start = self.dialog_dir();
        let rx = crate::tabs::dialog_thread(ctx, move || {
            let all = [crate::suite::ext(), "kiln", "md", "csv", "clip", "psd", "psb", "png", "jpg", "jpeg", "webp", "gif", "bmp", "tga", "tif", "tiff", "ico", "pnm", "ppm", "pgm", "glb", "gltf", "vrm", "fbx", "json", "kdlg", "gdshader", "mid", "midi", "sf2", "wav", "ogg", "mp3", "flac"];
            let mine = [crate::suite::ext(), "kiln"]; let mut d = crate::tabs::fd::Dialog::new().add_filter(format!("{} file", crate::suite::window_title()), &mine[..if mine[0] == "kiln" { 1 } else { 2 }]).add_filter("All supported", &all).add_filter("Layered images (.clip .psd .psb)", &["clip", "psd", "psb"]).add_filter("Images", &crate::imgfmt::EXTS)
                .add_filter("3D models and rigs (.glb .gltf .vrm .fbx)", &["glb", "gltf", "vrm", "fbx"]).add_filter("Audio, MIDI, SoundFonts, songs (.kmus.json)", &["wav", "ogg", "mp3", "flac", "mid", "midi", "sf2", "json"]).add_filter("Dialogue (.kdlg)", &["kdlg", "json"])
                .add_filter("Godot shaders", &["gdshader"]);
            if let Some(dir) = start { d = d.set_directory(dir); } d.pick_file() });
        self.dlg = Some((Dlg::Open, rx));
    }
    fn begin_save_dialog(&mut self, ctx: &egui::Context, after: Option<Act>) {
        if self.dlg.is_some() { return; } let start = self.dialog_dir();
        let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or(format!("untitled.{}", crate::suite::ext()), |n| n.to_string_lossy().to_string());
        let rx = crate::tabs::dialog_thread(ctx, move || { let mut d = crate::tabs::fd::Dialog::new().add_filter(format!("{} file", crate::suite::window_title()), &[crate::suite::ext()]).set_file_name(name); if let Some(dir) = start { d = d.set_directory(dir); } d.save_file() });
        self.dlg = Some((Dlg::SaveAs(after, self.module), rx));
    }
    fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some((_, rx)) = &self.dlg else { return };
        let res = match rx.try_recv() { Ok(r) => r, Err(std::sync::mpsc::TryRecvError::Empty) => { ctx.request_repaint_after(std::time::Duration::from_millis(120)); return } Err(_) => None };
        let Some((kind, _)) = self.dlg.take() else { return };
        let Some(p) = res else { return };
        match kind {
            Dlg::Open => self.open_file(p, ctx),
            Dlg::SaveAs(after, target) => { let p = if crate::suite::is_project(&p) { p } else { p.with_extension(crate::suite::ext()) };
                let ok = match target { Some(m) => self.with_module(m, |s| s.save_to(p)), None => self.save_to(p) };
                if ok { match after { Some(a @ (Act::Close | Act::Recover(_) | Act::Project(_))) => self.request(a, ctx), Some(a) => self.perform(a, ctx), None => {} } } }
        }
    }
    fn save_project(&mut self, ctx: &egui::Context, as_new: bool) -> bool {
        match (&self.project_path, as_new) { (Some(p), false) => { let p = p.clone(); self.save_to(p) } _ => { self.begin_save_dialog(ctx, None); false } }
    }
    fn save_to(&mut self, path: PathBuf) -> bool {
        let t = Instant::now(); let (mut entries, texs) = self.collect_entries(); entries.extend(encode_shared(texs));
        if !self.unsavable.is_empty() { notify(Level::Error, format!("Not saved: {} hit an internal error. The file on disk was left as it was", self.unsavable.join(", "))); return false; }
        entries.push(("kiln.json".into(), serde_json::to_vec(&serde_json::json!({"version": crate::update::VERSION})).unwrap_or_default()));
        project::keep_backup(&path);
        match project::write_zip(&path, &entries) {
            Ok(_) => { self.live_mtime = None; if !self.quiet_save { notify(Level::Success, format!("Saved {} ({:.0} ms)", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), t.elapsed().as_secs_f64() * 1000.0)); } if let Some(m) = self.module { self.remember_file(m.id, &path); } self.project_path = Some(path); crate::tabs::set_project_path(self.project_path.clone()); self.mark_clean_soon(); self.thumb_at = self.frame + 2; self.poll_autosave(true); if self.dirty_modules().is_empty() { self.remove_own_autosave(); }
                for i in self.scope() { let mut cx = cx!(self, 0.0); let tab = &mut self.tabs[i]; if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.after_save(&mut cx))).is_err() { notify(Level::Error, format!("{}: post-save step failed (internal error) - the project itself was saved", tab.title())); } }
                true }
            Err(e) => { notify(Level::Error, format!("Save failed: {e}")); false }
        }
    }
    fn open_project(&mut self, p: &Path, reset: bool) -> bool {
        let t = Instant::now();
        let mut all = match project::read_zip(p) { Ok(a) => a, Err(e) => { notify(Level::Error, format!("Could not open {}: {e}", p.display())); return false; } };
        let _ = project::take_damage();
        for (k, b) in &all { if k.ends_with(".json") && serde_json::from_slice::<serde::de::IgnoredAny>(b).is_err() { project::note_damage(k.clone()); } }
        if let Some(v) = all.get("kiln.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()).and_then(|v| v["version"].as_str().map(String::from)) { if crate::update::newer(&v, crate::update::VERSION) { notify(Level::Warn, format!("{} was saved by Kiln {v}, this is {}. Update Kiln: nodes of it may not load", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), crate::update::VERSION)); } }
        let scope = self.scope(); if reset { self.reset_tabs(&scope); }
        if crate::sfx::bank().rev == 0 && all.contains_key("sounds.json") { crate::sfx::bank().load_entries(&all); }
        let alone = self.popped.is_empty() && self.open.iter().all(|o| self.module.is_some_and(|m| m.id == o.id));
        let replace = reset && alone && renumber::textures_clash(&self.shared, &all);
        if !replace { renumber::renumber(&self.shared, &mut all); }
        self.load_shared(&all, replace);
        self.load_tabs(&scope, &all);
        if !self.quiet_save { notify(Level::Info, format!("Opened {} ({:.0} ms)", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), t.elapsed().as_secs_f64() * 1000.0)); }
        let damage = project::take_damage();
        if !damage.is_empty() { notify(Level::Error, crate::pl(format!("{} is damaged: {} node(s) could not be read and were left out. To keep the original safe, Save will ask for a new file name", p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), damage.len()))); self.project_path = None; if let Some(m) = self.module { self.remember_file(m.id, p); } return true; }
        self.live_mtime = None; self.project_path = Some(p.to_path_buf()); if let Some(m) = self.module { self.remember_file(m.id, p); } self.mark_clean_soon(); self.thumb_at = self.frame + 24; true
    }
    fn load_shared(&mut self, all: &HashMap<String, Vec<u8>>, replace: bool) {
        let Some(m) = all.get("shared.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) else { return };
        if replace { self.shared.reset(); }
        self.shared.next_id = self.shared.next_id.max(m["next_id"].as_u64().unwrap_or(0) as u32);
        for t in m["textures"].as_array().cloned().unwrap_or_default() { let id = t["id"].as_u64().unwrap_or(0) as u32; if self.shared.textures.iter().any(|x| x.id == id) { continue; }
            match all.get(&format!("shared/{id}.png")).and_then(|b| project::decode_rgba(b)) { Some((w, h, px)) => self.shared.textures.push(SharedTex { id, name: t["name"].as_str().unwrap_or("tex").into(), w, h, rgba: Arc::new(px), rev: 1 }), None => project::note_damage(format!("shared/{id}.png")) } }
        self.shared.next_id = self.shared.next_id.max(self.shared.textures.iter().map(|t| t.id).max().unwrap_or(0));
        self.shared.sync_events();
    }
    fn load_tabs(&mut self, scope: &[usize], all: &HashMap<String, Vec<u8>>) {
        for &i in scope {
            let id = self.tabs[i].id(); let prefix = format!("{id}/");
            let mut mine: HashMap<String, Vec<u8>> = all.iter().filter_map(|(k, v)| k.strip_prefix(&prefix).map(|r| (r.to_string(), v.clone()))).collect();
            if mine.is_empty() && matches!(id, "model" | "level") { mine = all.iter().filter_map(|(k, v)| k.strip_prefix("build/").map(|r| (r.to_string(), v.clone()))).collect(); }
            if !mine.is_empty() { let mut cx = cx!(self, 0.0); let tab = &mut self.tabs[i]; if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.load_entries(&mine, &mut cx))).is_err() { notify(Level::Error, format!("{id}: this part of the file is damaged and could not be loaded")); self.tabs[i] = self.fresh_tab(i); } }
        }
        self.shared.sync_events();
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.help;
        egui::Window::new("Help and shortcuts").open(&mut open).default_width(580.0).default_height(540.0).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| { theme::window_heat(ui);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Project (everywhere)");
                ui.monospace("Ctrl+K - go to a workspace, tool or command        Ctrl + / Ctrl - - interface size");
                ui.monospace("Ctrl+N - new file in this module    Ctrl+O - open a file\nCtrl+S - save                      Ctrl+Shift+S - save as\nAlt+Left - the Kiln tab             F1 - this help\nCtrl+Shift+P - pop the module out into its own window (again: dock it back)\nEsc - release keyboard focus from a button / field\nDrop files onto the window - a Kiln file opens in its module, anything else in the module that can use it");
                ui.label("Undo / redo belong to each workspace: Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z redoes, in the tab you are looking at. Opening or creating a project clears undo history.");
                ui.label("Pop out: right-click a module's tab (or its small window button) to move it into its own window, e.g. onto a second screen. Shortcuts typed there act on that module; Dock back or closing that window puts it back. Its file, Save and unsaved changes stay its own.");
                ui.label("Projects autosave every 2 minutes while there are unsaved changes; after a crash the work is offered back on the next start. A dot in the window title means unsaved changes.");
                let order: Vec<usize> = if self.module.is_some() { std::iter::once(self.cur).chain(self.scope().into_iter().filter(|i| *i != self.cur)).collect() } else { vec![] };
                if self.module.is_none() { ui.separator(); ui.label("On the Kiln tab: click a module's brick to open it as a tab, right-click it for its recent files; the empty cell adds a module; recent files are on the left. Alt+Left comes back to the Kiln tab and leaves the module's work open."); }
                for i in order { ui.separator(); let h = self.tabs[i].help(); ui.strong(format!("{}{}", self.tabs[i].title(), if i == self.cur { "  (current)" } else { "" }));
                    if h.is_empty() { ui.weak("no shortcuts listed"); } else { ui.monospace(h); } }
            });
        });
        self.help = open;
    }
    fn session_windows(&mut self, ctx: &egui::Context) {
        self.finish_saving_work(ctx);
        if self.unsaved.is_none() { if let Some(a) = self.recover.first().cloned() {
            let mut choice = None;
            egui::Modal::new(egui::Id::unique("kiln_recover")).show(ctx, |ui| { theme::window_heat(ui);
                ui.set_max_width(420.0); ui.heading("Recover unsaved work?");
                let age = mtime(&a).elapsed().ok().map_or(String::new(), |d| { let m = d.as_secs() / 60; if m < 120 { format!(" from {m} min ago") } else { format!(" from {} h ago", m / 60) } });
                ui.label(format!("Kiln found work that was not saved when it last closed{age}."));
                let known = egui::Id::new(("recover_project", &a));
                let from: Option<String> = ui.data(|d| d.get_temp::<Option<String>>(known)).unwrap_or_else(|| { let found = project::read_zip(&a).ok().and_then(|all| self.autosaved_in(&all)).and_then(|f| self.project_name(f.as_deref())); ui.data_mut(|d| d.insert_temp(known, found.clone())); found });
                if let Some(name) = from { ui.label(format!("It is from the project {name}. Recovering switches to it.")); }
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
            let m = egui::Modal::new(egui::Id::unique("kiln_unsaved")).show(ctx, |ui| { theme::window_heat(ui);
                ui.set_max_width(420.0); ui.heading("Save changes?");
                let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or("The untitled file".to_string(), |n| format!("\"{}\"", n.to_string_lossy()));
                let what = match act { Act::Close => "before closing", Act::CloseTab(_) => "before closing its tab", Act::New => "before starting a new one", Act::Example => "before opening the example", Act::Open(_) => "before opening another file", Act::Project(_) => "before switching projects", Act::Recover(_) => "before recovering the autosave" };
                let others: Vec<String> = self.docs.iter().filter(|(_, d)| d.baseline.is_some()).filter_map(|(id, _)| suite::module(id)).filter(|m| matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) && self.module.map(|x| x.id) != Some(m.id)).map(|m| m.title.to_string()).collect();
                let here = match act { Act::CloseTab(id) => { let n = if self.module.is_some_and(|m| m.id == id) { name.clone() } else { self.docs.get(id).and_then(|d| d.path.as_ref()).and_then(|p| p.file_name()).map_or("The untitled file".to_string(), |n| format!("\"{}\"", n.to_string_lossy())) }; format!("{n} in Kiln {}", suite::module(id).map_or(id, |m| m.title)) } _ => self.module.map_or(String::new(), |m| format!("{} in Kiln {}", name, m.title)) };
                if matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) && self.module.is_none_or(|_| !others.is_empty()) { ui.label(format!("Some modules have changes that are not saved. Save them {what}? Each one asks for a name if it has none.")); }
                else { ui.label(format!("{here} has changes that are not saved. Save them {what}?")); }
                ui.add_space(8.0);
                ui.horizontal(|ui| { if ui.button(egui::RichText::new("Save").strong()).clicked() { choice = Some(0); } if ui.button(egui::RichText::new("Don't save").color(theme::DANGER)).clicked() { choice = Some(1); } if ui.button("Cancel").clicked() { choice = Some(2); } });
            });
            if choice.is_none() && m.should_close() { choice = Some(2); }
            match choice {
                Some(0) => {
                    let todo = match act { Act::Close | Act::Recover(_) | Act::Project(_) => self.dirty_modules(), Act::CloseTab(id) => suite::module(id).into_iter().collect(), _ => self.module.into_iter().collect() };
                    let mut waiting = false; let mut working = false;
                    for m in todo { self.switch_to(Some(m)); if self.tab_work(m) { for i in self.tabs_of(m) { self.tabs[i].save_work(); } working = true; continue; } if self.project_path.is_some() { self.save_project(ctx, false); } else { self.unsaved = None; self.begin_save_dialog(ctx, Some(act.clone())); waiting = true; break; } }
                    if working && !waiting { self.unsaved = None; self.saving_work = Some((act, Instant::now())); } else if !waiting { self.unsaved = None; if self.dirty_modules().is_empty() || !matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) { self.perform(act, ctx); } }
                }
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
                let r = egui::Frame::new().fill(theme::INK2).stroke(egui::Stroke::new(1.0, if t.level == Level::Error { accent } else { theme::LINE })).corner_radius(8.0).shadow(egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: egui::Color32::from_black_alpha(90) }).inner_margin(egui::Margin { left: 14, right: 12, top: 9, bottom: 9 }).show(ui, |ui| {
                    ui.horizontal(|ui| { if !label.is_empty() { ui.label(egui::RichText::new(label).strong().color(accent)); } ui.add(egui::Label::new(egui::RichText::new(&t.msg).color(theme::BONE)).wrap()); });
                }).response;
                ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(r.rect.min.x + 5.0, r.rect.center().y), vec2(3.0, (r.rect.height() - 14.0).max(6.0))), 1.5, accent);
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
        if self.module.is_some() { self.prefs.tab = Some(self.tabs[self.cur].id().to_string()); }
        self.prefs.open_tabs = self.open.iter().filter(|m| !suite::is_instance(m.id)).map(|m| m.id.to_string()).collect();
        self.prefs.popped = self.popped.iter().map(|p| p.m.id.to_string()).collect();
        if self.prefs != self.prefs_saved && self.prefs_at.elapsed() > Duration::from_secs(2) {
            match self.prefs.save(&dir) { Ok(_) => self.prefs_saved = self.prefs.clone(), Err(e) => if !self.prefs_warned { self.prefs_warned = true; notify(Level::Warn, format!("Could not save preferences: {e}")); } }
            self.prefs_at = Instant::now();
        }
    }
    fn update_title(&mut self, ctx: &egui::Context) {
        if self.dirty_at.elapsed() > Duration::from_millis(700) { self.dirty_at = Instant::now(); self.dirty_shown = self.dirty(false); }
        let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
        let t = if self.module.is_some() { format!("{name}{} \u{2014} {}", if self.dirty_shown { " \u{2022}" } else { "" }, suite::window_title()) } else { "Kiln".to_string() };
        if t != self.title { ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone())); self.title = t; }
    }
    fn manage_focus(&mut self, ctx: &egui::Context) { release_focus(ctx, &mut self.last_focus, &mut self.focus_by_key); }
    fn tab_strip(&mut self, ui: &mut egui::Ui) {
        let busy = self.unsaved.is_some() || !self.recover.is_empty(); let (mut go, mut close): (Option<Option<&'static Module>>, Option<&'static str>) = (None, None);
        let (mut pop, mut dock): (Option<&'static Module>, Option<&'static str>) = (None, None); let mut newtab: Option<&'static Module> = None;
        let ctx = ui.ctx().clone(); crate::unity::set_engine(self.prefs.engine);
        egui::Panel::top("tabs").exact_size(TAB_H).resizable(false).show_separator_line(false).frame(egui::Frame::NONE.fill(HEADER)).show(ui, |ui| {
            let full = ui.max_rect(); theme::heat_lines(ui, full, 0.5); let p = ui.painter().clone();
            p.line_segment([full.left_bottom() - vec2(0.0, 0.5), full.right_bottom() - vec2(0.0, 0.5)], egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 122, 46, 60)));
            let (top, bot) = (full.top() + 7.0, full.bottom() - 7.0); let font = egui::FontId::new(13.0, theme::semibold());
            let module = self.module; let has_file = module.is_some_and(|m| !m.ext.is_empty());
            let right_w = if module.is_some() { 400.0f32 } else { 250.0 }.min(full.width() * 0.45);
            let idx: Vec<usize> = module.map(|m| self.tabs_of(m)).unwrap_or_default();
            let seg_font = egui::FontId::new(12.5, theme::semibold());
            let mut titles: Vec<String> = idx.iter().map(|i| nice_title(self.tabs[*i].title())).collect();
            let width_of = |ts: &[String]| ts.iter().map(|t| p.layout_no_wrap(t.clone(), seg_font.clone(), theme::BONE).size().x + 22.0).sum::<f32>() + 4.0;
            let reserve: f32 = 100.0 + 78.0 * self.open.len().clamp(1, 3) as f32;
            let room: f32 = ((full.right() - right_w - 12.0) - (full.left() + reserve)).max(60.0);
            if width_of(&titles) > room { let per = ((room - 4.0) / titles.len().max(1) as f32 - 22.0).max(16.0); titles = titles.iter().map(|t| theme::elide(&p, t, &seg_font, per, false)).collect(); }
            let seg_w: f32 = width_of(&titles);
            let seg = (idx.len() > 1).then(|| { let lo = full.left() + reserve + seg_w * 0.5; let cx = full.center().x.clamp(lo, (full.right() - right_w - 12.0 - seg_w * 0.5).max(lo)); egui::Rect::from_center_size(egui::pos2(cx, full.center().y), vec2(seg_w, 28.0)) });
            let tabs_end = seg.map_or(full.right() - right_w, |r| r.left() - 14.0);
            let mut x = full.left() + 8.0; let wall = egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + 84.0, bot)); x = wall.right() + 4.0;
            let r = ui.interact(wall, ui.scope_id().with("tab_wall"), egui::Sense::click()); let on = module.is_none();
            tab_shape(&p, wall, on, r.hovered(), theme::EMBER); theme::kiln_mark(&p, egui::pos2(wall.left() + 20.0, wall.center().y), 0.5, 0.0);
            p.text(egui::pos2(wall.left() + 36.0, wall.center().y), egui::Align2::LEFT_CENTER, "Kiln", font.clone(), if on { theme::BONE } else { theme::BONE2 });
            if r.on_hover_text("Home: your modules and recent files (Alt+Left)").clicked() && !busy { go = Some(None); }
            let widths: Vec<f32> = self.open.iter().map(|m| { let text = p.layout_no_wrap(m.title.to_string(), font.clone(), theme::BONE).size().x; let extra = if module.is_some_and(|c| c.id == m.id) || self.popped.iter().any(|o| o.m.id == m.id) { TAB_ACTIVE_EXTRA } else { TAB_IDLE_EXTRA }; text + extra }).collect();
            let current = module.and_then(|c| self.open.iter().position(|o| o.id == c.id));
            let shown = tabs_that_fit(&widths, current, tabs_end - x, 58.0);
            let visible: Vec<&'static Module> = shown.iter().map(|i| self.open[*i]).collect();
            let spilled: Vec<&'static Module> = self.open.iter().enumerate().filter(|(i, _)| !shown.contains(i)).map(|(_, m)| *m).collect();
            let end = if spilled.is_empty() { tabs_end } else { tabs_end - 58.0 }; let clip = p.with_clip_rect(egui::Rect::from_min_max(full.min, egui::pos2(tabs_end, full.max.y)));
            for m in visible {
                let on = module.is_some_and(|c| c.id == m.id); let extra = if on || self.popped.iter().any(|o| o.m.id == m.id) { TAB_ACTIVE_EXTRA } else { TAB_IDLE_EXTRA }; let natural = clip.layout_no_wrap(m.title.to_string(), font.clone(), theme::BONE).size().x; let w = (natural + extra).min((end - x).max(extra + 24.0)); let name = if w + 0.5 < natural + extra { theme::elide(&clip, m.title, &font, w - extra, false) } else { m.title.to_string() }; let g = clip.layout_no_wrap(name, font.clone(), theme::BONE); let r = egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + w, bot)); x += w + 4.0;
                if r.left() > tabs_end { break; }
                let resp = ui.interact(r, ui.scope_id().with(("tab", m.id)), egui::Sense::click()); let glaze = hearth::glaze(m.id);
                tab_shape(&clip, r, on, resp.hovered(), glaze);
                hearth::glazed_brick(&clip, egui::Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), vec2(15.0, 10.0)), glaze, 0.8);
                clip.galley(egui::pos2(r.left() + 33.0, r.center().y - g.size().y * 0.5), g, if on { theme::BONE } else { theme::BONE2 });
                let popped = self.popped.iter().find(|p| p.m.id == m.id).map(|p| p.dirty_shown);
                let unsaved = if let Some(d) = popped { d } else if on { self.dirty_shown } else { self.docs.get(m.id).is_some_and(|d| d.unsaved) };
                let pr = if on || popped.is_some() { egui::Rect::from_center_size(egui::pos2(r.right() - 34.0, r.center().y), vec2(18.0, 18.0)) } else { egui::Rect::NOTHING };
                let pb = ui.interact(pr, ui.scope_id().with(("tab_pop", m.id)), egui::Sense::click()).on_hover_text(if popped.is_some() { "In its own window: click to bring it forward" } else { "Pop out to its own window (Ctrl+Shift+P)" });
                if pb.hovered() { clip.rect_filled(pr, 5.0, egui::Color32::from_white_alpha(22)); }
                if popped.is_some() || (on && (pb.hovered() || resp.hovered())) { pop_glyph(&clip, pr.center(), if popped.is_some() { glaze } else if pb.hovered() { theme::BONE } else { theme::BONE3 }); }
                if pb.clicked() && !busy { pop = Some(m); }
                let xr = egui::Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), vec2(18.0, 18.0)); let xb = ui.interact(xr, ui.scope_id().with(("tab_x", m.id)), egui::Sense::click()).on_hover_text("Close (Ctrl+W)");
                if xb.hovered() { clip.rect_filled(xr, 5.0, egui::Color32::from_white_alpha(22)); }
                if unsaved && !xb.hovered() { clip.circle_filled(xr.center(), 3.5, theme::EMBER_HI); } else if on || resp.hovered() || xb.hovered() { let c = xr.center(); let col = if xb.hovered() { theme::BONE } else { theme::BONE3 }; for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] { clip.line_segment([c - d, c + d], egui::Stroke::new(1.4, col)); } }
                let resp = resp.on_hover_text(m.blurb);
                resp.context_menu(|ui| { if popped.is_some() { if ui.button("Focus window").clicked() { pop = Some(m); ui.close(); } if ui.button("Dock back").clicked() { dock = Some(m.id); ui.close(); } }
                    else if ui.add(egui::Button::new("Pop out to window").shortcut_text("Ctrl+Shift+P")).clicked() { pop = Some(m); ui.close(); }
                    if suite::multi(m.id) && ui.button(format!("New {} tab", suite::module(suite::base_id(m.id)).map_or(m.title, |b| b.title))).on_hover_text("Another tab of this module, to work on two files at once").clicked() { newtab = Some(m); ui.close(); }
                    ui.separator(); if ui.add(egui::Button::new("Close").shortcut_text("Ctrl+W")).clicked() { close = Some(m.id); ui.close(); } });
                if xb.clicked() || resp.middle_clicked() { close = Some(m.id); } else if resp.clicked() && !busy { go = Some(Some(m)); }
            }
            if !spilled.is_empty() {
                let more = egui::Rect::from_min_max(egui::pos2(x, top + 5.0), egui::pos2(x + 52.0, bot - 3.0));
                let dirty = spilled.iter().any(|m| self.docs.get(m.id).is_some_and(|d| d.unsaved));
                ui.scope_builder(egui::UiBuilder::new().max_rect(more), |ui| { ui.menu_button(format!("+{}{}", spilled.len(), if dirty { " •" } else { "" }), |ui| {
                    ui.set_min_width(190.0);
                    for m in &spilled { let mark = if self.docs.get(m.id).is_some_and(|d| d.unsaved) { "  •" } else { "" }; ui.horizontal(|ui| { if ui.add(egui::Button::new(format!("{}{mark}", m.title)).min_size(vec2(150.0, 24.0))).on_hover_text(m.blurb).clicked() && !busy { go = Some(Some(*m)); ui.close(); } if theme::icon_btn(ui, "close", "").on_hover_text("Close").clicked() { close = Some(m.id); ui.close(); } }); }
                }).response.on_hover_text("More open modules"); });
            }
            if let Some(sr) = seg { let mut cur = self.cur; let items: Vec<(usize, &str, &str)> = idx.iter().zip(titles.iter()).map(|(i, t)| (*i, t.as_str(), tab_blurb(self.tabs[*i].id()))).collect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(sr), |ui| { if theme::segmented(ui, &mut cur, &items) { self.cur = cur; } }); }
            ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(full.right() - right_w, top), egui::pos2(full.right() - 10.0, bot))).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if theme::quiet_button(ui, "Help", "Shortcuts and tips (F1)").clicked() { self.help = !self.help; }
                if ui.add(egui::Button::new(egui::RichText::new("Search   Ctrl K").color(theme::BONE2)).fill(theme::INK1).corner_radius(8.0).min_size(vec2(0.0, 28.0))).on_hover_text("Jump to a module, a workspace or a command (Ctrl+K)").clicked() { self.palette = Some(Palette::default()); }
                update_ui(ui);
                if module.is_some() {
                    if let Some(p) = self.ws.active().cloned() {
                        let mut ask = None;
                        ui.menu_button(egui::RichText::new(format!("● {}", p.about.name.chars().take(16).collect::<String>())).color(crate::workspace::rgb(p.about.colour)), |ui| { ask = crate::workspace::menu(ui, &self.ws); }).response.on_hover_text("The project you are working in");
                        if let Some(a) = ask { self.project_ask(a, &ctx); }
                    }
                    ui.add_space(8.0);
                    if !has_file { ui.label(egui::RichText::new("Saved automatically").small().color(theme::BONE3)).on_hover_text("This module keeps its data in Kiln's data folder; there is no file to save"); }
                    else {
                        let name = self.project_path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string()); let dirty = self.dirty_shown;
                        let tip = match &self.project_path { Some(p) => format!("{}\n{}", p.display(), if dirty { "Unsaved changes. Click to save (Ctrl+S)" } else { "All changes saved" }), None => "Not saved yet. Click to choose where (Ctrl+S)".to_string() };
                        if dirty { let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover()); ui.painter().circle_filled(d.center(), 3.5, theme::EMBER_HI); }
                        let r = ui.add(egui::Button::new(egui::RichText::new(&name).color(if dirty { theme::BONE } else { theme::BONE2 })).frame(false).truncate().min_size(vec2(0.0, 28.0))).on_hover_text(tip);
                        if r.clicked() && !busy { self.save_project(&ctx, false); }
                        ui.add_enabled_ui(!busy, |ui| { let b = egui::containers::menu::MenuButton::from_button(egui::Button::new(egui::RichText::new("File").strong()).corner_radius(8.0).min_size(vec2(0.0, 28.0))); b.ui(ui, |ui| { self.file_menu(ui, &ctx, busy); }); }).response.on_hover_text("File: new, open, save, export target");
                    }
                }
            });
        });
        if let Some(id) = close { if !busy { self.request(Act::CloseTab(id), ui.ctx()); } }
        if let Some(t) = go { self.switch_to(t); }
        if let Some(m) = pop { if !busy { self.pop_out(m, &ctx); } }
        if let Some(m) = newtab { if !busy { self.new_instance(m); } }
        if let Some(id) = dock { self.dock(id, !busy); }
    }
    fn file_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, _busy: bool) {
        ui.set_min_width(210.0); let m = self.module;
        let row = |ui: &mut egui::Ui, l: &str, k: &str| ui.add(egui::Button::new(l).shortcut_text(k)).clicked();
        if row(ui, &format!("New {}", m.map_or("project", |m| m.title)), "Ctrl+N") { self.request(Act::New, ctx); ui.close(); }
        if row(ui, "Open…", "Ctrl+O") { self.open_dialog(ctx); ui.close(); }
        if m.is_some_and(|m| self.example_ids().contains(&suite::base_id(m.id))) && ui.button("Open an example").on_hover_text("A filled-in file that shows what this module can do").clicked() { self.request(Act::Example, ctx); ui.close(); }
        let recent = m.map(|m| self.prefs.recent(m.id)).unwrap_or_default();
        ui.add_enabled_ui(!recent.is_empty(), |ui| { ui.menu_button("Open recent", |ui| {
            let mut pick = None;
            for p in &recent { let n = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string()); if ui.button(n).on_hover_text(p.display().to_string()).clicked() { pick = Some(p.clone()); ui.close(); } }
            ui.separator(); if ui.button("Clear list").clicked() { if let Some(m) = m { self.prefs.recent_by.remove(m.id); } ui.close(); }
            if let Some(p) = pick { self.open_file(p, ctx); } }); });
        ui.separator();
        if row(ui, "Save", "Ctrl+S") { self.save_project(ctx, false); ui.close(); }
        if row(ui, "Save as…", "Ctrl+Shift+S") { self.save_project(ctx, true); ui.close(); }
        if m.is_some_and(|m| matches!(m.id, "rig" | "model" | "level" | "animate" | "texture" | "story" | "audio" | "assets")) {
            ui.separator(); let cur = crate::unity::ENGINES.iter().find(|e| e.0 == self.prefs.engine).map_or("Godot", |e| e.1);
            ui.menu_button(format!("Export for: {cur}"), |ui| { for (k, l) in crate::unity::ENGINES { if ui.selectable_value(&mut self.prefs.engine, k, l).clicked() { crate::unity::set_engine(k); ui.close(); } } });
        }
        ui.separator(); if ui.button("Preferences").clicked() { self.show_prefs = true; ui.close(); } if ui.add(egui::Button::new("Help").shortcut_text("F1")).clicked() { self.help = true; ui.close(); } if ui.button("About Kiln").clicked() { self.open_about(); ui.close(); }
    }
    fn open_about(&mut self) {
        use std::io::Read; let mut text = String::new(); let _ = flate2::read::GzDecoder::new(&include_bytes!("../assets/third_party.txt.gz")[..]).read_to_string(&mut text);
        self.about = Some(text.lines().map(String::from).collect());
    }
    fn about_window(&mut self, ctx: &egui::Context) {
        let Some(lines) = &self.about else { return }; let mut open = true;
        egui::Window::new("About Kiln").open(&mut open).collapsible(false).default_size([620.0, 480.0]).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            theme::window_heat(ui);
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::hover()); hearth::wordmark(ui.painter(), egui::pos2(hr.left(), hr.center().y));
            ui.painter().text(egui::pos2(hr.left() + 104.0, hr.center().y + 2.0), egui::Align2::LEFT_CENTER, format!("v{}", crate::update::VERSION), egui::FontId::proportional(13.0), theme::BONE3);
            ui.label(egui::RichText::new("Tools for making games.").color(theme::BONE2));
            ui.add_space(8.0); ui.strong("Third-party software"); ui.small("Kiln is built with these open source components and fonts. Their licenses are reproduced below. Symphonia (MPL-2.0) source is available from its repository, listed below.");
            ui.add_space(4.0); let h = ui.text_style_height(&egui::TextStyle::Small);
            egui::ScrollArea::both().auto_shrink(false).show_rows(ui, h, lines.len(), |ui, rows| { for l in &lines[rows] { ui.add(egui::Label::new(egui::RichText::new(l).small().monospace()).wrap_mode(egui::TextWrapMode::Extend)); } });
        });
        if !open { self.about = None; }
    }
    fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.show_prefs { return; } let mut open = true;
        egui::Window::new("Preferences").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| { theme::window_heat(ui);
            egui::Grid::new("prefs").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Interface size"); let mut z = ctx.zoom_factor(); if ui.add(crate::theme::slider(&mut z, 0.7..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed() { ctx.set_zoom_factor(z); } ui.end_row();
                ui.label("Home"); let mut on = !self.prefs.still; if ui.checkbox(&mut on, "Rising sparks").on_hover_text("A few sparks drifting up from the bottom of the home screen").changed() { self.prefs.still = !on; } ui.end_row();
                ui.label("Background"); let mut on = !self.prefs.no_heat; if ui.checkbox(&mut on, "Background pattern").on_hover_text("The faint lines behind Home and over the modules. Pick which one in Settings, under Look").changed() { self.prefs.no_heat = !on; } ui.end_row();
                ui.label("Export for"); ui.horizontal(|ui| { for (k, l) in crate::unity::ENGINES { ui.selectable_value(&mut self.prefs.engine, k, l); } }); ui.end_row();
            });
            ui.small("Ctrl + and Ctrl - also change the interface size. Saved on this computer.");
        });
        self.show_prefs = open;
    }
    fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut pal) = self.palette.take() else { return };
        let mut cmds: Vec<(String, &'static str, Cmd)> = self.scope().into_iter().map(|i| (nice_title(self.tabs[i].title()), "Workspace", Cmd::Tab(i))).collect();
        for (k, m) in suite::MODULES.iter().enumerate() { if suite::built(m.id) && self.module.map(|x| x.id) != Some(m.id) { cmds.push((format!("Open Kiln {}", m.title), "Module", Cmd::Module(k))); } }
        if let Some(m) = self.module { cmds.push(("Back to the wall".to_string(), "Module", Cmd::Wall)); if !m.ext.is_empty() { for (l, c) in [("New", Cmd::New), ("Save", Cmd::Save), ("Save as…", Cmd::SaveAs)] { cmds.push((l.to_string(), "File", c)); } } }
        for (l, c) in [("Open…", Cmd::Open), ("Help and shortcuts", Cmd::Help)] { cmds.push((l.to_string(), "File", c)); }
        for (k, l) in crate::unity::ENGINES { cmds.push((format!("Export for {l}"), "Engine", Cmd::Engine(k))); }
        cmds.push(("Preferences".to_string(), "Project", Cmd::Prefs)); cmds.push(("About Kiln".to_string(), "Project", Cmd::About));
        let here = if self.module.is_some() { self.tabs[self.cur].commands() } else { vec![] }; let names: Vec<String> = here.iter().map(|c| c.1.clone()).collect(); for (n, (l, _)) in here.into_iter().enumerate() { cmds.push((l, "Here", Cmd::Here(n))); }
        let mut recent_files: Vec<PathBuf> = vec![];
        if !pal.query.trim().is_empty() { for (mid, list) in &self.prefs.recent_by { let Some(m) = suite::module(mid) else { continue }; for p in list { let path = PathBuf::from(p); if !path.exists() { continue; } let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); cmds.push((format!("{name}  ·  {}", m.title), "Recent file", Cmd::File(recent_files.len()))); recent_files.push(path); } } }
        let q = pal.query.to_lowercase(); let fits = |t: &str| { let mut it = t.to_lowercase().chars().collect::<Vec<_>>().into_iter(); q.chars().all(|c| it.any(|x| x == c)) }; let list: Vec<&(String, &str, Cmd)> = cmds.iter().filter(|c| fits(&c.0)).collect();
        let (down, up, enter, esc) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
        if down { pal.sel = (pal.sel + 1).min(list.len().saturating_sub(1)); } if up { pal.sel = pal.sel.saturating_sub(1); } pal.sel = pal.sel.min(list.len().saturating_sub(1));
        let mut run = if enter { list.get(pal.sel).map(|c| c.2) } else { None };
        let room = ctx.content_rect().size(); let size = vec2((room.x - 40.0).clamp(160.0, 480.0), (room.y - 130.0).clamp(90.0, 360.0)); let win = egui::Window::new("palette").title_bar(false).resizable(false).collapsible(false).fixed_size(size).anchor(egui::Align2::CENTER_TOP, vec2(0.0, (room.y * 0.1).min(90.0))).show(ctx, |ui| { theme::window_heat(ui);
            let r = ui.add(egui::TextEdit::singleline(&mut pal.query).hint_text("Go to a workspace, open a recent file, or run a command…").desired_width(f32::INFINITY)); r.request_focus(); if r.changed() { pal.sel = 0; }
            ui.separator();
            let tall: f32 = (size.y - 70.0).max(24.0).min(ui.ctx().content_rect().bottom() - ui.cursor().top() - 6.0).min(ui.available_height()).max(0.0); let bar = if tall < 40.0 { egui::scroll_area::ScrollBarVisibility::AlwaysHidden } else { egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded }; egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).auto_shrink([false, false]).scroll_bar_visibility(bar).show(ui, |ui| { if list.is_empty() { ui.weak("Nothing matches"); }
                for (i, c) in list.iter().enumerate() { ui.horizontal(|ui| { let w = ui.available_width(); let resp = ui.add_sized([w - 80.0, 26.0], egui::Button::selectable(i == pal.sel, c.0.as_str())); if i == pal.sel { resp.scroll_to_me(None); } if resp.clicked() { run = Some(c.2); } ui.weak(c.1); }); } });
        });
        let esc = esc || win.is_some_and(|w| ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !w.response.rect.contains(p))));
        match run { Some(Cmd::Tab(i)) => self.cur = i, Some(Cmd::Module(k)) => self.switch_to(Some(&suite::MODULES[k])), Some(Cmd::Wall) => self.switch_to(None), Some(Cmd::New) => self.request(Act::New, ctx), Some(Cmd::Open) => self.open_dialog(ctx), Some(Cmd::Save) => { self.save_project(ctx, false); } Some(Cmd::SaveAs) => { self.save_project(ctx, true); } Some(Cmd::Help) => self.help = true, Some(Cmd::Engine(k)) => self.prefs.engine = k, Some(Cmd::Prefs) => self.show_prefs = true, Some(Cmd::About) => self.open_about(), Some(Cmd::Here(n)) => { if let Some(id) = names.get(n) { self.tabs[self.cur].run_command(id); } } Some(Cmd::File(n)) => { if let Some(p) = recent_files.get(n).cloned() { self.open_file(p, ctx); } } None => { if !esc { self.palette = Some(pal); } } }
    }

}

impl eframe::App for Shell {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let screen = raw.screen_rect.map(|r| r.size()).unwrap_or_else(|| ctx.content_rect().size());
        if crate::dev_env("KILN_DEBUG").is_ok() { eprintln!("hook ready={} f={}", self.ready, self.input_frame); } if self.ready { self.input_frame += 1; if let Some(s) = &mut self.script { s.inject(self.input_frame, raw, screen); } }
    }
    fn on_exit(&mut self) {
        crate::update::relaunch_if_requested();
        if let Some(dir) = &self.data_dir { if let Err(e) = self.prefs.save(dir) { eprintln!("prefs: {e}"); } }
        self.poll_autosave(true);
        if self.allow_close { self.remove_own_autosave(); }
        if let Some(s) = &self.session { if !s.own.exists() { let _ = std::fs::remove_file(&s.lock_path); } }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::tabs::set_project_path(self.project_path.clone());
        let ctx = ui.ctx().clone(); let ctx = &ctx;
        { let (group, key): (&str, String) = match self.module { None => ("home", "home".to_string()), Some(m) => (m.group, if m.id == "engine" { crate::wallpaper::context() } else { m.id.to_string() }) }; let module = self.module.map_or("home", |m| m.id); let holes = crate::wallpaper::take_holes(); crate::wallpaper::draw_builtin_overlay(ctx, group, module, &key, &holes);
          let cfg = crate::wallpaper::config(); crate::backdrop::choose(&crate::wallpaper::pattern_for(&cfg, module), cfg.pattern_strength);
          if let Some(area) = self.content_rect { crate::wallpaper::draw_pattern_overlay(ctx, module, area, &holes); } }
        self.manage_focus(ctx); self.prefs.ui_scale = ctx.zoom_factor();
        let now = Instant::now(); let dt = (now - self.last).as_secs_f32().min(0.1); self.last = now;
        self.ready = self.module.is_none() || self.tabs[self.cur].ready();
        let shown: Option<usize> = self.module.filter(|m| !self.is_popped(m.id)).map(|_| self.cur);
        if shown != self.last_shown { if let Some(p) = self.last_shown { if let Some(t) = self.tabs.get_mut(p) { t.hidden(ctx); } } self.last_shown = shown; }
        for (i, t) in self.tabs.iter_mut().enumerate() { if Some(i) != shown { t.background(ctx); } }
        self.live_board(ctx);
        let modal = self.unsaved.is_some() || !self.recover.is_empty();
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !modal { for p in dropped { self.drop_file(p, ctx); } }
        self.drop_window(ctx);
        let game_keys = tabs::raw_keys_focused(ctx);
        let has_files = self.module.is_some_and(|m| !m.ext.is_empty());
        let (mut kn, mut ko, mut kss, mut ks, mut kf1) = (false, false, false, false, false);
        if !game_keys {
            if take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::D) { notify(Level::Info, if theme::toggle_dev() { "Developer overlay on (timings and counters) - Ctrl+Shift+D hides it" } else { "Developer overlay off" }); }
            let m = egui::Modifiers::COMMAND;
            ko = take_key(ctx, m, egui::Key::O); kf1 = take_key(ctx, egui::Modifiers::NONE, egui::Key::F1);
            if has_files { kn = take_key(ctx, m, egui::Key::N); kss = take_key(ctx, m | egui::Modifiers::SHIFT, egui::Key::S); ks = take_key(ctx, m, egui::Key::S); }
            if !modal && (take_key(ctx, m, egui::Key::K) || take_key(ctx, m, egui::Key::P) || take_key(ctx, egui::Modifiers::NONE, egui::Key::F3)) { self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) }; }
        }
        if !modal && !game_keys {
            let files = self.module.is_none_or(|m| !m.ext.is_empty());
            if ko && files { self.open_dialog(ctx); }
            if ko && !files { notify(Level::Info, "This module keeps its data by itself: there are no files to open"); }
            if self.module.is_some() && files { if kn { self.request(Act::New, ctx); } if kss { self.save_project(ctx, true); } else if ks { self.save_project(ctx, false); } }
            if self.module.is_some() && take_key(ctx, egui::Modifiers::ALT, egui::Key::ArrowLeft) { self.switch_to(None); }
            if let Some(m) = self.module { if take_key(ctx, egui::Modifiers::COMMAND, egui::Key::W) { self.request(Act::CloseTab(m.id), ctx); } }
            if let Some(m) = self.module { if take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P) { if m.id == "engine" { self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) }; } else { self.pop_out(m, ctx); } } }
            let (next, prev) = (take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Tab), take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Tab));
            if next || prev { let mut ring: Vec<Option<&'static Module>> = vec![None]; ring.extend(self.open.iter().map(|m| Some(*m))); let k = ring.iter().position(|t| t.map(|m| m.id) == self.module.map(|m| m.id)).unwrap_or(0); let n = ring.len(); let to = if next { (k + 1) % n } else { (k + n - 1) % n }; self.switch_to(ring[to]); }
        }
        if kf1 { self.help = !self.help; }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.unsaved.is_some() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); }
            else if !self.dirty_modules().is_empty() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.unsaved = Some(Act::Close); } else { self.allow_close = true; }
        }
        self.frame += 1;
        if self.module.is_some() && !self.touched && self.baseline.is_some() && ctx.input(|i| !i.raw.dropped_files.is_empty() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::PointerButton { pressed: true, .. }))) { self.touched = true; }
        self.poll_fetches(ctx); theme::set_heat(!self.prefs.no_heat);
        self.tab_strip(ui);
        let Some(_module) = self.module else {
            let wall: Vec<&'static Module> = self.prefs.wall.iter().filter_map(|w| suite::module(w)).filter(|m| suite::built(m.id)).collect();
            let downloading: Vec<&'static Module> = self.fetching.keys().filter_map(|id| suite::module(id)).collect(); self.home.downloading = downloading;
            let mut recent: Vec<(std::time::SystemTime, PathBuf, &'static Module)> = wall.iter().flat_map(|m| self.prefs.recent(m.id).into_iter().map(move |f| (mtime(&f), f, *m))).collect();
            recent.sort_by(|a, b| b.0.cmp(&a.0)); recent.truncate(12);
            if let Some(folder) = self.ws.current.clone() { recent = self.project_files(&folder); }
            self.home.workspace = self.ws.clone();
            let mut names: Vec<String> = self.prefs.collections.clone(); if let Some(g) = crate::tabs::fd::game_project().map(|g| g.display().to_string()) { if !names.contains(&g) { names.insert(0, g); } }
            self.home.collections = names.clone(); self.home.collection = self.prefs.collection;
            if self.home.shelf_mode { if let Some(folder) = names.get(self.prefs.collection.min(names.len().saturating_sub(1))) { recent = self.shelf_docs(std::path::Path::new(folder)); } else { recent.clear(); } }
            if let Some(mut v) = crate::tabs::fd::take_many("collection_add") { if let Some(p) = v.pop() { let s = p.display().to_string(); if !self.prefs.collections.contains(&s) { self.prefs.collections.push(s); } self.prefs.collection = self.prefs.collections.len().saturating_sub(1) + usize::from(crate::tabs::fd::game_project().is_some()); self.home.shelf_mode = true; } }
            self.home.embers = !self.prefs.still; self.home.pins = self.prefs.pins.clone(); self.home.thumbs = self.data_dir.as_ref().map(|d| d.join("thumbs")).or_else(|| crate::dev_env("KILN_SHOT_THUMBS").ok().map(PathBuf::from));
            let mut acts = vec![]; egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK0)).show(ui, |ui| { self.home.examples = self.example_ids(); acts = self.home.ui(ui, &wall, &recent); });
            for a in acts { match a {
                home::Act::Open(m) => self.switch_to(Some(m)),
                home::Act::Example(m) => { self.switch_to(Some(m)); self.request(Act::Example, ctx); }
                home::Act::SetPins(v) => self.prefs.pins = Some(v),
                home::Act::AddCollection => crate::tabs::fd::pick_folder("collection_add", || crate::tabs::fd::Dialog::new().outside_projects().set_title("Folder to gather Kiln documents from")),
                home::Act::PickCollection(i) => self.prefs.collection = i,
                home::Act::RemoveCollection(i) => { let g = crate::tabs::fd::game_project().map(|g| g.display().to_string()); let offset = usize::from(g.as_ref().is_some_and(|g| !self.prefs.collections.contains(g))); if i >= offset { let k = i - offset; if k < self.prefs.collections.len() { self.prefs.collections.remove(k); } } self.prefs.collection = 0; }
                home::Act::OpenFile(m, p) => { self.switch_to(Some(m)); if self.project_path.as_deref() != Some(p.as_path()) { self.request(Act::Open(p), ctx); } }
                home::Act::Add(m) => { if suite::built(m.id) { if !self.prefs.wall.iter().any(|w| w == m.id) { self.prefs.wall.push(m.id.to_string()); } } else { self.fetch_module(m, ctx); } }
                home::Act::Remove(m) => { self.prefs.wall.retain(|w| w != m.id); }
                home::Act::OpenDialog => self.open_dialog(ctx),
                home::Act::Project(ask) => self.project_ask(ask, ctx),
            } }
            self.popped_windows(ctx, dt);
            self.palette_window(ctx); self.prefs_window(ctx); self.about_window(ctx); self.help_window(ctx); self.session_windows(ctx); self.examples_window(ctx); crate::tabs::fd::place::window(ctx); self.project_windows(ctx); self.switching_screen(ctx); self.toasts(ctx); self.remember_window(ctx);
            self.autosave_tick(); self.poll_dialog(ctx); if self.data_dir.is_some() { self.update_title(ctx); }
            if self.auto_shot.is_some() { ctx.request_repaint(); }
            return;
        };
        if self.module.is_none() { return; }
        if self.frame % 60 == 0 { self.publish_assets(); }
        self.shared.sync_events();
        let cur = self.cur; let away = self.is_popped(_module.id); let mut cx = cx!(self, dt);
        let crashed = self.crashed.as_ref().filter(|c| c.0 == cur).map(|c| c.1.clone()); let (mut crash_now, mut card) = (false, 0u8);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK0)).show(ui, |ui| { self.content_rect = Some(ui.max_rect()); match &crashed {
            _ if away => card = popped_card(ui, _module.title),
            Some(msg) => card = crash_card(ui, self.tabs[cur].title(), msg),
            None => { let tab = &mut self.tabs[cur]; tabs::set_current_tab(tab.id()); crash_now = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.ui(ui, &mut cx))).is_err(); }
        } });
        if away { match card { 1 => ctx.send_viewport_cmd_to(pop_vid(_module.id), egui::ViewportCommand::Focus), 2 => self.dock(_module.id, false), _ => {} } card = 0; }
        if self.crashed.is_none() && !away { self.shell_undo_tick(ctx); }
        if !away && self.project_path.is_some() && (self.frame >= self.thumb_at || self.thumb_last.elapsed() > Duration::from_secs(60)) { self.thumb_at = u64::MAX; self.capture_thumb(ctx); }
        if crash_now { let msg = LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_else(|| "unknown error".into()); self.crashed = Some((cur, msg)); self.autosave_now(true);
            notify(Level::Error, format!("{} hit a problem. Your project was saved for recovery; the other workspaces keep working.", self.tabs[cur].title())); }
        if self.crashed.is_some() && self.auto_shot.is_some() { ctx.request_repaint(); }
        match card { 1 => self.crashed = None, 2 => { self.tabs[cur] = self.fresh_tab(cur); self.crashed = None; } _ => {} }
        self.shared.sync_events(); tabs::set_current_tab("");
        if let Some(path) = tabs::take_open_file() { let ext: String = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(); if let Some(m) = suite::MODULES.iter().find(|m| !m.ext.is_empty() && m.ext == ext && suite::built(m.id)) { self.switch_to(Some(m)); self.request(Act::Open(path), ui.ctx()); } }
        if let Some((id, path)) = tabs::take_new_tab() { if let Some(m) = suite::module(&id) { if suite::multi(m.id) { self.new_instance(m); if let Some(i) = self.module.and_then(|cur| self.tabs_of(cur).first().copied()) { let g = self.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &self.rs, shared: &mut self.shared, dt: 0.016 }; self.tabs[i].open_path(&path, &mut cx); } } } }
        if let Some(t) = tabs::take_tab_request() { let owner = if self.module.is_some_and(|m| m.tabs.contains(&t.as_str())) { self.module } else { suite::MODULES.iter().find(|m| suite::built(m.id) && m.tabs.contains(&t.as_str())) };
            if let Some(m) = owner { self.switch_to(Some(m)); if let Some(i) = self.tabs.iter().position(|x| x.id() == t) { self.cur = i; } } }
        self.popped_windows(ctx, dt);
        self.palette_window(ctx); self.prefs_window(ctx); self.about_window(ctx); self.help_window(ctx); self.session_windows(ctx); self.examples_window(ctx); crate::tabs::fd::place::window(ctx); self.project_windows(ctx); self.switching_screen(ctx); self.toasts(ctx); self.remember_window(ctx);
        if self.module.is_some() && self.baseline.is_none() && self.frame >= self.baseline_frame { self.baseline = Some(self.current_fp(true)); self.autosave_at = Instant::now(); }
        self.autosave_tick();
        self.poll_dialog(ctx);
        if self.data_dir.is_some() { self.update_title(ctx); }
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

fn take_key(ctx: &egui::Context, mods: egui::Modifiers, key: egui::Key) -> bool {
    ctx.input_mut(|i| { let mut hit = false; i.events.retain(|e| { let m = matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && modifiers.matches_exact(mods)); hit |= m; !m }); hit })
}
fn release_focus(ctx: &egui::Context, last: &mut Option<egui::Id>, by_key: &mut bool) {
    let focused = ctx.memory(|m| m.focused());
    if focused != *last {
        *by_key = ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab | egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight, pressed: true, .. })));
        *last = focused;
    }
    let Some(id) = focused else { return };
    if ctx.text_edit_focused() || tabs::is_keyboard_owner(id) { return; }
    if !*by_key || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { ctx.memory_mut(|m| m.surrender_focus(id)); }
}
fn pop_glyph(p: &egui::Painter, c: egui::Pos2, col: egui::Color32) {
    let st = egui::Stroke::new(1.3, col);
    p.rect_stroke(egui::Rect::from_min_max(c + vec2(-5.5, -3.5), c + vec2(3.5, 5.5)), 1.5, st, egui::StrokeKind::Middle);
    p.line_segment([c + vec2(-1.0, 1.0), c + vec2(5.5, -5.5)], st);
    p.line_segment([c + vec2(1.5, -5.5), c + vec2(5.5, -5.5)], st); p.line_segment([c + vec2(5.5, -5.5), c + vec2(5.5, -1.5)], st);
}

fn screenshot(ctx: &egui::Context, p: PathBuf, exit: bool) {
    ctx.request_screenshot(move |image| {
        let px: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
        let _ = image::save_buffer(&p, &px, image.width() as u32, image.height() as u32, image::ColorType::Rgba8); if exit { std::process::exit(0); } });
}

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

static LAST_PANIC: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub fn install_panic_hook(dir: Option<PathBuf>) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("Kiln {} - {}\n{info}\n\n{}", crate::update::VERSION, std::env::consts::OS, std::backtrace::Backtrace::force_capture());
        if let Ok(mut g) = LAST_PANIC.lock() { *g = Some(msg.clone()); }
        if let Some(d) = &dir { let c = d.join("crashes"); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); if std::fs::create_dir_all(&c).is_ok() { let _ = std::fs::write(c.join(format!("crash-{t}.txt")), &msg); } }
        default(info);
    }));
}
#[cfg(test)] pub fn audit_hook() { std::panic::set_hook(Box::new(|info| {
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    let ours: Vec<&str> = trace.lines().filter(|l| l.contains("src/") && !l.contains(".cargo") && !l.contains("/rustc/")).map(str::trim).take(6).collect();
    if let Ok(mut g) = LAST_PANIC.lock() { let first = info.to_string().replace('\n', " "); *g = Some(format!("{first} {}", ours.join(" <- "))); }
})); }
fn crash_card(ui: &mut egui::Ui, title: &str, msg: &str) -> u8 {
    let mut out = 0; theme::heat_lines(ui, ui.max_rect(), 0.8);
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

#[derive(Default)]
struct ShellUndo { cur: Option<(u64, Vec<(String, Vec<u8>)>)>, undo: Vec<Vec<(String, Vec<u8>)>>, redo: Vec<Vec<(String, Vec<u8>)>> }
impl Shell {
    fn shell_undo_tick(&mut self, ctx: &egui::Context) {
        let i = self.cur; if !self.tabs[i].shell_undo() { return; }
        let typing = ctx.text_edit_focused();
        let (z, y) = if typing { (false, false) } else { let redo_z = take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z); let undo = take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Z); (undo, redo_z || take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Y)) };
        let settled = ctx.input(|inp| inp.pointer.any_released() || inp.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: false, .. })) || (self.frame % 30 == 0 && !inp.pointer.any_down()));
        let first = self.sundo.get(&i).is_none_or(|s| s.cur.is_none());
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

impl Shell {
    fn autosave_tick(&mut self) {
        self.poll_autosave(false);
        if self.session.is_some() && (self.baseline.is_some() || !self.popped.is_empty()) && self.autosave_at.elapsed() >= AUTOSAVE_EVERY { self.autosave(); self.autosave_at = Instant::now(); }
    }
    fn popped_windows(&mut self, ctx: &egui::Context, dt: f32) {
        #[cfg(test)] if crate::dev_env("KILN_MONKEY_NO_WINDOWS").is_ok() { self.popped.clear(); }
        let list: Vec<(&'static Module, [f32; 2])> = self.popped.iter().map(|p| (p.m, p.size)).collect();
        for (m, size) in list {
            let b = egui::ViewportBuilder::default().with_title(format!("{} \u{2014} Kiln", m.title)).with_inner_size(size).with_min_inner_size([480.0, 320.0]);
            let dock = ctx.show_viewport_immediate(pop_vid(m.id), b, |ui, _| self.popped_ui(ui, m, dt));
            if dock { self.dock(m.id, true); }
        }
    }
    fn popped_ui(&mut self, ui: &mut egui::Ui, m: &'static Module, dt: f32) -> bool {
        let ctx = ui.ctx().clone(); let Some(k) = self.popped.iter().position(|p| p.m.id == m.id) else { return true };
        if ctx.input(|i| i.viewport().close_requested()) { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.request(Act::CloseTab(m.id), &ctx); return false; }
        if let Some(r) = ctx.input(|i| i.viewport().inner_rect) { if r.width() >= 320.0 && r.height() >= 240.0 { self.prefs.popped_size.insert(m.id.to_string(), [r.width().round(), r.height().round()]); } }
        { let p = &mut self.popped[k]; release_focus(&ctx, &mut p.last_focus, &mut p.focus_by_key); }
        let busy = self.unsaved.is_some() || !self.recover.is_empty();
        let mut dock = false; let mut close = false;
        self.with_module(m, |s| {
            if !s.touched && s.baseline.is_some() && ctx.input(|i| !i.raw.dropped_files.is_empty() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::PointerButton { pressed: true, .. }))) { s.touched = true; }
            if !busy { for p in ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>()) { s.drop_popped(m, p); } }
            let has_file = !m.ext.is_empty();
            let game_keys = tabs::raw_keys_focused(&ctx);
            let (kss, ks, kf1) = if game_keys { (false, false, false) } else { (has_file && take_key(&ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::S), has_file && take_key(&ctx, egui::Modifiers::COMMAND, egui::Key::S), take_key(&ctx, egui::Modifiers::NONE, egui::Key::F1)) };
            if !busy && has_file { if kss { s.save_project(&ctx, true); } else if ks { s.save_project(&ctx, false); } }
            if !game_keys && take_key(&ctx, egui::Modifiers::COMMAND, egui::Key::W) { close = true; }
            if kf1 { s.help = !s.help; }
            if !game_keys && take_key(&ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P) { dock = true; }
            let dirty = s.popped[k].dirty_shown;
            egui::Panel::top("pop_head").exact_size(40.0).resizable(false).show_separator_line(false).frame(egui::Frame::NONE.fill(HEADER).inner_margin(egui::Margin::symmetric(10, 0))).show(ui, |ui| {
                let full = ui.max_rect(); theme::heat_lines(ui, full, 0.5);
                ui.painter().line_segment([full.left_bottom() - vec2(0.0, 0.5), full.right_bottom() - vec2(0.0, 0.5)], egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 122, 46, 60)));
                ui.horizontal_centered(|ui| {
                    let (br, _) = ui.allocate_exact_size(vec2(18.0, 12.0), egui::Sense::hover()); hearth::glazed_brick(ui.painter(), br.shrink(1.0), hearth::glaze(m.id), 0.8);
                    ui.label(egui::RichText::new(m.title).strong().color(theme::BONE));
                    let idx = s.tabs_of(m);
                    if idx.len() > 1 { ui.add_space(10.0); let titles: Vec<String> = idx.iter().map(|i| nice_title(s.tabs[*i].title())).collect(); let items: Vec<(usize, &str, &str)> = idx.iter().zip(titles.iter()).map(|(i, t)| (*i, t.as_str(), tab_blurb(s.tabs[*i].id()))).collect();
                        let mut cur = s.cur; if theme::segmented(ui, &mut cur, &items) { s.cur = cur; } }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.spacing_mut().item_spacing.x = 4.0;
                        if theme::quiet_button(ui, "Dock back", "Put this module back into the main window").clicked() { dock = true; }
                        if theme::quiet_button(ui, "Close", "Close this module (Ctrl+W); you are asked to save first if it has unsaved changes").clicked() { close = true; }
                        if has_file {
                            ui.add_space(6.0);
                            if ui.add_enabled(!busy, egui::Button::new(egui::RichText::new("Save").strong()).corner_radius(8.0).min_size(vec2(0.0, 28.0))).on_hover_text("Save this module's file (Ctrl+S here)").clicked() { s.save_project(&ctx, false); }
                            let name = s.project_path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
                            let tip = match &s.project_path { Some(p) => format!("{}\n{}", p.display(), if dirty { "Unsaved changes" } else { "All changes saved" }), None => "Not saved yet".to_string() };
                            ui.add(egui::Label::new(egui::RichText::new(&name).color(if dirty { theme::BONE } else { theme::BONE2 })).truncate()).on_hover_text(tip);
                            if dirty { let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover()); ui.painter().circle_filled(d.center(), 3.5, theme::EMBER_HI); }
                        } else { ui.label(egui::RichText::new("Saved automatically").small().color(theme::BONE3)); }
                    });
                });
            });
            s.shared.sync_events();
            let cur = s.cur; let crashed = s.popped[k].crashed.clone(); let (mut crash_now, mut card) = (false, 0u8);
            { let mut cx = cx!(s, dt); let all = &mut s.tabs;
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK0)).show(ui, |ui| { theme::heat_lines(ui, ui.max_rect(), 0.6); match &crashed {
                    Some(msg) => card = crash_card(ui, all[cur].title(), msg),
                    None => { let tab = &mut all[cur]; tabs::set_current_tab(tab.id()); crash_now = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.ui(ui, &mut cx))).is_err(); }
                } }); }
            if crashed.is_none() && !crash_now { s.shell_undo_tick(&ctx); }
            if crash_now { let msg = LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_else(|| "unknown error".into()); s.popped[k].crashed = Some(msg); s.autosave_now(true);
                notify(Level::Error, format!("{} hit a problem. Your project was saved for recovery; the other workspaces keep working.", s.tabs[cur].title())); }
            match card { 1 => s.popped[k].crashed = None, 2 => { s.tabs[cur] = s.fresh_tab(cur); s.popped[k].crashed = None; } _ => {} }
            s.shared.sync_events(); tabs::set_current_tab("");
            if s.baseline.is_none() && s.frame >= s.baseline_frame { s.baseline = Some(s.current_fp(true)); }
            if s.popped[k].dirty_at.elapsed() > Duration::from_millis(700) { s.popped[k].dirty_at = Instant::now(); s.popped[k].dirty_shown = s.dirty(false); }
        });
        if close { self.request(Act::CloseTab(m.id), &ctx); return false; }
        self.toasts(&ctx);
        dock
    }
}
fn popped_card(ui: &mut egui::Ui, title: &str) -> u8 {
    let mut out = 0;
    ui.vertical_centered(|ui| { ui.add_space(ui.available_height() * 0.32);
        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover()); pop_glyph(ui.painter(), r.center(), theme::BONE2);
        ui.add_space(6.0); ui.label(egui::RichText::new(format!("{title} is in its own window")).size(22.0).color(theme::BONE));
        ui.add_space(6.0); ui.label(egui::RichText::new("Keep working there; the other modules stay here.").color(theme::BONE2));
        ui.add_space(14.0);
        ui.horizontal(|ui| { ui.add_space((ui.available_width() - 250.0).max(0.0) / 2.0);
            if ui.add(egui::Button::new(egui::RichText::new("Focus window").strong()).fill(theme::ACTION_FILL).min_size(vec2(120.0, 30.0))).clicked() { out = 1; }
            if ui.add(egui::Button::new("Dock back").min_size(vec2(120.0, 30.0))).on_hover_text("Show it in this window again").clicked() { out = 2; } });
    });
    out
}

fn canon_fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    fn canon(v: &serde_json::Value, out: &mut String) {
        match v { serde_json::Value::Object(m) => { let mut ks: Vec<&String> = m.keys().collect(); ks.sort(); out.push('{'); for k in ks { out.push_str(k); out.push(':'); canon(&m[k], out); out.push(','); } out.push('}'); }
            serde_json::Value::Array(a) => { out.push('['); for x in a { canon(x, out); out.push(','); } out.push(']'); }
            x => out.push_str(&x.to_string()) }
    }
    let norm: Vec<(String, Vec<u8>)> = entries.iter().map(|(n, b)| { let c = if n.ends_with(".json") { serde_json::from_slice::<serde_json::Value>(b).ok().map(|v| { let mut s = String::new(); canon(&v, &mut s); s.into_bytes() }) } else { None }; (n.clone(), c.unwrap_or_else(|| b.clone())) }).collect();
    fingerprint(&norm)
}

const TAB_ACTIVE_EXTRA: f32 = 84.0;
const TAB_IDLE_EXTRA: f32 = 62.0;

fn tabs_that_fit(widths: &[f32], current: Option<usize>, room: f32, more: f32) -> Vec<usize> {
    let total: f32 = widths.iter().map(|w| w + 4.0).sum();
    if total <= room + 0.5 { return (0..widths.len()).collect(); }
    let mut left = room - more - current.map_or(0.0, |i| widths[i] + 4.0);
    let mut shown: Vec<usize> = vec![];
    for (index, width) in widths.iter().enumerate() {
        if Some(index) == current { continue; }
        if width + 4.0 > left { break; }
        left -= width + 4.0;
        shown.push(index);
    }
    if let Some(index) = current { shown.push(index); }
    if shown.is_empty() && !widths.is_empty() { shown.push(0); }
    shown.sort_unstable();
    shown
}

#[cfg(test)]
mod tab_fit {
    use super::tabs_that_fit;
    #[test] fn every_tab_shows_when_there_is_room() { assert_eq!(tabs_that_fit(&[90.0, 90.0, 90.0], Some(1), 400.0, 58.0), vec![0, 1, 2]); }
    #[test] fn the_open_module_always_stays_on_the_bar() { assert_eq!(tabs_that_fit(&[90.0, 90.0, 90.0, 90.0], Some(3), 260.0, 58.0), vec![0, 3]); assert_eq!(tabs_that_fit(&[90.0, 120.0], Some(1), 60.0, 58.0), vec![1]); assert_eq!(tabs_that_fit(&[200.0, 90.0], None, 100.0, 58.0), vec![0]); }
}

#[cfg(test)]
mod shots {
    use super::*;
    use eframe::{wgpu, App};
    #[test] #[ignore] fn ui_shots() {
        let Ok(dir) = crate::dev_env("KILN_SHOTS") else { return }; std::fs::create_dir_all(&dir).unwrap();
        let (w, h): (u32, u32) = (crate::dev_env("KILN_SHOT_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1600), crate::dev_env("KILN_SHOT_H").ok().and_then(|v| v.parse().ok()).unwrap_or(900));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
                let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue: queue.clone(), target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, format, Default::default()))) };
        let ctx = egui::Context::default(); let mut cc = eframe::CreationContext::_new_kittest(ctx.clone()); cc.wgpu_render_state = Some(rs.clone());
        let mut app = Shell::new(&cc, None, None, None, None, None);
        let mut frame = eframe::Frame::_new_kittest();
        let render = |a: &mut dyn App, name: &str, frame: &mut eframe::Frame| {
            let mut out = None;
            for f in 0..8 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))), time: Some(f as f64 * 0.033), ..Default::default() }; out = Some(ctx.run_ui(input, |ui| a.ui(ui, frame))); if f < 7 { let o = out.as_mut().unwrap(); { let mut r = rs.renderer.write(); for (tid, ds) in &o.textures_delta.set { for d in ds.iter() { r.update_texture(&device, &queue, *tid, d); } } } o.textures_delta.clear(); } }
            let mut o = out.unwrap(); { let mut r = rs.renderer.write(); for (tid, ds) in &o.textures_delta.set { for d in ds.iter() { r.update_texture(&device, &queue, *tid, d); } } } o.textures_delta.clear(); let prims = ctx.tessellate(o.shapes, 1.0); let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
            let view = tex.create_view(&Default::default()); let mut enc = device.create_command_encoder(&Default::default());
            { let mut r = rs.renderer.write(); r.update_buffers(&device, &queue, &mut enc, &prims, &sd);
              let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
              r.render(&mut pass.forget_lifetime(), &prims, &sd); }
            let stride = (w * 4 + 255) & !255; let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            queue.submit([enc.finish()]); let slice = buf.slice(..); slice.map_async(wgpu::MapMode::Read, |_| {}); let _ = device.poll(wgpu::PollType::wait_indefinitely());
            let data = slice.get_mapped_range().unwrap(); let mut px = Vec::with_capacity((w * h * 4) as usize); for y in 0..h { let row = &data[(y * stride) as usize..(y * stride + w * 4) as usize]; for c in row.chunks(4) { px.extend_from_slice(&[c[2], c[1], c[0], 255]); } }
            image::save_buffer(format!("{dir}/{name}.png"), &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
        };
        if crate::dev_env("KILN_SHOT_WALL").is_ok() { app.prefs.wall = crate::dev_env("KILN_SHOT_WALL").unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(String::from).collect(); for kv in crate::dev_env("KILN_SHOT_RECENT").unwrap_or_default().split(',').filter(|x| x.contains(':')) { let (m, f) = kv.split_once(':').unwrap_or_default(); app.prefs.recent_by.entry(m.to_string()).or_default().push(f.to_string()); }
            for t in crate::dev_env("KILN_SHOT_OPEN").unwrap_or_default().split(',') { if let Some(m) = suite::module(t) { app.open.push(m); } }
            app.switch_to(None); render(&mut app, "wall", &mut frame); return; }
        let only = crate::dev_env("KILN_SHOT_TABS").ok();
        let sample = crate::dev_env("KILN_SHOT_SAMPLE").is_ok();
        for i in 0..app.tabs.len() { let id = app.tabs[i].id(); if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) { continue; }
            if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) { app.switch_to(Some(m)); } app.cur = i; if sample { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let t = &mut app.tabs[i]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.test_scenario(&mut cx))); }
            render(&mut app, id, &mut frame);
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
pub(crate) mod dogfood;

#[cfg(test)]
mod audit {
    use super::*;
    use eframe::{wgpu, App};
    fn setup() -> (egui::Context, egui_wgpu::RenderState, Shell, eframe::Frame) {
        unsafe { std::env::set_var("KILN_AUDIO", "off"); }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()); let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let f = wgpu::TextureFormat::Bgra8Unorm; let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue, target_format: f, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, f, Default::default()))) };
        let ctx = egui::Context::default(); let mut cc = eframe::CreationContext::_new_kittest(ctx.clone()); cc.wgpu_render_state = Some(rs.clone()); crate::shell::audit_hook(); let app = Shell::new(&cc, None, None, None, None, None); (ctx, rs, app, eframe::Frame::_new_kittest())
    }
    #[test] #[ignore] fn write_example() {
        let id = std::env::var("KILN_EXAMPLE").expect("KILN_EXAMPLE"); let out = std::path::PathBuf::from(std::env::var("KILN_EXAMPLE_OUT").expect("KILN_EXAMPLE_OUT"));
        let m = suite::module(&id).expect("module"); let (ctx, _rs, mut app, mut frame) = setup();
        let mut input = egui::RawInput::default(); input.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0)));
        app.switch_to(Some(m)); app.reset_scope(); app.shared.reset(); app.project_path = None;
        for _ in 0..3 { let _ = ctx.run_ui(input.clone(), |ui| app.ui(ui, &mut frame)); }
        { let i = app.cur; let mut cx = cx!(app, 0.016); app.tabs[i].make_example(&mut cx); }
        for _ in 0..6 { let _ = ctx.run_ui(input.clone(), |ui| app.ui(ui, &mut frame)); }
        app.quiet_save = true; std::fs::create_dir_all(&out).unwrap();
        let file = out.join(format!("{id}.{}", m.ext)); assert!(app.save_to(file.clone()), "{id} did not save");
        let entries = crate::project::read_zip(&file).unwrap(); let own: Vec<&String> = entries.keys().filter(|k| k.contains('/') && !k.starts_with("shared/")).collect();
        println!("{id}: {} bytes, parts {:?}", std::fs::metadata(&file).unwrap().len(), own);
        assert!(!own.is_empty(), "{id}: the example holds nothing of its own");
    }
    #[test] #[ignore] fn every_example_opens_with_its_work() {
        let (ctx, _rs, mut app, mut frame) = setup(); let dir = std::env::temp_dir().join(format!("kiln-open-examples-{}", std::process::id()));
        crate::examples::write_all(&dir).unwrap();
        let mut input = egui::RawInput::default(); input.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0)));
        let mut bad = vec![];
        for (id, _, _) in crate::examples::ALL {
            let m = suite::module(id).unwrap(); app.switch_to(Some(m)); app.shared.reset();
            for _ in 0..2 { let _ = ctx.run_ui(input.clone(), |ui| app.ui(ui, &mut frame)); }
            let file = crate::examples::file_in(&dir, id).unwrap(); let _ = crate::project::take_damage();
            if !app.open_project(&file, true) { bad.push(format!("{id}: did not open")); continue; }
            for _ in 0..4 { let _ = ctx.run_ui(input.clone(), |ui| app.ui(ui, &mut frame)); }
            if app.project_path.is_none() { bad.push(format!("{id}: damaged")); }
            let (entries, _) = app.collect_entries(); if !entries.iter().any(|(k, _)| k.contains('/') && !k.starts_with("shared/") && !k.starts_with("sounds/")) { bad.push(format!("{id}: came back empty")); }
        }
        let _ = std::fs::remove_dir_all(dir); assert!(bad.is_empty(), "{bad:?}");
    }
    struct Rng(u64); impl Rng { fn n(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn r(&mut self, k: u64) -> u64 { self.n() % k.max(1) } fn f(&mut self, k: f32) -> f32 { (self.n() % 100000) as f32 / 100000.0 * k } }
    const KEYS: &[egui::Key] = { use egui::Key::*; &[A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z, Num0, Num1, Num2, Num3, Num4, Num7, Escape, Enter, Tab, Space, Delete, Backspace, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Home, End, PageUp, PageDown, F1, F2, Slash, Equals, Minus, Plus] };
    #[test] #[ignore] fn monkey() {
        let frames: u64 = crate::dev_env("KILN_MONKEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(1500); let seed0: u64 = crate::dev_env("KILN_MONKEY_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1); let only = crate::dev_env("KILN_SHOT_TABS").ok();
        let (ctx, rs, mut app, mut frame) = setup(); let mut seen = std::collections::HashSet::new(); let mut total = 0; let sizes = [(1600.0f32, 900.0f32), (1280.0, 720.0), (800.0, 500.0), (320.0, 240.0)];
        let mut when = 100.0f64; for t in 0..app.tabs.len() { let id = app.tabs[t].id(); if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) { continue; } println!("MONKEY {id}"); app.cur = t;
            { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tb = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.test_scenario(&mut cx))); }
            if id == "rig2d" {
                let dir = std::env::temp_dir().join(format!("kiln_monkey_{}", std::process::id())); let _ = std::fs::create_dir_all(&dir);
                let mut idle = |app: &mut Shell, n: usize| { for k in 0..n { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))), time: Some(k as f64 * 0.03), ..Default::default() }; let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); std::thread::sleep(std::time::Duration::from_millis(5)); } };
                for n in 0..3u8 { let p = dir.join(format!("layer{n}.png")); let px: Vec<u8> = (0..128 * 128).flat_map(|i: u32| [(i % 251) as u8, n * 90, 120, if (i % 128) > 20 && (i / 128) > 20 { 255 } else { 0 }]).collect(); image::save_buffer(&p, &px, 128, 128, image::ExtendedColorType::Rgba8).unwrap(); app.open_path(p); idle(&mut app, 80); }
                let _ = std::fs::remove_dir_all(&dir); println!("rig open: {}", app.tabs[t].ready()); }
            let mut rng = Rng(seed0.wrapping_mul(0x9E3779B97F4A7C15) ^ (t as u64 + 1)); let (mut pos, mut down) = (egui::pos2(800.0, 450.0), false); let mut queue: std::collections::VecDeque<Vec<egui::Event>> = Default::default(); let mut last = String::new();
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
                let evs = format!("{:?}", input.events); let t0 = Instant::now(); let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); })); let ms = t0.elapsed().as_millis(); if ms > 400 { println!("SLOW {id} frame {f}: {ms} ms after {last} / {evs}"); }
                let msg = if run.is_err() { Some(("SHELL".to_string(), LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default())) } else { app.crashed.take().map(|c| (app.tabs[c.0].id().to_string(), c.1)) };
                if let Some((who, m)) = msg { total += 1; let key = m.lines().take(7).collect::<Vec<_>>().join(" | "); if seen.insert(key.clone()) { println!("CRASH {who} frame {f} after {last}: {key}"); } let i = app.tabs.iter().position(|x| x.id() == who).unwrap_or(t); app.tabs[i] = make_tab(i, &app.gpu, &rs); }
                if crate::dev_env("KILN_MONKEY_STRICT").is_ok() && total > 0 { break; }
            } }
        println!("MONKEY DONE crashes {total} unique {}", seen.len());
    }
    #[test] #[ignore] fn hostile_files() {
        let (ctx, rs, mut app, mut frame) = setup(); let dir = std::env::temp_dir().join(format!("kiln_hostile_{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        for t in 0..app.tabs.len() { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tb = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.test_scenario(&mut cx))); }
        let mut good = None; { let mut cx_entries = app.collect_entries(); cx_entries.0.extend(encode_shared(cx_entries.1)); let p = dir.join("good.kiln"); project::write_zip(&p, &cx_entries.0).unwrap(); good = std::fs::read(&p).ok().or(good); }
        let good = good.unwrap(); let mut cases: Vec<(String, Vec<u8>)> = vec![("empty.kiln".into(), vec![]), ("junk.kiln".into(), vec![0x55; 4096]), ("half.kiln".into(), good[..good.len() / 2].to_vec()), ("x.png".into(), vec![0x89, b'P', b'N', b'G', 0, 0, 0]), ("x.psd".into(), b"8BPS\0\0junk".to_vec()), ("x.clip".into(), b"CSFCHUNKjunk".to_vec()), ("x.glb".into(), b"glTF\x02\0\0\0junkjunk".to_vec()), ("x.gltf".into(), b"{not json".to_vec()), ("x.wav".into(), b"RIFFjunk".to_vec()), ("x.mp3".into(), vec![0xff; 100]), ("x.kdlg".into(), b"{}".to_vec()), ("x.mid".into(), b"MThd".to_vec()), ("x.gdshader".into(), vec![0xff, 0xfe, 0x00]), ("x.tres".into(), vec![0; 10])];
        { let entries = project::read_zip(&dir.join("good.kiln")).unwrap(); let names: Vec<String> = entries.keys().cloned().collect(); for n in names.iter().take(400) { for mode in 0..3 { let mut e: Vec<(String, Vec<u8>)> = entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect(); for x in e.iter_mut() { if x.0 == *n { x.1 = match mode { 0 => b"{\"nonsense\": [1, 2".to_vec(), 1 => x.1[..x.1.len() / 2].to_vec(), _ => { let mut v = x.1.clone(); let l = v.len(); for i in (0..l).step_by(l / 40 + 1) { v[i] ^= 0x5a; } v } }; } } let p = dir.join(format!("bad{mode}_{}.kiln", n.replace('/', "_"))); project::write_zip(&p, &e).unwrap(); cases.push((p.file_name().unwrap().to_string_lossy().to_string(), std::fs::read(&p).unwrap())); } } }
        println!("HOSTILE {} cases", cases.len());
        for (n, b) in cases { let p = dir.join(&n); std::fs::write(&p, &b).unwrap(); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { if n.ends_with(".kiln") { app.open_project(&p, true); } else { app.open_path(p.clone()); } for f in 0..3 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(f as f64 * 0.03), ..Default::default() }; let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); } })); if r.is_err() { println!("HOSTILE CRASH {n}: {}", LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default().lines().next().unwrap_or("")); } if n.starts_with("bad") && !n.contains("kiln.json") && app.project_path.is_some() { println!("HOSTILE SILENT {n}"); } if let Some(m) = LAST_PANIC.lock().ok().and_then(|mut g| g.take()) { println!("HOSTILE PANIC {}: {}", n.split('_').next().unwrap_or(""), m.lines().take(2).collect::<Vec<_>>().join(" | ")); } if let Some(c) = app.crashed.take() { println!("HOSTILE TAB CRASH {n} in {}: {}", app.tabs[c.0].id(), c.1.lines().next().unwrap_or("")); app.tabs[c.0] = make_tab(c.0, &app.gpu, &app.rs); } }
        let _ = std::fs::remove_dir_all(&dir); println!("HOSTILE DONE");
    }
    #[test] #[ignore] fn opening_a_second_file_keeps_its_own_pictures() {
        let (ctx, _rs, mut app, mut frame) = setup(); let dir = std::env::temp_dir().join(format!("kiln_clash_{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        let m = suite::module("paint").unwrap(); app.switch_to(Some(m)); app.open.retain(|o| o.id == "paint");
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
        let mut make = |app: &mut Shell, colour: u8, name: &str| -> std::path::PathBuf {
            app.reset_scope(); app.shared.reset(); app.shared.add_texture(name, 4, 4, vec![colour; 64]); app.shared.sync_events(); app.project_path = None;
            for _ in 0..3 { let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| app.ui(ui, &mut frame)); }
            let path = dir.join(format!("{name}.kpaint")); app.quiet_save = true; assert!(app.save_to(path.clone())); path
        };
        let first = make(&mut app, 40, "grass"); let second = make(&mut app, 200, "stone");
        for (path, colour, name) in [(&first, 40u8, "grass"), (&second, 200, "stone"), (&first, 40, "grass")] {
            assert!(app.open_project(path, true), "{name} did not open");
            let held = app.shared.textures.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("{name} lost its picture"));
            assert!(held.rgba.iter().all(|v| *v == colour), "{name} shows another file's picture");
            assert_eq!(app.project_path.as_deref(), Some(path.as_path()));
        }
        app.open.push(suite::module("model").unwrap());
        assert!(app.open_project(&second, true), "the second file did not open beside another module");
        for (colour, name) in [(40u8, "grass"), (200, "stone")] {
            assert!(app.shared.textures.iter().any(|t| t.name == name && t.rgba.iter().all(|v| *v == colour)), "{name} is missing with two modules open");
        }
        let mut numbers: Vec<u32> = app.shared.textures.iter().map(|t| t.id).collect(); numbers.sort_unstable(); numbers.dedup();
        assert_eq!(numbers.len(), app.shared.textures.len(), "two pictures share a number");
        assert_eq!(app.project_path.as_deref(), Some(second.as_path()));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test] #[ignore] fn command_search_opens_in_any_window_size() {
        let (ctx, _rs, mut app, mut frame) = setup(); let m = suite::module("paint").unwrap(); app.switch_to(Some(m));
        let mut when = 1.0f64; let mut crashed: Vec<String> = vec![];
        for width in [160.0f32, 240.0, 320.0, 520.0, 1280.0] { for step in 0..60 {
            let height = 60.0 + step as f32 * 8.0;
            for round in 0..4 {
                when += 0.05;
                let events = if round == 0 { vec![egui::Event::Key { key: egui::Key::K, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }] } else { vec![] };
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))), time: Some(when), events, ..Default::default() };
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); }));
                if ran.is_err() { crashed.push(format!("{width}x{height}: {}", LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default())); break; }
            }
            if crashed.is_empty() {
                assert!(app.palette.is_some(), "the search did not open at {width}x{height}");
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                let edge = (width + (width - 40.0).clamp(160.0, 480.0).min(width)) * 0.5;
                'grab: for back in [2.0f32, 6.0, 10.0, 14.0, 20.0] { for spot in 0..24 {
                    let from = egui::pos2(edge - back, height * spot as f32 / 24.0 + 2.0); let to = from + egui::vec2(0.0, 25.0);
                    let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                    let typed = vec![egui::Event::Text("zzzzqqqq".into()), egui::Event::PointerMoved(from + egui::vec2(0.0, 1.0))];
                    for events in [vec![egui::Event::PointerMoved(from)], vec![button(from, true)], typed, vec![egui::Event::PointerMoved(to)], vec![], vec![button(to, false)], std::iter::repeat_n(egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }, 8).collect(), vec![]] {
                        if app.palette.is_none() { break 'grab; }
                        when += 0.05;
                        let held = events.iter().any(|e| matches!(e, egui::Event::PointerMoved(at) if *at == to));
                        let screen = if held { egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, (from.y - 20.0).max(40.0))) } else { area };
                        let input = egui::RawInput { screen_rect: Some(screen), time: Some(when), events, ..Default::default() };
                        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); }));
                        if ran.is_err() { crashed.push(format!("{width}x{height} dragging at {from:?}: {}", LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default())); break 'grab; }
                    }
                } }
            }
            if !crashed.is_empty() { break; }
            app.palette = None;
        } if !crashed.is_empty() { break; } }
        assert!(crashed.is_empty(), "{}", crashed.join("\n"));
    }
    #[test] #[ignore] fn small_click_targets() {
        let (ctx, rs, mut app, mut frame) = setup(); ctx.enable_accesskit(); let mut report: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
        for t in 0..app.tabs.len() { let id = app.tabs[t].id(); if id == "engine" { continue; }
            if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) { app.switch_to(Some(m)); } app.cur = t;
            for stage in 0..2 {
                if stage == 1 { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tab = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.test_scenario(&mut cx))); }
                let mut last = None;
                for f in 0..5 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 850.0))), time: Some((stage * 10 + f) as f64 * 0.05), ..Default::default() }; last = Some(ctx.run_ui(input, |ui| app.ui(ui, &mut frame))); }
                let Some(update) = last.and_then(|o| o.platform_output.accesskit_update) else { continue };
                for (_, node) in &update.nodes {
                    if !matches!(node.role(), egui::accesskit::Role::Button | egui::accesskit::Role::CheckBox | egui::accesskit::Role::RadioButton | egui::accesskit::Role::Tab) { continue; }
                    let Some(b) = node.bounds() else { continue };
                    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
                    if w <= 0.5 || h <= 0.5 || b.y0 < 80.0 || (w >= 15.5 && h >= 15.5) { continue; }
                    report.entry(id.to_string()).or_default().insert(format!("{w:.0}x{h:.0} {:?}", node.label().unwrap_or("(no name)")));
                }
            }
        }
        for (id, list) in &report { println!("SMALL {id} ({}): {}", list.len(), list.iter().take(8).cloned().collect::<Vec<_>>().join(", ")); }
        println!("SMALL DONE");
    }
    #[test] #[ignore] fn project_round_trip() {
        let (ctx, rs, mut app, mut frame) = setup(); let dir = std::env::temp_dir().join(format!("kiln_rt_{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        for t in 0..app.tabs.len() { let g = app.gpu.clone(); let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 }; let tb = &mut app.tabs[t]; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.test_scenario(&mut cx))); }
        for f in 0..3 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(f as f64 * 0.03), ..Default::default() }; let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); }
        let snapshot = |app: &mut Shell| -> Vec<(String, Vec<u8>)> { let (mut e, t) = app.collect_entries(); e.extend(encode_shared(t)); e.sort_by(|a, b| a.0.cmp(&b.0)); e };
        let a = snapshot(&mut app); let p = dir.join("rt.kiln"); project::write_zip(&p, &a).unwrap(); assert!(app.open_project(&p, true)); for f in 0..3 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(f as f64 * 0.03), ..Default::default() }; let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)); } let b = snapshot(&mut app);
        let (ma, mb): (HashMap<_, _>, HashMap<_, _>) = (a.iter().cloned().collect(), b.iter().cloned().collect()); println!("ROUNDTRIP {} entries", a.len()); for k in ma.keys() { match mb.get(k) { None => println!("LOST {k}"), Some(v) if *v != ma[k] && serde_json::from_slice::<serde_json::Value>(v).ok().is_some_and(|x| serde_json::from_slice::<serde_json::Value>(&ma[k]).ok().is_some_and(|y| x == y)) => {}
                Some(v) if *v != ma[k] => { let i = v.iter().zip(ma[k].iter()).position(|(x, y)| x != y).unwrap_or(0); let w = |b: &[u8]| String::from_utf8_lossy(&b[i.saturating_sub(60)..(i + 60).min(b.len())]).to_string(); println!("CHANGED {k} ({} -> {} bytes)\n  A {}\n  B {}", ma[k].len(), v.len(), w(&ma[k]), w(v)); } _ => {} } } for k in mb.keys() { if !ma.contains_key(k) { println!("NEW {k}"); } } println!("ROUNDTRIP DONE"); let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tutorial {
    use super::*;
    use eframe::{wgpu, App};
    use serde_json::{json, Value};
    struct W { label: String, rect: egui::Rect, sel: bool }
    #[test] #[ignore] fn tutorial_shots() {
        let Ok(script) = crate::dev_env("KILN_TUT") else { return }; let dir = crate::dev_env("KILN_TUT_OUT").unwrap(); std::fs::create_dir_all(&dir).unwrap();
        unsafe { std::env::set_var("KILN_AUDIO", "off"); }
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(&script).unwrap()).unwrap();
        let (w, h): (u32, u32) = (sc["size"][0].as_u64().unwrap_or(1440) as u32, sc["size"][1].as_u64().unwrap_or(900) as u32);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue: queue.clone(), target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, format, Default::default()))) };
        let ctx = egui::Context::default(); let mut cc = eframe::CreationContext::_new_kittest(ctx.clone()); cc.wgpu_render_state = Some(rs.clone());
        let mut app = Shell::new(&cc, None, None, None, None, None); let mut frame = eframe::Frame::_new_kittest();
        ctx.enable_accesskit(); let seen: std::cell::RefCell<Vec<W>> = Default::default();
        let mut t = 0.0f64; let mut pos = egui::pos2(w as f32 / 2.0, h as f32 / 2.0);
        let rec: std::cell::RefCell<Option<(String, Vec<Value>, egui::Pos2, bool)>> = Default::default();
        let mut step = |app: &mut Shell, ev: Vec<egui::Event>, mods: egui::Modifiers, shot: Option<String>| {
            let shot = { let mut g = rec.borrow_mut(); match g.as_mut() { Some((name, fr, p, down)) => { let mut click = false; let mut keys = vec![];
                for e in &ev { match e { egui::Event::PointerMoved(q) => *p = *q, egui::Event::PointerButton { pressed, pos, .. } => { *p = *pos; if *pressed { click = true; } *down = *pressed; } egui::Event::Key { key, pressed: true, .. } => keys.push(key.name().to_string()), egui::Event::PointerGone => *p = egui::pos2(-100.0, -100.0), _ => {} } }
                let m = [mods.ctrl.then_some("Ctrl"), mods.shift.then_some("Shift"), mods.alt.then_some("Alt")].into_iter().flatten().collect::<Vec<_>>();
                fr.push(json!({"p": [p.x, p.y], "down": *down, "click": click, "keys": keys, "mods": m})); Some(format!("{dir}/{name}/{:04}.png", fr.len() - 1)) } None => shot } };
            t += 1.0 / 30.0; let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))), time: Some(t), events: { let mut e = vec![egui::Event::ModifiersChanged(mods)]; e.extend(ev); e }, ..Default::default() };
            let mut o = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
            if let Some(u) = o.platform_output.accesskit_update.take() { *seen.borrow_mut() = u.nodes.iter().filter_map(|(_, n)| { let label = n.label().map(|x| x.to_string()).or_else(|| n.value().map(|x| x.to_string()))?; let b = n.bounds()?; let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)); (!label.trim().is_empty() && rect.area() > 4.0 && rect.max.x > 0.0 && rect.max.y > 0.0 && rect.min.x < w as f32 && rect.min.y < h as f32).then(|| W { label: label.trim().to_string(), rect, sel: n.is_selected() == Some(true) || n.toggled() == Some(egui::accesskit::Toggled::True) }) }).collect(); }
            let mut r = rs.renderer.write(); for (tid, ds) in &o.textures_delta.set { for d in ds.iter() { r.update_texture(&device, &queue, *tid, d); } }
            o.textures_delta.clear();
            if let Some(path) = shot {
                let prims = ctx.tessellate(o.shapes, 1.0); let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
                let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
                let view = tex.create_view(&Default::default()); let mut enc = device.create_command_encoder(&Default::default());
                { r.update_buffers(&device, &queue, &mut enc, &prims, &sd);
                  let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                  r.render(&mut pass.forget_lifetime(), &prims, &sd); }
                let stride = (w * 4 + 255) & !255; let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
                queue.submit([enc.finish()]); let slice = buf.slice(..); slice.map_async(wgpu::MapMode::Read, |_| {}); let _ = device.poll(wgpu::PollType::wait_indefinitely());
                let data = slice.get_mapped_range().unwrap(); let mut px = Vec::with_capacity((w * h * 4) as usize); for y in 0..h { let row = &data[(y * stride) as usize..(y * stride + w * 4) as usize]; for c in row.chunks(4) { px.extend_from_slice(&[c[2], c[1], c[0], 255]); } }
                image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
            }
        };
        let widgets = |_ctx: &egui::Context| -> Vec<W> { seen.borrow().iter().map(|x| W { label: x.label.clone(), rect: x.rect, sel: x.sel }).collect() };
        let find = |ctx: &egui::Context, q: &Value| -> Option<egui::Rect> {
            if let Some(a) = q.get("rect").and_then(|r| r.as_array()) { let f: Vec<f32> = a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect(); return Some(egui::Rect::from_min_size(egui::pos2(f[0], f[1]), egui::vec2(f[2], f[3]))); }
            let name = q.as_str().or_else(|| q.get("label").and_then(|x| x.as_str()))?.to_lowercase(); let ws = widgets(ctx);
            let mut hits: Vec<&W> = ws.iter().filter(|x| x.label.to_lowercase() == name).collect();
            if hits.is_empty() { hits = ws.iter().filter(|x| x.label.to_lowercase().starts_with(&name)).collect(); }
            if hits.is_empty() { hits = ws.iter().filter(|x| x.label.to_lowercase().contains(&name)).collect(); }
            if let Some(n) = q.get("near").and_then(|x| x.as_array()) { let p = egui::pos2(n[0].as_f64().unwrap() as f32, n[1].as_f64().unwrap() as f32); hits.sort_by(|a, b| a.rect.center().distance(p).total_cmp(&b.rect.center().distance(p))); }
            let n = q.get("nth").and_then(|x| x.as_u64()).unwrap_or(0) as usize; hits.get(n).map(|x| x.rect)
        };
        let mods_of = |v: &Value| -> egui::Modifiers { let s = v.get("mods").and_then(|x| x.as_str()).unwrap_or("").to_lowercase(); egui::Modifiers { shift: s.contains("shift"), ctrl: s.contains("ctrl"), command: s.contains("ctrl"), alt: s.contains("alt"), mac_cmd: false } };
        let p_of = |v: &Value| egui::pos2(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32);
        let mut marks = serde_json::Map::new();
        let glide = |from: egui::Pos2, to: egui::Pos2, app: &mut Shell, step: &mut dyn FnMut(&mut Shell, Vec<egui::Event>, egui::Modifiers, Option<String>), on: bool| { if !on || from.distance(to) < 2.0 { return; } let n = (from.distance(to) / 40.0).clamp(8.0, 22.0) as usize; for i in 1..=n { let k = i as f32 / n as f32; let e = k * k * (3.0 - 2.0 * k); step(app, vec![egui::Event::PointerMoved(from + (to - from) * e)], Default::default(), None); } };
        for _ in 0..10 { step(&mut app, vec![], Default::default(), None); }
        for (k, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let m = mods_of(s); let idle = |n: usize, app: &mut Shell, step: &mut dyn FnMut(&mut Shell, Vec<egui::Event>, egui::Modifiers, Option<String>)| for _ in 0..n { step(app, vec![], Default::default(), None); };
            if let Some(id) = s.get("open").and_then(|x| x.as_str()) { if let Some(md) = suite::MODULES.iter().find(|md| md.tabs.contains(&id)) { app.switch_to(Some(md)); } app.cur = app.tabs.iter().position(|x| x.id() == id).unwrap(); idle(20, &mut app, &mut step); }
            let target = s.get("click").or(s.get("rclick")).or(s.get("dclick")).or(s.get("hover"));
            if let Some(q) = target { let p = match q { Value::Array(_) => p_of(q), _ => match find(&ctx, q) { Some(r) => r.center(), None => { let names: Vec<String> = widgets(&ctx).into_iter().map(|x| x.label).collect(); panic!("step {k}: no widget {q} among {names:?}") } } };
                let on = rec.borrow().is_some(); glide(pos, p, &mut app, &mut step, on); if on { idle(4, &mut app, &mut step); }
                pos = p; let button = if s.get("rclick").is_some() { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                step(&mut app, vec![egui::Event::PointerMoved(p)], m, None); step(&mut app, vec![egui::Event::PointerMoved(p)], m, None);
                if s.get("hover").is_none() { for _ in 0..if s.get("dclick").is_some() { 2 } else { 1 } { step(&mut app, vec![egui::Event::PointerButton { pos: p, button, pressed: true, modifiers: m }], m, None); step(&mut app, vec![egui::Event::PointerButton { pos: p, button, pressed: false, modifiers: m }], m, None); } }
                idle(4, &mut app, &mut step); }
            if let Some(d) = s.get("drag") { let (a, b) = (p_of(&d[0]), p_of(&d[1])); let button = if s.get("button").and_then(|x| x.as_str()) == Some("middle") { egui::PointerButton::Middle } else if s.get("button").and_then(|x| x.as_str()) == Some("right") { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                let on = rec.borrow().is_some(); glide(pos, a, &mut app, &mut step, on); if on { idle(4, &mut app, &mut step); } let ns = s.get("steps").and_then(|x| x.as_u64()).unwrap_or(14) as usize;
                step(&mut app, vec![egui::Event::PointerMoved(a)], m, None); step(&mut app, vec![egui::Event::PointerButton { pos: a, button, pressed: true, modifiers: m }], m, None);
                for i in 1..=ns { let q = a + (b - a) * (i as f32 / ns as f32); step(&mut app, vec![egui::Event::PointerMoved(q)], m, None); }
                step(&mut app, vec![egui::Event::PointerButton { pos: b, button, pressed: false, modifiers: m }], m, None); pos = b; idle(4, &mut app, &mut step); }
            if let Some(mv) = s.get("move") { let on = rec.borrow().is_some(); glide(pos, p_of(mv), &mut app, &mut step, on); pos = p_of(mv); step(&mut app, vec![egui::Event::PointerMoved(pos)], m, None); idle(3, &mut app, &mut step); }
            if let Some(sc) = s.get("scroll") { step(&mut app, vec![egui::Event::PointerMoved(pos), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, source: egui::MouseWheelSource::Unknown, delta: egui::vec2(0.0, sc.as_f64().unwrap() as f32), phase: egui::TouchPhase::Move, modifiers: m }], m, None); idle(3, &mut app, &mut step); }
            if let Some(keys) = s.get("key") { for kn in keys.as_str().unwrap().split(' ') { let key = egui::Key::from_name(kn).unwrap_or_else(|| panic!("key {kn}"));
                step(&mut app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }], m, None); step(&mut app, vec![egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m }], m, None); } idle(4, &mut app, &mut step); }
            if let Some(tx) = s.get("text").and_then(|x| x.as_str()) { step(&mut app, vec![egui::Event::Text(tx.into())], m, None); idle(2, &mut app, &mut step); }
            if let Some(nm) = s.get("rec").and_then(|x| x.as_str()) { std::fs::create_dir_all(format!("{dir}/{nm}")).unwrap(); *rec.borrow_mut() = Some((nm.to_string(), vec![], pos, false)); }
            if s.get("stop").is_some() { if let Some((nm, fr, _, _)) = rec.borrow_mut().take() { std::fs::write(format!("{dir}/{nm}/frames.json"), serde_json::to_string(&fr).unwrap()).unwrap(); println!("REC {nm} {}", fr.len()); } }
            if let Some(n) = s.get("wait").and_then(|x| x.as_u64()) { idle(n as usize, &mut app, &mut step); }
            if let Some(name) = s.get("shot").and_then(|x| x.as_str()) {
                if s.get("away").is_some() { step(&mut app, vec![egui::Event::PointerGone], Default::default(), None); }
                idle(6, &mut app, &mut step); step(&mut app, vec![], Default::default(), Some(format!("{dir}/{name}.png")));
                let mut list = vec![]; for q in s.get("mark").and_then(|x| x.as_array()).cloned().unwrap_or_default() { match find(&ctx, &q) { Some(r) => list.push(json!({"q": q, "r": [r.min.x, r.min.y, r.width(), r.height()]})), None => panic!("shot {name}: mark {q} not found") } }
                let all: Vec<Value> = widgets(&ctx).into_iter().map(|x| json!([x.label, x.rect.min.x.round(), x.rect.min.y.round(), x.rect.width().round(), x.rect.height().round(), x.sel])).collect();
                marks.insert(name.into(), json!({"marks": list, "all": all})); println!("SHOT {name}"); std::fs::write(format!("{dir}/marks.json"), serde_json::to_string(&Value::Object(marks.clone())).unwrap()).unwrap();
            }
        }
        std::fs::write(format!("{dir}/marks.json"), serde_json::to_string(&Value::Object(marks)).unwrap()).unwrap();
    }
}
