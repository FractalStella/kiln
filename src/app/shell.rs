use crate::ui::window;
use crate::{
    app::inject::Script,
    gpu::Gpu,
    hearth,
    home,
    // Named tabs here: the shell has its own `modules` submodule (module list and instances).
    modules::{self as tabs, *},
    project,
    suite::{self, Module},
    theme,
};
use eframe::{egui, egui_wgpu};
use egui::vec2;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
macro_rules! cx {
    ($s:ident, $dt:expr) => {
        TabCtx { gpu: &$s.gpu, rs: &$s.rs, shared: &mut $s.shared, dt: $dt }
    };
}

mod prefs;
mod tab_table;
#[allow(unused_imports)]
use prefs::*;
pub use prefs::{Prefs, data_dir, restore_geometry, seed_test_build_dir};
use tab_table::tab_blurb;
pub(crate) use tab_table::tab_title;
mod modules;
#[allow(unused_imports)]
use modules::*;
mod saving;
#[allow(unused_imports)]
use saving::*;
mod project_io;
#[allow(unused_imports)]
use project_io::*;
mod windows;
#[allow(unused_imports)]
use windows::*;
mod tab_strip;
#[allow(unused_imports)]
use tab_strip::*;
mod menus;
mod prefs_window;
mod usage_window;
#[allow(unused_imports)]
use menus::*;
mod home_screen;
mod undo;
#[allow(unused_imports)]
use undo::*;

const AUTOSAVE_EVERY: Duration = Duration::from_secs(120);
const TAB_H: f32 = 36.0;
fn tab_shape(p: &egui::Painter, r: egui::Rect, on: bool, hot: bool, accent: egui::Color32) {
    let r = r.shrink2(vec2(0.0, 1.0));
    if on {
        p.rect_filled(r, 8.0, theme::DOCK);
        p.rect_filled(
            egui::Rect::from_center_size(egui::pos2(r.center().x, r.bottom() - 1.5), vec2((r.width() * 0.5).min(56.0), 2.0)),
            1.0,
            accent,
        );
    } else if hot {
        p.rect_filled(r, 8.0, crate::theme::a(crate::theme::TEXT, 10));
    }
}
const HEADER: egui::Color32 = crate::theme::WINDOW_GAP;
const RECENT_MAX: usize = 8;
const AUTOSAVE_PROJECT: &str = "kiln-project.json";
pub(crate) fn n_tabs() -> usize {
    crate::suite::tab_ids().len()
}
// Tab indices past n_tabs() are second copies of a module; this panics for them.
pub(crate) fn make_tab(i: usize, g: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    make_tab_id(crate::suite::tab_ids()[i], g, rs)
}
pub(crate) fn make_tab_id(id: &str, g: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let unbuilt = || -> Box<dyn Tab> { Box::new(Unbuilt(suite::ALL_TABS.iter().copied().find(|t| *t == id).unwrap_or("unknown"))) };
    match tab_table::find(id) {
        Some(t) if t.needs.is_none_or(suite::built) => (t.make)(g, rs),
        _ => unbuilt(),
    }
}
struct Unbuilt(&'static str);
impl Tab for Unbuilt {
    fn id(&self) -> &'static str {
        self.0
    }
    fn ui(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        true
    }
    fn placeholder(&self) -> bool {
        true
    }
}

type PendingPng = Vec<(u32, u32, u32, Arc<Vec<u8>>)>;
fn encode_shared(texs: PendingPng) -> Vec<(String, Vec<u8>)> {
    use rayon::prelude::*;
    texs.into_par_iter()
        .filter_map(|(id, w, h, px)| {
            crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).ok().map(|b| (format!("shared/{id}.png"), b))
        })
        .collect()
}

#[derive(Clone, Debug)]
enum Act {
    New,
    Example,
    Project(Option<PathBuf>),
    Open(PathBuf),
    Recover(PathBuf),
    Close,
    CloseTab(&'static str),
    NewIn(&'static str),
}
enum Dlg {
    Open,
    SaveAs(Option<Act>, Option<&'static Module>),
}

struct Toast {
    level: Level,
    msg: String,
    until: Instant,
}
struct AutosaveJob {
    rx: mpsc::Receiver<anyhow::Result<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

struct Session {
    dir: PathBuf,
    own: PathBuf,
    lock_path: PathBuf,
    _lock: Option<std::fs::File>,
}
impl Session {
    fn start(data: &Path) -> (Option<Session>, Vec<PathBuf>) {
        let dir = data.join("autosave");
        if std::fs::create_dir_all(&dir).is_err() {
            return (None, vec![]);
        }
        let pid = std::process::id();
        let own = dir.join(format!("{pid}.kiln"));
        let lock_path = dir.join(format!("{pid}.lock"));
        let lock = std::fs::File::create(&lock_path).ok().filter(|f| f.try_lock().is_ok());
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = vec![];
        let legacy = data.join("autosave.kiln");
        if legacy.exists() {
            found.push((mtime(&legacy), legacy));
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
                match p.extension().and_then(|x| x.to_str()) {
                    Some("kiln") if stem != pid.to_string() => {
                        if !lock_held(&dir.join(format!("{stem}.lock"))) {
                            found.push((mtime(&p), p));
                        }
                    }
                    Some("lock") if stem != pid.to_string() => {
                        if !dir.join(format!("{stem}.kiln")).exists() && !lock_held(&p) {
                            let _ = std::fs::remove_file(&p);
                        }
                    }
                    _ => {}
                }
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        (Some(Session { dir, own, lock_path, _lock: lock }), found.into_iter().map(|x| x.1).collect())
    }
    fn forget(&self, p: &Path) {
        let _ = std::fs::remove_file(p);
        if p.parent() == Some(self.dir.as_path()) {
            if let Some(stem) = p.file_stem() {
                let l = self.dir.join(format!("{}.lock", stem.to_string_lossy()));
                if l != self.lock_path {
                    let _ = std::fs::remove_file(l);
                }
            }
        }
    }
}
fn legacy_owner(p: &Path, wall: &[String]) -> Option<&'static Module> {
    let keys: Vec<String> = project::load_doc(p).ok()?.into_keys().collect();
    let has = |m: &Module| m.tabs.iter().any(|t| keys.iter().any(|k| k.starts_with(&format!("{t}/"))));
    wall.iter().filter_map(|w| suite::module(w)).chain(suite::MODULES.iter()).find(|m| suite::built(m.id) && has(m))
}
fn migrate_separate_programs(root: &Path, prefs: &mut Prefs) {
    let old = root.join("modules");
    let Ok(rd) = std::fs::read_dir(&old) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if let Some(m) = n.strip_prefix("kiln-").map(|x| x.trim_end_matches(".exe")).and_then(suite::module) {
            if !prefs.wall.iter().any(|w| w == m.id) {
                prefs.wall.push(m.id.to_string());
            }
        }
    }
    for m in suite::MODULES {
        let p = Prefs::load(&root.join(m.id));
        if !p.recent.is_empty() && !prefs.recent_by.contains_key(m.id) {
            prefs.recent_by.insert(m.id.to_string(), p.recent);
        }
    }
    let _ = std::fs::remove_dir_all(&old);
}
fn mtime(p: &Path) -> std::time::SystemTime {
    std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH)
}
fn lock_held(p: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).open(p) {
        Ok(f) => matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
        Err(_) => false,
    }
}

struct Popped {
    m: &'static Module,
    crashed: Option<String>,
    dirty_shown: bool,
    dirty_at: Instant,
    last_focus: Option<egui::Id>,
    focus_by_key: bool,
    size: [f32; 2],
}
fn pop_vid(id: &str) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("kiln_pop", id))
}
#[derive(Default)]
struct ModDoc {
    path: Option<PathBuf>,
    baseline: Option<u64>,
    baseline_frame: u64,
    cur: usize,
    touched: bool,
    unsaved: bool,
}

#[path = "shell/linked.rs"]
mod linked;
#[path = "shell/messages.rs"]
mod messages;
#[path = "shell/pinned_version.rs"]
mod pinned_version;
#[path = "shell/projects_ui.rs"]
mod projects_ui;
use projects_ui::FileScan;
#[path = "shell/renumber.rs"]
mod renumber;
pub mod tab_groups;

pub struct Shell {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    tabs: Vec<Box<dyn Tab>>,
    cur: usize,
    shared: Shared,
    project_path: Option<PathBuf>,
    module: Option<&'static Module>,
    docs: HashMap<&'static str, ModDoc>,
    home: home::Home,
    open: Vec<&'static Module>,
    touched: bool,
    content_rect: Option<egui::Rect>,
    thumb_at: u64,
    thumb_last: Instant,
    auto_shot: Option<(PathBuf, u32)>,
    scenario_done: bool,
    last: Instant,
    frame: u64,
    asset_sig: HashMap<&'static str, String>,
    asset_rev: HashMap<&'static str, u64>,
    switching: Option<(Option<PathBuf>, u8)>,
    show_prefs: bool,
    usage: usage_window::UsageView,
    prefs_zoom: Option<f32>,
    sheet: Option<&'static Module>,
    about: Option<Vec<String>>,
    palette: Option<Palette>,
    data_dir: Option<PathBuf>,
    session: Option<Session>,
    prefs: Prefs,
    prefs_saved: Prefs,
    prefs_at: Instant,
    prefs_warned: bool,
    help: bool,
    autosave_at: Instant,
    autosave_job: Option<AutosaveJob>,
    baseline: Option<u64>,
    baseline_frame: u64,
    tab_fp: Vec<u64>,
    dirty_shown: bool,
    dirty_at: Instant,
    title: String,
    crashed: Option<(usize, String)>,
    popped: Vec<Popped>,
    renaming: Option<(String, String)>,
    send_keys: Option<egui::Modifiers>,
    release_keys: bool,
    quiet_save: bool,
    live_seen: HashMap<PathBuf, std::time::SystemTime>,
    live_poll: Instant,
    live_told: std::collections::HashSet<PathBuf>,
    inst_tabs: HashMap<&'static str, Vec<usize>>,
    inst_free: Vec<&'static Module>,
    sundo: HashMap<usize, ShellUndo>,
    home_undo: home::History<home::WallState>,
    saving_work: Option<(Act, Instant)>,
    unsavable: Vec<String>,
    dlg: Option<(Dlg, std::sync::mpsc::Receiver<Option<PathBuf>>)>,
    ws: crate::workspace::Workspace,
    ws_files: FileScan,
    projects_ui: projects_ui::ProjectUi,
    drop_choice: Option<PathBuf>,
    links: std::collections::HashMap<&'static str, PathBuf>,
    recover: Vec<PathBuf>,
    unsaved: Option<Act>,
    /// Tests never ask which Kiln opens a project, except to take that window's picture.
    #[cfg(test)]
    ask_pinned_in_test: bool,
    allow_close: bool,
    toasts: Vec<Toast>,
    // Every toast of this session with its full text, and whether the Messages page is open.
    messages: Vec<messages::Message>,
    messages_open: bool,
    last_focus: Option<egui::Id>,
    focus_by_key: bool,
    last_shown: Option<usize>,
    tab_drag: Option<&'static str>,
    tab_closing: Vec<&'static str>,
    told_by_hand: std::collections::HashSet<&'static str>,
    to_rebuild: Vec<PathBuf>,
    rebuild_seen: u64,
    ids_checked: Instant,
    script: Option<Script>,
    pen: Option<crate::platform::tablet::Tablet>,
    /// Drops winit misses, such as pictures from a web browser (QA-0135).
    drops: Option<crate::platform::drops::Drops>,
    input_frame: u64,
    shot_frame: u64,
    ready: bool,
}

#[derive(Default)]
struct Palette {
    query: String,
    sel: usize,
}
#[derive(Clone, Copy)]
enum Cmd {
    Tab(usize),
    Module(usize),
    Wall,
    New,
    Open,
    Save,
    SaveAs,
    Help,
    Prefs,
    About,
    Messages,
    Usage,
    ControlNames,
    Here(usize),
    // Index into the current tab's `actions()`.
    Action(usize),
    File(usize),
}

impl Shell {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        open: Option<PathBuf>,
        tab: Option<String>,
        module: Option<String>,
        auto_shot: Option<PathBuf>,
        data_dir: Option<PathBuf>,
    ) -> Self {
        let rs = cc.wgpu_render_state.clone().expect("wgpu backend");
        let gpu = Gpu { device: rs.device.clone(), queue: rs.queue.clone() };
        theme::apply(&cc.egui_ctx);
        crate::wallpaper::adopt_old_ligature_choice();
        crate::wallpaper::apply_look(&cc.egui_ctx);
        let eager = cfg!(test) || auto_shot.is_some() || crate::dev_env("KILN_INPUT").is_ok();
        let tabs: Vec<Box<dyn Tab>> = (0..n_tabs())
            .map(|i| if eager { make_tab(i, &gpu, &rs) } else { Box::new(Unbuilt(suite::tab_ids()[i])) as Box<dyn Tab> })
            .collect();
        let mut prefs = data_dir.as_deref().map(Prefs::load).unwrap_or_default();
        if let Some(d) = &data_dir {
            migrate_separate_programs(d, &mut prefs);
        }
        for list in [&mut prefs.wall, &mut prefs.open_tabs, &mut prefs.popped] {
            list.retain(|id| !suite::is_panel(id));
        }
        // Scripted and screenshot runs never count: their clicks are not a person's.
        let counted = auto_shot.is_none() && crate::dev_env("KILN_INPUT").is_err();
        crate::ui::usage::start(data_dir.as_deref().filter(|_| counted), prefs.usage == Some(true));
        crate::ui::usage::set_kiln_windows(&usage_window::KILN_WINDOWS);
        crate::ui::usage::install(&cc.egui_ctx);
        let cur = tab.clone().and_then(|t| tabs.iter().position(|x| x.id() == t)).unwrap_or(0);
        let script = match crate::dev_env("KILN_INPUT") {
            Ok(p) => match Script::load(&p) {
                Ok(s) => Some(s),
                Err(e) => {
                    eprintln!("KILN_INPUT: {e}");
                    std::process::exit(3)
                }
            },
            Err(_) => None,
        };
        let shot_frame = crate::dev_env("KILN_INPUT_END_FRAME")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| script.as_ref().map_or(0, |s| s.end_frame + 6));
        let (session, recover) = match data_dir.as_deref() {
            Some(d) => Session::start(d),
            None => (None, vec![]),
        };
        let mut s = Self {
            gpu,
            rs,
            tabs,
            cur,
            shared: Shared::default(),
            project_path: None,
            module: None,
            docs: HashMap::new(),
            home: home::Home::default(),
            open: vec![],
            touched: false,
            content_rect: None,
            thumb_at: u64::MAX,
            thumb_last: Instant::now(),
            auto_shot: auto_shot.map(|p| (p, 0)),
            scenario_done: false,
            last: Instant::now(),
            frame: 0,
            asset_sig: HashMap::new(),
            asset_rev: HashMap::new(),
            prefs_saved: {
                // Old switches that moved from Preferences to Settings > Looks and storage: carried over once.
                if prefs.no_heat || prefs.still {
                    let mut look = crate::wallpaper::config();
                    look.heat &= !prefs.no_heat;
                    look.sparks &= !prefs.still;
                    crate::wallpaper::set_config(look);
                    crate::wallpaper::apply_look(&cc.egui_ctx);
                    prefs.no_heat = false;
                    prefs.still = false;
                }
                theme::set_density(&cc.egui_ctx, prefs.density);
                if prefs.ui_scale > 0.1 {
                    cc.egui_ctx.set_zoom_factor(theme::clamp_scale(prefs.ui_scale));
                }
                prefs.clone()
            },
            prefs,
            prefs_at: Instant::now(),
            prefs_warned: false,
            help: false,
            autosave_at: Instant::now(),
            autosave_job: None,
            baseline: None,
            baseline_frame: 0,
            tab_fp: vec![0; n_tabs()],
            saving_work: None,
            unsavable: vec![],
            dirty_shown: false,
            renaming: None,
            send_keys: None,
            release_keys: false,
            dirty_at: Instant::now(),
            title: String::new(),
            recover,
            unsaved: None,
            #[cfg(test)]
            ask_pinned_in_test: false,
            allow_close: false,
            toasts: vec![],
            messages: vec![],
            messages_open: false,
            last_focus: None,
            focus_by_key: false,
            last_shown: None,
            tab_drag: None,
            tab_closing: vec![],
            told_by_hand: Default::default(),
            to_rebuild: vec![],
            rebuild_seen: 0,
            ids_checked: Instant::now(),
            show_prefs: false,
            usage: Default::default(),
            prefs_zoom: None,
            sheet: None,
            about: None,
            palette: None,
            script,
            input_frame: 0,
            pen: crate::platform::tablet::start(cc),
            drops: crate::platform::drops::start(cc),
            shot_frame,
            ready: false,
            ws: data_dir.as_deref().map(crate::workspace::Workspace::load).unwrap_or_default(),
            data_dir,
            session,
            dlg: None,
            projects_ui: Default::default(),
            ws_files: FileScan::default(),
            drop_choice: None,
            links: Default::default(),
            crashed: None,
            popped: vec![],
            switching: None,
            quiet_save: false,
            live_seen: Default::default(),
            live_poll: Instant::now(),
            live_told: Default::default(),
            inst_tabs: HashMap::new(),
            inst_free: vec![],
            sundo: HashMap::new(),
            home_undo: Default::default(),
        };
        crate::platform::session_end::watch(cc);
        crate::platform::tablet::watch(cc);
        crate::ui::files::init(&cc.egui_ctx);
        crate::update::cleanup();
        crate::update::set_channel(s.prefs.update_channel);
        if s.data_dir.is_some() && !crate::update::is_dev_build() {
            crate::update::check(&cc.egui_ctx);
        }
        let updated = s.data_dir.is_some() && !cfg!(test) && s.ws.active().is_some_and(pinned_version::asks_first);
        if updated {
            s.ws.current = None;
            notify(Level::Info, format!("Kiln {} is new here: pick a project to open", crate::update::VERSION));
        } else {
            s.open = s.prefs.open_tabs.iter().filter_map(|t| suite::module(t)).filter(|m| suite::built(m.id)).collect();
        }
        let start = module
            .as_deref()
            .and_then(suite::module)
            .or_else(|| tab.as_deref().and_then(|t| suite::MODULES.iter().find(|m| m.tabs.contains(&t))))
            .or_else(|| crate::dev_env("KILN_MODULE").ok().and_then(|m| suite::module(&m)));
        if let Some(m) = start {
            s.switch_to(Some(m));
            if let Some(i) = tab.and_then(|t| s.tabs.iter().position(|x| x.id() == t)) {
                s.cur = i;
            }
        }
        if let Some(p) = open {
            s.open_file(p, &cc.egui_ctx);
        }
        for id in if updated { vec![] } else { s.prefs.popped.clone() } {
            if let Some(m) = s.open.iter().copied().find(|m| m.id == id) {
                s.pop_out(m, &cc.egui_ctx);
            }
        }
        s
    }
}

fn has_undo_buttons(module: &str) -> bool {
    !matches!(suite::base_id(module), "customize" | "projects" | "engine" | "assets")
}

fn press(raw: &mut egui::RawInput, key: egui::Key, mut modifiers: egui::Modifiers) {
    if modifiers.command {
        if cfg!(target_os = "macos") {
            modifiers.mac_cmd = true;
        } else {
            modifiers.ctrl = true;
        }
    }
    raw.events.push(egui::Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        raw.events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
}

impl eframe::App for Shell {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let screen = raw.screen_rect.map(|r| r.size()).unwrap_or_else(|| ctx.content_rect().size());
        if crate::dev_env("KILN_DEBUG").is_ok() {
            eprintln!("hook ready={} f={}", self.ready, self.input_frame);
        }
        let pen_fed = self.pen.as_mut().is_some_and(|pen| pen.feed(ctx, raw));
        if let Some(d) = &mut self.drops {
            d.feed(raw);
        }
        if self.ready {
            self.input_frame += 1;
            if let Some(s) = &mut self.script {
                s.inject(self.input_frame, raw, screen);
            }
        }
        if std::mem::take(&mut self.release_keys) {
            raw.events.insert(0, egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        }
        if let Some(modifiers) = self.send_keys.take() {
            press(raw, egui::Key::Z, modifiers);
            self.release_keys = true;
            ctx.request_repaint();
        }
        crate::ui::pointer::steady_hover(ctx, raw, pen_fed);
        crate::platform::tablet::absorb(raw);
    }
    fn on_exit(&mut self) {
        crate::ui::usage::save();
        crate::auto_export::wait();
        if let Some(root) = self.ws.current.clone() {
            let _ = crate::auto_export::keep_godot_ids(&root);
        }
        if let Some(dir) = &self.data_dir {
            if let Err(e) = self.prefs.save(dir) {
                eprintln!("prefs: {e}");
            }
        }
        self.poll_autosave(true);
        if self.allow_close {
            self.remove_own_autosave();
        }
        if let Some(s) = &self.session {
            if !s.own.exists() {
                let _ = std::fs::remove_file(&s.lock_path);
            }
        }
        crate::update::relaunch_if_requested();
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame_ui(ui);
        // Everything after the module (Kiln's own windows) counts for Kiln, not for the module under it.
        crate::ui::usage::collect(ui.ctx(), crate::ui::usage::KILN);
    }
}

impl Shell {
    fn frame_ui(&mut self, ui: &mut egui::Ui) {
        crate::modules::set_project_path(self.project_path.clone());
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        {
            let (group, key): (&str, String) = match self.module {
                None => ("home", "home".to_string()),
                Some(m) => (m.group, if m.id == "engine" { crate::wallpaper::context() } else { m.id.to_string() }),
            };
            let module = self.module.map_or("home", |m| m.id);
            let holes = crate::wallpaper::take_holes();
            let dims = crate::wallpaper::take_dims();
            crate::wallpaper::paint_base(ctx);
            let behind = ctx.layer_painter(egui::LayerId::background());
            let picture = crate::wallpaper::draw_builtin_behind(&behind, ctx, group, module, &key, &holes, &dims);
            let cfg = crate::wallpaper::config();
            crate::backdrop::choose(&crate::wallpaper::pattern_for(&cfg, module), cfg.pattern_strength);
            let pattern = self.content_rect.is_some_and(|area| crate::wallpaper::draw_pattern_behind(&behind, ctx, module, area, &holes));
            theme::set_see_through(ctx, picture || pattern);
        }
        self.manage_focus(ctx);
        if (ctx.zoom_factor() - theme::clamp_scale(ctx.zoom_factor())).abs() > 0.001 {
            ctx.set_zoom_factor(theme::clamp_scale(ctx.zoom_factor()));
        }
        self.prefs.ui_scale = ctx.zoom_factor();
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.ready = self.module.is_none() || self.tabs[self.cur].loaded();
        let shown: Option<usize> = self.module.filter(|m| !self.is_popped(m.id)).map(|_| self.cur);
        if shown != self.last_shown {
            if let Some(t) = self.last_shown.and_then(|p| self.tabs.get_mut(p)) {
                t.on_hide(ctx);
            }
            if let Some(t) = shown.and_then(|p| self.tabs.get_mut(p)) {
                t.on_show(ctx);
            }
            self.last_shown = shown;
        }
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if Some(i) != shown {
                t.while_hidden(ctx);
            }
        }
        self.live_board(ctx);
        let modal = self.unsaved.is_some() || !self.recover.is_empty();
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !modal {
            for p in dropped {
                self.drop_file(p, ctx);
            }
        }
        self.drop_window(ctx);
        let game_keys = tabs::raw_keys_focused(ctx);
        let has_files = self.module.is_some_and(|m| !m.ext.is_empty());
        let (mut kn, mut ko, mut kss, mut ks, mut kf1) = (false, false, false, false, false);
        if !game_keys {
            if take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::D) {
                notify(
                    Level::Info,
                    if theme::toggle_dev() {
                        "Developer overlay on (timings and counters) - Ctrl+Shift+D hides it"
                    } else {
                        "Developer overlay off"
                    },
                );
            }
            let m = egui::Modifiers::COMMAND;
            let claims_open = self.module.is_some() && self.tabs.get(self.cur).is_some_and(|t| t.claims_open_key());
            ko = !claims_open && take_key(ctx, m, egui::Key::O);
            kf1 = take_key(ctx, egui::Modifiers::NONE, egui::Key::F1);
            let claims_new = self.module.is_some() && self.tabs.get(self.cur).is_some_and(|t| t.claims_new_key());
            if shell_takes_new_key(has_files, claims_new) {
                kn = take_key(ctx, m, egui::Key::N);
            }
            if has_files {
                kss = take_key(ctx, m | egui::Modifiers::SHIFT, egui::Key::S);
                ks = take_key(ctx, m, egui::Key::S);
            }
            if !modal && take_key(ctx, m, egui::Key::Comma) {
                self.show_prefs = true;
            }
            // The Messages page is also reachable after its toast has gone (QA review F11).
            if !modal && take_key(ctx, m | egui::Modifiers::SHIFT, egui::Key::M) {
                self.messages_open = !self.messages_open;
            }
            if !modal
                && (take_key(ctx, m, egui::Key::K) || take_key(ctx, m, egui::Key::P) || take_key(ctx, egui::Modifiers::NONE, egui::Key::F3))
            {
                self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) };
            }
        }
        if !modal && !game_keys {
            let files = self.module.is_none_or(|m| !m.ext.is_empty());
            if ko && files {
                self.open_dialog(ctx);
            }
            if ko && !files {
                notify(Level::Info, "This module keeps its data by itself: there are no files to open");
            }
            if self.module.is_some() && files {
                if kn {
                    self.request(Act::New, ctx);
                }
                if kss {
                    self.save_project(ctx, true);
                } else if ks && self.save_linked().is_none() {
                    self.save_project(ctx, false);
                }
            }
            if self.module.is_some() && !crate::modules::back_is_undo(ctx) && take_key(ctx, egui::Modifiers::ALT, egui::Key::ArrowLeft) {
                self.switch_to(None);
            }
            if let Some(m) = self.module {
                if take_key(ctx, egui::Modifiers::COMMAND, egui::Key::W) {
                    self.request(Act::CloseTab(m.id), ctx);
                }
            }
            if let Some(m) = self.module {
                if take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P) {
                    if m.id == "engine" {
                        self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) };
                    } else {
                        self.pop_out(m, ctx);
                    }
                }
            }
            let (next, prev) = (
                take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Tab),
                take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Tab),
            );
            if next || prev {
                let mut ring: Vec<Option<&'static Module>> = vec![None];
                ring.extend(self.open.iter().map(|m| Some(*m)));
                let k = ring.iter().position(|t| t.map(|m| m.id) == self.module.map(|m| m.id)).unwrap_or(0);
                let n = ring.len();
                let to = if next { (k + 1) % n } else { (k + n - 1) % n };
                self.switch_to(ring[to]);
            }
        }
        if kf1 {
            self.help = !self.help;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.unsaved.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if !self.dirty_modules().is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.unsaved = Some(Act::Close);
            } else {
                self.allow_close = true;
            }
        }
        self.frame += 1;
        if self.module.is_some()
            && !self.touched
            && self.baseline.is_some()
            && ctx.input(|i| {
                !i.raw.dropped_files.is_empty()
                    || i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key { pressed: true, .. }
                                | egui::Event::Text(_)
                                | egui::Event::Paste(_)
                                | egui::Event::PointerButton { pressed: true, .. }
                        )
                    })
            })
        {
            self.touched = true;
        }
        crate::sfx::play::set_master(if self.prefs.muted { 0.0 } else { 1.0 - self.prefs.volume_down });
        self.home.overview.relaxed = self.module.is_some();
        if self.module.is_some() {
            let jam = self.ws.active().map_or_else(String::new, |p| p.about.jam.clone());
            let folder = self.ws.current.clone();
            self.home.overview.tick(folder.as_deref(), &jam, ctx);
        }
        self.tab_strip(ui);
        self.link_bar(ui);
        self.rebuild_tick(ctx);
        let Some(_module) = self.module else {
            crate::ui::usage::visit(ctx, crate::ui::usage::HOME);
            self.home_screen(ui, ctx, dt);
            crate::ui::usage::collect(ctx, crate::ui::usage::HOME);
            self.usage_windows(ctx);
            return;
        };
        crate::ui::usage::visit(ctx, suite::base_id(_module.id));
        if self.frame % 60 == 0 {
            self.publish_assets();
        }
        self.shared.sync_events();
        let cur = self.cur;
        let away = self.is_popped(_module.id);
        let mut cx = cx!(self, dt);
        let crashed = self.crashed.as_ref().filter(|c| c.0 == cur).map(|c| c.1.clone());
        let (mut crash_now, mut card) = (false, 0u8);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::back_fill())).show(ui, |ui| {
            self.content_rect = Some(ui.max_rect());
            match &crashed {
                _ if away => card = popped_card(ui, _module.title),
                Some(msg) => card = crash_card(ui, tab_title(self.tabs[cur].id()), msg),
                None => {
                    let tab = &mut self.tabs[cur];
                    tabs::set_current_tab(tab.id());
                    theme::set_accent(self.module.map(|m| hearth::glaze(m.id)));
                    crash_now = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        crate::modules::run_pressed_actions(tab.as_mut(), ui.ctx(), &mut cx);
                        tab.ui(ui, &mut cx)
                    }))
                    .is_err();
                    theme::set_accent(None);
                }
            }
        });
        // The top bar and the module both count for the module: its own menus sit in the top bar.
        crate::ui::usage::collect(ctx, suite::base_id(_module.id));
        if away {
            match card {
                1 => ctx.send_viewport_cmd_to(pop_vid(_module.id), egui::ViewportCommand::Focus),
                2 => self.dock(_module.id, false),
                _ => {}
            }
            card = 0;
        }
        if self.crashed.is_none() && !away {
            self.shell_undo_tick(ctx);
        }
        if !away && self.project_path.is_some() && (self.frame >= self.thumb_at || self.thumb_last.elapsed() > Duration::from_secs(60)) {
            self.thumb_at = u64::MAX;
            self.capture_thumb(ctx);
        }
        if crash_now {
            let msg = LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_else(|| "unknown error".into());
            self.crashed = Some((cur, msg));
            self.autosave_now(true);
            notify(
                Level::Error,
                format!(
                    "{} hit a problem. Your project was saved for recovery; the other workspaces keep working.",
                    tab_title(self.tabs[cur].id())
                ),
            );
        }
        if self.crashed.is_some() && self.auto_shot.is_some() {
            ctx.request_repaint();
        }
        match card {
            1 => self.crashed = None,
            2 => {
                self.tabs[cur] = self.fresh_tab(cur);
                self.crashed = None;
            }
            _ => {}
        }
        self.shared.sync_events();
        tabs::set_current_tab("");
        if tabs::take_new_file() && !away {
            self.request(Act::NewIn(_module.id), ctx);
        }
        if let Some(path) = tabs::take_open_file() {
            let ext: String = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if let Some(m) = suite::MODULES.iter().find(|m| !m.ext.is_empty() && m.ext == ext && suite::built(m.id)) {
                self.switch_to(Some(m));
                self.request(Act::Open(path), ui.ctx());
            } else if let [m] = suite::opening(&ext)[..] {
                // Only when one module opens this type: with several, guessing could be wrong.
                self.switch_to(Some(m));
                self.open_path(path);
            } else {
                Self::told_removed_type(&path);
            }
        }
        if let Some((id, path)) = tabs::take_new_tab() {
            if let Some(m) = suite::module(&id) {
                if suite::multi(m.id) {
                    self.new_instance(m);
                    if let Some(i) = self.module.and_then(|cur| self.tabs_of(cur).first().copied()) {
                        let g = self.gpu.clone();
                        let mut cx = TabCtx { gpu: &g, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
                        self.tabs[i].open(&path, OpenAs::Other, &mut cx);
                    }
                }
            }
        }
        if let Some(t) = tabs::take_tab_request() {
            let owner = if self.module.is_some_and(|m| m.tabs.contains(&t.as_str())) {
                self.module
            } else {
                suite::MODULES.iter().find(|m| suite::built(m.id) && m.tabs.contains(&t.as_str()))
            };
            if let Some(m) = owner {
                self.switch_to(Some(m));
                if let Some(i) = self.tabs.iter().position(|x| x.id() == t) {
                    self.cur = i;
                }
            }
        }
        if let Some(id) = crate::modules::take_beside_request() {
            match suite::module(&id).filter(|m| suite::built(m.id)) {
                Some(m) => {
                    if !self.open.iter().any(|o| o.id == m.id) {
                        let back = self.module;
                        self.switch_to(Some(m));
                        self.switch_to(back);
                    }
                    self.pop_out(m, ctx);
                }
                None => notify(Level::Info, "That module is not part of this edition of Kiln"),
            }
        }
        self.popped_windows(ctx, dt);
        self.palette_window(ctx);
        self.prefs_window(ctx);
        self.sheet_window(ctx);
        self.about_window(ctx);
        self.help_window(ctx);
        self.usage_windows(ctx);
        self.session_windows(ctx);
        crate::ui::files::place::window_for(ctx, |asked| !self.popped.iter().any(|p| suite::base_id(p.m.id) == asked));
        self.library_inbox(ctx);
        crate::platform::blender::ui::window(ctx);
        self.project_windows(ctx);
        self.switching_screen(ctx);
        self.toasts(ctx);
        self.remember_window(ctx);
        if self.module.is_some() && self.baseline.is_none() && self.frame >= self.baseline_frame {
            self.baseline = Some(self.current_fp(true));
            self.autosave_at = Instant::now();
        }
        self.autosave_tick();
        self.poll_dialog(ctx);
        if self.data_dir.is_some() {
            self.update_title(ctx);
        }
        let shoot = |p: PathBuf, exit: bool| screenshot(ctx, p, exit);
        if let Some(s) = &self.script {
            for p in s.shots_at(self.input_frame) {
                shoot(p, false);
            }
        }
        if self.script.is_some() {
            if let Some((path, _)) = &self.auto_shot {
                if self.input_frame == 2 && !self.scenario_done && crate::dev_env("KILN_SCENARIO").is_ok() {
                    self.scenario_done = true;
                    let mut cx = cx!(self, 0.0);
                    self.tabs[self.cur].example(&mut cx);
                }
                if self.input_frame == self.shot_frame && self.ready {
                    shoot(path.clone(), true);
                }
                if self.input_frame > self.shot_frame + 120 {
                    std::process::exit(2);
                }
            }
            ctx.request_repaint();
        } else if let Some((path, frames)) = &mut self.auto_shot {
            if self.tabs[self.cur].loaded() || self.crashed.is_some() {
                *frames += 1;
            }
            if *frames == 2 && !self.scenario_done && crate::dev_env("KILN_SCENARIO").is_ok() {
                self.scenario_done = true;
                let mut cx = cx!(self, 0.0);
                self.tabs[self.cur].example(&mut cx);
            }
            if *frames == 10 {
                shoot(path.clone(), true);
            }
            if *frames > 90 {
                std::process::exit(2);
            }
            ctx.request_repaint();
        }
    }
}

/// Shows or hides every control's name over it (palette or Preferences > Debug, betas only), for checking names by eye.
fn toggle_control_names() {
    notify(
        Level::Info,
        if crate::ui::usage::toggle_names() {
            "Control names shown over every control (red outline: no name)"
        } else {
            "Control names hidden"
        },
    );
}

/// Whether the shell takes Ctrl+N as New project: only in a module with files whose shown tab does not make its own
/// new document (`Tab::claims_new_key`).
pub(crate) fn shell_takes_new_key(has_files: bool, tab_claims: bool) -> bool {
    has_files && !tab_claims
}

// Exact match: egui's consume_key ignores an extra Shift or Alt, so Ctrl+S would also take Ctrl+Shift+S.
fn take_key(ctx: &egui::Context, mods: egui::Modifiers, key: egui::Key) -> bool {
    ctx.input_mut(|i| {
        let mut hit = false;
        i.events.retain(|e| {
            let m = matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && modifiers.matches_exact(mods));
            hit |= m;
            !m
        });
        hit
    })
}
fn release_focus(ctx: &egui::Context, last: &mut Option<egui::Id>, by_key: &mut bool) {
    let focused = ctx.memory(|m| m.focused());
    let pass = ctx.cumulative_pass_nr();
    let seen = egui::Id::unique(("nav_key_pass", ctx.viewport_id()));
    let navigated = ctx.input(|i| {
        i.raw.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Tab | egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight,
                    pressed: true,
                    ..
                }
            )
        })
    });
    if navigated {
        ctx.data_mut(|d| d.insert_temp(seen, pass));
    }
    if focused != *last {
        *by_key = ctx.data(|d| d.get_temp::<u64>(seen)).is_some_and(|at| pass.saturating_sub(at) <= 2);
        *last = focused;
    }
    let Some(id) = focused else { return };
    if ctx.text_edit_focused() || tabs::is_keyboard_owner(id) {
        return;
    }
    if !*by_key || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
}
fn pop_glyph(p: &egui::Painter, c: egui::Pos2, col: egui::Color32) {
    let st = egui::Stroke::new(1.3, col);
    p.rect_stroke(egui::Rect::from_min_max(c + vec2(-5.5, -3.5), c + vec2(3.5, 5.5)), 1.5, st, egui::StrokeKind::Middle);
    p.line_segment([c + vec2(-1.0, 1.0), c + vec2(5.5, -5.5)], st);
    p.line_segment([c + vec2(1.5, -5.5), c + vec2(5.5, -5.5)], st);
    p.line_segment([c + vec2(5.5, -5.5), c + vec2(5.5, -1.5)], st);
}

fn screenshot(ctx: &egui::Context, p: PathBuf, exit: bool) {
    ctx.request_screenshot(move |image| {
        let px: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
        let _ = image::save_buffer(&p, &px, image.width() as u32, image.height() as u32, image::ColorType::Rgba8);
        if exit {
            std::process::exit(0);
        }
    });
}

/// `compact`: the bar is narrow, so the idle version chip (not an action) is left out rather than drawn over the tabs.
fn update_ui(ui: &mut egui::Ui, compact: bool) {
    use crate::update::{self, State};
    let ctx = ui.ctx().clone();
    match update::state() {
        State::Available { ver, notes, .. } => {
            let flag = egui::Id::unique("update_window_open");
            if ui
                .add_sized(
                    [112.0, 26.0],
                    crate::theme::kit::Button::new(egui::RichText::new(format!("Update to {ver}")).strong()).fill(theme::ACCENT_FILL),
                )
                .on_hover_text("See what is new before you install")
                .clicked()
            {
                ctx.data_mut(|d| d.insert_temp(flag, true));
            }
            if ctx.data(|d| d.get_temp::<bool>(flag)).unwrap_or(false) {
                let mut open = true;
                let mut install = false;
                let kind = update::Channel::of(&ver);
                let title = if kind == update::Channel::Stable {
                    format!("Kiln {ver} is ready")
                } else {
                    format!("Kiln {ver} ({}) is ready", kind.label().to_lowercase())
                };
                window::Window::new(title)
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(460.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(&ctx, |ui| {
                        theme::dialog_look(ui);
                        ui.label(
                            egui::RichText::new(format!(
                                "You have {}. Nothing is downloaded until you press Install update.",
                                update::VERSION
                            ))
                            .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(6.0);
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            for line in notes.lines() {
                                let t = line.trim();
                                if t.is_empty() {
                                    ui.add_space(4.0);
                                } else if let Some(h) = t.strip_prefix("**").and_then(|x| x.strip_suffix("**")) {
                                    ui.label(egui::RichText::new(h).strong().color(theme::TEXT));
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(t.trim_start_matches("- "))
                                                .size(crate::theme::text::BODY)
                                                .color(theme::TEXT_SECONDARY),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        });
                        if let Some(why) = update::install_error() {
                            ui.add_space(6.0);
                            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Rust, &format!("The last try failed: {why}."));
                            ui.add_space(theme::SPACE_S);
                            if crate::theme::btn(ui, "Open releases page").clicked()
                                && crate::open_target::open_target(&format!("https://github.com/{}/releases", update::REPO)).is_err()
                            {
                                crate::modules::notify(crate::modules::Level::Warn, "Couldn't open the releases page");
                            }
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    crate::theme::kit::Button::new(egui::RichText::new("Install update").strong())
                                        .fill(theme::ACCENT_FILL)
                                        .min_size(egui::vec2(130.0, 28.0)),
                                )
                                .clicked()
                            {
                                install = true;
                            }
                            if crate::theme::btn(ui, "Later").clicked() {
                                ctx.data_mut(|d| d.insert_temp(flag, false));
                            }
                        });
                    });
                if install {
                    ctx.data_mut(|d| d.insert_temp(flag, false));
                    update::install(&ctx);
                } else if !open {
                    ctx.data_mut(|d| d.insert_temp(flag, false));
                }
            }
        }
        State::Downloading { .. } => {
            ui.add(egui::ProgressBar::new(update::progress()).desired_width(112.0).text("downloading"));
        }
        State::Ready { ver } => {
            if ui
                .add_sized(
                    [112.0, 26.0],
                    crate::theme::kit::Button::new(egui::RichText::new("Restart to update").strong()).fill(theme::ACCENT_FILL),
                )
                .on_hover_text(format!("{ver} is installed; it starts after a restart (you will be asked to save first)"))
                .clicked()
            {
                update::request_relaunch();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        _ if compact => {}
        st => {
            let (txt, tip) = match &st {
                State::Checking => ("checking…".to_string(), "Looking for a newer version".to_string()),
                State::UpToDate => (format!("v{} · up to date", update::VERSION), "Click to check again".into()),
                State::Failed(e) => (format!("v{}", update::VERSION), format!("Update check failed: {e}\nClick to retry")),
                _ => (format!("v{}", update::VERSION), "Click to check for updates".into()),
            };
            let build = update::build_channel();
            let col = if build == update::Channel::Stable { theme::TEXT_MUTED } else { build.colour() };
            if ui
                .add(egui::Label::new(egui::RichText::new(txt).small().color(col)).sense(egui::Sense::click()))
                .on_hover_text(tip)
                .clicked()
            {
                update::check(&ctx);
            }
        }
    }
}

static LAST_PANIC: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub fn install_panic_hook(dir: Option<PathBuf>) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg =
            format!("Kiln {} - {}\n{info}\n\n{}", crate::update::VERSION, std::env::consts::OS, std::backtrace::Backtrace::force_capture());
        if let Ok(mut g) = LAST_PANIC.lock() {
            *g = Some(msg.clone());
        }
        if let Some(d) = &dir {
            let c = d.join("crashes");
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            if std::fs::create_dir_all(&c).is_ok() {
                let _ = std::fs::write(c.join(format!("crash-{t}.txt")), &msg);
            }
        }
        default(info);
    }));
}
#[cfg(test)]
pub fn audit_hook() {
    std::panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let ours: Vec<&str> = trace
            .lines()
            .filter(|l| l.contains("src/") && !l.contains(".cargo") && !l.contains("/rustc/"))
            .map(str::trim)
            .take(6)
            .collect();
        if let Ok(mut g) = LAST_PANIC.lock() {
            let first = info.to_string().replace('\n', " ");
            *g = Some(format!("{first} {}", ours.join(" <- ")));
        }
    }));
}
fn crash_card(ui: &mut egui::Ui, title: &str, msg: &str) -> u8 {
    let mut out = 0;
    theme::heat_lines(ui, ui.max_rect(), 0.8);
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.25);
        ui.label(egui::RichText::new(format!("{title} hit a problem")).size(crate::theme::text::TITLE).color(theme::TEXT));
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Your project was saved for recovery and the other workspaces keep working.").color(theme::TEXT_SECONDARY),
        );
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 420.0).max(0.0) / 2.0);
            if ui
                .add_sized(
                    [110.0, 30.0],
                    crate::theme::kit::Button::new(egui::RichText::new("Try again").strong())
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .fill(theme::ACCENT_FILL)
                        .min_size(vec2(110.0, 30.0)),
                )
                .clicked()
            {
                out = 1;
            }
            if ui
                .add_sized(
                    [160.0, 30.0],
                    crate::theme::kit::Button::new("Reset this workspace")
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .min_size(vec2(160.0, 30.0)),
                )
                .on_hover_text("Start this workspace fresh (its unsaved changes are lost; the recovery file keeps them)")
                .clicked()
            {
                out = 2;
            }
            if ui
                .add_sized(
                    [110.0, 30.0],
                    crate::theme::kit::Button::new("Copy details").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(110.0, 30.0)),
                )
                .on_hover_text("For a bug report")
                .clicked()
            {
                ui.ctx().copy_text(msg.to_string());
                notify(Level::Info, "Crash details copied");
            }
        });
        ui.add_space(10.0);
        ui.label(egui::RichText::new(msg.lines().nth(1).unwrap_or("")).small().color(theme::TEXT_MUTED));
    });
    out
}

fn popped_card(ui: &mut egui::Ui, title: &str) -> u8 {
    let mut out = 0;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.32);
        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
        pop_glyph(ui.painter(), r.center(), theme::TEXT_SECONDARY);
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("{title} is in its own window")).size(crate::theme::text::TITLE).color(theme::TEXT));
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Keep working there; the other modules stay here.").color(theme::TEXT_SECONDARY));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 250.0).max(0.0) / 2.0);
            if ui
                .add_sized(
                    [120.0, 30.0],
                    crate::theme::kit::Button::new(egui::RichText::new("Focus window").strong())
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .fill(theme::ACCENT_FILL)
                        .min_size(vec2(120.0, 30.0)),
                )
                .clicked()
            {
                out = 1;
            }
            if ui
                .add_sized(
                    [120.0, 30.0],
                    crate::theme::kit::Button::new("Dock back").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(120.0, 30.0)),
                )
                .on_hover_text("Show it in this window again")
                .clicked()
            {
                out = 2;
            }
        });
    });
    out
}

fn canon_fingerprint(entries: &[(String, Vec<u8>)]) -> u64 {
    fn canon(v: &serde_json::Value, out: &mut String) {
        match v {
            serde_json::Value::Object(m) => {
                let mut ks: Vec<&String> = m.keys().collect();
                ks.sort();
                out.push('{');
                for k in ks {
                    out.push_str(k);
                    out.push(':');
                    canon(&m[k], out);
                    out.push(',');
                }
                out.push('}');
            }
            serde_json::Value::Array(a) => {
                out.push('[');
                for x in a {
                    canon(x, out);
                    out.push(',');
                }
                out.push(']');
            }
            x => out.push_str(&x.to_string()),
        }
    }
    let norm: Vec<(String, Vec<u8>)> = entries
        .iter()
        .map(|(n, b)| {
            let c = if n.ends_with(".json") {
                serde_json::from_slice::<serde_json::Value>(b).ok().map(|v| {
                    let mut s = String::new();
                    canon(&v, &mut s);
                    s.into_bytes()
                })
            } else {
                None
            };
            (n.clone(), c.unwrap_or_else(|| b.clone()))
        })
        .collect();
    fingerprint(&norm)
}

const TAB_ACTIVE_EXTRA: f32 = 84.0;
const TAB_IDLE_EXTRA: f32 = 62.0;

fn move_on_wall(wall: &mut Vec<String>, from: &str, to: &str) {
    let (Some(a), Some(b)) = (wall.iter().position(|w| w == from), wall.iter().position(|w| w == to)) else { return };
    let moved = wall.remove(a);
    wall.insert(b.min(wall.len()), moved);
}
fn tabs_that_fit(widths: &[f32], current: Option<usize>, room: f32, more: f32) -> Vec<usize> {
    let total: f32 = widths.iter().map(|w| w + 4.0).sum();
    if total <= room + 0.5 {
        return (0..widths.len()).collect();
    }
    let mut left = room - more - current.map_or(0.0, |i| widths[i] + 4.0);
    let mut shown: Vec<usize> = vec![];
    for (index, width) in widths.iter().enumerate() {
        if Some(index) == current {
            continue;
        }
        if width + 4.0 > left {
            break;
        }
        left -= width + 4.0;
        shown.push(index);
    }
    if let Some(index) = current {
        shown.push(index);
    }
    if shown.is_empty() && !widths.is_empty() {
        shown.push(0);
    }
    shown.sort_unstable();
    shown
}

#[cfg(test)]
#[path = "../../tests/unit/app/shell/tab_fit.rs"]
mod tab_fit;

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../tests/unit/app/shell/dogfood/dogfood.rs"]
pub(crate) mod dogfood;

#[cfg(test)]
#[path = "../../tests/unit/app/shell/audit.rs"]
mod audit;

#[cfg(test)]
#[path = "../../tests/unit/app/shell/tutorial.rs"]
mod tutorial;

#[cfg(test)]
#[path = "../../tests/unit/app/shell/new_key.rs"]
mod new_key;

static UPDATE_LATER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The toast's height plus gap: other toasts stack above it.
pub(super) const UPDATE_TOAST_LIFT: f32 = 104.0;

pub(super) fn update_toast_wanted() -> bool {
    use crate::update::State;
    !UPDATE_LATER.load(std::sync::atomic::Ordering::Relaxed)
        && matches!(crate::update::state(), State::Available { .. } | State::Ready { .. })
}

/// A card at the bottom right, never modal: "Later" hides it until the next launch. No network, no card.
pub(super) fn update_toast(ctx: &egui::Context) {
    use crate::update::{self, State};
    if !update_toast_wanted() {
        return;
    }
    let st = update::state();
    let (ver, ready) = match &st {
        State::Available { ver, .. } => (ver.clone(), false),
        State::Ready { ver } => (ver.clone(), true),
        _ => return,
    };
    let (what, why) = if ready {
        ("Restart to update", "Installed. Kiln asks you to save first.")
    } else {
        ("Install update", "Nothing is downloaded until you press Install update.")
    };
    let (mut later, mut go) = (false, false);
    egui::Area::new(egui::Id::unique("kiln_update_toast"))
        .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0))
        .order(egui::Order::Foreground)
        .interactable(true)
        .show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 32.0).clamp(220.0, 340.0);
            egui::Frame::new()
                .fill(theme::DOCK)
                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                        theme::glyph(ui.painter(), theme::infer_glyph("install"), r.center(), theme::SUCCESS);
                        ui.label(egui::RichText::new(format!("Kiln {ver} is ready")).strong().color(theme::TEXT));
                    });
                    ui.add(egui::Label::new(egui::RichText::new(why).color(theme::TEXT_SECONDARY)).wrap());
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(theme::main_button(what)).clicked() {
                            go = true;
                        }
                        if theme::btn(ui, "Later").clicked() {
                            later = true;
                        }
                    });
                });
        });
    if later {
        UPDATE_LATER.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if go {
        if ready {
            update::request_relaunch();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            update::install(ctx);
        }
    }
}
