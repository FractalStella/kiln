use super::*;

/// Edits are announced by the host (`KILN CHANGED`), so these polls only catch what changes without an edit, such
/// as a running tool script.
pub(super) const SAFETY_POLL: Duration = Duration::from_secs(3);

impl Engine {
    pub(super) fn send_cams(&mut self) {
        self.xf.x.cam_sent = Some(Instant::now());
        let (c2, c3) = (self.cam2, self.cam3);
        self.call("cam2", json!([c2[0], c2[1], c2[2]]), Rk::Cam2(c2));
        if self.scene.as_ref().is_some_and(|s| s.is3d) {
            self.call("cam3", json!([c3[0], c3[1], c3[2], c3[3], c3[4], c3[5]]), Rk::Quiet);
        }
    }

    pub(super) fn housekeeping(&mut self, ctx: &egui::Context) {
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
        if self.need_refresh && self.scene.is_some() {
            self.need_refresh = false;
            let sel = self.sel.clone();
            self.call("tree", Value::Null, Rk::Tree);
            if !sel.is_empty() {
                self.props_for = (sel.clone(), self.sub.clone());
                self.xf.x.props_read_at = Instant::now();
                self.read_inline_rows();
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
        let panel_for: Option<(Bottom, String)> = Some((self.bottom, self.sel.clone()));
        if matches!(self.bottom, Bottom::Tiles | Bottom::Frames | Bottom::Audio)
            && self.scene.is_some()
            && !self.playing
            && (self.take_edits(1) || self.xf.x.panel_for != panel_for || self.xf.poll_at.is_none_or(|t| t.elapsed() > SAFETY_POLL))
        {
            self.xf.x.panel_for = panel_for;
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
            && (self.xf.nav.is_busy() || self.take_edits(0) || self.xf.x.info_for != self.sel || self.xf.info_at.elapsed() > SAFETY_POLL)
        {
            self.xf.x.info_for = self.sel.clone();
            self.xf.info_at = Instant::now();
            self.info_inflight = true;
            let s = self.sel.clone();
            self.call("info", json!([s]), Rk::Info);
        }
        // QA-0112: any host edit (a move in the view, undo, a tool) can change the selected node's values, so the
        // inspector re-reads them instead of waiting for the node to be picked again.
        if !self.playing
            && !self.need_refresh
            && !self.sel.is_empty()
            && self.scene.is_some()
            && self.xf.x.props_read_at.elapsed() > Duration::from_millis(150)
            && self.take_edits(3)
        {
            self.xf.x.props_read_at = Instant::now();
            self.props_for = (self.sel.clone(), self.sub.clone());
            let (sel, sub) = self.props_for.clone();
            self.call("props", json!([sel.clone(), sub.clone()]), Rk::Props(sel, sub));
            self.read_inline_rows();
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

    pub(super) fn run(&mut self, a: Act) {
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
            Act::OpenScene(p) => {
                if self.xf.station == forge::Station::Code {
                    self.xf.station = forge::Station::Stage;
                }
                self.open_scene(p)
            }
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
                        Err(error) => notify(Level::Error, format!("{error:#}")),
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
            Act::ProjectPage(sub) => self.open_hub_page(hub::HTab::Project, Some(sub)),
            Act::Packages => self.open_hub_page(hub::HTab::Kits, None),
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
            Act::EditAssetIn(p, tab) => {
                self.open_asset_in(p, Some(tab));
            }
            Act::ThemeOpen(res) => self.open_theme_editor(res),
            Act::FindReplace => {
                self.xf.x.find_replace.open = true;
            }
            Act::ImportOpen(res) => self.open_import_editor(res),
            Act::MeshLibrary(scene) => {
                let out: String = format!("{}.meshlib", scene.trim_end_matches(".tscn").trim_end_matches(".scn"));
                self.call("export_meshlib", json!([out, scene]), Rk::Toast);
            }
            Act::OpenFile(p) if file_kinds::module_of(&p).is_some() => {
                crate::modules::request_open_file(&p);
            }
            Act::OpenFile(p)
                if p.extension().is_some_and(|e| e == "gd")
                    && p.with_extension("kn").is_file()
                    && std::fs::read_to_string(&p).is_ok_and(|t| {
                        t.trim_end().ends_with(&format!(
                            "# kiln-generated-from: {}",
                            p.with_extension("kn").file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                        ))
                    }) =>
            {
                if let Some(i) = self.open_files.iter().position(|f| f.path == p) {
                    self.center = i + 1;
                } else if let Ok(t) = std::fs::read_to_string(&p) {
                    let mut f = self.new_open_file(p, t);
                    f.read_only = true;
                    self.open_files.push(f);
                    self.center = self.open_files.len();
                }
                if self.xf.station != forge::Station::Code {
                    self.xf.station = forge::Station::Code;
                }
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
            Act::SetInline(slot, name, text) => {
                let mut deeper = self.sub.clone();
                deeper.push(slot.clone());
                let key = self.inline_key(&slot);
                if let Some(value) = self.xf.x.inline.get_mut(&key).and_then(|rows| rows.iter_mut().find(|row| row.n == name)) {
                    value.s = text.clone();
                }
                self.call("set", json!([self.sel.clone(), deeper, name, text]), Rk::Mut);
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
                    let c = crate::ui::files::ctx();
                    std::thread::spawn(move || {
                        let _working = crate::modules::working("Importing assets");
                        let r = host::import_project(&bin, &p, true);
                        notify(
                            if r.is_ok() { Level::Success } else { Level::Error },
                            match r {
                                Ok(_) => "Imported".to_string(),
                                Err(e) => format!("{e:#}"),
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

impl Engine {
    /// Reads every open resource row of the selection again. QA-0129: the rows keep their old values on screen
    /// meanwhile, instead of flashing "Loading…".
    fn read_inline_rows(&mut self) {
        let sel = self.sel.clone();
        let mine = format!("{}|{}|", sel, self.sub.join("/"));
        self.xf.x.inline.retain(|key, _| key.starts_with(&mine));
        let open: Vec<String> = self.xf.x.inline.keys().cloned().collect();
        for key in open {
            let mut deeper = self.sub.clone();
            deeper.push(key[mine.len()..].to_string());
            self.call("props", json!([sel.clone(), deeper]), Rk::Inline(key));
        }
    }

    /// True once per new batch of host edits for poll `which` (0 info, 1 bottom panel, 2 history, 3 inspector).
    pub(super) fn take_edits(&mut self, which: usize) -> bool {
        let edits: u64 = self.host.as_ref().map_or(0, |host| host.edits());
        let fresh: bool = edits != self.xf.x.edits_seen[which];
        self.xf.x.edits_seen[which] = edits;
        fresh
    }
}

impl Engine {
    /// Opens a page of the game's settings hub (Project › Game settings…, Project › Packages…).
    fn open_hub_page(&mut self, tab: hub::HTab, sub: Option<projset::Sub>) {
        if self.hub.is_none() {
            self.open_hub();
        }
        if let Some(h) = self.hub.as_mut() {
            h.tab = tab;
            if let Some(sub) = sub {
                h.ps.sub = sub;
            }
        }
        self.apply_workspace(docking::WORKSPACE_PROJECT);
    }
}
