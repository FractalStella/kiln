use crate::{
    tabs::{Level, Tab, TabCtx, fd, notify},
    theme,
};
use eframe::egui::{self, Color32};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
mod addons;
mod anim_ed;
mod anim_panel;
mod arrange;
mod asset_lib;
mod bg;
mod brackets;
mod code_extras;
mod csharp_ui;
mod dbg;
mod debug_more;
mod dock_tabs;
mod docs_ui;
mod engine_dl;
mod export;
mod flags;
mod forge;
mod frame_strip;
mod gate;
mod git_dock;
mod gizmo_live;
mod graphics;
mod history;
mod home;
pub mod host;
mod hub;
mod icons;
mod ide_ui;
mod inspector_bar;
mod inspector_pages;
mod keymap;
mod lean;
mod library_bar;
mod libx;
mod live_sync;
mod main_screen;
mod merge;
mod pad;
mod parts;
mod parts_ui;
mod pcfg;
#[cfg(test)]
#[path = "../../tests/unit/tabs/engine/perf.rs"]
mod perf;
mod pictures;
mod plugins;
mod po;
mod problems;
mod projset;
mod projset_more;
mod psettings;
mod runtime_xform;
#[cfg(test)]
#[path = "../../tests/unit/tabs/engine/shots.rs"]
mod shots;
mod store;
mod studio;
mod tile_ed;
mod vshader;
mod watch;
mod web;
mod wiring;
mod panels_git {
    pub use crate::tabs::projects::core::Row;
}
mod add_part;
mod assets;
mod budget;
mod console;
mod desk_export;
mod docking;
mod dope_sheet;
mod drawer;
mod editor_prefs;
mod embed;
mod engine_complete;
mod engine_lint;
mod extras;
mod file_kinds;
mod game_view;
mod grid2d;
mod help;
mod ide_pick;
mod kind_glyphs;
mod kinds;
mod known_messages;
mod library;
mod lint_settings;
mod menubar;
mod nav;
pub(crate) mod newgame;
mod panels;
mod poly_edit;
mod profiler;
mod project_menu;
mod recovery;
mod refs;
mod run_debug;
mod scene_ops;
mod scripts;
mod settings;
mod special_cards;
mod sprite_card;
mod stage_cmds;
mod stage_drop;
mod stage_keys;
mod stage_menu;
mod stage_overlay;
mod stage_prefs;
mod stage_sync;
mod start;
mod state_editor;
mod traits_card;
mod view;
mod viewcube;
mod welcome;
use crate::svgprev;
mod curve_ed;
mod find_replace;
mod gm_paint;
mod gradient_ed;
mod import_ed;
mod pot;
mod presets_ed;
mod theme_ed;
use crate::ember::{self, Diag, ide as eide};
use host::Host;

const HOST_SCRIPT: &str = include_str!("../../assets/engine/kiln_host.gd");

#[derive(Clone, Debug)]
enum Rk {
    AnimStart(u8),
    TreeInfo,
    LinkInfo,
    TilePick,
    Handles,
    Vs,
    VsClasses,
    ShaderPreview,
    Locales,
    Evaluated(PathBuf, usize, usize),
    NewResFile,
    Connected(String),
    PickList,
    Gradient,
    Curve,
    GmInfo,
    Toast,
    ThemeEd,
    Open(String),
    Tree,
    Props(String, Vec<String>),
    Info,
    Mut,
    Classes,
    ResClasses(String),
    Anims,
    Groups,
    Methods,
    Saved(bool),
    Play,
    Picked,
    Focus,
    RTree,
    RProps,
    Quiet,
    ClassInfo(String),
    Lint(engine_lint::LintTarget),
    Complete(engine_complete::CompleteTarget),
    Hint(engine_complete::HintTarget),
    Lookup(engine_complete::LookupTarget),
    Boxed,
    TileInfo,
    FramesInfo,
    BusInfo,
    Stats,
    History,
    Material,
    Bones,
    Sm,
    Poly,
    Shape,
    GamePick,
    Watch(String),
}

#[derive(Default)]
struct Scene {
    path: String,
    tree: Value,
    dirty: bool,
    can_undo: bool,
    can_redo: bool,
    is3d: bool,
}
#[derive(Clone, Default)]
struct PropItem {
    n: String,
    t: i64,
    h: i64,
    hs: String,
    s: String,
    res: String,
    cat: String,
    group: String,
    d: String,
    rp: String,
    r: bool,
}
#[derive(Default, Clone)]
struct Pause {
    frames: Vec<(String, i64, String)>,
    vars: Vec<(String, i64, String)>,
    want_vars: usize,
    frame_sel: usize,
    error: String,
    cond: Option<String>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FKind {
    Gd,
    Kn,
    Cs,
    Plain,
}
pub(super) struct Comp {
    pub items: Vec<eide::Item2>,
    pub sel: usize,
    pub start: usize,
    pub at: usize,
}
#[derive(Clone)]
pub(super) struct FindBar {
    pub q: String,
    pub repl: String,
    pub replace: bool,
    pub case: bool,
    pub focus: bool,
}
#[derive(Clone, Copy)]
pub(super) enum EditorAct {
    Definition,
    Docs,
    References,
    Rename,
    Find(bool),
    FindNext(bool),
    Format,
    Save,
    GotoLine,
    Breakpoint,
}
pub(super) struct OpenFile {
    pub path: PathBuf,
    pub text: String,
    pub saved: String,
    pub kind: FKind,
    pub diags: Vec<Diag>,
    pub lint_hash: u64,
    pub lint_at: Instant,
    pub map: Vec<u32>,
    pub comp: Option<Comp>,
    pub goto: Option<(usize, usize)>,
    pub find: Option<FindBar>,
    pub outline: bool,
    pub cursor: usize,
    pub hover: (u64, usize, Option<String>),
    pub check_msg: Option<String>,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Bottom {
    Library,
    States,
    Profiler,
    Output,
    Problems,
    Anim,
    Tiles,
    Frames,
    Audio,
    Debug,
    Git,
}
#[derive(Clone, Copy, PartialEq)]
enum InspTab {
    Props,
    Node,
}
enum Dlg {
    FixErrors { count: usize, first: String },
    ClearCache,
    AddNode { parent: String, q: String, name: String },
    Instance { parent: String, q: String, list: Vec<String> },
    NewScene { dir: PathBuf, name: String, root: usize },
    NewScript { dir: PathBuf, name: String, attach: Option<(String, String)>, kind: u8, template: u8 },
    NewFolder { dir: PathBuf, name: String },
    RenameFile { path: PathBuf, name: String },
    DeleteFile(PathBuf),
    Unsaved(String),
    Refs(String, Vec<(PathBuf, u32, u32, String)>),
    Rename { path: PathBuf, old: String, new: String, project: bool, local_line: Option<u32> },
    GotoLine(String),
    FindFiles { q: String, results: Vec<(PathBuf, u32, String)> },
}
enum Act {
    PickLink(Option<(String, String)>),
    PathAdding(bool),
    ShowWiring,
    FindReplace,
    ImportOpen(String),
    MeshLibrary,
    ThemeOpen(String),
    ShowProblems,
    IgnoreWarning(PathBuf, u32, String),
    UndoAny,
    RedoAny,
    RenameFile(PathBuf, PathBuf),
    DeleteFile(PathBuf),
    Created(Vec<PathBuf>),
    Part(parts_ui::PartCmd),
    Restart,
    ProjectPage(projset::Sub),
    CloseFile(PathBuf),
    MoveFile(String, String),
    EditAsset(PathBuf),
    Multi(String),
    Select(String),
    Call(&'static str, Value, Rk),
    OpenScene(String),
    SetMainScene(String),
    OpenFile(PathBuf),
    Toggle(String),
    StartRename(String),
    Reparent(String, String),
    SetProp(String, String),
    PushSub(String),
    PopSub(usize),
    Dlg(Dlg),
    RefreshFiles,
    Reimport,
    FileSel(PathBuf),
    EndRename,
    Debug(&'static str),
    OpenAt(PathBuf, u32, u32),
    CheckProject,
    PlayPath(String),
    ClearCache,
    TogglePolyEdit,
    NewScript(Option<(String, String)>),
    FindUses(String),
    NewVariant(PathBuf),
    Ops(scene_ops::Cmd),
    ReplaceInFiles { picks: Vec<(PathBuf, u32)>, q: String, repl: String },
}

pub(crate) struct Xf {
    pub tool: u8,
    pub snap: bool,
    pub local: bool,
    pub step: f32,
    pub acc: (f32, f32),
    pub ang_last: f32,
    pub ang_acc: f32,
    pub sent: (bool, bool, i32),
    pub multi: Vec<String>,
    pub filter: String,
    pub box_a: Option<(f32, f32)>,
    pub box_b: (f32, f32),
    pub tabs: Vec<String>,
    pub tinfo: Value,
    pub finfo: Value,
    pub tsel: (i64, i64),
    pub paint: bool,
    pub ttex: Option<(String, egui::TextureHandle)>,
    pub poll_at: Option<Instant>,
    pub pick_img: String,
    pub tw: (i64, i64),
    pub fcols: (i64, i64),
    pub fname: String,
    pub ffps: f64,
    pub ainfo: Value,
    pub new_bus: String,
    pub station: forge::Station,
    pub heat: forge::Heat,
    pub flow: Option<(Vec<forge::FlowNode>, Vec<forge::FlowEdge>, Instant)>,
    pub flow_open: Option<PathBuf>,
    pub docs: docs_ui::DocsUi,
    pub parts: parts_ui::PartsUi,
    pub web: web::WebUi,
    pub desk: desk_export::DeskUi,
    pub plug: plugins::PluginUi,
    pub pics: pictures::PicState,
    pub flags: Option<(Vec<flags::FlagRow>, Vec<String>, Instant)>,
    pub flag_q: String,
    pub flag_hits: Vec<(String, String)>,
    pub mode2d: bool,
    pub lib_tab: u8,
    pub lib_q: String,
    pub nav: nav::Nav,
    pub sel_sent: Vec<String>,
    pub info_at: Instant,
    pub lib_view: u8,
    pub lib_size: f32,
    pub maximized: bool,
    pub stats: bool,
    pub stats_at: Instant,
    pub stats_val: Value,
    pub paused_game: bool,
    pub cmds: Vec<String>,
    pub place_at: Option<String>,
    pub x: extras::Extras,
}
impl Default for Xf {
    fn default() -> Self {
        Xf {
            tool: 1,
            snap: false,
            local: false,
            step: 8.0,
            acc: (0.0, 0.0),
            ang_last: 0.0,
            ang_acc: 0.0,
            sent: (false, false, 8),
            multi: vec![],
            filter: String::new(),
            box_a: None,
            box_b: (0.0, 0.0),
            tabs: vec![],
            tinfo: Value::Null,
            finfo: Value::Null,
            tsel: (0, 0),
            paint: false,
            ttex: None,
            poll_at: None,
            pick_img: String::new(),
            tw: (16, 16),
            fcols: (4, 1),
            fname: "walk".into(),
            ffps: 8.0,
            ainfo: Value::Null,
            new_bus: String::new(),
            station: forge::Station::Forge,
            heat: Default::default(),
            flow: None,
            docs: docs_ui::DocsUi::default(),
            parts: parts_ui::PartsUi::default(),
            web: web::WebUi::default(),
            desk: desk_export::DeskUi::default(),
            plug: plugins::PluginUi::default(),
            pics: pictures::PicState::default(),
            flags: None,
            flag_q: String::new(),
            flag_hits: vec![],
            flow_open: None,
            mode2d: false,
            lib_tab: 0,
            lib_q: String::new(),
            nav: nav::Nav::default(),
            sel_sent: vec![],
            info_at: Instant::now(),
            lib_view: 0,
            lib_size: 96.0,
            maximized: false,
            stats: false,
            stats_at: Instant::now(),
            stats_val: Value::Null,
            paused_game: false,
            cmds: vec![],
            place_at: None,
            x: extras::Extras::default(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Crash {
    pub count: u32,
    pub retry_at: Option<Instant>,
    pub scene: Option<String>,
    pub stable_since: Option<Instant>,
    pub booting: Option<(Instant, usize)>,
}

impl Crash {
    pub(crate) fn boot_stalled(&mut self, now: Instant, lines: usize, limit: Duration) -> bool {
        match self.booting {
            Some((since, seen)) if seen == lines => now.duration_since(since) >= limit,
            _ => {
                self.booting = Some((now, lines));
                false
            }
        }
    }
}

fn boot_limit() -> Duration {
    #[cfg(test)]
    if let Some(seconds) = std::env::var("KILN_BOOT_LIMIT").ok().and_then(|v| v.parse().ok()) {
        return Duration::from_secs(seconds);
    }
    Duration::from_secs(60)
}
pub(crate) fn backoff(count: u32) -> Duration {
    Duration::from_millis(1000 * (1u64 << count.min(4)))
}

pub struct Engine {
    crash: Crash,
    fcol: icons::FolderColors,
    xf: Xf,
    bin: Option<PathBuf>,
    projects: Vec<PathBuf>,
    proj: Option<PathBuf>,
    host: Option<Host>,
    starting: Option<mpsc::Receiver<Result<Host, String>>>,
    status: String,
    tex: Option<egui::TextureHandle>,
    frame_size: (usize, usize),
    want: (u32, u32),
    want_since: Instant,
    sent_size: (u32, u32),
    fps: (Instant, u32, u32),
    pending: Vec<(mpsc::Receiver<String>, Rk)>,
    scene: Option<Scene>,
    sel: String,
    props: Vec<PropItem>,
    props_for: (String, Vec<String>),
    props_cls: String,
    sub: Vec<String>,
    info: Value,
    info_inflight: bool,
    need_refresh: bool,
    groups: Value,
    expanded: HashSet<String>,
    rename: Option<String>,
    classes: Vec<(String, i64)>,
    resclasses: HashMap<String, Vec<String>>,
    dlg: Option<Dlg>,
    insp_tab: InspTab,
    prop_filter: String,
    cam2: [f32; 3],
    cam3: [f32; 6],
    view_drag: Option<view::Drag>,
    buttons: i32,
    last_pos: Option<(f32, f32)>,
    files: Vec<(PathBuf, usize, bool)>,
    files_at: Instant,
    collapsed: HashSet<PathBuf>,
    file_sel: Option<PathBuf>,
    open_files: Vec<OpenFile>,
    center: usize,
    bottom: Bottom,
    show_bottom: bool,
    pending_play: Option<Option<String>>,
    play_import: Option<(mpsc::Receiver<Result<(Vec<String>, std::time::SystemTime), String>>, Option<String>)>,
    recovery_seen: String,
    recovery_at: Instant,
    resting: bool,
    recovery_offer: Option<String>,
    just_imported: bool,
    play_from: Option<forge::Station>,
    was_playing: bool,
    game_host: Option<Host>,
    anims: Value,
    anim_cur: String,
    anim_time: f32,
    anim_play: bool,
    anim_sent: Instant,
    anim_for: String,
    anim_new: String,
    anim_target: String,
    emb: Vec<embed::Embedded>,
    emb_host: Option<embed::EmbedHost>,
    save_embedded_next: Option<usize>,
    hub: Option<hub::HubState>,
    pending_locate: Option<(String, i64)>,
    requested: HashSet<String>,
    remote_ids: std::collections::HashMap<String, u64>,
    bp_cond: std::collections::HashMap<(String, i64), String>,
    bp_edit: Option<(String, i64, String)>,
    db: eide::Db,
    project_classes: Vec<String>,
    exec: Option<(PathBuf, u32)>,
    pending_sel: Option<(usize, usize)>,
    comp_accept: bool,
    editor_action: Option<EditorAct>,
    project_diags: Vec<(PathBuf, Diag)>,
    project_lint_pending: usize,
    project_lint_notify: bool,
    git_msg: String,
    git_changes: Vec<(char, String)>,
    git_rows: Vec<panels_git::Row>,
    git_at: Instant,
    dbg_connected: bool,
    dbg: Option<dbg::Dbg>,
    paused: Option<Pause>,
    breakpoints: HashMap<PathBuf, std::collections::BTreeSet<u32>>,
    #[cfg(test)]
    boot: bool,
    playing: bool,
    remote: Value,
    remote_sel: String,
    remote_props: Vec<(String, String)>,
    remote_at: Instant,
    connect_form: (String, String, String),
}

fn scene_by_uid(root: &Path, uid: &str) -> Option<String> {
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path: PathBuf = entry.path();
            if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "uid") && std::fs::read_to_string(&path).is_ok_and(|t| t.trim() == uid) {
                return Some(res_path(root, &path.with_extension("")));
            }
        }
    }
    None
}

fn bin_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    crate::shell::data_dir(false)
        .map(|d| d.join("engine").join(if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" }))
        .filter(|p| p.is_file())
}

#[cfg(test)]
#[path = "../../tests/unit/tabs/engine/e2e/e2e.rs"]
mod e2e;

pub fn new() -> Box<dyn Tab> {
    Box::new(make())
}

fn make() -> Engine {
    #[cfg(test)]
    let shot = crate::dev_env("KILN_ENGINE_SHOT").ok().map(PathBuf::from);
    #[cfg(not(test))]
    let shot: Option<PathBuf> = None;
    #[cfg(test)]
    let projects: Vec<PathBuf> = vec![];
    #[cfg(not(test))]
    let projects = super::projects::godot_projects();
    let now = Instant::now();
    #[cfg(test)]
    let booting = shot.is_some();
    let projects = if let Some(p) = &shot { vec![p.clone()] } else { projects };
    Engine {
        crash: Crash::default(),
        fcol: Default::default(),
        xf: Xf::default(),
        bin: bin_path(),
        proj: projects.first().cloned(),
        projects,
        host: None,
        starting: None,
        status: String::new(),
        tex: None,
        frame_size: (0, 0),
        want: (1280, 720),
        want_since: now,
        sent_size: (0, 0),
        fps: (now, 0, 0),
        pending: vec![],
        scene: None,
        sel: String::new(),
        props: vec![],
        props_for: (String::new(), vec![]),
        props_cls: String::new(),
        sub: vec![],
        info: Value::Null,
        info_inflight: false,
        need_refresh: false,
        groups: Value::Null,
        expanded: HashSet::new(),
        rename: None,
        classes: vec![],
        resclasses: HashMap::new(),
        dlg: None,
        insp_tab: InspTab::Props,
        prop_filter: String::new(),
        cam2: [1.0, 0.0, 0.0],
        cam3: [0.6, 0.5, 8.0, 0.0, 0.0, 0.0],
        view_drag: None,
        buttons: 0,
        last_pos: None,
        files: vec![],
        files_at: now - Duration::from_secs(60),
        collapsed: HashSet::new(),
        file_sel: None,
        open_files: vec![],
        pending_play: None,
        play_import: None,
        just_imported: false,
        recovery_seen: String::new(),
        recovery_at: now,
        resting: false,
        recovery_offer: None,
        play_from: None,
        was_playing: false,
        game_host: None,
        center: 0,
        bottom: Bottom::Library,
        show_bottom: true,
        anims: Value::Null,
        anim_cur: String::new(),
        anim_time: 0.0,
        anim_play: false,
        anim_sent: now,
        anim_for: String::new(),
        anim_new: String::new(),
        anim_target: String::new(),
        emb: vec![],
        emb_host: None,
        save_embedded_next: None,
        hub: None,
        pending_locate: None,
        requested: HashSet::new(),
        remote_ids: std::collections::HashMap::new(),
        bp_cond: std::collections::HashMap::new(),
        bp_edit: None,
        db: eide::Db::new(),
        project_classes: vec![],
        exec: None,
        pending_sel: None,
        comp_accept: false,
        editor_action: None,
        project_diags: vec![],
        project_lint_pending: 0,
        project_lint_notify: false,
        git_msg: String::new(),
        git_changes: vec![],
        git_rows: vec![],
        git_at: now - Duration::from_secs(60),
        dbg_connected: false,
        dbg: None,
        paused: None,
        breakpoints: HashMap::new(),
        #[cfg(test)]
        boot: booting,
        playing: false,
        remote: Value::Null,
        remote_sel: ".".into(),
        remote_props: vec![],
        remote_at: now,
        connect_form: (String::new(), String::new(), String::new()),
    }
}

fn parse_props(v: &Value) -> Vec<PropItem> {
    let all: Vec<PropItem> = v["props"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| PropItem {
                    n: p["n"].as_str().unwrap_or("").into(),
                    t: p["t"].as_i64().unwrap_or(0),
                    h: p["h"].as_i64().unwrap_or(0),
                    hs: p["hs"].as_str().unwrap_or("").into(),
                    s: p["s"].as_str().unwrap_or("").into(),
                    res: p["res"].as_str().unwrap_or("").into(),
                    d: p["d"].as_str().unwrap_or("").into(),
                    r: p["r"].as_bool() == Some(true),
                    rp: p["rp"].as_str().unwrap_or("").into(),
                    cat: p["cat"].as_str().unwrap_or("").into(),
                    group: p["group"].as_str().unwrap_or("").into(),
                })
                .collect()
        })
        .unwrap_or_default();
    let mut blocks: Vec<Vec<PropItem>> = vec![];
    for it in all {
        if !it.cat.is_empty() || blocks.is_empty() {
            blocks.push(vec![]);
        }
        if let Some(b) = blocks.last_mut() {
            b.push(it);
        }
    }
    blocks.reverse();
    blocks.into_iter().flatten().collect()
}

fn find<'a>(n: &'a Value, path: &str) -> Option<&'a Value> {
    if n["p"].as_str() == Some(path) {
        return Some(n);
    }
    n["k"].as_array()?.iter().find_map(|c| find(c, path))
}

pub(super) fn res_path(project: &Path, p: &Path) -> String {
    format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/"))
}

impl Engine {
    pub(super) fn scan_files(&mut self) {
        self.files_at = Instant::now();
        self.files.clear();
        let Some(root) = self.host.as_ref().map(|h| h.project.clone()).or_else(|| self.proj.clone()) else { return };
        self.files = watch::scan_rows(&root, &self.collapsed);
    }
    fn remote_props_of(props: &[dbg::Var]) -> Vec<(String, String)> {
        props
            .iter()
            .filter_map(|p| {
                let dbg::Var::Arr(f) = p else { return None };
                let name = f.first()?.text();
                let usage = f.get(4).map_or(0, |x| x.int());
                if name.is_empty() || usage & (64 | 128 | 256) != 0 || usage & (4 | 4096) == 0 {
                    return None;
                }
                let value = f
                    .get(5)
                    .map(|x| match x {
                        dbg::Var::Str(s) | dbg::Var::Path(s) => s.clone(),
                        o => o.show(),
                    })
                    .unwrap_or_default();
                Some((name, value))
            })
            .collect()
    }
    fn remote_call(&mut self, m: &str, args: &Value) -> bool {
        if self.game_host.is_none() {
            return false;
        }
        let Some(d) = &self.dbg else { return true };
        match m {
            "stats" => true,
            "play_tree" => {
                if std::env::var("KILN_TRACE_REMOTE").is_ok() {
                    eprintln!("REMOTE tree request connected={}", d.is_connected());
                }
                if self.show_bottom
                    && (self.bottom == Bottom::Debug || (self.bottom == Bottom::Profiler && !self.xf.x.prof.watches.is_empty()))
                {
                    d.send("scene:request_scene_tree", vec![]);
                }
                true
            }
            "play_props" => {
                if let Some(id) = args[0].as_str().and_then(|p| self.remote_ids.get(p)) {
                    d.send("scene:inspect_objects", vec![dbg::Var::Arr(vec![dbg::Var::Int(*id as i64)]), dbg::Var::Bool(false)]);
                }
                true
            }
            "play_set" => {
                if let (Some(id), Some(name), Some(text)) =
                    (args[0].as_str().and_then(|p| self.remote_ids.get(p)), args[1].as_str(), args[2].as_str())
                {
                    d.send(
                        "scene:set_object_property",
                        vec![dbg::Var::Int(*id as i64), dbg::Var::Str(name.to_string()), dbg::parse_value(text)],
                    );
                    self.remote_at = Instant::now() - Duration::from_secs(5);
                }
                true
            }
            "play_xbegin" => {
                let path: String = args[0].as_str().unwrap_or("").to_string();
                self.xf.x.game.xbase = runtime_xform::base_from(&path, &self.remote_props);
                true
            }
            "play_xdrag" => {
                if let (Some(base), Some(mode)) = (self.xf.x.game.xbase.as_mut(), args[0].as_str()) {
                    if let Some((name, text)) =
                        runtime_xform::dragged(mode, base, args[1].as_f64().unwrap_or(0.0), args[2].as_f64().unwrap_or(0.0))
                    {
                        base.touched = Some(name);
                        if let Some(id) = self.remote_ids.get(&base.path) {
                            d.send(
                                "scene:set_object_property",
                                vec![dbg::Var::Int(*id as i64), dbg::Var::Str(name.to_string()), dbg::parse_value(&text)],
                            );
                        }
                    }
                }
                true
            }
            "play_xend" => {
                if let Some(base) = self.xf.x.game.xbase.take() {
                    if let Some(name) = base.touched {
                        if let Some(text) = runtime_xform::original(&base, name) {
                            self.xf.x.game.xundo.push((base.path.clone(), name, text));
                        }
                    }
                }
                self.remote_at = Instant::now() - Duration::from_secs(5);
                true
            }
            "play_undo" => {
                if let Some((path, name, text)) = self.xf.x.game.xundo.pop() {
                    if let Some(id) = self.remote_ids.get(&path) {
                        d.send(
                            "scene:set_object_property",
                            vec![dbg::Var::Int(*id as i64), dbg::Var::Str(name.to_string()), dbg::parse_value(&text)],
                        );
                    }
                    self.remote_at = Instant::now() - Duration::from_secs(5);
                }
                true
            }
            _ => false,
        }
    }
    fn rest(&mut self, resting: bool) {
        if self.resting == resting || (resting && self.playing) || !self.host.as_ref().is_some_and(|h| h.is_ready()) {
            return;
        }
        self.resting = resting;
        self.call("frame_rate", json!([if resting { 5 } else { host::display_hz() }]), Rk::Quiet);
    }
    fn call(&mut self, m: &str, args: Value, k: Rk) {
        if self.remote_call(m, &args) {
            return;
        }
        self.live_push(m, &args);
        if m == "save" {
            self.xf.x.self_write_at = Instant::now();
        }
        if !matches!(
            k,
            Rk::Handles
                | Rk::Info
                | Rk::TileInfo
                | Rk::FramesInfo
                | Rk::BusInfo
                | Rk::RTree
                | Rk::RProps
                | Rk::Stats
                | Rk::History
                | Rk::Material
                | Rk::Bones
                | Rk::Sm
                | Rk::Poly
                | Rk::Shape
                | Rk::Watch(_)
                | Rk::Lint(_)
                | Rk::Complete(_)
                | Rk::Hint(_)
                | Rk::Lookup(_)
        ) {
            self.xf.nav.touch();
        }
        if let Some(h) = &mut self.host {
            let rx = h.api(m, &args.to_string());
            self.pending.push((rx, k));
        }
    }
    fn warn_missing_files(&mut self, scene: &str) {
        let lines: Vec<String> = self
            .host
            .as_ref()
            .map(|h| h.log.lock().map(|l| l.iter().rev().take(40).cloned().collect()).unwrap_or_default())
            .unwrap_or_default();
        let mut missing: Vec<String> = vec![];
        for l in &lines {
            if let Some(i) = l.find("referenced non-existent resource at: ") {
                let f = l[i + 37..].trim().to_string();
                if !missing.contains(&f) && !self.requested.contains(&format!("missing:{scene}:{f}")) {
                    missing.push(f);
                }
            }
        }
        if missing.is_empty() {
            return;
        }
        for f in &missing {
            self.requested.insert(format!("missing:{scene}:{f}"));
        }
        notify(
            Level::Warn,
            format!(
                "{scene} points at {} file(s) that do not exist: {}",
                missing.len(),
                missing.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
            ),
        );
    }
    fn sel_class(&self) -> String {
        self.scene.as_ref().and_then(|s| find(&s.tree, &self.sel)).and_then(|n| n["c"].as_str()).unwrap_or("").to_string()
    }
    fn project(&self) -> Option<PathBuf> {
        let h = self.host.as_ref().map(|h| h.project.clone());
        #[cfg(test)]
        {
            return h.or_else(|| self.proj.clone());
        }
        #[cfg(not(test))]
        {
            h
        }
    }
    fn start(&mut self, ctx: &egui::Context) {
        let (Some(bin), Some(p)) = (self.bin.clone(), self.proj.clone()) else { return };
        let Some(dir) = crate::shell::data_dir(false).map(|d| d.join("engine")) else { return };
        let _ = std::fs::create_dir_all(&dir);
        let script = dir.join("kiln_host.gd");
        let _ = std::fs::write(&script, HOST_SCRIPT);
        crate::tabs::fd::set_game_project(Some(p.clone()));
        let dbgs = dbg::Dbg::listen(Some(ctx.clone()));
        let dbg_port = dbgs.as_ref().map(|d| d.port);
        self.dbg = dbgs;
        self.paused = None;
        let (tx, rx) = mpsc::channel();
        let c = ctx.clone();
        self.starting = Some(rx);
        self.status = "Importing the project and warming up the kiln…".into();
        self.sent_size = (0, 0);
        std::thread::spawn(move || {
            let r = host::import_project(&bin, &p, false)
                .and_then(|_| Host::start(&bin, &p, &script, Some(c.clone()), if inproc() { dbg_port } else { None }));
            let _ = tx.send(r);
            c.request_repaint();
        });
    }
    fn stop(&mut self) {
        self.play_import = None;
        self.game_host = None;
        self.xf.x.game.xbase = None;
        self.xf.x.game.xundo.clear();
        self.xf.nav.sent = None;
        self.xf.sel_sent.clear();
        self.xf.x.guides_sent.clear();
        self.xf.x.vertex_sent = false;
        self.xf.x.pseudoloc_sent = false;
        self.xf.x.game.dual_sent = false;
        self.xf.x.game.focused_once = false;
        self.xf.x.proto_warned = false;
        self.xf.x.quit_seen = 0;
        self.xf.x.game.tex = None;
        self.xf.x.game.blank_since = None;
        crate::tabs::fd::set_game_project(None);
        self.paused = None;
        self.exec = None;
        self.dbg = None;
        self.dbg_connected = false;
        self.requested.clear();
        self.host = None;
        self.starting = None;
        self.tex = None;
        self.playing = false;
        self.scene = None;
        self.pending.clear();
        self.status.clear();
        self.frame_size = (0, 0);
        self.sel.clear();
        self.props.clear();
        self.info = Value::Null;
        self.info_inflight = false;
    }
    fn select(&mut self, p: String) {
        let cls = self.scene.as_ref().and_then(|s| find(&s.tree, &p)).and_then(|n| n["c"].as_str()).unwrap_or("").to_string();
        if cls != "AnimationPlayer" && !p.is_empty() {
            self.anim_target = p.clone();
        }
        self.sel = p;
        self.sub.clear();
        self.need_refresh = true;
        self.info = Value::Null;
        self.xf.x.anim_stale = true;
    }
    fn main_scene(&self) -> Option<String> {
        #[cfg(test)]
        if let Ok(s) = crate::dev_env("KILN_ENGINE_SHOT_SCENE") {
            return Some(s);
        }
        let root: PathBuf = self.project()?;
        let text: String = std::fs::read_to_string(root.join("project.godot")).ok()?;
        let raw: String = pcfg::get(&text, "application/run/main_scene")?.trim().trim_matches('"').to_string();
        let res: String = if raw.starts_with("uid://") { scene_by_uid(&root, &raw)? } else { raw };
        if res.is_empty() || !root.join(res.trim_start_matches("res://")).is_file() {
            return None;
        }
        Some(res)
    }
    fn set_main_scene(&mut self, res: &str) {
        let Some(root) = self.project() else { return };
        let file: PathBuf = root.join("project.godot");
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        let next: String = pcfg::set(&text, "application/run/main_scene", &format!("\"{res}\""));
        match crate::util::save_file(&file, next) {
            Ok(_) => notify(Level::Success, format!("{} is now the main scene", res.trim_start_matches("res://"))),
            Err(e) => notify(Level::Error, format!("Could not save project.godot: {e}")),
        }
    }
    fn session_load(&self) -> (Vec<String>, Option<String>) {
        let Some(root) = self.project() else { return (vec![], None) };
        let Some(v) = std::fs::read_to_string(root.join(".godot").join("kiln_session.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            return (vec![], None);
        };
        let exists = |r: &str| root.join(r.trim_start_matches("res://")).is_file();
        let tabs: Vec<String> = v["tabs"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str()).filter(|r| exists(r)).map(String::from).collect())
            .unwrap_or_default();
        let active: Option<String> = v["active"].as_str().filter(|r| exists(r)).map(String::from).or_else(|| tabs.first().cloned());
        (tabs, active)
    }
    fn session_save(&mut self) {
        let (Some(root), Some(scene)) = (self.project(), self.scene.as_ref()) else { return };
        let text: String = json!({"tabs": self.xf.tabs, "active": scene.path}).to_string();
        if text == self.xf.x.session_last {
            return;
        }
        self.xf.x.session_last = text.clone();
        let _ = std::fs::create_dir_all(root.join(".godot"));
        let _ = std::fs::write(root.join(".godot").join("kiln_session.json"), text);
    }
    fn main_scene_prompt(&mut self, ctx: &egui::Context) {
        if !self.xf.x.main_prompt {
            return;
        }
        let Some(root) = self.project() else { return };
        let scenes: Vec<String> = panels::scenes_in(&root);
        let mut chosen: Option<String> = None;
        let mut close: bool = false;
        egui::Window::new("Pick the main scene").collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label("Pick the scene your game starts with. You can change it later in Project settings.");
            egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(240.0).show(ui, |ui| {
                for scene in &scenes {
                    if ui.selectable_label(false, scene.trim_start_matches("res://")).clicked() {
                        chosen = Some(scene.clone());
                    }
                }
                if scenes.is_empty() {
                    ui.label("This project has no scenes yet. Make one with File, New scene.");
                }
            });
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
        if let Some(scene) = chosen {
            self.xf.x.main_prompt = false;
            self.set_main_scene(&scene);
            self.play(None);
        }
        if close {
            self.xf.x.main_prompt = false;
        }
    }
    fn open_scene(&mut self, res: String) {
        if self.scene.as_ref().is_some_and(|s| s.dirty) {
            if self.xf.x.ep.prefs.confirm_discard {
                self.dlg = Some(Dlg::Unsaved(res));
                return;
            }
            self.call("save", json!([]), Rk::Saved(false));
        }
        self.call("open", json!([res.clone()]), Rk::Open(res));
        self.center = 0;
    }
    fn start_game_process(&mut self, scene: &str) {
        self.game_host = None;
        let (Some(bin), Some(project)) = (self.bin.clone(), self.project()) else { return };
        let native: (u32, u32) = game_view::native_game_size(&project);
        let want: (u32, u32) = if self.xf.x.game.want.0 > 0 { self.xf.x.game.want } else { native };
        let wants_debugger: bool = self.breakpoints.values().any(|set| !set.is_empty()) || run_debug::opts().break_on_errors;
        let _ = wants_debugger;
        let port: Option<u16> = if std::env::var("KILN_NO_DEBUGGER").is_ok() || run_debug::opts().no_debugger {
            None
        } else {
            self.dbg.as_ref().map(|d| d.port)
        };
        let shared = self.host.as_ref().map(|h| h.log.clone()).unwrap_or_default();
        match Host::start_game(&bin, &project, scene, want, crate::tabs::fd::ctx(), port, shared) {
            Ok(mut h) => {
                h.gfps(host::display_hz());
                self.xf.x.game.focus_sent = None;
                self.xf.x.game.rts = None;
                self.game_host = Some(h);
                self.xf.x.game.speed_sent = usize::MAX;
                self.game_release_all();
                self.xf.x.game.focused_once = false;
                self.xf.x.game.last_pos = None;
                self.xf.x.game.tex = None;
                self.xf.x.game.sent = want;
                self.xf.x.game.blank_since = None;
                self.xf.x.game.frame = (0, 0);
                self.playing = true;
                self.remote_at = Instant::now() - Duration::from_secs(5);
                home::mark_played(&project);
            }
            Err(e) => {
                notify(Level::Error, e);
                self.playing = false;
            }
        }
    }

    fn play(&mut self, path: Option<String>) {
        if self.play_import.is_some() {
            return;
        }
        let just_imported = std::mem::take(&mut self.just_imported);
        let t_play = Instant::now();
        let trace = std::env::var("KILN_TRACE_PLAY").is_ok();
        if !self.compile_all() {
            self.fix_errors_first();
            return;
        }
        if trace {
            eprintln!("PLAYTRACE compile {:?}", t_play.elapsed());
        }
        if trace {
            eprintln!("PLAYTRACE check {:?}", t_play.elapsed());
        }
        if inproc() && self.xf.x.game.host_used && self.host.is_some() {
            self.pending_play = Some(path);
            self.xf.x.game.host_used = false;
            notify(Level::Info, "Starting a fresh engine so the game runs like a new Godot launch…");
            self.crash = Crash::default();
            self.stop();
            return;
        }
        self.xf.x.game.host_used = true;
        for i in 0..self.open_files.len() {
            if self.open_files[i].text != self.open_files[i].saved {
                let mut f = self.open_files.remove(i);
                self.save_open_file(&mut f);
                self.open_files.insert(i, f);
            }
        }
        let Some(p) = path.or_else(|| self.main_scene()) else {
            self.xf.x.main_prompt = true;
            return;
        };
        if !just_imported {
            self.save_changed_scripts();
            self.xf.x.cs.looked = None;
            self.cs_refresh();
            if self.xf.x.cs.is_cs && !self.xf.x.cs.ready {
                notify(Level::Error, "This game uses C#, which is not installed. Add it in Settings, under Storage");
                return;
            }
            self.xf.x.cs.build_wanted = false;
            let sharp = self.xf.x.cs.setup.clone().filter(|_| self.xf.x.cs.is_cs);
            let built = self.xf.x.cs.built.clone();
            if let (Some(bin), Some(project)) = (self.bin.clone(), self.project()) {
                host::repair_scene_uids(&project);
                let import = host::needs_import(&project);
                let scripts = self.scripts_to_check();
                if import || !scripts.is_empty() || sharp.is_some() {
                    if import {
                        notify(Level::Info, "Importing new pictures, sounds and models. The game starts when that is done");
                    }
                    self.status = "Getting ready to play…".into();
                    let (tx, rx) = mpsc::channel();
                    let c = crate::tabs::fd::ctx();
                    let started = std::time::SystemTime::now();
                    std::thread::spawn(move || {
                        let imported = if import { host::import_project(&bin, &project, true) } else { Ok(()) };
                        let _ = tx.send(imported.map(|()| {
                            let mut errors = ide_ui::check_script_files(&bin, &project, &scripts);
                            if let Some(setup) = sharp {
                                let result = crate::csharp::build(&setup, &project);
                                errors.extend(csharp_ui::build_lines(&project, &result));
                                if let Ok(mut slot) = built.lock() {
                                    *slot = Some(result);
                                }
                            }
                            (errors, started)
                        }));
                        if let Some(c) = c {
                            c.request_repaint();
                        }
                    });
                    self.play_import = Some((rx, Some(p.clone())));
                    return;
                }
            }
        }
        if trace {
            eprintln!("PLAYTRACE import {:?}", t_play.elapsed());
        }
        if self.xf.x.ep.prefs.clear_output_on_play {
            if let Some(h) = &self.host {
                if let Ok(mut log) = h.log.lock() {
                    log.clear();
                }
            }
        }
        self.show_output_on_play();
        if self.xf.station != forge::Station::Anvil {
            self.play_from = Some(self.xf.station);
        }
        self.xf.station = forge::Station::Anvil;
        self.apply_run_opts();
        let spawn_scene = p.clone();
        if inproc() {
            self.call("play", json!([p]), Rk::Play);
        } else {
            self.start_game_process(&p);
        }
        if trace {
            eprintln!("PLAYTRACE spawned {:?}", t_play.elapsed());
        }
        self.spawn_instances(&spawn_scene);
    }

    // print output is only visible on the Output tab
    fn show_output_on_play(&mut self) {
        if matches!(self.bottom, Bottom::Library | Bottom::States | Bottom::Tiles | Bottom::Frames | Bottom::Audio) {
            self.bottom = Bottom::Output;
        }
        self.show_bottom = true;
    }

    fn heat_tick(&mut self, ctx: &egui::Context) {
        let Some(pr) = self.project() else { return };
        let min_age = Duration::from_secs(if self.xf.nav.is_busy() || self.playing { 20 } else { 3 });
        let p2 = pr.clone();
        if let Some(h) = bg::cached(&format!("heat:{}", pr.display()), self.xf.x.watch_rev, min_age, ctx, move || forge::compute_heat(&p2))
        {
            if self.xf.heat.at != h.at {
                self.xf.heat = h;
            }
        }
    }

    fn live_assets(&mut self) {
        if self.game_host.is_none() {
            self.xf.x.play_changed.clear();
            self.xf.x.asset_jobs.clear();
            return;
        }
        let mut done: Vec<String> = vec![];
        self.xf.x.asset_jobs.retain(|(rx, res)| match rx.try_recv() {
            Ok(ok) => {
                if ok {
                    done.push(res.clone());
                }
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        if let Some(g) = &mut self.game_host {
            for res in done {
                g.greload(&res);
            }
        }
        let (Some(root), Some(bin)) = (self.project(), self.bin.clone()) else { return };
        let changed: Vec<PathBuf> = std::mem::take(&mut self.xf.x.play_changed);
        for p in changed.into_iter().take(4) {
            let res: String = res_path(&root, &p);
            let (tx, rx) = std::sync::mpsc::channel();
            let (b, r2) = (bin.clone(), root.clone());
            std::thread::spawn(move || {
                let _ = tx.send(host::import_project(&b, &r2, true).is_ok());
            });
            self.xf.x.asset_jobs.push((rx, res));
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        if self.playing {
            pad::ensure(ctx);
        }
        if pad::started() {
            let evs = pad::drain();
            if self.playing {
                for e in evs {
                    match e {
                        pad::PadEv::Button(d, b, p) => {
                            if let Some(g) = &mut self.game_host {
                                g.joy_button(d, b, p);
                            } else {
                                self.call("joy", json!(["btn", d, b, p]), Rk::Quiet);
                            }
                        }
                        pad::PadEv::Axis(d, a, v) if d >= 0 => {
                            if let Some(g) = &mut self.game_host {
                                g.joy_axis(d, a, v);
                            } else {
                                self.call("joy", json!(["axis", d, a, v]), Rk::Quiet);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        self.live_assets();
        if let Some(rx) = &self.starting {
            if let Ok(r) = rx.try_recv() {
                self.starting = None;
                match r {
                    Ok(h) => {
                        self.host = Some(h);
                        self.status = "Starting…".into();
                        self.files_at = Instant::now() - Duration::from_secs(60);
                    }
                    Err(e) => {
                        self.status = e.clone();
                        notify(Level::Error, e);
                    }
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if self.playing
            && self.host.as_ref().is_some_and(|h| h.quit_events.load(std::sync::atomic::Ordering::Acquire) != self.xf.x.quit_seen)
        {
            self.xf.x.quit_seen = self.host.as_ref().map_or(0, |h| h.quit_events.load(std::sync::atomic::Ordering::Acquire));
            self.playing = false;
            self.remote = Value::Null;
            self.paused = None;
            self.xf.x.game.tex = None;
            self.xf.x.game.blank_since = None;
            self.xf.x.game.dual_sent = false;
        }
        if let Some(t) = self.xf.x.step_until {
            if Instant::now() >= t {
                self.xf.x.step_until = None;
                if let Some(g) = &mut self.game_host {
                    g.gpause(true);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(10));
            }
        }
        if let Some(g) = &mut self.game_host {
            if !g.alive() {
                if let Some(note) = g.exit_note() {
                    notify(Level::Warn, note);
                }
                self.game_host = None;
                self.playing = false;
                self.remote = Value::Null;
                self.paused = None;
                self.xf.paused_game = false;
            }
        }
        let show_known_messages: bool = self.xf.x.ep.prefs.show_known_godot_messages;
        if let Some(h) = &mut self.host {
            if !h.alive() {
                let by_game: bool = h.game_quit.load(std::sync::atomic::Ordering::Acquire);
                let tail = h
                    .log
                    .lock()
                    .map(|l| {
                        known_messages::visible(l.clone(), show_known_messages)
                            .iter()
                            .rev()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(" | ")
                    })
                    .unwrap_or_default();
                let was = self.scene.as_ref().map(|s| s.path.clone());
                self.stop();
                if by_game {
                    self.crash.scene = was.clone();
                    self.crash.retry_at = Some(Instant::now());
                    self.status = "The game quit; restarting the engine…".into();
                    notify(Level::Info, "The game quit. Restarting the engine for the next run");
                } else {
                    self.crash.count += 1;
                }
                if by_game {
                } else if self.crash.count <= 3 {
                    self.crash.scene = was;
                    self.crash.retry_at = Some(Instant::now() + backoff(self.crash.count));
                    self.status = format!("The engine stopped; restarting ({}/3). {tail}", self.crash.count);
                    notify(Level::Warn, "The engine stopped; restarting it");
                } else {
                    self.status = format!("The engine stopped {} times in a row, so it stays off. {tail}", self.crash.count);
                    notify(Level::Error, "The engine keeps stopping. Press Start to try again");
                }
            }
        }
        self.watch_boot(ctx);
        if let Some(t) = self.crash.retry_at {
            if self.host.is_none() && self.starting.is_none() {
                if Instant::now() >= t {
                    self.crash.retry_at = None;
                    self.start(ctx);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(300));
                }
            }
        }
        if self.host.as_ref().is_some_and(|h| h.is_ready()) {
            let since = *self.crash.stable_since.get_or_insert_with(Instant::now);
            if since.elapsed() > Duration::from_secs(30) {
                self.crash.count = 0;
            }
        } else {
            self.crash.stable_since = None;
        }
        if let Some(h) = &self.host {
            if h.is_ready() && self.sent_size == (0, 0) {
                self.sent_size = (1, 1);
                self.status = "Running".into();
                if let Some(h) = self.host.as_mut() {
                    h.gfps(host::display_hz());
                }
                self.call("classes", Value::Null, Rk::Classes);
                self.call("bus_load", Value::Null, Rk::Quiet);
                if self.hub.is_none() {
                    self.open_hub();
                }
                let resume: Option<String> = self.crash.scene.take();
                let (tabs, active) = if resume.is_some() { (vec![], None) } else { self.session_load() };
                if resume.is_none() {
                    self.xf.tabs = tabs;
                }
                let main = resume.or(active).or_else(|| self.main_scene());
                if let Some(m) = main {
                    self.open_scene(m);
                }
            }
        }
        let mut done = vec![];
        let mut i = 0;
        while i < self.pending.len() {
            if let Ok(r) = self.pending[i].0.try_recv() {
                let (_, k) = self.pending.remove(i);
                done.push((k, r));
            } else {
                i += 1;
            }
        }
        for (k, r) in done {
            let v: Value = serde_json::from_str(&r).unwrap_or(Value::Null);
            self.handle(k, v);
        }
        self.pump_debug();
        if let Some((f, l)) = self.pending_locate.take() {
            self.locate_and_open(&f, l);
        }
    }

    fn watch_boot(&mut self, ctx: &egui::Context) {
        let Some(h) = self.host.as_ref().filter(|h| !h.is_ready()) else {
            self.crash.booting = None;
            return;
        };
        let lines: usize = h.log.lock().map_or(0, |l| l.len());
        ctx.request_repaint_after(Duration::from_secs(1));
        if !self.crash.boot_stalled(Instant::now(), lines, boot_limit()) {
            return;
        }
        let scene: Option<String> = self.crash.scene.take();
        self.stop();
        self.crash.booting = None;
        self.crash.count += 1;
        if self.crash.count <= 3 {
            self.crash.scene = scene;
            self.crash.retry_at = Some(Instant::now());
            self.status = format!("The engine froze while starting; trying again ({}/3)", self.crash.count);
            notify(Level::Warn, "The engine froze while starting. Trying again");
        } else {
            self.status = "The engine froze while starting 3 times in a row. Press Try again".into();
            notify(Level::Error, "The engine will not start. Open the Output panel to see why, then use Debug, Restart the engine");
        }
    }

    fn pump_debug(&mut self) {
        let mut msgs = vec![];
        let mut connected = false;
        if let Some(d) = &self.dbg {
            while let Ok(m) = d.rx.try_recv() {
                msgs.push(m);
            }
            connected = d.is_connected();
        }
        if connected && !self.dbg_connected {
            self.dbg_connected = true;
            self.sync_breakpoints();
        }
        if !connected {
            self.dbg_connected = false;
        }
        for m in msgs {
            if std::env::var("KILN_TRACE_REMOTE").is_ok() {
                eprintln!("DBGMSG {} {}", m.name, m.data.len());
            }
            match m.name.as_str() {
                "error" if self.game_host.is_some() => {
                    let d = &m.data;
                    let t = |i: usize| d.get(i).map(|x| x.text()).unwrap_or_default();
                    let warn = d.get(9).is_some_and(|x| x.int() != 0);
                    let msg = if t(8).is_empty() { t(7) } else { t(8) };
                    let line = d.get(6).map(|x| x.int()).unwrap_or(0);
                    if let Some(h) = &self.host {
                        if let Ok(mut l) = h.log.lock() {
                            for entry in [
                                format!("{}: {}", if warn { "WARNING" } else { "SCRIPT ERROR" }, msg),
                                format!("          at: {} ({}:{})", t(5), t(4), line),
                            ] {
                                host::stamp(&entry);
                                l.push(entry);
                            }
                        }
                    }
                }
                "debug_enter" => {
                    if !run_debug::opts().break_on_errors && run_debug::is_error_stop(&m.data.get(1).map(|x| x.text()).unwrap_or_default())
                    {
                        if let Some(d) = &self.dbg {
                            d.send("continue", vec![]);
                        }
                        continue;
                    }
                    self.paused = Some(Pause { error: m.data.get(1).map(|x| x.text()).unwrap_or_default(), ..Default::default() });
                    if let Some(d) = &self.dbg {
                        d.send("get_stack_dump", vec![]);
                    }
                }
                "stack_dump" => {
                    let n = m.data.first().map(|x| x.int()).unwrap_or(0) as usize;
                    let mut frames = vec![];
                    for i in 0..n / 3 {
                        if m.data.len() > 3 + i * 3 {
                            frames.push((m.data[1 + i * 3].text(), m.data[2 + i * 3].int(), m.data[3 + i * 3].text()));
                        }
                    }
                    let foreign = frames.first().is_some_and(|f| !f.0.starts_with("res://"));
                    if foreign || frames.is_empty() {
                        if let Some(d) = &self.dbg {
                            d.send("continue", vec![]);
                        }
                        self.paused = None;
                        continue;
                    }
                    let top = frames[0].clone();
                    let cond: Option<String> = self.bp_cond.get(&(top.0.clone(), top.1)).cloned().filter(|c| !c.trim().is_empty());
                    let is_breakpoint: bool = self.paused.as_ref().is_some_and(|p| !run_debug::is_error_stop(&p.error));
                    if let (Some(c), true) = (cond, is_breakpoint) {
                        if let Some(p) = &mut self.paused {
                            p.frames = frames;
                            p.frame_sel = 0;
                            p.cond = Some(c.clone());
                        }
                        if let Some(d) = &self.dbg {
                            d.send("evaluate", vec![dbg::Var::Str(c), dbg::Var::Int(0)]);
                        }
                        continue;
                    }
                    if let Some(p) = &mut self.paused {
                        p.frames = frames;
                        p.frame_sel = 0;
                    }
                    self.locate_and_open(&top.0, top.1);
                    if let Some(d) = &self.dbg {
                        d.send("get_stack_frame_vars", vec![dbg::Var::Int(0)]);
                    }
                }
                "evaluation_return" if self.paused.as_ref().is_some_and(|p| p.cond.is_some()) => {
                    let value: Option<&dbg::Var> = m.data.get(3).or(m.data.last());
                    let truthy: bool = match value {
                        Some(dbg::Var::Bool(b)) => *b,
                        Some(dbg::Var::Int(i)) => *i != 0,
                        Some(dbg::Var::Float(f)) => *f != 0.0,
                        Some(dbg::Var::Nil) | None => true,
                        Some(_) => true,
                    };
                    if let Some(p) = &mut self.paused {
                        p.cond = None;
                    }
                    if !truthy {
                        if let Some(d) = &self.dbg {
                            d.send("continue", vec![]);
                        }
                        self.paused = None;
                        self.exec = None;
                    } else if let Some(top) = self.paused.as_ref().and_then(|p| p.frames.first().cloned()) {
                        self.locate_and_open(&top.0, top.1);
                        if let Some(d) = &self.dbg {
                            d.send("get_stack_frame_vars", vec![dbg::Var::Int(0)]);
                        }
                    }
                }
                "evaluation_return" => {
                    let value = m
                        .data
                        .get(3)
                        .or(m.data.last())
                        .map(|x| match x {
                            dbg::Var::Str(s) | dbg::Var::Path(s) => format!("\"{s}\""),
                            o => o.show(),
                        })
                        .unwrap_or_default();
                    self.xf.x.eval_out = format!("= {value}");
                }
                "stack_frame_vars" => {
                    if let Some(p) = &mut self.paused {
                        p.vars.clear();
                        p.want_vars = m.data.first().map(|x| x.int()).unwrap_or(0) as usize;
                    }
                }
                "stack_frame_var" => {
                    if let Some(p) = &mut self.paused {
                        if m.data.len() >= 4 {
                            p.vars.push((m.data[0].text(), m.data[1].int(), m.data[3].show()));
                        }
                    }
                }
                "multiplayer:bandwidth" => self.xf.x.netdbg.take_bandwidth(&m.data),
                "multiplayer:rpc" => self.xf.x.netdbg.take_rpc(&m.data),
                "servers:memory_usage" => self.xf.x.netdbg.take_memory(&m.data),
                "scene:click_ctrl" => self.xf.x.netdbg.take_click(&m.data),
                "scene:scene_tree" => {
                    fn build(d: &[dbg::Var], at: &mut usize, parent: &str, ids: &mut std::collections::HashMap<String, u64>) -> Value {
                        let i: usize = *at * 6;
                        *at += 1;
                        let (count, name, class, id): (usize, String, String, i64) = (
                            d.get(i).map_or(0, |x| x.int()) as usize,
                            d.get(i + 1).map(|x| x.text()).unwrap_or_default(),
                            d.get(i + 2).map(|x| x.text()).unwrap_or_default(),
                            d.get(i + 3).map_or(0, |x| x.int()),
                        );
                        let path: String = if parent.is_empty() {
                            ".".into()
                        } else if parent == "." {
                            name.clone()
                        } else {
                            format!("{parent}/{name}")
                        };
                        ids.insert(path.clone(), id as u64);
                        let mut kids: Vec<Value> = vec![];
                        for _ in 0..count {
                            if *at * 6 >= d.len() {
                                break;
                            }
                            kids.push(build(d, at, &path, ids));
                        }
                        json!({"n": name, "c": class, "p": path, "k": kids})
                    }
                    let mut ids: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
                    let mut at: usize = 0;
                    if !m.data.is_empty() {
                        self.remote = build(&m.data, &mut at, "", &mut ids);
                        self.remote_ids = ids;
                        if std::env::var("KILN_TRACE_REMOTE").is_ok() {
                            eprintln!("REMOTE TREE {}", self.remote);
                        }
                    }
                }
                "remote_objects_selected" => {
                    if let Some(dbg::Var::Arr(obj)) = m.data.first() {
                        let id: u64 = obj.first().map_or(0, |x| x.int()) as u64;
                        if let Some(path) = self.remote_ids.iter().find(|(_, v)| **v == id).map(|(k, _)| k.clone()) {
                            self.remote_sel = path;
                        }
                        if let Some(dbg::Var::Arr(props)) = obj.get(2) {
                            self.remote_props = Self::remote_props_of(props);
                        }
                        if self.remote_sel.is_empty() || !self.remote_ids.contains_key(&self.remote_sel) {
                            if let Some(d) = &self.dbg {
                                d.send("scene:request_scene_tree", vec![]);
                            }
                        }
                    }
                }
                "performance:profile_frame" if self.game_host.is_some() => {
                    if self.xf.stats_at.elapsed() > Duration::from_millis(150) {
                        self.xf.stats_at = Instant::now();
                        let g = |i: usize| {
                            m.data.get(i).map_or(0.0, |x| match x {
                                dbg::Var::Float(f) => *f,
                                o => o.int() as f64,
                            })
                        };
                        let v: Value = json!({"fps": g(0) as i64, "time_process": g(1) * 1000.0, "time_physics": g(2) * 1000.0, "mem": g(4) as i64, "nodes": g(9) as i64, "orphans": g(10) as i64, "objects": g(11) as i64, "draw": g(13) as i64, "vram": g(14) as i64, "active2d": g(17) as i64, "active3d": g(20) as i64, "pipes": [g(34), g(35), g(36), g(37), g(38)]});
                        self.xf.x.prof.push(profiler::sample_from(&v));
                        self.xf.stats_val = v;
                    }
                }
                "scene:inspect_objects" => {
                    if let Some(dbg::Var::Arr(obj)) = m.data.first() {
                        if let Some(dbg::Var::Arr(props)) = obj.get(2) {
                            self.remote_props = Self::remote_props_of(props);
                        }
                    }
                }
                "debug_exit" => {
                    self.paused = None;
                    self.exec = None;
                }
                _ => {}
            }
        }
        if !self.playing && self.paused.is_some() && self.host.is_none() {
            self.paused = None;
        }
    }

    fn handle(&mut self, k: Rk, v: Value) {
        if v["ok"] == Value::Bool(false) {
            if let Some(e) = v["err"].as_str() {
                if !matches!(k, Rk::Quiet | Rk::Lint(_) | Rk::Complete(_) | Rk::Hint(_) | Rk::Lookup(_)) {
                    notify(Level::Error, e);
                }
            }
        }
        if let Some(s) = &mut self.scene {
            if let Some(d) = v["dirty"].as_bool() {
                s.dirty = d;
            }
            if let Some(b) = v["can_undo"].as_bool() {
                s.can_undo = b;
            }
            if let Some(b) = v["can_redo"].as_bool() {
                s.can_redo = b;
            }
        }
        if let (Some(u), Some(r)) = (v["undo_n"].as_u64(), v["redo_n"].as_u64()) {
            self.xf.x.hist.sync_scene(u as usize, r as usize);
        }
        match k {
            Rk::Open(path) => {
                if v["ok"] == Value::Bool(true) {
                    self.warn_missing_files(&path);
                    let fresh_scene: bool = self.scene.as_ref().map(|s| s.path.clone()).as_ref() != Some(&path);
                    if fresh_scene {
                        self.anim_for.clear();
                        self.call("frame_all", Value::Null, Rk::Quiet);
                    }
                    self.xf.mode2d = false;
                    self.xf.x.view_open_at = Some(Instant::now());
                    self.xf.x.view_frame_for.clear();
                    self.xf.x.view_kicks = 0;
                    if !self.xf.tabs.contains(&path) {
                        self.xf.tabs.push(path.clone());
                    }
                    self.scene = Some(Scene { path, is3d: v["is3d"].as_bool().unwrap_or(false), ..Default::default() });
                    self.sel = ".".into();
                    #[cfg(test)]
                    {
                        if let Ok(x) = crate::dev_env("KILN_ENGINE_SHOT_SEL") {
                            self.sel = x;
                        }
                        if crate::dev_env("KILN_ENGINE_SHOT_DRAWER").is_ok() {
                            self.xf.x.drawer = true;
                        }
                        if let Ok(x) = crate::dev_env("KILN_ENGINE_SHOT_BOTTOM") {
                            self.bottom = match x.as_str() {
                                "anim" => Bottom::Anim,
                                "problems" => Bottom::Problems,
                                "git" => Bottom::Git,
                                _ => Bottom::Debug,
                            };
                        }
                    }
                    self.sub.clear();
                    self.need_refresh = true;
                    self.expanded.insert(".".into());
                    self.cam2 = [1.0, 0.0, 0.0];
                    self.cam3 = [0.6, 0.5, 8.0, 0.0, 0.0, 0.0];
                    self.send_cams();
                    self.last_pos = None;
                } else {
                    let why: String = v["err"].as_str().unwrap_or("The scene could not be opened").to_string();
                    self.xf.tabs.retain(|t| *t != path);
                    self.xf.x.ops.forget_recent(&path);
                    if self.scene.as_ref().is_some_and(|s| s.path == path) {
                        self.scene = None;
                    }
                    self.status = why.clone();
                    notify(Level::Error, why);
                }
            }
            Rk::Tree => {
                if let Some(s) = &mut self.scene {
                    s.tree = v["tree"].clone();
                }
            }
            Rk::Props(p, sub) => {
                if (p.clone(), sub.clone()) == self.props_for {
                    self.props = parse_props(&v);
                    self.props_cls = v["cls"].as_str().unwrap_or("").into();
                }
            }
            Rk::BusInfo => {
                self.xf.ainfo = v;
            }
            Rk::TileInfo => {
                self.xf.tinfo = v;
            }
            Rk::FramesInfo => {
                self.xf.finfo = v;
            }
            Rk::Info => {
                self.info = v;
                self.info_inflight = false;
            }
            Rk::Connected(method) => {
                if let (Some(project), Some(script)) = (self.project(), v["sc"].as_str()) {
                    if script.ends_with(".gd") && !script.contains("::") {
                        let file: PathBuf = project.join(script.trim_start_matches("res://"));
                        let busy: bool = self.open_files.iter().any(|f| f.path == file && f.text != f.saved);
                        if !busy {
                            match wiring::add_method(&file, &method, v["args"].as_str().unwrap_or("")) {
                                Ok(true) => {
                                    if let Some(f) = self.open_files.iter_mut().find(|f| f.path == file) {
                                        if let Ok(text) = std::fs::read_to_string(&file) {
                                            f.text = text.clone();
                                            f.saved = text;
                                        }
                                    }
                                    notify(Level::Success, format!("Added {method}() to the script"));
                                }
                                Ok(false) => {}
                                Err(error) => notify(Level::Error, error),
                            }
                        } else {
                            notify(Level::Warn, format!("Save the script, then add {method}() to it"));
                        }
                    }
                }
                self.call("groups", json!([self.sel.clone()]), Rk::Groups);
            }
            Rk::NewResFile => {
                if let Some(path) = v["path"].as_str() {
                    let made: String = path.to_string();
                    self.scan_files();
                    self.ops_cmd(scene_ops::Cmd::EditRes(made));
                }
            }
            Rk::Evaluated(path, from, to) => match v["result"].as_str() {
                Some(result) => {
                    if let Some(f) = self.open_files.iter_mut().find(|f| f.path == path) {
                        if to <= f.text.chars().count() {
                            ide_ui::splice(&mut f.text, from, to, result);
                        }
                    }
                }
                None => notify(Level::Error, v["err"].as_str().unwrap_or("That is not a sum the engine can work out")),
            },
            Rk::Locales => {
                self.xf.x.locales =
                    v["locales"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            }
            Rk::Vs => self.take_graph(v),
            Rk::VsClasses => {
                self.xf.x.vs.classes =
                    v["classes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            }
            Rk::ShaderPreview => {
                if let Some(file) = v["file"].as_str() {
                    self.xf.x.preview.file = file.to_string();
                }
            }
            Rk::Handles => {
                self.xf.x.handles.list = v;
            }
            Rk::AnimStart(kind) => {
                if let Some(created) = v["path"].as_str() {
                    let created: String = created.to_string();
                    self.anim_started(kind, created);
                }
            }
            Rk::TilePick => {
                if let Some(source) = v["source"].as_i64() {
                    let at = (v["atlas"][0].as_i64().unwrap_or(0), v["atlas"][1].as_i64().unwrap_or(0));
                    self.xf.x.tiles.source = source;
                    if at.0 >= 0 {
                        self.xf.tsel = at;
                        self.xf.x.tiles.scene_tile = -1;
                    } else {
                        self.xf.x.tiles.scene_tile = v["scene_tile"].as_i64().unwrap_or(-1);
                    }
                    self.xf.x.tiles.tool = 0;
                    self.xf.paint = true;
                }
            }
            Rk::PickList => {
                self.xf.x.arrange.under_mouse =
                    v["paths"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            }
            Rk::Boxed => {
                let paths: Vec<String> =
                    v["paths"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                if let Some(f) = paths.first().cloned() {
                    self.xf.multi = if paths.len() > 1 { paths } else { vec![] };
                    self.select(f);
                } else {
                    self.xf.multi.clear();
                }
            }
            Rk::Stats => {
                if self.game_host.is_none() {
                    self.xf.x.prof.push(profiler::sample_from(&v));
                }
                self.xf.stats_val = v;
            }
            Rk::Watch(expression) => {
                self.xf.x.prof.results.insert(expression, (v["ok"].as_bool().unwrap_or(false), v["s"].as_str().unwrap_or("").to_string()));
            }
            Rk::History => {
                self.xf.x.history =
                    v["undo"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
            }
            Rk::Material => {
                self.xf.x.material = v;
            }
            Rk::Bones => {
                self.xf.x.bones = v;
            }
            Rk::Sm => {
                self.xf.x.sm = v;
            }
            Rk::Poly => {
                self.poly_store(v);
            }
            Rk::Shape => {
                self.xf.x.poly.shape = v;
            }
            Rk::GamePick => {
                if let Some(picked) = v["path"].as_str() {
                    if !picked.is_empty() {
                        self.remote_sel = picked.to_string();
                        self.remote_at = Instant::now() - Duration::from_secs(5);
                    }
                }
            }
            Rk::Mut => {
                if let Some(position) = self.xf.place_at.take() {
                    if let Some(created) = v["path"].as_str() {
                        let created: String = created.to_string();
                        self.call("set", json!([created, [], "position", position]), Rk::Mut);
                    }
                }
                if let Some((card_id, card_name)) = self.xf.x.cast_bind.take() {
                    if let Some(created) = v["path"].as_str() {
                        let created: String = created.to_string();
                        self.call("meta", json!([created.clone(), "kiln_cast", card_id]), Rk::Quiet);
                        self.call("rename", json!([created, card_name]), Rk::Mut);
                    }
                }
                self.need_refresh = true;
                if let Some(p) = v["path"].as_str() {
                    if self.rename.is_some() || v["path"].is_string() {
                        let p = p.to_string();
                        self.select(p);
                    }
                }
            }
            Rk::Classes => {
                self.xf.x.class_tree = v["tree"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|c| {
                                (
                                    c["c"].as_str().unwrap_or("").to_string(),
                                    c["p"].as_str().unwrap_or("").to_string(),
                                    c["i"].as_bool().unwrap_or(false),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.classes = v["classes"]
                    .as_array()
                    .map(|a| a.iter().map(|c| (c["c"].as_str().unwrap_or("").to_string(), c["k"].as_i64().unwrap_or(0))).collect())
                    .unwrap_or_default()
            }
            Rk::ResClasses(b) => {
                let l =
                    v["classes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                self.resclasses.insert(b, l);
            }
            Rk::Curve => curve_ed::store(&v),
            Rk::Gradient => gradient_ed::store(&v),
            Rk::GmInfo => {
                let mut state = gm_paint::get();
                if v["ok"] == Value::Bool(true) {
                    state.info = v.clone();
                    if state.item == 0 && v["items"].as_array().is_some_and(|l| !l.is_empty()) {
                        state.item = v["items"][0]["id"].as_i64().unwrap_or(0);
                    }
                }
                gm_paint::set(state);
            }
            Rk::Toast => {
                if v["ok"] == Value::Bool(true) {
                    if let Some(m) = v["msg"].as_str() {
                        notify(Level::Success, m);
                    }
                } else {
                    notify(Level::Error, v["err"].as_str().unwrap_or("That did not work").to_string());
                }
            }
            Rk::ThemeEd => {
                if v["ok"] == Value::Bool(true) {
                    self.xf.x.theme_ed.types = v["types"].clone();
                    self.xf.x.theme_ed.err.clear();
                } else {
                    self.xf.x.theme_ed.err = v["err"].as_str().unwrap_or("Could not read the theme").to_string();
                }
            }
            Rk::Anims => {
                self.anims = v["anims"].clone();
                self.xf.x.anim.libraries = v["libraries"].clone();
                self.xf.x.anim.autoplay = v["autoplay"].as_str().unwrap_or("").to_string();
                self.xf.x.anim.root_motion = v["root_motion"].as_str().unwrap_or("").to_string();
            }
            Rk::TreeInfo => {
                self.xf.x.anim.tree = v;
            }
            Rk::LinkInfo => {
                self.xf.x.anim.link_info = v;
            }
            Rk::Groups => {
                let methods = self.groups["methods"].clone();
                self.groups = v;
                self.groups["methods"] = methods;
            }
            Rk::Methods => self.groups["methods"] = v["methods"].clone(),
            Rk::Saved(then_play) => {
                if v["ok"] == Value::Bool(true) {
                    self.xf.x.self_write_at = Instant::now();
                    notify(Level::Success, "Scene saved");
                    self.forget_recovery();
                    if then_play || (self.playing && run_debug::opts().sync_scene && self.game_host.is_none()) {
                        let p = self.scene.as_ref().map(|s| s.path.clone());
                        self.play(p);
                    }
                }
            }
            Rk::Play => {
                if v["ok"] == Value::Bool(true) {
                    if let Some(project) = self.project() {
                        home::mark_played(&project);
                    }
                    self.game_release_all();
                    self.xf.x.game.focused_once = false;
                    self.xf.x.game.last_pos = None;
                    self.playing = true;
                    self.remote_at = Instant::now() - Duration::from_secs(5);
                } else {
                    let why: String = v["err"].as_str().unwrap_or("The game could not start").to_string();
                    self.status = why.clone();
                    self.bottom = Bottom::Output;
                    notify(Level::Error, why);
                }
            }
            Rk::Picked => {
                let p = v["path"].as_str().unwrap_or("").to_string();
                if !p.is_empty() {
                    let mut cur = p.clone();
                    loop {
                        if let Some(i) = cur.rfind('/') {
                            cur.truncate(i);
                            self.expanded.insert(cur.clone());
                        } else {
                            break;
                        }
                    }
                    self.expanded.insert(".".into());
                    self.select(p);
                } else {
                    self.select(".".into());
                }
            }
            Rk::Focus => {
                if let Some(c) = v["cam3"].as_object() {
                    for (i, key) in ["yaw", "pitch", "dist", "tx", "ty", "tz"].iter().enumerate() {
                        if let Some(x) = c.get(*key).and_then(|x| x.as_f64()) {
                            self.cam3[i] = x as f32;
                        }
                    }
                }
                if let Some(c) = v["cam2"].as_object() {
                    for (i, key) in ["zoom", "ox", "oy"].iter().enumerate() {
                        if let Some(x) = c.get(*key).and_then(|x| x.as_f64()) {
                            self.cam2[i] = x as f32;
                        }
                    }
                }
            }
            Rk::RTree => self.remote = v["tree"].clone(),
            Rk::RProps => {
                self.remote_props = v["props"]
                    .as_array()
                    .map(|a| {
                        a.iter().map(|p| (p["n"].as_str().unwrap_or("").to_string(), p["s"].as_str().unwrap_or("").to_string())).collect()
                    })
                    .unwrap_or_default()
            }
            Rk::ClassInfo(c) => {
                if v["parent"].is_string() {
                    let strs = |x: &Value| -> Vec<String> {
                        x.as_array().map(|a| a.iter().filter_map(|y| y.as_str().map(String::from)).collect()).unwrap_or_default()
                    };
                    let info = eide::ClassInfo {
                        parent: v["parent"].as_str().unwrap_or("").into(),
                        methods: v["methods"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|m| eide::Method {
                                        n: m["n"].as_str().unwrap_or("").into(),
                                        args: strs(&m["a"]),
                                        r: m["r"].as_str().unwrap_or("").into(),
                                        stat: m["s"].as_bool().unwrap_or(false),
                                        virt: m["v"].as_bool().unwrap_or(false),
                                    })
                                    .collect()
                            })
                            .unwrap_or_default(),
                        props: v["props"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|p| (p["n"].as_str().unwrap_or("").to_string(), p["t"].as_str().unwrap_or("").to_string()))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        signals: v["signals"]
                            .as_array()
                            .map(|a| a.iter().map(|g| (g["n"].as_str().unwrap_or("").to_string(), strs(&g["a"]))).collect())
                            .unwrap_or_default(),
                        consts: strs(&v["consts"]),
                    };
                    self.db.info.insert(c, info);
                    for f in self.open_files.iter_mut() {
                        f.lint_hash = 0;
                    }
                }
            }
            Rk::Lint(target) => self.apply_engine_lint(target, &v),
            Rk::Complete(target) => self.apply_engine_completion(target, &v),
            Rk::Hint(target) => self.apply_engine_hint(target, &v),
            Rk::Lookup(target) => self.apply_engine_lookup(target, &v),
            Rk::Quiet => {}
        }
    }

    fn send_cams(&mut self) {
        self.xf.x.cam_sent = Some(Instant::now());
        let (c2, c3) = (self.cam2, self.cam3);
        self.call("cam2", json!([c2[0], c2[1], c2[2]]), Rk::Quiet);
        if self.scene.as_ref().is_some_and(|s| s.is3d) {
            self.call("cam3", json!([c3[0], c3[1], c3[2], c3[3], c3[4], c3[5]]), Rk::Quiet);
        }
    }

    fn housekeeping(&mut self, ctx: &egui::Context) {
        self.sync_warning_settings();
        if self.xf.x.autoplay
            && !self.xf.x.start_open
            && self.proj.is_some()
            && self.host.as_ref().is_some_and(|h| h.is_ready())
            && self.scene.is_some()
            && !self.playing
        {
            self.xf.x.autoplay = false;
            self.xf.station = forge::Station::Anvil;
            self.play(None);
        }
        let need: Vec<String> = self.db.needed.borrow_mut().drain(..).collect();
        for c in need {
            if self.host.is_some() && !self.db.info.contains_key(&c) && self.requested.insert(c.clone()) {
                self.call("class_info", json!([c.clone()]), Rk::ClassInfo(c));
            }
        }
        if self.host.as_ref().is_some_and(|h| h.is_ready())
            && self.db.user_classes.is_empty()
            && self.project_classes.is_empty()
            && self.files_at.elapsed() < Duration::from_secs(1)
        {
            self.scan_project_classes();
        }
        if self.bottom == Bottom::Git && self.git_at.elapsed() > Duration::from_secs(2) {
            self.git_at = Instant::now();
            if let Some(p) = self.project() {
                self.git_changes = super::projects::core::changes(&p);
                self.git_rows = super::projects::core::graph(&p, 12);
            }
        }
        if self.need_refresh && self.scene.is_some() {
            self.need_refresh = false;
            let sel = self.sel.clone();
            self.call("tree", Value::Null, Rk::Tree);
            if !sel.is_empty() {
                self.props_for = (sel.clone(), self.sub.clone());
                let sub = self.sub.clone();
                self.call("props", json!([sel.clone(), sub.clone()]), Rk::Props(sel.clone(), sub));
                self.call("groups", json!([sel.clone()]), Rk::Groups);
                let cls: String = Some(self.sel_class()).filter(|c| !c.is_empty()).unwrap_or_else(|| self.props_cls.clone());
                if kinds::is_a(&cls, "GeometryInstance3D") {
                    self.call("material", json!([sel.clone()]), Rk::Material);
                }
                if cls == "Skeleton3D" {
                    self.call("bones", json!([sel.clone()]), Rk::Bones);
                }
                if cls == "AnimationTree" {
                    self.call("sm", json!([sel.clone()]), Rk::Sm);
                    self.call("tree_info", json!([sel.clone()]), Rk::TreeInfo);
                }
            }
        }
        if matches!(self.bottom, Bottom::Tiles | Bottom::Frames | Bottom::Audio)
            && self.scene.is_some()
            && !self.playing
            && self.xf.poll_at.is_none_or(|t| t.elapsed() > Duration::from_millis(500))
        {
            self.xf.poll_at = Some(Instant::now());
            let s = self.sel.clone();
            if self.bottom == Bottom::Tiles {
                let wanted: Value = self.tile_info_args();
                self.call("tile_info", wanted, Rk::TileInfo);
            } else if self.bottom == Bottom::Audio {
                self.call("bus_list", Value::Null, Rk::BusInfo);
            } else {
                self.call("frames_info", json!([s]), Rk::FramesInfo);
            }
        }
        if !self.playing
            && !self.info_inflight
            && !self.sel.is_empty()
            && self.scene.is_some()
            && self.center == 0
            && (self.xf.nav.is_busy() || self.xf.info_at.elapsed() > Duration::from_millis(700))
        {
            self.xf.info_at = Instant::now();
            self.info_inflight = true;
            let s = self.sel.clone();
            self.call("info", json!([s]), Rk::Info);
        }
        if self.playing && self.remote_at.elapsed() > Duration::from_millis(700) {
            self.remote_at = Instant::now();
            self.call("play_tree", Value::Null, Rk::RTree);
            if self.bottom == Bottom::Debug || (self.bottom == Bottom::Profiler && !self.xf.x.prof.watches.is_empty()) {
                let s = self.remote_sel.clone();
                self.call("play_props", json!([s]), Rk::RProps);
            }
        }
        self.watch_tick(ctx);
        if self.bottom == Bottom::States
            && self.xf.x.sm["has"].as_bool() == Some(true)
            && !self.sel.is_empty()
            && self.sel_class() == "AnimationTree"
            && self.xf.x.states.drag.is_none()
            && self.xf.x.states.polled.is_none_or(|t| t.elapsed() > Duration::from_millis(250))
        {
            self.xf.x.states.polled = Some(Instant::now());
            let s = self.sel.clone();
            self.call("sm", json!([s]), Rk::Sm);
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.anim_play {
            let dt = ctx.input(|i| i.stable_dt);
            self.anim_time += dt;
            let len = self
                .anims
                .as_array()
                .and_then(|a| a.iter().find(|x| x["n"].as_str() == Some(&self.anim_cur)))
                .and_then(|x| x["len"].as_f64())
                .unwrap_or(1.0) as f32;
            if self.anim_time > len {
                self.anim_time = 0.0;
            }
            if self.anim_sent.elapsed() > Duration::from_millis(30) {
                self.anim_sent = Instant::now();
                let (s, c, t) = (self.anim_for.clone(), self.anim_cur.clone(), self.anim_time);
                self.call("anim_seek", json!([s, c, t]), Rk::Quiet);
            }
            ctx.request_repaint();
        }
    }

    fn run(&mut self, a: Act) {
        match a {
            Act::Multi(p) => {
                if self.xf.multi.is_empty() && !self.sel.is_empty() && self.sel != p {
                    self.xf.multi.push(self.sel.clone());
                }
                if let Some(i) = self.xf.multi.iter().position(|x| *x == p) {
                    self.xf.multi.remove(i);
                } else {
                    self.xf.multi.push(p.clone());
                }
                self.sel = p;
                self.need_refresh = true;
            }
            Act::Select(p) => {
                self.xf.multi.clear();
                self.select(p)
            }
            Act::Call(m, args, rk) => {
                self.call(m, args, rk);
                if !matches!(m, "undo" | "redo" | "save" | "play" | "stop" | "focus" | "cam2" | "cam3" | "xbegin" | "anim_seek") {
                    self.need_refresh = true;
                }
                if matches!(m, "undo" | "redo" | "anim_new" | "anim_key" | "anim_len") {
                    self.xf.x.anim_stale = true;
                }
            }
            Act::OpenScene(p) => self.open_scene(p),
            Act::SetMainScene(p) => self.set_main_scene(&p),
            Act::PlayPath(p) => self.play(Some(p)),
            Act::NewScript(attach) => self.open_new_script(attach),
            Act::FindUses(resource) => {
                let results = self.search_project(&resource);
                self.dlg = Some(Dlg::FindFiles { q: resource, results });
            }
            Act::NewVariant(base) => {
                if let Some(root) = self.project() {
                    match assets::create_variant(&root, &base) {
                        Ok(made) => {
                            self.files_at = Instant::now() - Duration::from_secs(60);
                            let res = res_path(&root, &made);
                            self.open_scene(res);
                            notify(Level::Success, "Variant created. Changes apply to the variant only.");
                        }
                        Err(error) => notify(Level::Error, error),
                    }
                }
            }
            Act::TogglePolyEdit => {
                self.xf.x.poly.on = !self.xf.x.poly.on;
                self.xf.x.poly.for_sel.clear();
            }
            Act::ReplaceInFiles { picks, q, repl } => {
                let (files, lines) = refs::replace_picks(&picks, &q, &repl);
                for f in self.open_files.iter_mut() {
                    if picks.iter().any(|pick| pick.0 == f.path) {
                        if let Ok(t) = std::fs::read_to_string(&f.path) {
                            f.text = t.clone();
                            f.saved = t;
                        }
                    }
                }
                self.files_at = Instant::now() - Duration::from_secs(60);
                notify(Level::Success, format!("Replaced {lines} place(s) in {files} file(s)"));
            }
            Act::Restart => {
                self.crash = Crash::default();
                self.stop();
            }
            Act::ProjectPage(sub) => {
                if self.hub.is_none() {
                    self.open_hub();
                }
                if let Some(h) = self.hub.as_mut() {
                    h.tab = hub::HTab::Project;
                    h.ps.sub = sub;
                }
                self.apply_workspace(docking::WORKSPACE_PROJECT);
            }
            Act::ClearCache => {
                if let Some(p) = self.project() {
                    self.stop();
                    for sub in ["imported", "shader_cache"] {
                        let _ = std::fs::remove_dir_all(p.join(".godot").join(sub));
                    }
                    let _ = std::fs::remove_file(p.join(".godot").join("global_script_class_cache.cfg"));
                    self.crash = Crash::default();
                    notify(Level::Info, "Project cache cleared. The engine restarts and rebuilds it.");
                }
            }
            Act::EditAsset(p) => {
                self.open_asset(p);
            }
            Act::ThemeOpen(res) => self.open_theme_editor(res),
            Act::FindReplace => {
                self.xf.x.find_replace.open = true;
            }
            Act::ImportOpen(res) => self.open_import_editor(res),
            Act::MeshLibrary => {
                if let Some(scene) = &self.scene {
                    let out: String = format!("{}.meshlib", scene.path.trim_end_matches(".tscn").trim_end_matches(".scn"));
                    self.call("export_meshlib", json!([out]), Rk::Toast);
                }
            }
            Act::OpenFile(p) if file_kinds::module_of(&p).is_some() => {
                crate::tabs::request_open_file(&p);
            }
            Act::OpenFile(p) => {
                let outside: bool = self.xf.x.ep.prefs.external_on_open
                    && (p.extension().is_some_and(|e| e == "gd" || e == "kn" || e == "gdshader" || e == "cs") || file_kinds::is_text(&p))
                    && self.open_external(&p, 0);
                if outside {
                } else if let Some(i) = self.open_files.iter().position(|f| f.path == p) {
                    self.center = i + 1;
                } else if let Ok(t) = std::fs::read_to_string(&p) {
                    let f = self.new_open_file(p, t);
                    self.open_files.push(f);
                    self.center = self.open_files.len();
                } else {
                    notify(Level::Warn, "That file is not text, so the editor cannot show it");
                }
            }
            Act::IgnoreWarning(path, line, code) => self.ignore_warning(path, line, code),
            Act::OpenAt(p, l, c) => {
                self.run(Act::OpenFile(p.clone()));
                if let Some(f) = self.open_files.iter_mut().find(|f| f.path == p) {
                    f.goto = Some((l as usize, c as usize));
                }
            }
            Act::Debug(cmd) => {
                if let Some(d) = &self.dbg {
                    d.send(cmd, vec![]);
                }
                self.paused = None;
            }
            Act::ShowProblems => {
                self.bottom = Bottom::Problems;
                self.show_bottom = true;
                if self.xf.station == forge::Station::Anvil {
                    self.xf.station = forge::Station::Stage;
                }
            }
            Act::CheckProject => {
                self.project_lint_notify = true;
                if self.lint_project_forced(true) {
                    notify(Level::Info, "Checking the scripts with the engine");
                } else {
                    notify(Level::Info, format!("Checked: {} problems", self.project_diags.len()));
                }
            }
            Act::Toggle(p) => {
                if !self.expanded.remove(&p) {
                    self.expanded.insert(p);
                }
            }
            Act::StartRename(p) => self.rename = Some(p),
            Act::Reparent(p, np) => {
                self.call("reparent", json!([p, np]), Rk::Mut);
            }
            Act::SetProp(n, text) => {
                let (sel, sub) = (self.sel.clone(), self.sub.clone());
                if let Some(it) = self.props.iter_mut().find(|x| x.n == n) {
                    it.s = text.clone();
                }
                let targets: Vec<String> = if self.xf.multi.len() > 1 && sub.is_empty() { self.xf.multi.clone() } else { vec![sel] };
                for target in targets {
                    self.call("set", json!([target, sub.clone(), n.clone(), text.clone()]), Rk::Mut);
                }
            }
            Act::PushSub(n) => {
                self.sub.push(n);
                self.need_refresh = true;
            }
            Act::PopSub(i) => {
                self.sub.truncate(i);
                self.need_refresh = true;
            }
            Act::Part(cmd) => self.part_cmd(cmd),
            Act::Dlg(d) => {
                self.dlg = Some(d);
            }
            Act::Ops(c) => self.ops_cmd(c),
            Act::RefreshFiles => self.scan_files(),
            Act::UndoAny => self.undo_any(),
            Act::RedoAny => self.redo_any(),
            Act::RenameFile(from, to) => {
                if self.rename_with_refs(&from, &to) {
                    self.record_step(
                        history::Step::Renamed { from: from.clone(), to: to.clone() },
                        format!(
                            "Rename {} to {}",
                            from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                            to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                        ),
                    );
                } else {
                    notify(
                        Level::Error,
                        "It could not be renamed. Check the name is new and has no / \\ : * ? characters, and that the file is not open elsewhere",
                    );
                }
            }
            Act::ShowWiring => self.insp_tab = InspTab::Node,
            Act::PathAdding(on) => self.xf.x.handles.adding = on,
            Act::PickLink(link) => {
                self.xf.x.anim.link = link.clone();
                self.xf.x.anim.link_info = Value::Null;
                if let Some((from, to)) = link {
                    let s = self.sel.clone();
                    self.call("sm_transition", json!([s, from, to]), Rk::LinkInfo);
                }
            }
            Act::DeleteFile(path) => self.delete_to_trash(&path),
            Act::Created(paths) => self.record_created(&paths),
            Act::CloseFile(p) => {
                if let Some(i) = self.open_files.iter().position(|f| f.path == p) {
                    self.open_files.remove(i);
                    self.center_after_close(i);
                }
            }
            Act::MoveFile(from, to_dir) => self.move_dragged(&from, &to_dir),
            Act::FileSel(p) => self.file_sel = Some(p),
            Act::EndRename => self.rename = None,
            Act::Reimport => {
                if let (Some(bin), Some(p)) = (self.bin.clone(), self.project()) {
                    notify(Level::Info, "Importing the project's assets…");
                    let c = fd::ctx();
                    std::thread::spawn(move || {
                        let r = host::import_project(&bin, &p, true);
                        notify(
                            if r.is_ok() { Level::Success } else { Level::Error },
                            match r {
                                Ok(_) => "Imported".to_string(),
                                Err(e) => e,
                            },
                        );
                        if let Some(c) = c {
                            c.request_repaint();
                        }
                    });
                }
            }
        }
    }
}

impl Tab for Engine {
    fn unsaved_work(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.dirty) || self.open_files.iter().any(|f| f.text != f.saved) || self.embedded_unsaved()
    }
    fn save_work(&mut self) {
        self.ops_cmd(scene_ops::Cmd::SaveAll);
    }
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        self.open_path(p, cx) || self.import_dropped(p)
    }
    fn id(&self) -> &'static str {
        "engine"
    }
    fn title(&self) -> &'static str {
        "Forge"
    }
    fn commands(&self) -> Vec<(String, String)> {
        stage_cmds::list(&self.xf.x.settings)
    }
    fn run_command(&mut self, id: &str) {
        self.xf.cmds.push(id.to_string());
    }
    fn help(&self) -> &'static str {
        "Make a game: start or open a project, build scenes on the Stage, write scripts, play it and export it."
    }
    fn open_path(&mut self, p: &Path, _cx: &mut TabCtx) -> bool {
        if p.join("project.godot").is_file() {
            self.open_game(p.to_path_buf());
            self.xf.x.start_open = false;
            true
        } else {
            false
        }
    }
    fn hidden(&mut self, ctx: &egui::Context) {
        self.game_release_all();
        self.xf.x.game.pane_seen = false;
        self.game_input_guard(ctx);
        self.rest(true);
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.rest(false);
        self.follow_kiln_project();
        self.ui_frame(ui, cx);
        self.game_input_guard(&ctx);
    }
}

impl Engine {
    fn ui_frame(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if self.emb_host.is_none() {
            self.emb_host = Some(embed::EmbedHost { gpu: cx.gpu.clone(), rs: cx.rs.clone(), shared: crate::tabs::Shared::default() });
        }
        if let Some(i) = self.save_embedded_next.take() {
            self.save_embedded(i);
        }
        #[cfg(test)]
        if self.boot {
            self.boot = false;
            self.boot_for_shot(&ctx);
        }
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.xf.x.files_focus = false;
        }
        self.pump(&ctx);
        self.theme_editor_window(&ctx);
        self.import_editor_window(&ctx);
        self.find_replace_window(&ctx);
        self.visual_shader_window(&ctx);
        self.asset_library_window(&ctx);
        if let Some(pr) = self.project() {
            let id = egui::Id::new(("version_checked", pr.clone()));
            if !ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
                ctx.data_mut(|d| d.insert_temp(id, true));
                if let Some(msg) = pcfg::version_warning(&pr) {
                    notify(Level::Warn, msg);
                }
                if host::asked_renderer(&pr) == "gl_compatibility" {
                    notify(
                        Level::Info,
                        "This game uses the Compatibility renderer. Kiln draws it with the Mobile renderer, so check the look in an exported build too.",
                    );
                }
            }
        }
        if let Some((rx, path)) = &self.play_import {
            match rx.try_recv() {
                Ok(Ok((errors, started))) => {
                    let path = path.clone();
                    self.play_import = None;
                    self.status = "Running".into();
                    if errors.is_empty() {
                        self.xf.x.scripts_checked = started;
                        self.just_imported = true;
                        self.play(path);
                    } else {
                        self.report_script_errors(errors);
                        self.fix_errors_first();
                    }
                }
                Ok(Err(e)) => {
                    self.play_import = None;
                    self.status = "Running".into();
                    notify(Level::Error, e);
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.play_import = None;
                    notify(Level::Error, "Getting ready to play stopped before it finished");
                }
            }
        }
        self.recovery_tick(&ctx);
        {
            let mut cs_acts = vec![];
            self.cs_tick(&ctx, &mut cs_acts);
            for a in cs_acts {
                self.run(a);
            }
            self.cs_fix_window(&ctx);
        }
        if self.pending_play.is_some() && self.host.as_ref().is_some_and(|h| h.is_ready()) && self.scene.is_some() {
            if let Some(p) = self.pending_play.take() {
                self.play(p);
            }
        }
        if self.was_playing && !self.playing && self.pending_play.is_none() {
            if let Some(from) = self.play_from.take() {
                if self.xf.station == forge::Station::Anvil {
                    self.xf.station = from;
                }
            }
        }
        self.was_playing = self.playing;
        let (mut want_start, mut want_stop, want_pick, want_refresh) = (false, false, false, false);
        let mut acts: Vec<Act> = vec![];
        let running = self.host.is_some();
        let ready = self.host.as_ref().is_some_and(|h| h.is_ready());
        let starting = self.starting.is_some();
        let has_bin = self.bin.is_some();
        let _playing = self.playing;
        let (dirty, has_scene) = self.scene.as_ref().map_or((false, false), |s| (s.dirty, true));
        let on_start: bool = self.xf.x.start_open || self.proj.is_none();
        let mut open_start: bool = false;
        let ws_now: usize = self.workspace_now();
        let mut pick_workspace: Option<usize> = None;
        let mut layout_cmd: Option<String> = None;
        let mut want_pause: bool = false;
        let mut want_step: bool = false;
        let mut stop_play = false;
        let mut play_main = false;
        let mut play_scene = false;
        let mut do_save = false;
        let mut bar: menubar::BarCmds = menubar::BarCmds::default();
        let mut tr: menubar::Transport = menubar::Transport::default();
        egui::Panel::top("eng_bar").frame(theme::bar_card()).show(ui, |ui| {
            theme::heat_lines(ui, ui.max_rect().expand2(egui::vec2(10.0, 6.0)), 0.4);
            let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
            let full_nav: bool = running && ready && !on_start;
            let compact: bool = row.width() < 1500.0;
            let left_w: f32 = if full_nav { if compact { 250.0 } else { 520.0 } } else { row.width() * 0.5 };
            let right_w: f32 = if full_nav { 300.0 } else { 260.0 };
            let transport_w: f32 = if !(running && !on_start) {
                0.0
            } else if self.playing {
                3.0 * (menubar::TRANSPORT_BUTTON + 4.0)
            } else {
                2.0 * (menubar::TRANSPORT_BUTTON + 4.0)
            };
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(row.min, egui::vec2(left_w.min(row.width() * 0.4), row.height())))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let cur = self
                        .proj
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "No project".into());
                    if home_button(ui, "Forge", &format!("Back to your projects (now: {cur})")).clicked() {
                        open_start = true;
                    }
                    if full_nav {
                        ui.add_space(6.0);
                        ui.scope(|ui| {
                            let v = ui.visuals_mut();
                            let none = egui::Stroke::NONE;
                            v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                            v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                            v.widgets.inactive.bg_stroke = none;
                            v.widgets.hovered.weak_bg_fill = theme::INK3;
                            v.widgets.hovered.bg_stroke = none;
                            v.widgets.active.weak_bg_fill = theme::INK3;
                            v.widgets.active.bg_stroke = none;
                            v.widgets.open.weak_bg_fill = theme::INK3;
                            v.widgets.open.bg_stroke = none;
                            ui.spacing_mut().button_padding = egui::vec2(9.0, 5.0);
                            ui.spacing_mut().item_spacing.x = 0.0;
                            self.menubar(ui, &mut acts, &mut bar, compact);
                        });
                    } else if !self.status.is_empty() {
                        ui.label(egui::RichText::new(&self.status).color(theme::BONE3));
                    }
                },
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_max(egui::pos2(row.right() - right_w, row.top()), row.right_bottom()))
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if running && !on_start && !full_nav {
                        self.transport(ui, ready, &mut tr);
                    }
                    if full_nav {
                        ui.add_space(8.0);
                        if top_button(
                            ui,
                            "Settings",
                            ws_now == docking::WORKSPACE_PROJECT,
                            "Project settings, input, autoloads and packages",
                        )
                        .clicked()
                        {
                            pick_workspace = Some(docking::WORKSPACE_PROJECT);
                        }
                        if top_button(ui, "Ship", ws_now == docking::WORKSPACE_SHIP, "Budget, profiles and builds").clicked() {
                            pick_workspace = Some(docking::WORKSPACE_SHIP);
                        }
                        ui.add_space(8.0);
                        self.language_badge(ui);
                    } else if self.crash.count > 3 {
                        if theme::primary_button(ui, "", "Try again", "The engine stopped several times in a row").clicked() {
                            want_start = true;
                        }
                    }
                },
            );
            if full_nav {
                let story_on: bool = self.content_installed();
                let items: Vec<(usize, &str, &str)> = docking::BAR_ORDER
                    .iter()
                    .filter(|i| **i != docking::WORKSPACE_STORY || story_on)
                    .map(|i| (*i, docking::WORKSPACES[*i].0, docking::WORKSPACES[*i].1))
                    .collect();
                let natural: f32 = items
                    .iter()
                    .map(|(_, t, _)| {
                        ui.painter().layout_no_wrap(t.to_string(), egui::FontId::new(12.5, theme::semibold()), theme::BONE).size().x + 22.0
                    })
                    .sum::<f32>()
                    + 4.0;
                let room: f32 = (row.width() - left_w - right_w - transport_w - 40.0).max(200.0);
                let w: f32 = natural.min(room) + transport_w + 16.0;
                let mut centre: egui::Rect = self.centred(row, w);
                let shift: f32 =
                    (row.left() + left_w + 12.0 - centre.left()).max(0.0).min(((row.right() - right_w - 12.0) - centre.right()).max(0.0));
                centre = centre.translate(egui::vec2(shift, 0.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(centre).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    let mut ws: usize = ws_now;
                    ui.spacing_mut().item_spacing.x = 4.0;
                    self.transport(ui, ready, &mut tr);
                    ui.add_space(12.0);
                    if theme::segmented(ui, &mut ws, &items) {
                        pick_workspace = Some(ws);
                    }
                });
            }
        });
        if tr.stop {
            stop_play = true;
        }
        if tr.step {
            want_step = true;
        }
        if tr.pause {
            want_pause = true;
        }
        if tr.play {
            play_main = true;
        }
        if tr.play_scene {
            play_scene = true;
        }
        if bar.switch {
            open_start = true;
        }
        if bar.save {
            do_save = true;
        }
        if bar.restart {
            want_stop = true;
        }
        if let Some(l) = bar.layout.take() {
            layout_cmd = Some(l);
        }
        if let Some(w) = bar.workspace {
            pick_workspace = Some(w);
        }
        if open_start {
            self.xf.x.start_open = true;
        }
        if let Some(w) = pick_workspace {
            self.apply_workspace(w);
        }
        if let Some(chosen) = layout_cmd {
            self.apply_layout_cmd(&chosen);
        }
        if want_pause {
            self.toggle_pause();
        }
        if want_step {
            self.step_game();
        }

        if want_pick {
            fd::pick_folder("engine_pick", || crate::tabs::fd::Dialog::new().outside_projects());
        }
        if let Some(mut v) = fd::take_many("engine_pick") {
            if let Some(p) = v.pop() {
                if p.join("project.godot").exists() {
                    if !self.projects.contains(&p) {
                        self.projects.push(p.clone());
                    }
                    if running {
                        self.stop();
                    }
                    self.crash = Crash::default();
                    self.proj = Some(p);
                    self.purge_old_trash();
                    self.xf.x.start_open = false;
                    self.xf.station = forge::Station::Forge;
                } else {
                    notify(Level::Warn, "That folder is not a Kiln game yet. Start a new game instead.");
                }
            }
        }
        if want_refresh {
            self.projects = super::projects::godot_projects();
            if self.proj.is_none() {
                self.proj = self.projects.first().cloned();
            }
        }

        if has_bin && self.proj.is_some() && !running && !starting && self.crash.retry_at.is_none() && self.crash.count == 0 {
            want_start = true;
        }
        if want_start {
            self.crash = Crash::default();
            self.start(&ctx);
        }
        if want_stop {
            self.crash = Crash::default();
            self.stop();
        }
        if stop_play {
            self.game_host = None;
            acts.push(Act::Call("stop", Value::Null, Rk::Quiet));
            self.playing = false;
            self.remote = Value::Null;
        }
        if play_main {
            if has_scene && dirty {
                self.call("save", json!([]), Rk::Saved(false));
            }
            self.play(None);
        }
        if play_scene {
            if let Some(s) = &self.scene {
                let p = s.path.clone();
                if s.dirty {
                    self.call("save", json!([]), Rk::Saved(true));
                } else {
                    self.play(Some(p));
                }
            }
        }
        if do_save {
            self.call("save", json!([]), Rk::Saved(false));
        }
        if self.xf.x.start_open || self.proj.is_none() {
            if crate::workspace::hosted() {
                self.gate_page(ui, &ctx);
            } else {
                self.start_page(ui, &ctx);
            }
            return;
        }
        let avail = ui.available_rect_before_wrap();
        if !has_bin {
            self.engine_missing_panel(ui);
            return;
        }
        if !(running && ready) {
            if self.xf.station == forge::Station::Forge {
                self.heat_tick(&ctx);
                self.project_home(ui, &ctx);
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            if !running {
                if starting {
                    let status = self.status.clone();
                    crate::loader::paint(ui, avail, "Warming up the kiln…", &status);
                } else if self.crash.retry_at.is_some() {
                    let status = self.status.clone();
                    crate::loader::paint(ui, avail, "Warming up the kiln…", &status);
                } else {
                    let why: String = if self.status.is_empty() { "The engine is off".into() } else { self.status.clone() };
                    ui.painter().text(
                        avail.center(),
                        egui::Align2::CENTER_CENTER,
                        theme::elide(ui.painter(), &why, &egui::FontId::proportional(14.0), (avail.width() - 24.0).max(40.0), false),
                        egui::FontId::proportional(14.0),
                        theme::BONE3,
                    );
                }
                return;
            }
            {
                let game = self.proj.as_ref().and_then(|p| p.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                crate::loader::paint(ui, avail, "Warming up the kiln…", &format!("Opening {game}"));
            }
            return;
        }
        self.heat_tick(&ctx);
        let content_on: bool = self.content_installed();
        if !content_on && forge::is_content(self.xf.station) {
            self.xf.station = forge::Station::Forge;
        }
        let page: bool =
            !matches!(self.xf.station, forge::Station::Stage | forge::Station::Code | forge::Station::Anvil | forge::Station::Forge);
        if !page && self.xf.station != forge::Station::Forge {
            self.xf.x.under = self.xf.station;
        }
        let shown: forge::Station = if page { self.xf.x.under } else { self.xf.station };
        self.run_commands(&mut acts);
        self.shortcuts(&ctx, &mut acts);
        self.xf.x.dock_area = ui.max_rect();
        crate::wallpaper::set_context(match self.xf.station {
            forge::Station::Forge => "engine_home",
            forge::Station::Systems => "engine_settings",
            forge::Station::Fire => "engine_ship",
            forge::Station::Code => "engine_code",
            forge::Station::Cast | forge::Station::Moments | forge::Station::Flow | forge::Station::Ledger => "engine_story",
            _ => "",
        });
        match shown {
            forge::Station::Stage => {
                let game_full: bool = false;
                if game_full {
                    egui::CentralPanel::default().frame(theme::card()).show_inside(ui, |ui| {
                        self.game_pane_ui(ui, &mut acts);
                    });
                } else {
                    if !self.xf.maximized {
                        self.draw_left(ui, &mut acts);
                        self.draw_right(ui, &mut acts);
                        if self.show_bottom {
                            self.draw_bottom(ui, &mut acts);
                        }
                    }
                }
                if !game_full && self.center != 0 && !self.open_files.is_empty() {}
                if !game_full {
                    self.draw_center(ui, &mut acts);
                }
            }
            forge::Station::Code => {
                self.code_files(ui, &mut acts);
                if self.show_bottom {
                    self.draw_bottom(ui, &mut acts);
                }
                if self.center == 0 {
                    self.center = if self.open_files.is_empty() { 0 } else { 1 };
                }
                self.draw_center(ui, &mut acts);
            }
            forge::Station::Anvil => {
                self.anvil_page(ui, &mut acts);
            }
            forge::Station::Forge => {
                self.station_page(ui, &ctx);
            }
            _ => {}
        }
        self.dock_overlay(ui);
        if page {
            self.page_window(&ctx);
        }
        self.dialogs(&ctx, &mut acts);
        self.settings_window(&ctx);
        self.help_window(&ctx);
        self.editor_prefs_windows(&ctx);
        self.game_window(&ctx, &mut acts);
        self.content_drawer(&ctx, &mut acts);
        for a in acts {
            self.run(a);
        }
        self.sync_stage();
        self.housekeeping(&ctx);
        self.main_scene_prompt(&ctx);
        self.bp_condition_window(&ctx);
        self.session_save();
    }
}

#[cfg(test)]
impl Engine {
    fn boot_for_shot(&mut self, ctx: &egui::Context) {
        self.xf.x.start_open = std::env::var("KILN_ENGINE_SHOT_START").is_ok();
        if let Ok(name) = crate::dev_env("KILN_ENGINE_SHOT_STATION") {
            self.xf.station = match name.as_str() {
                "stage" => forge::Station::Stage,
                "code" => forge::Station::Code,
                "anvil" => forge::Station::Anvil,
                "cast" => forge::Station::Cast,
                "moments" => forge::Station::Moments,
                "flow" => forge::Station::Flow,
                "ledger" => forge::Station::Ledger,
                "fire" => forge::Station::Fire,
                "systems" => forge::Station::Systems,
                _ => forge::Station::Forge,
            };
        }
        self.start(ctx);
        let t0 = Instant::now();
        let mut ready_at: Option<Instant> = None;
        while t0.elapsed() < Duration::from_secs(60) {
            self.pump(ctx);
            self.housekeeping(ctx);
            if ready_at.is_none()
                && self.scene.as_ref().is_some_and(|s| !s.tree.is_null())
                && !self.props.is_empty()
                && !self.info.is_null()
            {
                ready_at = Some(Instant::now());
            }
            if ready_at.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
                if let Ok(fp) = crate::dev_env("KILN_ENGINE_SHOT_FILE") {
                    let p = PathBuf::from(fp);
                    self.run(Act::OpenFile(p.clone()));
                    self.scan_project_classes();
                    if let Ok(b) = crate::dev_env("KILN_ENGINE_SHOT_BP") {
                        let lines: std::collections::BTreeSet<u32> = b.split(',').filter_map(|x| x.parse().ok()).collect();
                        if let Some(l) = lines.iter().next() {
                            self.exec = Some((p.clone(), *l));
                        }
                        self.breakpoints.insert(p.clone(), lines);
                    }
                    for _ in 0..30 {
                        self.housekeeping(ctx);
                        self.pump(ctx);
                        if let Some(f) = self.open_files.last_mut() {
                            f.lint_hash = 0;
                            let st = Self::style_of(f);
                            let _ = eide::lint(&f.text, st, &self.db, &self.project_classes);
                        }
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    if let Ok(t) = crate::dev_env("KILN_ENGINE_SHOT_HUB") {
                        self.open_hub();
                        if let Some(h) = &mut self.hub {
                            h.tab = match t.as_str() {
                                "cast" => hub::HTab::Cast,
                                "moments" => hub::HTab::Moments,
                                "ledger" => hub::HTab::Ledger,
                                "fire" => hub::HTab::Fire,
                                "events" => hub::HTab::Events,
                                "project" => hub::HTab::Project,
                                _ => hub::HTab::Kits,
                            };
                            if h.tab == hub::HTab::Events {
                                if let Some(f) =
                                    h.events.iter().find(|f| f.ends_with("demo.json")).cloned().or_else(|| h.events.first().cloned())
                                {
                                    h.ev =
                                        std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
                                    h.ev_sel = Some(f);
                                }
                            }
                        }
                    }
                    if crate::dev_env("KILN_ENGINE_SHOT_PAUSED").is_ok() {
                        self.paused = Some(Pause {
                            frames: vec![
                                ("res://scripts/Mover.gd".into(), 14, "_process".into()),
                                ("res://main.gd".into(), 3, "_ready".into()),
                            ],
                            vars: vec![
                                ("dir".into(), 0, "Vector2(1, 0)".into()),
                                ("delta".into(), 0, "0.016".into()),
                                ("_hp".into(), 1, "10".into()),
                                ("speed".into(), 1, "120".into()),
                                ("PI".into(), 2, "3.14159".into()),
                            ],
                            error: String::new(),
                            ..Default::default()
                        });
                    }
                    if let Ok(c) = crate::dev_env("KILN_ENGINE_SHOT_COMPLETE") {
                        let mut it = c.split(',');
                        let (l, col): (usize, usize) =
                            (it.next().and_then(|x| x.parse().ok()).unwrap_or(0), it.next().and_then(|x| x.parse().ok()).unwrap_or(0));
                        if let Some(f) = self.open_files.last_mut() {
                            let st = Self::style_of(f);
                            let (start, items) = eide::complete(&f.text, st, l, col, &self.db, &self.project_classes);
                            let mut idx = 0;
                            for (i, ln) in f.text.split('\n').enumerate() {
                                if i == l {
                                    idx += col.min(ln.chars().count());
                                    break;
                                }
                                idx += ln.chars().count() + 1;
                            }
                            let mut sidx = 0;
                            for (i, ln) in f.text.split('\n').enumerate() {
                                if i == l {
                                    sidx += start;
                                    break;
                                }
                                sidx += ln.chars().count() + 1;
                            }
                            f.comp = Some(Comp { items, sel: 0, start: sidx, at: idx });
                            f.cursor = idx;
                            self.pending_sel = Some((idx, idx));
                        }
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

impl Engine {
    fn shortcuts(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if self.paused.is_some() {
            let sh = ctx.input(|i| i.modifiers.shift);
            if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
                acts.push(Act::Debug("continue"));
                return;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F10)) {
                acts.push(Act::Debug("next"));
                return;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                acts.push(Act::Debug(if sh { "out" } else { "step" }));
                return;
            }
        }
        if ctx.memory(|m| m.focused().is_some()) && !self.playing {
            return;
        }
        if !self.playing && self.files_keys(ctx, acts) {
            return;
        }
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let game_focus: bool = self.playing && crate::tabs::raw_keys_focused(ctx);
        if self.playing {
            let (pause_key, step_key) = (self.xf.x.settings.key("pause"), self.xf.x.settings.key("step"));
            if ctx.input(|i| i.key_pressed(pause_key)) {
                self.toggle_pause();
            }
            if ctx.input(|i| i.key_pressed(step_key)) {
                self.step_game();
            }
        }
        if self.xf.x.game.speed != self.xf.x.game.speed_sent {
            if let Some(h) = &mut self.game_host {
                h.gscale(game_view::SPEEDS[self.xf.x.game.speed.min(game_view::SPEEDS.len() - 1)].1);
                self.xf.x.game.speed_sent = self.xf.x.game.speed;
            } else {
                self.xf.x.game.speed_sent = self.xf.x.game.speed;
            }
        }
        let hits: Vec<&'static str> = if self.xf.x.rebinding.is_some() { vec![] } else { keymap::pressed(&self.xf.x.settings, ctx) };
        if game_focus {
            if hits.contains(&"stop") {
                self.engine_command("stop", acts);
            }
            return;
        }
        if self.playing {
            if hits.contains(&"stop") || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.engine_command("stop", acts);
                return;
            }
            for id in hits.iter().filter(|id| {
                matches!(
                    **id,
                    "settings" | "maximize" | "drawer" | "focus_mode" | "screen_2d" | "screen_3d" | "screen_script" | "screen_game"
                )
            }) {
                self.engine_command(id, acts);
            }
            return;
        }
        if self.center == 0 && self.scene.is_some() {
            let targets: Vec<String> = self.arrange_targets();
            let (copy, paste, cut) = ctx.input(|i| {
                (
                    i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                    i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
                    i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                )
            });
            if copy && !targets.is_empty() {
                acts.push(Act::Call("copy", json!([targets.clone()]), Rk::Quiet));
            }
            if paste {
                let parent = if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() };
                acts.push(Act::Call("paste", json!([parent]), Rk::Mut));
            }
            if cut && !targets.is_empty() {
                acts.push(Act::Call("copy", json!([targets.clone()]), Rk::Quiet));
                for t in &targets {
                    acts.push(Act::Call("delete", json!([t]), Rk::Mut));
                }
                acts.push(Act::Select(".".into()));
            }
        }
        let _ = (ctrl, shift);
        for id in hits {
            if id != "stop" {
                self.engine_command(id, acts);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/tabs/engine/crash_tests.rs"]
mod crash_tests;

pub(crate) fn inproc() -> bool {
    std::env::var_os("KILN_GAME_INPROC").is_some()
}

pub struct KitSrc {
    pub name: &'static str,
    pub text: &'static str,
}
pub fn kit_sources() -> Vec<KitSrc> {
    hub::KIT_FILES.iter().map(|f| KitSrc { name: f.name, text: f.text }).collect()
}
pub fn kit_autoload_for(file: &str) -> Option<String> {
    hub::KITS.iter().find_map(|k| k.4.filter(|a| a.1 == file).map(|a| a.0.to_string()))
}
pub fn event_command_docs() -> Vec<crate::ember::docs::Entry> {
    hub::command_docs()
}

fn home_button(ui: &mut egui::Ui, label: &str, tip: &str) -> egui::Response {
    use egui::{Rect, pos2, vec2};
    let font: egui::FontId = egui::FontId::new(16.0, theme::logo_font());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme::BONE);
    let (rect, response) = ui.allocate_exact_size(vec2(14.0 + 18.0 + galley.size().x + 14.0, 28.0), egui::Sense::click());
    let fill: Color32 = if response.is_pointer_button_down_on() {
        theme::INK3
    } else if response.hovered() {
        theme::INK3
    } else {
        theme::INK2
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, if response.hovered() { theme::EMBER_DIM } else { theme::INK3 }),
        egui::StrokeKind::Inside,
    );
    let c: egui::Pos2 = pos2(rect.left() + 14.0 + 7.0, rect.center().y + 1.0);
    let st = egui::Stroke::new(1.6, theme::EMBER_HI);
    let roof: Vec<egui::Pos2> = vec![c + vec2(-8.0, -1.0), c + vec2(0.0, -8.0), c + vec2(8.0, -1.0)];
    ui.painter().add(egui::Shape::line(roof, st));
    ui.painter().add(egui::Shape::line(vec![c + vec2(-5.5, -2.0), c + vec2(-5.5, 7.0), c + vec2(5.5, 7.0), c + vec2(5.5, -2.0)], st));
    ui.painter().rect_stroke(
        Rect::from_center_size(c + vec2(0.0, 4.0), vec2(3.5, 6.0)),
        1.0,
        egui::Stroke::new(1.2, theme::EMBER_HI),
        egui::StrokeKind::Middle,
    );
    ui.painter().galley(pos2(rect.left() + 14.0 + 18.0, rect.center().y - galley.size().y * 0.5), galley, theme::BONE);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn top_button(ui: &mut egui::Ui, label: &str, on: bool, tip: &str) -> egui::Response {
    use egui::{Rect, pos2, vec2};
    let font: egui::FontId = egui::FontId::new(13.0, theme::semibold());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, if on { theme::BONE } else { theme::BONE2 });
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 28.0), egui::Sense::click());
    let fill: Color32 = if on {
        theme::EMBER_DIM
    } else if response.hovered() {
        theme::INK3
    } else {
        theme::INK2
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(1.0, if on { theme::EMBER } else { theme::INK3 }), egui::StrokeKind::Inside);
    let at: egui::Pos2 = pos2(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5);
    let _ = Rect::NOTHING;
    ui.painter().galley(at, galley, theme::BONE);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}
