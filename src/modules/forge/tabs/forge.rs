use crate::{
    modules::{Level, Tab, TabCtx, notify, notify_detail},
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
#[path = "forge/assets/addons.rs"]
mod addons;
#[path = "forge/project/android_setup.rs"]
mod android_setup;
#[path = "forge/anim/anim_ed.rs"]
mod anim_ed;
#[path = "forge/anim/anim_panel.rs"]
mod anim_panel;
#[path = "forge/stage/arrange.rs"]
mod arrange;
#[path = "forge/assets/asset_lib.rs"]
mod asset_lib;
#[path = "forge/core/battle_data.rs"]
mod battle_data;
#[path = "forge/core/bg.rs"]
mod bg;
#[path = "forge/core/cast_data.rs"]
mod cast_data;
#[path = "forge/project/class_cache.rs"]
mod class_cache;
#[path = "forge/script/code_extras.rs"]
mod code_extras;
#[path = "forge/script/code_tools.rs"]
mod code_tools;
#[path = "forge/script/csharp_ui.rs"]
mod csharp_ui;
#[path = "forge/core/cutscene_ed.rs"]
mod cutscene_ed;
#[path = "forge/core/data_editors.rs"]
mod data_editors;
#[path = "forge/debug/dbg.rs"]
pub(crate) mod dbg;
#[path = "forge/debug/debug_more.rs"]
mod debug_more;
#[path = "forge/core/dock_tabs.rs"]
mod dock_tabs;
#[path = "forge/script/docs_ui.rs"]
mod docs_ui;
#[path = "forge/host/engine_dl.rs"]
mod engine_dl;
#[path = "forge/project/export.rs"]
mod export;
#[path = "forge/core/flags.rs"]
mod flags;
#[path = "forge/core/forge.rs"]
mod forge;
#[path = "forge/anim/frame_strip.rs"]
mod frame_strip;
#[path = "forge/host/frame_tex.rs"]
mod frame_tex;
#[path = "forge/core/gacha_data.rs"]
mod gacha_data;
#[path = "forge/core/gate.rs"]
mod gate;
#[path = "forge/project/git_dock.rs"]
mod git_dock;
#[path = "forge/stage/gizmo_live.rs"]
mod gizmo_live;
#[path = "forge/core/goals_data.rs"]
mod goals_data;
#[path = "forge/inspect/graphics.rs"]
mod graphics;
#[path = "forge/core/history.rs"]
mod history;
#[path = "forge/core/home.rs"]
mod home;
#[path = "forge/host/host.rs"]
pub mod host;
#[path = "forge/core/hub.rs"]
mod hub;
#[path = "forge/core/hub_history.rs"]
mod hub_history;
#[path = "forge/core/icons.rs"]
mod icons;
#[path = "forge/script/ide_host.rs"]
mod ide_host;
#[path = "forge/script/ide_ui.rs"]
mod ide_ui;
#[path = "forge/inspect/inspector_bar.rs"]
mod inspector_bar;
#[path = "forge/inspect/inspector_pages.rs"]
mod inspector_pages;
#[path = "forge/core/keymap.rs"]
mod keymap;
#[path = "forge/core/kit_editors.rs"]
mod kit_editors;
#[path = "forge/core/kit_samples.rs"]
mod kit_samples;
#[path = "forge/project/lean.rs"]
mod lean;
#[path = "forge/assets/library_bar.rs"]
mod library_bar;
#[path = "forge/assets/libx.rs"]
mod libx;
#[path = "forge/host/live_sync.rs"]
mod live_sync;
#[path = "forge/project/loc_extra.rs"]
mod loc_extra;
#[path = "forge/core/main_screen.rs"]
mod main_screen;
#[path = "forge/project/map_import.rs"]
mod map_import;
#[path = "forge/project/merge.rs"]
pub(crate) mod merge;
#[path = "forge/core/mod_tools.rs"]
mod mod_tools;
#[path = "forge/core/narration_looks.rs"]
mod narration_looks;
#[path = "forge/debug/pad.rs"]
mod pad;
#[path = "forge/assets/parts.rs"]
mod parts;
#[path = "forge/assets/parts_ui.rs"]
mod parts_ui;
#[path = "forge/inspect/pcfg.rs"]
mod pcfg;
#[cfg(test)]
#[path = "../../../../tests/unit/modules/forge/tabs/forge/perf.rs"]
mod perf;
#[path = "forge/stage/pictures.rs"]
mod pictures;
#[path = "forge/assets/plugins.rs"]
mod plugins;
#[path = "forge/project/po.rs"]
mod po;
#[path = "forge/assets/previews.rs"]
mod previews;
#[path = "forge/script/problems.rs"]
mod problems;
#[path = "forge/inspect/projset.rs"]
mod projset;
#[path = "forge/inspect/projset_more.rs"]
mod projset_more;
#[path = "forge/inspect/psettings.rs"]
mod psettings;
#[path = "forge/core/relations_data.rs"]
mod relations_data;
#[path = "forge/host/runtime_xform.rs"]
mod runtime_xform;
#[path = "forge/core/scene_def.rs"]
mod scene_def;
#[cfg(test)]
#[path = "../../../../tests/unit/modules/forge/tabs/forge/shots.rs"]
pub(crate) mod shots;
#[path = "forge/assets/store.rs"]
mod store;
#[path = "forge/core/studio.rs"]
mod studio;
#[path = "forge/stage/tile_ed.rs"]
mod tile_ed;
#[path = "forge/core/time_data.rs"]
mod time_data;
#[path = "forge/core/tres_data.rs"]
mod tres_data;
#[path = "forge/core/types.rs"]
mod types;
#[path = "forge/inspect/vshader.rs"]
mod vshader;
#[path = "forge/host/watch.rs"]
mod watch;
#[path = "forge/project/web.rs"]
mod web;
#[path = "forge/project/web_https.rs"]
mod web_https;
#[path = "forge/host/wiring.rs"]
mod wiring;
#[allow(unused_imports)]
use types::*;
pub(crate) use types::{Bottom, Crash, Xf, backoff};
#[path = "forge/core/session.rs"]
mod session;
#[allow(unused_imports)]
use session::*;
#[path = "forge/core/play.rs"]
mod play;
#[allow(unused_imports)]
use play::*;
#[path = "forge/core/pump.rs"]
mod pump;
#[allow(unused_imports)]
use pump::*;
#[path = "forge/core/actions.rs"]
mod actions;
#[allow(unused_imports)]
use actions::*;
#[path = "forge/assets/add_part.rs"]
mod add_part;
#[path = "forge/assets/assets.rs"]
mod assets;
#[path = "forge/project/budget.rs"]
mod budget;
#[path = "forge/debug/console.rs"]
mod console;
#[path = "forge/project/desk_export.rs"]
mod desk_export;
#[path = "forge/core/docking.rs"]
mod docking;
#[path = "forge/anim/dope_sheet.rs"]
mod dope_sheet;
#[path = "forge/core/drawer.rs"]
mod drawer;
#[path = "forge/inspect/editor_prefs.rs"]
mod editor_prefs;
#[path = "forge/host/embed.rs"]
mod embed;
pub(crate) use embed::{editors_for, write_back};
#[path = "forge/inspect/curve_ed.rs"]
mod curve_ed;
#[path = "forge/script/engine_complete.rs"]
mod engine_complete;
#[path = "forge/host/engine_lint.rs"]
mod engine_lint;
#[path = "forge/core/extras.rs"]
mod extras;
#[path = "forge/core/file_kinds.rs"]
mod file_kinds;
#[path = "forge/script/find_replace.rs"]
mod find_replace;
#[path = "forge/debug/fn_profile.rs"]
mod fn_profile;
#[path = "forge/stage/game_view.rs"]
mod game_view;
#[path = "forge/stage/gm_paint.rs"]
mod gm_paint;
#[path = "forge/inspect/gradient_ed.rs"]
mod gradient_ed;
#[path = "forge/stage/grid2d.rs"]
mod grid2d;
#[path = "forge/core/help.rs"]
mod help;
#[path = "forge/script/ide_pick.rs"]
mod ide_pick;
#[path = "forge/inspect/import_ed.rs"]
mod import_ed;
#[path = "forge/core/kind_glyphs.rs"]
mod kind_glyphs;
#[path = "forge/core/kinds.rs"]
mod kinds;
#[path = "forge/script/known_messages.rs"]
mod known_messages;
#[path = "forge/assets/library.rs"]
mod library;
#[path = "forge/host/lint_scope.rs"]
mod lint_scope;
#[path = "forge/inspect/lint_settings.rs"]
mod lint_settings;
#[path = "forge/inspect/list_edit.rs"]
mod list_edit;
#[path = "forge/core/menubar.rs"]
mod menubar;
#[path = "forge/stage/nav.rs"]
mod nav;
#[path = "forge/project/newgame.rs"]
pub(crate) mod newgame;
#[path = "forge/core/panels.rs"]
mod panels;
#[path = "forge/stage/playheat.rs"]
mod playheat;
#[path = "forge/stage/poly_edit.rs"]
mod poly_edit;
#[path = "forge/project/pot.rs"]
mod pot;
#[path = "forge/inspect/presets_ed.rs"]
mod presets_ed;
#[path = "forge/debug/profiler.rs"]
mod profiler;
#[path = "forge/project/project_menu.rs"]
mod project_menu;
#[path = "forge/core/recovery.rs"]
mod recovery;
#[path = "forge/project/refs.rs"]
mod refs;
#[path = "forge/debug/run_debug.rs"]
mod run_debug;
#[path = "forge/project/scene_ops.rs"]
mod scene_ops;
#[path = "forge/script/scripts.rs"]
mod scripts;
#[path = "forge/core/settings.rs"]
mod settings;
#[path = "forge/inspect/special_cards.rs"]
mod special_cards;
#[path = "forge/inspect/sprite_card.rs"]
mod sprite_card;
#[path = "forge/stage/stage_cmds.rs"]
mod stage_cmds;
#[path = "forge/stage/stage_drop.rs"]
mod stage_drop;
#[path = "forge/stage/stage_keys.rs"]
mod stage_keys;
#[path = "forge/stage/stage_menu.rs"]
mod stage_menu;
#[path = "forge/stage/stage_overlay.rs"]
mod stage_overlay;
#[path = "forge/stage/stage_prefs.rs"]
mod stage_prefs;
#[path = "forge/stage/stage_sync.rs"]
mod stage_sync;
#[path = "forge/core/start.rs"]
mod start;
#[path = "forge/inspect/state_editor.rs"]
mod state_editor;
#[path = "forge/inspect/theme_ed.rs"]
mod theme_ed;
#[path = "forge/inspect/traits_card.rs"]
mod traits_card;
#[path = "forge/stage/view.rs"]
mod view;
#[path = "forge/stage/viewcube.rs"]
mod viewcube;
#[path = "forge/core/welcome.rs"]
mod welcome;
use crate::ember::{self, Diag, ide as eide};
use host::Host;

const HOST_FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/host_files.rs"));

/// Writes the host scripts side by side into `dir` (each `extends` the one below it by relative path) and returns the entry script.
pub(crate) fn write_host_files(dir: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    for (name, text) in HOST_FILES {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(dir.join("kiln_host.gd"))
}

pub struct Engine {
    crash: Crash,
    fcol: icons::FolderColors,
    xf: Xf,
    bin: Option<PathBuf>,
    projects: Vec<PathBuf>,
    proj: Option<PathBuf>,
    host: Option<Host>,
    starting: Option<mpsc::Receiver<anyhow::Result<Host>>>,
    status: String,
    tex: Option<frame_tex::FrameTexture>,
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
    play_import: Option<(mpsc::Receiver<anyhow::Result<(Vec<String>, std::time::SystemTime)>>, Option<String>)>,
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

#[cfg(test)]
#[path = "../../../../tests/unit/modules/forge/tabs/forge/e2e/e2e.rs"]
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
    let projects = crate::modules::git::tabs::projects::godot_projects();
    let now = Instant::now();
    #[cfg(test)]
    let booting = shot.is_some();
    let projects = if let Some(p) = &shot { vec![p.clone()] } else { projects };
    Engine {
        crash: Crash::default(),
        fcol: Default::default(),
        xf: {
            let mut xf = Xf::default();
            xf.x.gate.picked = shot.is_some();
            xf
        },
        bin: crate::platform::engine::binary(),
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

/// Every node of a scene tree from the host (p path, n name, c class, k children), parents first.
fn tree_nodes(n: &Value) -> Vec<&Value> {
    let mut out = vec![n];
    for child in n["k"].as_array().into_iter().flatten() {
        out.extend(tree_nodes(child));
    }
    out
}

fn tree_paths(n: &Value) -> impl Iterator<Item = String> + '_ {
    tree_nodes(n).into_iter().filter_map(|n| n["p"].as_str().map(String::from))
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

impl Tab for Engine {
    // The engine keeps no .kiln project data, so the shell cannot see changes by fingerprint and asks here; scene saving is async, so closing waits for it.
    fn unsaved_files(&self) -> Vec<PathBuf> {
        let scene = self.scene.as_ref().filter(|s| s.dirty).map(|s| PathBuf::from(&s.path));
        let files = self.open_files.iter().filter(|f| f.text != f.saved).map(|f| f.path.clone());
        scene.into_iter().chain(files).chain(self.embedded_unsaved()).collect()
    }
    fn save_files(&mut self) {
        self.ops_cmd(scene_ops::Cmd::SaveAll);
    }
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        self.open_path(p, cx) || self.import_dropped(p)
    }
    fn id(&self) -> &'static str {
        "engine"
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
        let game = if p.file_name().is_some_and(crate::project::godot::is_game_file) { p.parent().unwrap_or(p) } else { p };
        if crate::project::godot::is_game(game) {
            self.open_game(game.to_path_buf());
            self.apply_workspace(1);
            self.xf.x.start_open = false;
            true
        } else {
            false
        }
    }
    fn on_hide(&mut self, ctx: &egui::Context) {
        self.game_release_all();
        self.xf.x.game.pane_seen = false;
        self.game_input_guard(ctx);
        self.rest(true);
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.rest(false);
        self.follow_kiln_project();
        self.take_code_requests();
        self.ui_frame(ui, cx);
        self.game_input_guard(&ctx);
    }
}

impl Engine {
    fn take_code_requests(&mut self) {
        if !self.host.as_ref().is_some_and(|h| h.is_ready()) {
            return;
        }
        for (_, scene) in crate::modules::mailbox::take("engine_scene") {
            self.run(Act::OpenScene(scene));
            self.xf.station = forge::Station::Anvil;
        }
        for (_, payload) in crate::modules::mailbox::take("engine_code") {
            if let Some((line, path)) = payload.split_once('\n') {
                let line = line.parse::<u32>().unwrap_or(1);
                self.run(Act::OpenAt(PathBuf::from(path), line.saturating_sub(1), 0));
            }
        }
    }

    fn ui_frame(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if self.emb_host.is_none() {
            self.emb_host = Some(embed::EmbedHost { gpu: cx.gpu.clone(), rs: cx.rs.clone(), shared: crate::modules::Shared::default() });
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
        self.code_tools_window(&ctx);
        self.visual_shader_window(&ctx);
        self.asset_library_window(&ctx);
        if let Some(pr) = self.project() {
            let id = egui::Id::unique(("version_checked", pr.clone()));
            if !ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
                ctx.data_mut(|d| d.insert_temp(id, true));
                if let Some(msg) = pcfg::version_warning(&pr) {
                    notify(Level::Warn, msg);
                }
                if host::asked_renderer(&pr) == "gl_compatibility" && !host::draws_with_opengl() {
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
                    notify(Level::Error, format!("{e:#}"));
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.play_import = None;
                    notify(Level::Error, "Getting ready to play stopped before it finished");
                }
            }
        }
        self.recovery_tick(&ctx);
        self.cs_tick(&ctx);
        self.cs_popups(&ctx);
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
        let mut go_home: bool = false;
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
            crate::wallpaper::dim(ui.max_rect());
            theme::heat_lines(ui, ui.max_rect().expand2(egui::vec2(10.0, 6.0)), 0.4);
            let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
            let full_nav: bool = running && ready && !on_start;
            let compact: bool = row.width() < 1500.0;
            let left_w: f32 = if full_nav { if compact { 250.0 } else { 520.0 } } else { row.width() * 0.5 };
            let right_w: f32 = if full_nav { 300.0 } else { 260.0 };
            let tight: bool = row.width() < 1250.0;
            let transport_w: f32 = if !(running && !on_start) {
                0.0
            } else if tight {
                if self.playing { 4.0 * 38.0 } else { 2.0 * 38.0 }
            } else if self.playing {
                330.0
            } else {
                196.0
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
                    // The game's own home; other games are on the switcher there (the games page is gone).
                    if home_button(ui, "Forge", &format!("{cur}: the game's home page")).clicked() {
                        go_home = true;
                    }
                    if full_nav {
                        ui.add_space(6.0);
                        ui.scope(|ui| {
                            let v = ui.visuals_mut();
                            let none = egui::Stroke::NONE;
                            v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                            v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                            v.widgets.inactive.bg_stroke = none;
                            v.widgets.hovered.weak_bg_fill = theme::SURFACE_RAISED;
                            v.widgets.hovered.bg_stroke = none;
                            v.widgets.active.weak_bg_fill = theme::SURFACE_RAISED;
                            v.widgets.active.bg_stroke = none;
                            v.widgets.open.weak_bg_fill = theme::SURFACE_RAISED;
                            v.widgets.open.bg_stroke = none;
                            ui.spacing_mut().button_padding = egui::vec2(9.0, 5.0);
                            ui.spacing_mut().item_spacing.x = 0.0;
                            self.menubar(ui, &mut acts, &mut bar, compact);
                        });
                    } else if !self.status.is_empty() && self.crash.count <= 3 {
                        let short = self.status.lines().next().unwrap_or("").to_string();
                        ui.add(egui::Label::new(egui::RichText::new(short).color(theme::TEXT_MUTED)).truncate());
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
                        self.transport(ui, ready, &mut tr, tight);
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
                        work_chips(ui);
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
                        ui.painter()
                            .layout_no_wrap(t.to_string(), egui::FontId::new(crate::theme::text::BODY, theme::semibold()), theme::TEXT)
                            .size()
                            .x
                            + 22.0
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
                    if theme::segmented(ui, &mut ws, &items) {
                        pick_workspace = Some(ws);
                    }
                    ui.add_space(10.0);
                    self.transport(ui, ready, &mut tr, tight);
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
        if tr.show_game {
            pick_workspace = Some(4);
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
        if go_home {
            self.xf.station = forge::Station::Forge;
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
            crate::ui::files::pick_folder("engine_pick", || crate::ui::files::Dialog::new().outside_projects());
        }
        if let Some(mut v) = crate::ui::files::take_many("engine_pick") {
            if let Some(p) = v.pop() {
                if p.join(crate::project::godot::GAME_FILE).exists() {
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
                } else if p.join(crate::project::godot::GODOT_FILE).is_file() {
                    crate::modules::mailbox::post("workspace", "import", p.display().to_string());
                } else {
                    notify(Level::Warn, "That folder is not a Kiln game yet. Start a new game instead.");
                }
            }
        }
        if want_refresh {
            self.projects = crate::modules::git::tabs::projects::godot_projects();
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
            self.gate_page(ui);
            return;
        }
        let avail = ui.available_rect_before_wrap();
        if !has_bin {
            self.engine_missing_panel(ui);
            return;
        }
        if !(running && ready) {
            // project_home needs the engine's host for the project path; before the host exists (project just created or
            // opened) it drew nothing, so the loader below shows instead of an empty page.
            if self.xf.station == forge::Station::Forge && self.project().is_some() {
                self.heat_tick(&ctx);
                self.project_home(ui);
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
                    let log = self.proj.as_ref().map(|p| p.join(".kiln").join("engine-crash.log")).filter(|f| f.is_file());
                    let (mut again, mut open_log, mut copy) = (false, false, false);
                    let width = (avail.width() - 48.0).clamp(240.0, 620.0);
                    let card = egui::Rect::from_center_size(avail.center(), egui::vec2(width, 240.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                        egui::Frame::new().fill(theme::SURFACE_SUNKEN).corner_radius(10.0).inner_margin(egui::Margin::same(18)).show(
                            ui,
                            |ui| {
                                ui.set_width(width - 36.0);
                                let stopped = self.crash.count > 0;
                                ui.label(
                                    egui::RichText::new(if stopped { "The engine stopped" } else { "The engine is off" })
                                        .size(crate::theme::text::HEADING)
                                        .color(if stopped { theme::DANGER } else { theme::TEXT }),
                                );
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(egui::RichText::new(&why).color(theme::TEXT_SECONDARY)).wrap());
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Your scenes and scripts on disk are safe. Unsaved scene changes are offered back when it starts.",
                                    )
                                    .small()
                                    .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(10.0);
                                ui.horizontal_wrapped(|ui| {
                                    again = ui.add(theme::main_button("Try again")).clicked();
                                    if log.is_some() {
                                        open_log = crate::theme::btn(ui, "Open the crash log").clicked();
                                    }
                                    copy = crate::theme::btn(ui, "Copy details").on_hover_text("For a bug report").clicked();
                                });
                            },
                        );
                    });
                    if again {
                        self.crash = Crash::default();
                        self.start(&ctx);
                    }
                    if open_log && let Some(f) = &log {
                        let _ = crate::open_target::open_target(&f.display().to_string());
                    }
                    if copy {
                        let tail = log.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| {
                            let lines: Vec<&str> = t.lines().collect();
                            lines[lines.len().saturating_sub(60)..].join("\n")
                        });
                        ctx.copy_text(format!(
                            "Kiln {} on {}\n{why}\n\n{}",
                            crate::update::VERSION,
                            std::env::consts::OS,
                            tail.unwrap_or_default()
                        ));
                        notify(Level::Info, "Copied. Paste it into your bug report");
                    }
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
        // Remember where a page was opened from, Forge home included, so Back returns there.
        if !page {
            self.xf.x.under = self.xf.station;
        }
        let shown: forge::Station = self.xf.station;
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
                    egui::CentralPanel::default().frame(theme::card()).show(ui, |ui| {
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
            _ if page => self.page_view(ui, &ctx),
            _ => {}
        }
        self.dock_overlay(ui);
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
        let workspace: Option<usize> = crate::dev_env("KILN_ENGINE_SHOT_WORKSPACE").ok().and_then(|w| w.parse().ok());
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
                if let Some(w) = workspace {
                    self.apply_workspace(w);
                }
                if crate::dev_env("KILN_ENGINE_SHOT_CRASH").is_ok() {
                    self.stop();
                    self.crash.count = 4;
                    self.crash.retry_at = None;
                    self.status = "The engine stopped 4 times in a row, so it stays off. ERROR: Vulkan device lost.\nThe full log is in /home/you/game/.kiln/engine-crash.log".into();
                    self.xf.station = forge::Station::Stage;
                    break;
                }
                if crate::dev_env("KILN_ENGINE_SHOT_ADD").is_ok() {
                    self.dlg = Some(Dlg::AddNode { parent: ".".into(), q: String::new(), name: String::new() });
                }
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
        let game_focus: bool = self.playing && crate::modules::raw_keys_focused(ctx);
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
                self.quiet_command("stop", acts);
            }
            return;
        }
        if self.playing {
            if hits.contains(&"stop") || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.quiet_command("stop", acts);
                return;
            }
            for id in hits.iter().filter(|id| {
                matches!(
                    **id,
                    "settings" | "maximize" | "drawer" | "focus_mode" | "screen_2d" | "screen_3d" | "screen_script" | "screen_game"
                )
            }) {
                self.quiet_command(id, acts);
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
                self.quiet_command(id, acts);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/forge/tabs/forge/crash_tests.rs"]
mod crash_tests;

fn work_chips(ui: &mut egui::Ui) {
    let now = crate::modules::work_now();
    if now.is_empty() {
        return;
    }
    let shown = if now.len() == 1 { now[0].clone() } else { format!("{} and {} more", now[0], now.len() - 1) };
    ui.add(egui::Spinner::new().size(12.0).color(theme::ACCENT)).on_hover_text(now.join("\n"));
    ui.label(egui::RichText::new(shown).size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
}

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
    let font: egui::FontId = egui::FontId::new(crate::theme::text::HEADING, theme::logo_font());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme::TEXT);
    let (rect, response) = ui.allocate_exact_size(vec2(14.0 + 18.0 + galley.size().x + 14.0, 28.0), egui::Sense::click());
    let fill: Color32 = if response.is_pointer_button_down_on() {
        theme::SURFACE_RAISED
    } else if response.hovered() {
        theme::SURFACE_RAISED
    } else {
        theme::SURFACE
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, if response.hovered() { theme::ACCENT_FILL } else { theme::SURFACE_RAISED }),
        egui::StrokeKind::Inside,
    );
    let c: egui::Pos2 = pos2(rect.left() + 14.0 + 7.0, rect.center().y + 1.0);
    let st = egui::Stroke::new(1.6, theme::ACCENT);
    let roof: Vec<egui::Pos2> = vec![c + vec2(-8.0, -1.0), c + vec2(0.0, -8.0), c + vec2(8.0, -1.0)];
    ui.painter().add(egui::Shape::line(roof, st));
    ui.painter().add(egui::Shape::line(vec![c + vec2(-5.5, -2.0), c + vec2(-5.5, 7.0), c + vec2(5.5, 7.0), c + vec2(5.5, -2.0)], st));
    ui.painter().rect_stroke(
        Rect::from_center_size(c + vec2(0.0, 4.0), vec2(3.5, 6.0)),
        1.0,
        egui::Stroke::new(1.2, theme::ACCENT),
        egui::StrokeKind::Middle,
    );
    ui.painter().galley(pos2(rect.left() + 14.0 + 18.0, rect.center().y - galley.size().y * 0.5), galley, theme::TEXT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn top_button(ui: &mut egui::Ui, label: &str, on: bool, tip: &str) -> egui::Response {
    use egui::{Rect, pos2, vec2};
    let font: egui::FontId = egui::FontId::new(crate::theme::text::BODY, theme::semibold());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, if on { theme::TEXT } else { theme::TEXT_SECONDARY });
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 28.0), egui::Sense::click());
    let fill: Color32 = if on {
        theme::ACCENT_FILL
    } else if response.hovered() {
        theme::SURFACE_RAISED
    } else {
        theme::SURFACE
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, if on { theme::ACCENT } else { theme::SURFACE_RAISED }),
        egui::StrokeKind::Inside,
    );
    let at: egui::Pos2 = pos2(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5);
    let _ = Rect::NOTHING;
    ui.painter().galley(at, galley, theme::TEXT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/forge/tabs/forge/new_checks.rs"]
mod new_checks;
