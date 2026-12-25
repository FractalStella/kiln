use super::*;

impl Engine {
    pub(super) fn play(&mut self, path: Option<String>) {
        if self.play_import.is_some() {
            return;
        }
        if !self.playing
            && self.host.as_ref().is_some_and(|h| h.is_ready())
            && self.scene.as_ref().is_some_and(|s| s.dirty && s.path.starts_with("res://"))
        {
            self.call("save", json!([]), Rk::SavedPlay(path));
            return;
        }
        if !self.save_code_then_play(&path) {
            self.play_saved(path);
        }
    }

    /// Plays once the scene and the scripts are on disk.
    pub(super) fn play_saved(&mut self, path: Option<String>) {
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
        if let Some(project) = self.project()
            && crate::project::class_cache::sync(&project)
        {
            self.xf.x.game.classes_changed = true;
        }
        if inproc() && (self.xf.x.game.host_used || self.xf.x.game.classes_changed) && self.host.is_some() {
            self.xf.x.game.classes_changed = false;
            self.pending_play = Some(path);
            self.xf.x.game.host_used = false;
            notify(Level::Info, "Starting a fresh engine so the game runs like a new launch…");
            self.crash = Crash::default();
            self.stop();
            return;
        }
        self.xf.x.game.host_used = true;
        let Some(p) = path.or_else(|| self.main_scene()) else {
            self.xf.x.main_prompt = true;
            return;
        };
        if !just_imported {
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
                    let c = crate::ui::files::ctx();
                    let started = std::time::SystemTime::now();
                    std::thread::spawn(move || {
                        let _working = crate::modules::working("Getting the game ready");
                        let imported = if import { host::import_project(&bin, &project, true) } else { Ok(()) };
                        let _ = tx.send(imported.map(|()| {
                            let mut errors = project_check::check_script_files(&bin, &project, &scripts);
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
        if self.xf.x.ep.prefs.clear_output_each_run {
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
    pub(super) fn show_output_on_play(&mut self) {
        // These stay useful while the game runs; anything else gives way to the output.
        let stays = [Bottom::Output, Bottom::Problems, Bottom::Debug, Bottom::Profiler, Bottom::Anim, Bottom::Git];
        if !stays.iter().any(|tool| self.tool_open(*tool)) {
            self.open_tool(Bottom::Output);
        }
    }

    pub(super) fn heat_tick(&mut self, ctx: &egui::Context) {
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

    pub(super) fn record_play_heat(&mut self, ctx: &egui::Context) {
        let Some(project) = self.project() else { return };
        self.xf.x.play_heat.open(&project);
        if !self.playing {
            self.xf.x.play_heat.stopped();
            return;
        }
        let Some(host) = self.game_host.as_mut().or(self.host.as_mut()) else { return };
        let probe: String = super::playheat::probe(&self.xf.x.play_heat.follow);
        self.xf.x.play_heat.tick(|| host.eval(&probe));
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    pub(super) fn live_assets(&mut self) {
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
            if p.extension().and_then(|e| e.to_str()).is_some_and(|e| super::watch::AS_WRITTEN.contains(&e)) {
                if let Some(g) = &mut self.game_host {
                    g.greload(&res);
                }
                continue;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let (b, r2) = (bin.clone(), root.clone());
            std::thread::spawn(move || {
                let _working = crate::modules::working("Updating the running game");
                let _ = tx.send(host::import_project(&b, &r2, true).is_ok());
            });
            self.xf.x.asset_jobs.push((rx, res));
        }
    }

    pub(super) fn pump(&mut self, ctx: &egui::Context) {
        self.hear_code();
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
        self.record_play_heat(ctx);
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
                        self.status = format!("{e:#}");
                        notify(Level::Error, self.status.clone());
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
                let full = h.log.lock().map(|l| l.clone()).unwrap_or_default();
                let mut tail = crash_reason(&known_messages::visible(full.clone(), show_known_messages));
                if !by_game && let Some(saved) = save_crash_log(&h.project, &full) {
                    tail = format!("{tail}\nThe full log is in {}", saved.display());
                }
                let was = self.scene.as_ref().map(|s| s.path.clone());
                let detail: String = crash_detail(&full, &tail);
                let script_broke: bool = host_script_failed(&full);
                let never_ready = self.host.as_ref().is_some_and(|h| !h.is_ready());
                self.stop();
                let fell_back = !by_game && never_ready && !script_broke && self.retry_without_opengl(was.clone());
                if by_game {
                    self.crash.scene = was.clone();
                    self.crash.retry_at = Some(Instant::now());
                    self.status = "The game quit; restarting the engine…".into();
                    notify(Level::Info, "The game quit. Restarting the engine for the next run");
                } else if !fell_back {
                    self.crash.count += 1;
                }
                if by_game || fell_back {
                } else if self.crash.count <= 3 {
                    // A start that failed in Kiln's own script is not the graphics card's fault: do not change the renderer for it.
                    if self.crash.count >= 2
                        && !script_broke
                        && let Some(project) = self.proj.clone()
                        && let Some(with) = super::host::try_simpler_graphics(&super::host::asked_renderer(&project))
                    {
                        notify(
                            Level::Warn,
                            format!("The engine stopped twice, so Kiln now draws with {with}. Your project's settings are unchanged"),
                        );
                    }
                    self.crash.scene = was;
                    self.crash.retry_at = Some(Instant::now() + backoff(self.crash.count));
                    self.status = format!("The engine stopped; restarting ({}/3). {tail}", self.crash.count);
                    notify_detail(Level::Warn, format!("The engine stopped; restarting it. {tail}"), Some(detail));
                } else {
                    self.status = format!("The engine stopped {} times in a row, so it stays off. {tail}", self.crash.count);
                    notify_detail(Level::Error, format!("The engine keeps stopping. Press Start to try again. {tail}"), Some(detail));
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
            self.show_stop(&f, l);
        }
        self.tell_code(ctx);
    }
}

pub(super) fn crash_reason(lines: &[String]) -> String {
    let noise = |l: &str| {
        let t = l.trim();
        t.is_empty() || t.starts_with("===") || t.starts_with('[') || t.contains("BACKTRACE") || t.contains("no debug info")
    };
    let telling = ["CrashHandlerException", "Program crashed", "handle_crash", "ERROR:", "FATAL", "error:"];
    let start = lines.iter().rposition(|l| l.contains("CrashHandlerException") || l.contains("Program crashed"));
    let before = start.map_or(lines, |at| &lines[..=at]);
    let found = before
        .iter()
        .rev()
        .take(40)
        .find(|l| l.contains("ERROR:") || l.contains("FATAL"))
        .or_else(|| lines.iter().rev().find(|l| telling.iter().any(|w| l.contains(w))))
        .or_else(|| lines.iter().rev().find(|l| !noise(l)));
    found.map_or_else(|| "It gave no reason.".to_string(), |l| l.trim().chars().take(300).collect())
}

// Lines of the engine's log kept with the message (the whole log is in the saved file).
const DETAIL_LINES: usize = 300;

// What the Messages page shows for an engine that stopped: why, and the end of its log.
pub(super) fn crash_detail(full: &[String], tail: &str) -> String {
    let from = full.len().saturating_sub(DETAIL_LINES);
    format!("{tail}\n\n{}", full[from..].join("\n"))
}

// Kiln's host script did not load (a parse error): a problem with the engine files, not with drawing.
pub(super) fn host_script_failed(full: &[String]) -> bool {
    full.iter().any(|l| {
        l.contains("Failed to load script")
            && HOST_FILES.iter().any(|(name, _)| ['/', '\\'].iter().any(|s| l.contains(&format!("{s}{name}\""))))
    })
}

fn save_crash_log(project: &Path, lines: &[String]) -> Option<PathBuf> {
    let folder = project.join(".kiln");
    std::fs::create_dir_all(&folder).ok()?;
    let file = folder.join("engine-crash.log");
    std::fs::write(&file, lines.join("\n")).ok()?;
    Some(file)
}
