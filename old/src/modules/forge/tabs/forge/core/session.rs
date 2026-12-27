use super::*;
use crate::ui::dialog::{Answer, Dialog};

impl Engine {
    // Lists the project's files again on a worker thread (a big game would stall the frame); the old rows stay
    // on screen until watch_tick picks up the new ones. A newer request replaces one still running.
    pub(super) fn scan_files(&mut self) {
        let Some(root) = self.host.as_ref().map(|h| h.project.clone()).or_else(|| self.proj.clone()) else {
            self.files.clear();
            return;
        };
        // Tests draw one panel straight after a scan, with no frame loop to pick the result up: list in place.
        if cfg!(test) {
            self.files = watch::scan_rows(&root, &self.collapsed);
            self.files_at = std::time::Instant::now();
            self.xf.x.scan_rx = None;
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let collapsed = self.collapsed.clone();
        self.xf.x.scan_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(watch::scan_rows(&root, &collapsed));
        });
    }

    pub(super) fn remote_props_of(props: &[dbg::Var]) -> Vec<(String, String)> {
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

    pub(super) fn remote_call(&mut self, m: &str, args: &Value) -> bool {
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
                if self.tool_open(Bottom::Debug) || (self.tool_open(Bottom::Profiler) && !self.xf.x.prof.watches.is_empty()) {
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
                    self.remote_at = crate::util::time::instant_ago(5);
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
                self.remote_at = crate::util::time::instant_ago(5);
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
                    self.remote_at = crate::util::time::instant_ago(5);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn rest(&mut self, resting: bool) {
        if self.resting == resting || (resting && self.playing) || !self.host.as_ref().is_some_and(|h| h.is_ready()) {
            return;
        }
        self.resting = resting;
        self.call("frame_rate", json!([if resting { 5 } else { host::display_hz() }]), Rk::Quiet);
    }

    pub(super) fn call(&mut self, m: &str, args: Value, k: Rk) {
        if self.remote_call(m, &args) {
            return;
        }
        if m == "save" {
            self.xf.x.self_write_at = Instant::now();
        }
        // Any other call wakes the engine to draw for a few frames; these background polls must not, or it never idles.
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
                | Rk::ForCode { .. }
        ) {
            self.xf.nav.touch();
        }
        if let Some(h) = &mut self.host {
            let rx = h.api(m, &args.to_string());
            self.pending.push((rx, k));
        }
    }

    /// Says once per scene and file what the scene names and the engine could not give it: `missing` is not on disk, `unread` is there
    /// but could not be imported.
    pub(super) fn warn_missing_files(&mut self, scene: &str, answer: &Value) {
        for (list, what, fix) in
            [("missing", "missing file(s)", "put them back"), ("unread", "file(s) that could not be imported", "replace them")]
        {
            let files: Vec<String> = answer[list]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|f| f.as_str())
                .filter(|f| self.requested.insert(format!("missing:{scene}:{f}")))
                .map(|f| f.trim_start_matches("res://").to_string())
                .collect();
            if !files.is_empty() {
                notify(Level::Warn, missing_words(scene, &files, what, fix));
            }
        }
    }

    /// The scene in `answer` needs files that are not imported yet: imports them, then opens it. Opens it at once when they all went
    /// through an import already: the engine cannot read them.
    pub(super) fn open_after_import(&mut self, scene: String, answer: &Value) {
        let Some(root) = self.project() else { return };
        let copy = answer["copy"].as_str().map(str::to_string);
        let x = &mut self.xf.x;
        let waiting: Vec<PathBuf> = answer["waiting"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_str())
            .map(|f| root.join(f.trim_start_matches("res://")))
            .filter(|f| !x.import_tried.get(f).is_some_and(|at| super::libx::modified(f) == *at))
            .collect();
        if waiting.is_empty() {
            match copy {
                Some(copy) => self.call("recovery_open", json!([scene, copy, "anyway"]), Rk::Open(scene)),
                None => self.call("open", json!([scene, "anyway"]), Rk::Open(scene)),
            }
            return;
        }
        let name = scene.rsplit('/').next().unwrap_or(&scene);
        notify(Level::Info, format!("{name} opens after importing {}", crate::util::text::pl(format!("{} file(s)", waiting.len()))));
        for file in waiting {
            if !x.pending_import.contains(&file) && !x.edit_imports.iter().any(|(_, files)| files.contains(&file)) {
                x.pending_import.push(file);
            }
        }
        x.import_due = Some(Instant::now());
        // Saving the open scene before its new version is read would lose that one.
        let again = copy.is_none() && self.scene.as_ref().is_some_and(|s| s.path == scene);
        let kept = again.then(|| crate::project::keep_copy(&root, &super::scene_ops::disk_path(&root, &scene)).ok()).flatten();
        let edits = self.xf.x.scene_edits;
        self.xf.x.open_waiting = Some(super::extras::OpenWaiting { scene, copy, edits, since: Instant::now(), kept });
    }

    /// Opens the scene that waited for its files. Asks about edits made to the open one since the click, not about older ones: those
    /// were given up then.
    pub(super) fn open_waited(&mut self, root: &Path) {
        let Some(super::extras::OpenWaiting { scene, copy, edits, since, kept }) = self.xf.x.open_waiting.take() else { return };
        let open = self.scene.as_ref();
        let same = open.is_some_and(|s| s.path == scene);
        let edited = self.xf.x.scene_edits != edits;
        let unsaved = edited && open.is_some_and(|s| s.dirty);
        match copy {
            Some(copy) if !unsaved => self.call("recovery_open", json!([scene, copy]), Rk::Open(scene)),
            // Asks again, now that there are newer edits.
            Some(_) => self.recovery_offer = Some(scene),
            None if same && unsaved => self.warn_changed_outside(root, &super::scene_ops::disk_path(root, &scene)),
            None if same && self.xf.x.self_write_at > since => {
                let name = scene.rsplit('/').next().unwrap_or(&scene);
                let kept = kept.map_or_else(String::new, |at| format!(". A copy of the replaced version is in {}", at.display()));
                notify(Level::Warn, format!("{name} was saved before it could be reloaded, which replaced its version on disk{kept}"));
            }
            None if same => self.reload_scene(),
            None if unsaved => self.open_scene(scene),
            None => self.call("open", json!([scene.clone()]), Rk::Open(scene)),
        }
    }

    // Use this for node-type data, not props_cls: at that moment props_cls is still the previously selected node's class.
    pub(super) fn sel_class(&self) -> String {
        self.scene.as_ref().and_then(|s| find(&s.tree, &self.sel)).and_then(|n| n["c"].as_str()).unwrap_or("").to_string()
    }

    pub(super) fn project(&self) -> Option<PathBuf> {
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

    pub(super) fn start(&mut self, ctx: &egui::Context) {
        let (Some(bin), Some(p)) = (self.bin.clone(), self.proj.clone()) else { return };
        let Some(dir) = crate::platform::engine::install_dir() else { return };
        let _ = std::fs::create_dir_all(&dir);
        let script = write_host_files(&dir).unwrap_or_else(|_| dir.join("kiln_host.gd"));
        crate::ui::files::set_game_project(Some(p.clone()));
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
            let working = crate::modules::working("Starting the engine");
            // Other modules save files into the game while Forge is closed, and the engine can't load those before an import.
            let r = host::import_project(&bin, &p, host::needs_import(&p), &working)
                .and_then(|_| Host::start(&bin, &p, &script, Some(c.clone()), if inproc() { dbg_port } else { None }));
            let _ = tx.send(r);
            c.request_repaint();
        });
    }

    pub(super) fn stop(&mut self) {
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
        crate::ui::files::set_game_project(None);
        self.paused = None;
        self.dbg = None;
        self.dbg_connected = false;
        self.requested.clear();
        self.host = None;
        self.starting = None;
        self.tex = None;
        self.playing = false;
        self.scene = None;
        self.drop_questions();
        self.pending.clear();
        self.xf.x.pending_import.clear();
        self.xf.x.import_due = None;
        self.xf.x.open_waiting = None;
        self.xf.x.import_tried.clear();
        self.status.clear();
        self.frame_size = (0, 0);
        self.sel.clear();
        self.props.clear();
        self.info = Value::Null;
        self.info_inflight = false;
    }

    pub(super) fn select(&mut self, p: String) {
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

    /// These nodes are picked, the first as the main one; without any, the main one stays.
    pub(super) fn pick_all(&mut self, paths: Vec<String>) {
        self.xf.multi_from = None;
        let first = paths.first().cloned();
        self.xf.multi = if paths.len() > 1 { paths } else { vec![] };
        if let Some(first) = first {
            self.select(first);
        }
    }

    /// Deleted nodes are picked no more; the rest of what was picked stays.
    pub(super) fn deselect(&mut self, deleted: &HashSet<&str>) {
        let gone = |picked: &str| deleted.contains(picked) || pick_tools::inside_any(picked, deleted);
        self.xf.multi.retain(|picked| !gone(picked));
        if gone(&self.sel) {
            let next = self.xf.multi.first().cloned().unwrap_or_else(|| ".".into());
            self.select(next);
        }
        // One node is not several: the edits would act on it, not on what is picked next.
        if self.xf.multi.len() < 2 {
            self.xf.multi.clear();
        }
    }

    pub(super) fn main_scene(&self) -> Option<String> {
        #[cfg(test)]
        if let Ok(s) = crate::dev_env("KILN_ENGINE_SHOT_SCENE") {
            return Some(s);
        }
        let root: PathBuf = self.project()?;
        crate::project::godot::main_scene(&root).filter(|res| root.join(res.trim_start_matches("res://")).is_file())
    }

    pub(super) fn set_main_scene(&mut self, res: &str) {
        let Some(root) = self.project() else { return };
        let change = |text: &str| pcfg::set(text, "application/run/main_scene", &format!("\"{res}\""));
        match crate::project::godot::edit_settings(&root, change) {
            Ok(_) => notify(Level::Success, format!("{} is now the main scene", res.trim_start_matches("res://"))),
            Err(e) => notify(Level::Error, format!("Could not save game.kgame: {e}")),
        }
    }

    pub(super) fn session_load(&self) -> (Vec<String>, Option<String>) {
        let Some(root) = self.project().filter(|_| self.xf.x.ep.prefs.restore_scenes) else { return (vec![], None) };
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

    /// Keeps the open scene and its tabs for the next start. Without an open scene (the engine is still starting)
    /// nothing is written, so the last session is not lost.
    pub(super) fn session_save(&mut self) {
        if let Some(open) = self.scene.as_ref().map(|s| s.path.clone()) {
            self.write_session(Some(open));
        }
    }

    pub(super) fn write_session(&mut self, open: Option<String>) {
        let Some(root) = self.project() else { return };
        let text: String = json!({"tabs": self.xf.tabs, "active": open}).to_string();
        if text == self.xf.x.session_last {
            return;
        }
        self.xf.x.session_last = text.clone();
        let _ = std::fs::create_dir_all(root.join(".godot"));
        let _ = crate::util::files::save_file(root.join(".godot").join("kiln_session.json"), text);
    }

    pub(super) fn main_scene_prompt(&mut self, ctx: &egui::Context) {
        if !self.xf.x.main_prompt {
            return;
        }
        let Some(root) = self.project() else { return };
        let scenes: Vec<String> = panels::scenes_in(&root);
        let mut chosen: Option<String> = None;
        let answer = Dialog::new("Pick the main scene").show(ctx, |ui, buttons| {
            ui.label("Pick the scene your game starts with. You can change it later in Game settings.");
            egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(240.0).show(ui, |ui| {
                for scene in &scenes {
                    if crate::theme::kit::selectable_label(ui, false, panels::shown_path(scene)).clicked() {
                        chosen = Some(scene.clone());
                        buttons.pick(Answer::Main);
                    }
                }
                if scenes.is_empty() {
                    ui.label("This project has no scenes yet. Make one with File, New scene.");
                }
            });
        });
        if let Some(scene) = chosen {
            self.xf.x.main_prompt = false;
            self.set_main_scene(&scene);
            self.play(None);
        } else if !answer.waiting() {
            self.xf.x.main_prompt = false;
        }
    }

    /// Whether a scene is on its way: the engine is starting, was asked for one, waits for its files or has not sent its nodes yet.
    pub(super) fn opening_scene(&self) -> bool {
        self.starting.is_some()
            || self.host.as_ref().is_some_and(|host| !host.is_ready())
            || self.pending.iter().any(|(_, reply)| matches!(reply, Rk::Open(_)))
            || self.xf.x.open_waiting.is_some()
            || self.scene.as_ref().is_some_and(|scene| scene.tree.is_null())
    }

    pub(super) fn open_scene(&mut self, res: String) {
        if self.scene.as_ref().is_some_and(|s| s.path == res) {
            return;
        }
        if self.scene.as_ref().is_some_and(|s| s.dirty) {
            if self.xf.x.ep.prefs.confirm_discard {
                self.dlg = Some(Dlg::Unsaved(res));
                return;
            }
            self.call("save", json!([]), Rk::Saved(false));
        }
        self.call("open", json!([res.clone()]), Rk::Open(res));
    }

    /// Stops the running game.
    pub(super) fn stop_playing(&mut self) {
        self.game_host = None;
        self.call("stop", Value::Null, Rk::Quiet);
        self.playing = false;
        self.paused = None;
        self.remote = Value::Null;
    }

    pub(super) fn start_game_process(&mut self, scene: &str) {
        self.game_host = None;
        let (Some(bin), Some(project)) = (self.bin.clone(), self.project()) else { return };
        let native: (u32, u32) = game_view::native_game_size(&project);
        let want: (u32, u32) = if self.xf.x.game.want.0 > 0 { self.xf.x.game.want } else { native };
        let port: Option<u16> = if std::env::var("KILN_NO_DEBUGGER").is_ok() || run_debug::opts().no_debugger {
            None
        } else {
            self.dbg.as_ref().map(|d| d.port)
        };
        let shared = self.host.as_ref().map(|h| h.log.clone()).unwrap_or_default();
        match Host::start_game(&bin, &project, scene, want, crate::ui::files::ctx(), port, shared) {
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
                self.remote_at = crate::util::time::instant_ago(5);
            }
            Err(e) => {
                notify(Level::Error, format!("{e:#}"));
                self.playing = false;
            }
        }
    }
}

/// The warning about files that `scene` names and the engine could not give it. `fix` says what to do with them.
fn missing_words(scene: &str, files: &[String], what: &str, fix: &str) -> String {
    let scene = scene.rsplit('/').next().unwrap_or(scene);
    let named = files.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let more = if files.len() > 3 { format!(" and {} more", files.len() - 3) } else { String::new() };
    let count = crate::util::text::pl(format!("{} {what}", files.len()));
    let them = if files.len() == 1 { "it" } else { "them" };
    let fix = fix.replace("them", them);
    format!("{scene} uses {count}: {named}{more}. Saving the scene would remove {them}: {fix} and reload the scene first.")
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/session/tests.rs"]
mod tests;
