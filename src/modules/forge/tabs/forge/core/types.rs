use super::*;

#[derive(Clone, Debug)]
pub(super) enum Rk {
    /// The engine took this 2D camera: the next picture is drawn with it.
    Cam2([f32; 3]),
    Inline(String),
    Overrides(String),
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
    Dropped,
    SceneGroups,
    Methods,
    Saved(bool),
    SavedPlay(Option<String>),
    SavedExport,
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
pub(super) struct Scene {
    pub(super) path: String,
    pub(super) tree: Value,
    pub(super) dirty: bool,
    pub(super) can_undo: bool,
    pub(super) can_redo: bool,
    pub(super) is3d: bool,
}

#[derive(Clone, Default)]
pub(crate) struct PropItem {
    pub(super) n: String,
    pub(super) t: i64,
    pub(super) h: i64,
    pub(super) hs: String,
    pub(super) s: String,
    pub(super) res: String,
    pub(super) cat: String,
    pub(super) group: String,
    pub(super) d: String,
    pub(super) rp: String,
    pub(super) r: bool,
    /// `r` as it was when the running edit began: where the row sits, while `r` stays live (inspector_pages::hold_rows).
    pub(super) held_r: Option<bool>,
}

impl PropItem {
    /// Whether the inspector places this row as a changed one.
    pub(super) fn listed(&self) -> bool {
        self.held_r.unwrap_or(self.r)
    }
}

#[derive(Default, Clone)]
pub(super) struct Pause {
    pub(super) frames: Vec<(String, i64, String)>,
    pub(super) vars: Vec<(String, i64, String)>,
    pub(super) want_vars: usize,
    pub(super) frame_sel: usize,
    pub(super) error: String,
    pub(super) cond: Option<String>,
    pub(super) raw: Vec<super::dbg::Var>,
    pub(super) thread: i64,
    pub(super) inside: std::collections::HashMap<u64, Vec<(String, super::dbg::Var)>>,
    pub(super) editing: Option<(String, String)>,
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

pub(super) use crate::ui::code::find::FindBar;

#[derive(Clone)]
pub(crate) struct NodeDrop {
    pub path: String,
    pub name: String,
    pub class: String,
    pub from: String,
}

pub(super) fn node_drop_text(drop: &NodeDrop, file: &std::path::Path, declare: bool) -> String {
    let path = if drop.path.is_empty() { ".".to_string() } else { drop.path.clone() };
    let csharp = file.extension().is_some_and(|e| e == "cs");
    let plain = path.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '/' || c == '%');
    let fetch = if csharp {
        format!("GetNode<{}>(\"{path}\")", if drop.class.is_empty() { "Node" } else { &drop.class })
    } else if path.starts_with('%') && plain {
        path.clone()
    } else if plain {
        format!("${path}")
    } else {
        format!("$\"{path}\"")
    };
    if !declare {
        return fetch;
    }
    let chars: Vec<char> = drop.name.chars().collect();
    let mut var = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = chars.get(i + 1).copied();
        if !c.is_alphanumeric() {
            if !var.ends_with('_') {
                var.push('_');
            }
            continue;
        }
        let gap = match prev {
            Some(p) if c.is_uppercase() => p.is_lowercase() || (p.is_uppercase() && next.is_some_and(|n| n.is_lowercase())),
            Some(p) if c.is_ascii_digit() => p.is_alphabetic(),
            _ => false,
        };
        if gap && !var.ends_with('_') {
            var.push('_');
        }
        var.extend(c.to_lowercase());
    }
    let var = var.trim_matches('_').to_string();
    let var = if var.is_empty() || var.starts_with(|c: char| c.is_ascii_digit()) { format!("node_{var}") } else { var };
    if csharp {
        format!("{} {} => {fetch};", if drop.class.is_empty() { "Node" } else { &drop.class }, var)
    } else if drop.class.is_empty() {
        format!("@onready var {var} = {fetch}")
    } else {
        format!("@onready var {var}: {} = {fetch}", drop.class)
    }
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
    Callers,
    Implementations,
    StopInFunction,
    TrimSpaces,
    IndentTabs,
    IndentSpaces,
    Peek,
    SymbolsFile,
    SymbolsProject,
    FormatSave,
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
    pub comp_shut: Option<(u64, usize)>,
    pub read_only: bool,
    pub goto: Option<(usize, usize)>,
    pub find: Option<FindBar>,
    pub outline: bool,
    pub cursor: usize,
    pub hover: (u64, usize, Option<String>),
    pub check_msg: Option<String>,
    pub tokens: Vec<(usize, usize, egui::Color32)>,
    pub tokens_hash: u64,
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
pub(super) enum InspTab {
    Props,
    Node,
}

pub(super) enum Dlg {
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

pub(super) enum Act {
    PickLink(Option<(String, String)>),
    PathAdding(bool),
    ShowWiring,
    FindReplace,
    ImportOpen(String),
    /// Turn a scene file (res:// path) into a GridMap tile library next to it.
    MeshLibrary(String),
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
    /// The game's package list (was the Settings page's Packages tab).
    Packages,
    CloseFile(PathBuf),
    MoveFile(String, String),
    EditAsset(PathBuf),
    EditAssetIn(PathBuf, &'static str),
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
    SetInline(String, String, String),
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
    ReplaceInFiles {
        picks: Vec<(PathBuf, u32)>,
        q: String,
        repl: String,
    },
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
    pub force3d: bool,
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
            force3d: false,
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

pub(super) fn boot_limit() -> Duration {
    #[cfg(test)]
    if let Some(seconds) = std::env::var("KILN_BOOT_LIMIT").ok().and_then(|v| v.parse().ok()) {
        return Duration::from_secs(seconds);
    }
    Duration::from_secs(60)
}

pub(crate) fn backoff(count: u32) -> Duration {
    Duration::from_millis(1000 * (1u64 << count.min(4)))
}
