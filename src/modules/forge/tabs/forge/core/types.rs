use super::*;

#[derive(Clone, Debug)]
pub(super) enum Rk {
    /// The engine took this 2D camera: the next picture is drawn with it.
    Cam2([f32; 3]),
    Inline(String),
    Overrides(String),
    AnimStart(super::anim_panel::Start),
    TreeInfo,
    /// `Mut`, with this message when it worked.
    Done(&'static str),
    /// The open scene was saved under this name, which is now its own.
    SavedAs(String),
    LinkInfo,
    TilePick,
    Handles,
    Vs,
    VsClasses,
    ShaderPreview,
    Locales,
    NewResFile,
    Connected(String),
    PickList,
    Gradient,
    Curve,
    GmInfo,
    GmPick,
    Uv,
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
    /// Whether a node with this many nodes in it can be deleted: only then the question comes.
    AskDelete(String, usize),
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
    /// The answer to a question Code asked.
    ForCode {
        id: u64,
        shader: bool,
    },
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
    /// Whether "Only what you changed" lists this row.
    pub(super) fn listed(&self) -> bool {
        self.held_r.unwrap_or(self.r)
    }
}

#[derive(Default, Clone)]
pub(super) struct Pause {
    pub(super) frames: Vec<(String, i64, String)>,
    /// How each of them is shown; None for one that is not.
    pub(super) names: Vec<Option<String>>,
    /// What the engine calls a variable that is shown under another name.
    pub(super) engine_names: std::collections::HashMap<String, String>,
    pub(super) boxed: Vec<super::ember_build::Boxed>,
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

pub(crate) use crate::modules::scripting::NodeDrop;

#[derive(Clone, Copy, PartialEq, Debug)]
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

pub(super) enum Dlg {
    FixErrors {
        first: String,
    },
    ClearCache,
    AddNode {
        parent: String,
        q: String,
        name: String,
    },
    Instance {
        parent: String,
        q: String,
        list: Vec<String>,
    },
    NewScene {
        dir: PathBuf,
        name: String,
        root: usize,
    },
    NewScript {
        dir: PathBuf,
        name: String,
        attach: Option<(String, String)>,
        /// "Attach to" is unticked: the node is remembered so it can be ticked again.
        detached: bool,
        kind: u8,
        template: u8,
    },
    NewFolder {
        dir: PathBuf,
        name: String,
    },
    RenameFile {
        path: PathBuf,
        name: String,
    },
    DeleteFile(PathBuf),
    Unsaved(String),
    /// Where the project names a file.
    Uses {
        of: String,
        results: Vec<(PathBuf, u32, String)>,
    },
}

pub(super) enum Act {
    PickLink(Option<(String, String)>),
    ShowWiring,
    /// Opens the Script section of a node and brings it into view.
    ShowScript(String),
    /// Search and replace in the project's files, in Code.
    FindInFiles,
    /// Write the code that reaches a node in the script open in Code.
    UseInScript(NodeDrop),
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
    MoveFile(String, String),
    EditAsset(PathBuf),
    EditAssetIn(PathBuf, &'static str),
    /// A node clicked with Ctrl, or with Shift (`range`): everything between it and the last one clicked.
    Multi {
        path: String,
        range: bool,
    },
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
    NewScript(Option<(String, String)>),
    FindUses(String),
    NewVariant(PathBuf),
    Ops(scene_ops::Cmd),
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
    /// Where a Shift-click in the scene tree starts from.
    pub multi_from: Option<String>,
    pub filter: String,
    pub box_a: Option<(f32, f32)>,
    pub box_b: (f32, f32),
    pub tabs: Vec<String>,
    pub tinfo: Value,
    pub finfo: Value,
    /// What the pictures being picked are for.
    pub frames_for: Option<super::frame_strip::FramesFor>,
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
    pub station: forge::Station,
    pub heat: forge::Heat,
    pub flow: Option<(Vec<forge::FlowNode>, Vec<forge::FlowEdge>, Instant)>,
    pub flow_open: Option<PathBuf>,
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
    pub stats: bool,
    pub stats_at: Instant,
    pub stats_val: Value,
    pub paused_game: bool,
    pub cmds: Vec<String>,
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
            multi_from: None,
            filter: String::new(),
            box_a: None,
            box_b: (0.0, 0.0),
            tabs: vec![],
            tinfo: Value::Null,
            finfo: Value::Null,
            frames_for: None,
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
            station: forge::Station::Forge,
            heat: Default::default(),
            flow: None,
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
            stats: false,
            stats_at: Instant::now(),
            stats_val: Value::Null,
            paused_game: false,
            cmds: vec![],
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

/// The panels about the picked node.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum NodePage {
    Properties,
    Links,
    Groups,
}
