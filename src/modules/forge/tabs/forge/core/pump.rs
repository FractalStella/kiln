use super::*;

impl Engine {
    // The engine can freeze during its own start, before kiln_host.gd runs, and never exit: restart it after 60 s of silence.
    pub(super) fn watch_boot(&mut self, ctx: &egui::Context) {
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
        let log: Vec<String> = self.host.as_ref().and_then(|h| h.log.lock().ok().map(|l| l.clone())).unwrap_or_default();
        self.stop();
        self.crash.booting = None;
        if self.retry_without_opengl(scene.clone()) {
            return;
        }
        self.crash.count += 1;
        if self.crash.count <= 3 {
            self.crash.scene = scene;
            self.crash.retry_at = Some(Instant::now());
            self.status = format!("The engine froze while starting; trying again ({}/3)", self.crash.count);
            notify(Level::Warn, "The engine froze while starting. Trying again");
        } else {
            self.status = "The engine froze while starting 3 times in a row. Press Try again".into();
            notify_detail(
                Level::Error,
                "The engine will not start. Use Debug, Restart the engine to try again",
                Some(super::play::crash_detail(&log, &super::play::crash_reason(&log))),
            );
        }
    }

    pub(super) fn retry_without_opengl(&mut self, scene: Option<String>) -> bool {
        let Some(project) = self.project() else { return false };
        if !super::host::give_up_on_opengl(&super::host::asked_renderer(&project)) {
            return false;
        }
        self.crash.scene = scene;
        self.crash.retry_at = Some(Instant::now());
        self.status = "OpenGL did not start here; starting again with the Mobile renderer".into();
        notify(Level::Warn, "OpenGL did not start on this computer, so Kiln draws this game with the Mobile renderer");
        true
    }

    pub(super) fn pump_debug(&mut self) {
        if let Some(request) = super::graphics::PREVIEW_REQUEST.lock().ok().and_then(|mut r| r.take()) {
            self.call("graphics_preview", json!([request]), Rk::Quiet);
        }
        if let Some(program) = crate::ui::files::take_many("debug_built_game").and_then(|mut f| f.pop()) {
            match self.debug_built_game(&program) {
                Ok(()) => notify(Level::Info, "Started the built game with the debugger: breakpoints and the Debugger panel work on it"),
                Err(why) => notify(Level::Error, format!("{why:#}")),
            }
        }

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
                    let thread: i64 = m.data.get(3).map(|x| x.int()).unwrap_or(1);
                    self.paused = Some(Pause { error: m.data.get(1).map(|x| x.text()).unwrap_or_default(), thread, ..Default::default() });
                    if let Some(d) = &self.dbg {
                        d.set_thread(thread);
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
                    if self.xf.station == forge::Station::Anvil && is_breakpoint {
                        self.xf.station = forge::Station::Code;
                    }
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
                        p.raw.clear();
                        p.want_vars = m.data.first().map(|x| x.int()).unwrap_or(0) as usize;
                    }
                }
                "stack_frame_var" => {
                    if let Some(p) = &mut self.paused {
                        if m.data.len() >= 4 {
                            p.vars.push((m.data[0].text(), m.data[1].int(), m.data[3].show()));
                            p.raw.push(m.data[3].clone());
                        }
                    }
                }
                "scene:inspect_objects" | "scene:inspect_object" if self.paused.is_some() => {
                    if let Some(p) = &mut self.paused {
                        for (id, fields) in dbg::object_fields(&m.data) {
                            p.inside.insert(id, fields);
                        }
                    }
                }
                "servers:function_signature" => self.xf.x.prof.functions.take_name(&m.data),
                "servers:profile_frame" => {
                    self.xf.x.prof.functions.take_frame(&m.data);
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

    pub(super) fn handle(&mut self, k: Rk, v: Value) {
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
                    if let Some(project) = self.project() {
                        self.remember_scene_disk(&super::scene_ops::disk_path(&project, &path));
                    }
                    self.warn_missing_files(&path);
                    let fresh_scene: bool = self.scene.as_ref().map(|s| s.path.clone()).as_ref() != Some(&path);
                    if fresh_scene {
                        self.anim_for.clear();
                    }
                    self.xf.mode2d = false;
                    self.xf.force3d = false;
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
                    if fresh_scene {
                        self.call("frame_all", Value::Null, Rk::Quiet);
                    }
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
                        let mut file: PathBuf = project.join(script.trim_start_matches("res://"));
                        let source = file.with_extension("kn");
                        let generated =
                            source.is_file() && std::fs::read_to_string(&file).is_ok_and(|t| t.contains("# kiln-generated-from:"));
                        if generated {
                            file = source;
                        }
                        let open_text: Option<String> = self.open_files.iter().find(|f| f.path == file).map(|f| f.text.clone());
                        let disk_text: String = std::fs::read_to_string(&file).unwrap_or_default();
                        let csharp_like =
                            generated && crate::ember::detect(open_text.as_deref().unwrap_or(&disk_text)) == crate::ember::Style::Cs;
                        if csharp_like {
                            notify(
                                Level::Info,
                                format!(
                                    "Connected. Add a {method} method to {} to handle it",
                                    file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                                ),
                            );
                        } else if let Some(current) =
                            open_text.filter(|_| self.open_files.iter().any(|f| f.path == file && f.text != f.saved))
                        {
                            match wiring::with_method(&current, &method, v["args"].as_str().unwrap_or("")) {
                                Ok(Some(next)) => {
                                    let line = next.lines().count().saturating_sub(2);
                                    if let Some(f) = self.open_files.iter_mut().find(|f| f.path == file) {
                                        f.text = next;
                                        f.goto = Some((line, 1));
                                    }
                                    notify(Level::Success, format!("Added {method}() to the open script. Save it to keep it"));
                                }
                                Ok(None) => {}
                                Err(error) => notify(Level::Error, format!("{error:#}")),
                            }
                        } else if generated {
                            match wiring::with_method(&disk_text, &method, v["args"].as_str().unwrap_or("")) {
                                Ok(Some(next)) => {
                                    if let Some(i) = self.open_files.iter().position(|f| f.path == file) {
                                        let mut f = self.open_files.remove(i);
                                        f.text = next;
                                        self.save_open_file(&mut f);
                                        self.open_files.insert(i, f);
                                    } else if crate::util::files::save_file(&file, &next).is_ok() {
                                        let _ = self.compile_kn(&file, &next);
                                    }
                                    notify(Level::Success, format!("Added {method}() to the script"));
                                }
                                Ok(None) => {}
                                Err(error) => notify(Level::Error, format!("{error:#}")),
                            }
                        } else {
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
                                Err(error) => notify(Level::Error, format!("{error:#}")),
                            }
                        }
                        if !csharp_like {
                            self.run(Act::OpenFile(file.clone()));
                            if let Some(f) = self.open_files.iter_mut().find(|f| f.path == file) {
                                if let Some(line) = f.text.lines().position(|l| l.contains(&format!("{method}("))) {
                                    f.goto = Some((line, 1));
                                }
                            }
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
            Rk::Dropped => {
                if v["ok"] == Value::Bool(true) && v["same"] != Value::Bool(true) {
                    if let Some(path) = v["path"].as_str() {
                        self.select(path.to_string());
                    }
                    self.need_refresh = true;
                    notify(Level::Info, "Moved under the node it was dropped on (Ctrl+Z undoes)");
                } else if v["ok"] == Value::Bool(false) {
                    notify(Level::Warn, v["err"].as_str().unwrap_or("It cannot go there"));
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
                let mut l: Vec<String> =
                    v["classes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let mut own: Vec<String> =
                    self.db.user_classes.keys().filter(|c| self.db.chain(c).iter().any(|x| *x == b)).cloned().collect();
                own.sort();
                for c in own {
                    if !l.contains(&c) {
                        l.insert(0, c);
                    }
                }
                self.resclasses.insert(b, l);
            }
            Rk::Curve => curve_ed::store(&v),
            Rk::Gradient => gradient_ed::store(&v),
            Rk::Inline(key) => {
                if v["ok"] == Value::Bool(false) {
                    self.xf.x.inline.remove(&key);
                } else {
                    self.xf.x.inline.insert(key, parse_props(&v));
                }
            }
            Rk::Overrides(node) => {
                if v["ok"] == Value::Bool(true) {
                    self.xf.x.ops.overrides = Some((node, v.clone()));
                }
            }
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
            Rk::SceneGroups => {
                if v["ok"] == Value::Bool(true) {
                    self.groups["scene_groups"] = v["scene_groups"].clone();
                } else {
                    notify(Level::Warn, v["err"].as_str().unwrap_or("The groups could not be changed"));
                }
            }
            Rk::SavedExport => {
                if v["ok"] == Value::Bool(true) {
                    self.remember_current_scene();
                    self.forget_recovery();
                    if let (Some(project), Some(ctx)) = (self.project(), crate::ui::files::ctx()) {
                        self.xf.desk.start(&project, &ctx);
                    }
                }
            }
            Rk::SavedPlay(path) => {
                if v["ok"] == Value::Bool(true) {
                    self.xf.x.self_write_at = Instant::now();
                    self.remember_current_scene();
                    self.forget_recovery();
                    if let Some(s) = self.scene.as_mut() {
                        s.dirty = false;
                    }
                    self.play(path);
                }
            }
            Rk::Saved(then_play) => {
                if v["ok"] == Value::Bool(true) {
                    self.xf.x.self_write_at = Instant::now();
                    self.remember_current_scene();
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
                    self.xf.x.cam2_applied = Some(self.cam2);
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
            Rk::Cam2(cam) => self.xf.x.cam2_applied = Some(cam),
            Rk::Quiet => {}
        }
    }
}
