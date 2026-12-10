use super::*;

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

    pub(super) fn rest(&mut self, resting: bool) {
        if self.resting == resting || (resting && self.playing) || !self.host.as_ref().is_some_and(|h| h.is_ready()) {
            return;
        }
        self.resting = resting;
        self.call("frame_rate", json!([if resting { 5 } else { host::display_hz() }]), Rk::Quiet);
    }

    pub(super) fn call(&mut self, m: &str, mut args: Value, k: Rk) {
        if m == "dup"
            && args.as_array().is_some_and(|a| a.len() == 1)
            && let Some(name) = self.scene.as_ref().and_then(|s| super::live_sync::copy_name(&s.tree, args[0].as_str().unwrap_or("")))
            && let Some(list) = args.as_array_mut()
        {
            list.push(Value::String(name));
        }
        if self.remote_call(m, &args) {
            return;
        }
        self.live_push(m, &args);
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

    pub(super) fn warn_missing_files(&mut self, scene: &str) {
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
        let Some(dir) = crate::shell::data_dir(false).map(|d| d.join("engine")) else { return };
        let _ = std::fs::create_dir_all(&dir);
        let script = dir.join("kiln_host.gd");
        let _ = std::fs::write(&script, HOST_SCRIPT);
        crate::ui::files::set_game_project(Some(p.clone()));
        let dbgs = dbg::Dbg::listen(Some(ctx.clone()));
        let dbg_port = dbgs.as_ref().map(|d| d.port);
        self.dbg = dbgs;
        self.paused = None;
        let (tx, rx) = mpsc::channel();
        let c = ctx.clone();
        self.starting = Some(rx);
        // The engine still starts, so the progress text stays; the mismatch is a separate warning.
        if crate::modules::forge::tabs::forge::engine_out_of_date(&bin) {
            notify(
                Level::Warn,
                "This engine was made for another Kiln version, so some tools may not work. Download the latest engine from the Kiln releases page.",
            );
        }
        self.status = "Importing the project and warming up the kiln…".into();
        self.sent_size = (0, 0);
        std::thread::spawn(move || {
            let _working = crate::modules::working("Starting the engine");
            let r = host::import_project(&bin, &p, false)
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

    pub(super) fn main_scene(&self) -> Option<String> {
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

    pub(super) fn set_main_scene(&mut self, res: &str) {
        let Some(root) = self.project() else { return };
        let file: PathBuf = root.join("project.godot");
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        let next: String = pcfg::set(&text, "application/run/main_scene", &format!("\"{res}\""));
        match crate::util::files::save_file(&file, next) {
            Ok(_) => notify(Level::Success, format!("{} is now the main scene", res.trim_start_matches("res://"))),
            Err(e) => notify(Level::Error, format!("Could not save project.godot: {e}")),
        }
    }

    pub(super) fn session_load(&self) -> (Vec<String>, Option<String>) {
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

    pub(super) fn session_save(&mut self) {
        let (Some(root), Some(scene)) = (self.project(), self.scene.as_ref()) else { return };
        let text: String = json!({"tabs": self.xf.tabs, "active": scene.path}).to_string();
        if text == self.xf.x.session_last {
            return;
        }
        self.xf.x.session_last = text.clone();
        let _ = std::fs::create_dir_all(root.join(".godot"));
        let _ = std::fs::write(root.join(".godot").join("kiln_session.json"), text);
    }

    pub(super) fn main_scene_prompt(&mut self, ctx: &egui::Context) {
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
            if crate::theme::btn(ui, "Cancel").clicked() {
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

    pub(super) fn open_scene(&mut self, res: String) {
        if self.scene.as_ref().is_some_and(|s| s.path == res) {
            self.center = 0;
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
        self.center = 0;
    }

    pub(super) fn start_game_process(&mut self, scene: &str) {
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
                self.remote_at = Instant::now() - Duration::from_secs(5);
                home::mark_played(&project);
            }
            Err(e) => {
                notify(Level::Error, format!("{e:#}"));
                self.playing = false;
            }
        }
    }
}
