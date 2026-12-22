use super::*;

impl Shell {
    pub(super) fn example_ids(&self) -> Vec<&'static str> {
        suite::MODULES.iter().filter(|m| !m.ext.is_empty() && suite::built(m.id)).map(|m| m.id).collect()
    }

    pub(super) fn open_example(&mut self) {
        let Some(m) = self.module else { return };
        self.poll_autosave(true);
        self.reset_scope();
        self.forget_last_file(m.id);
        let i = self.cur;
        let mut cx = cx!(self, 0.0);
        self.tabs[i].example(&mut cx);
        self.project_path = None;
        self.mark_clean_soon();
        notify(Level::Info, "This is an example: change anything you like, and save it only if you want to keep it");
    }

    pub(super) fn switching_screen(&mut self, ctx: &egui::Context) {
        let Some((to, shown)) = self.switching.clone() else { return };
        let name = to.as_ref().and_then(|f| self.ws.projects.iter().find(|p| &p.folder == f)).map(|p| p.about.name.clone());
        let title = name.map_or_else(|| "Leaving the project…".to_string(), |n| format!("Opening {n}…"));
        egui::Area::new(egui::Id::unique("kiln_switching")).order(egui::Order::Foreground).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.allocate_rect(screen, egui::Sense::click_and_drag());
            ui.painter().rect_filled(screen, 0.0, theme::BACKGROUND);
            crate::loader::paint(ui, screen, &title, "Putting its tools back where you left them");
        });
        if shown < 2 {
            self.switching = Some((to, shown + 1));
            ctx.request_repaint();
        } else {
            self.switching = None;
            self.switch_project(to, ctx);
        }
    }

    pub(super) fn reset_scope(&mut self) {
        let scope = self.scope();
        self.reset_tabs(&scope);
    }

    pub(super) fn reset_tabs(&mut self, scope: &[usize]) {
        let replaced: Vec<&'static str> = self
            .links
            .keys()
            .copied()
            .filter(|id| suite::module(id).is_some_and(|m| self.tabs_of(m).iter().any(|i| scope.contains(i))))
            .collect();
        for id in replaced {
            self.links.remove(id);
        }
        self.sundo.retain(|i, _| !scope.contains(i));
        for &i in scope {
            let mut cx = cx!(self, 0.0);
            if !self.tabs[i].reset(&mut cx) {
                self.tabs[i] = self.fresh_tab(i);
            }
        }
        self.shared.sync_events();
    }

    pub(super) fn recover_all(&mut self, p: &Path, ctx: &egui::Context) -> bool {
        let all = match project::load_doc(p) {
            Ok(a) => a,
            Err(e) => {
                notify(Level::Error, format!("Could not read the autosave: {e}"));
                return false;
            }
        };
        if let Some(folder) = self.autosaved_in(&all).filter(|folder| *folder != self.ws.current) {
            self.enter_project(folder, ctx);
            self.save_workspace();
        }
        self.keep_removed_parts(p, &all);
        let back = self.module;
        self.switch_to(None);
        let owners: Vec<&'static Module> = suite::MODULES
            .iter()
            .filter(|m| suite::built(m.id) && m.tabs.iter().any(|t| all.keys().any(|k| k.starts_with(&format!("{t}/")))))
            .collect();
        self.shared.reset();
        crate::sfx::bank().reset();
        crate::sfx::bank().load_entries(&all);
        self.load_shared(&all, true);
        for m in &owners {
            self.ensure_built(m);
            let idx = self.tabs_of(m);
            self.reset_tabs(&idx);
            self.load_tabs(&idx, &all);
            if !suite::is_instance(m.id) && !self.prefs.wall.iter().chain(&self.prefs.off_wall).any(|w| w == m.id) {
                self.prefs.wall.push(m.id.to_string());
            }
            if !self.open.iter().any(|o| o.id == m.id) {
                self.open.push(m);
            }
            self.docs.insert(
                m.id,
                ModDoc {
                    path: None,
                    baseline: Some(0),
                    baseline_frame: u64::MAX,
                    cur: idx.first().copied().unwrap_or(0),
                    touched: true,
                    unsaved: true,
                },
            );
        }
        self.switch_to(None);
        self.recover_copies(&all);
        self.switch_to(back);
        true
    }

    pub(super) fn drop_file(&mut self, p: PathBuf, ctx: &egui::Context) {
        if suite::is_project(&p) {
            return self.open_file(p, ctx);
        }
        if self.module.is_some() {
            let i = self.cur;
            if self.tabs[i].catches_drop(&p) {
                return;
            }
            let taken = {
                let mut cx = cx!(self, 0.0);
                self.tabs[i].open(&p, OpenAs::Here, &mut cx)
            };
            if taken {
                return;
            }
            for k in self.scope() {
                if k == i {
                    continue;
                }
                let mut cx = cx!(self, 0.0);
                if self.tabs[k].open(&p, OpenAs::Other, &mut cx) {
                    self.cur = k;
                    return;
                }
            }
        }
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        let here = self.module.map(|m| m.id);
        if suite::opening(&ext).iter().any(|m| Some(m.id) != here) {
            self.drop_choice = Some(p);
        } else {
            self.open_file(p, ctx);
        }
    }

    pub(super) fn drop_popped(&mut self, m: &'static Module, p: PathBuf) {
        let i = self.cur;
        if self.tabs[i].catches_drop(&p) {
            return;
        }
        if {
            let mut cx = cx!(self, 0.0);
            self.tabs[i].open(&p, OpenAs::Here, &mut cx)
        } {
            return;
        }
        for k in self.scope() {
            if k == i {
                continue;
            }
            let mut cx = cx!(self, 0.0);
            if self.tabs[k].open(&p, OpenAs::Other, &mut cx) {
                self.cur = k;
                return;
            }
        }
        notify(Level::Warn, format!("{} can't use that file. Drop it on the main window to pick another module", m.title));
    }

    pub(super) fn drop_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.drop_choice.clone() else { return };
        let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        let (mut picked, mut close) = (None, false);
        let m = egui::Modal::new(egui::Id::unique("drop_choice")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading("Open it where?");
            ui.add(
                egui::Label::new(
                    egui::RichText::new(path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()))
                        .color(theme::TEXT_SECONDARY),
                )
                .truncate(),
            );
            ui.add_space(8.0);
            for module in suite::opening(&ext) {
                if Some(module.id) == self.module.map(|m| m.id) {
                    continue;
                }
                if ui
                    .add(
                        crate::theme::kit::Button::new(format!("{}  ·  {}", module.title, module.tagline))
                            .min_size(egui::vec2(ui.available_width(), 30.0)),
                    )
                    .clicked()
                {
                    picked = Some(module);
                }
            }
            ui.add_space(6.0);
            if crate::theme::btn(ui, "Cancel").clicked() {
                close = true;
            }
        });
        if let Some(module) = picked {
            self.drop_choice = None;
            self.switch_to(Some(module));
            self.ensure_built(module);
            for i in self.tabs_of(module) {
                let mut cx = cx!(self, 0.0);
                if self.tabs[i].open(&path, OpenAs::Here, &mut cx) {
                    self.cur = i;
                    return;
                }
            }
            notify(Level::Warn, format!("{} could not open that file", module.title));
        } else if close || m.should_close() {
            self.drop_choice = None;
        }
    }

    pub(super) fn told_removed_type(p: &Path) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        let Some((_, _, module)) = suite::REMOVED_TYPES.iter().find(|t| t.0.eq_ignore_ascii_case(ext)) else { return false };
        let name = p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        notify(Level::Warn, format!("Kiln no longer has {module}, so it can't open {name}. The file is unchanged"));
        true
    }

    pub fn open_path(&mut self, p: PathBuf) {
        if Self::told_removed_type(&p) {
            return;
        }
        if let Some(m) = self.module {
            self.links.remove(m.id);
        }
        if self.module.is_some() {
            {
                let i = self.cur;
                let mut cx = cx!(self, 0.0);
                if self.tabs[i].open(&p, OpenAs::Here, &mut cx) {
                    return;
                }
            }
            let order: Vec<usize> = self.scope().into_iter().filter(|i| *i != self.cur).collect();
            for i in order {
                let mut cx = cx!(self, 0.0);
                if self.tabs[i].open(&p, OpenAs::Other, &mut cx) {
                    self.cur = i;
                    return;
                }
            }
        }
        let mut order: Vec<&'static Module> = self.prefs.wall.iter().filter_map(|w| suite::module(w)).collect();
        for m in suite::MODULES.iter().filter(|m| suite::built(m.id)) {
            if !order.iter().any(|o| o.id == m.id) {
                order.push(m);
            }
        }
        for m in order {
            if Some(m.id) == self.module.map(|x| x.id) {
                continue;
            }
            let built = self.tabs_of(m).iter().all(|i| !self.tabs[*i].placeholder());
            if !built {
                self.ensure_built(m);
            }
            for i in self.tabs_of(m) {
                let mut cx = cx!(self, 0.0);
                if self.tabs[i].open(&p, OpenAs::Other, &mut cx) {
                    self.switch_to(Some(m));
                    self.cur = i;
                    return;
                }
            }
        }
        notify(
            Level::Warn,
            format!("No workspace can open {}", p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string())),
        );
    }

    pub(super) fn dialog_dir(&self) -> Option<PathBuf> {
        let inside = self.ws.active().map(|p| p.folder.clone());
        if let Some(beside) =
            self.project_path.as_ref().and_then(|p| p.parent()).filter(|d| d.is_dir() && inside.as_ref().is_none_or(|f| d.starts_with(f)))
        {
            return Some(beside.to_path_buf());
        }
        let dir = self.ws.save_dir(self.module.map_or("Files", |m| m.title));
        if self.data_dir.is_some() {
            let _ = std::fs::create_dir_all(&dir);
        }
        dir.is_dir().then_some(dir)
    }

    pub(super) fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.dlg.is_some() {
            return;
        }
        let start = self.dialog_dir();
        let rx = crate::modules::dialog_thread(ctx, move || {
            let all = [
                crate::suite::ext(),
                "kiln",
                "md",
                "csv",
                "clip",
                "psd",
                "psb",
                "png",
                "jpg",
                "jpeg",
                "webp",
                "gif",
                "bmp",
                "tga",
                "tif",
                "tiff",
                "ico",
                "pnm",
                "ppm",
                "pgm",
                "glb",
                "gltf",
                "vrm",
                "fbx",
                "json",
                "kdlg",
                "gdshader",
                "mid",
                "midi",
                "sf2",
                "wav",
                "ogg",
                "mp3",
                "flac",
            ];
            let ext = crate::suite::ext();
            let mut mine = vec![ext];
            if ext == "kmodel" {
                mine.push("kanim");
            }
            if ext != "kiln" {
                mine.push("kiln");
            }
            let mut d = crate::ui::files::Dialog::new()
                .add_filter(format!("{} file", crate::suite::window_title()), &mine)
                .add_filter("All supported", &all)
                .add_filter("Layered images (.clip .psd .psb)", &["clip", "psd", "psb"])
                .add_filter("Images", &crate::imgfmt::EXTS)
                .add_filter("3D models and rigs (.glb .gltf .vrm .fbx)", &["glb", "gltf", "vrm", "fbx"])
                .add_filter("Audio, MIDI, SoundFonts, songs (.kmus.json)", &["wav", "ogg", "mp3", "flac", "mid", "midi", "sf2", "json"])
                .add_filter("Dialogue (.kdlg)", &["kdlg", "json"])
                .add_filter("Godot shaders", &["gdshader"]);
            if let Some(dir) = start {
                d = d.set_directory(dir);
            }
            d.pick_file()
        });
        self.dlg = Some((Dlg::Open, rx));
    }

    pub(super) fn begin_save_dialog(&mut self, ctx: &egui::Context, after: Option<Act>) {
        if self.dlg.is_some() {
            return;
        }
        let start = self.dialog_dir();
        let name = match self.project_path.as_ref().and_then(|p| p.file_name()) {
            Some(n) => n.to_string_lossy().to_string(),
            None => format!("{}.{}", self.suggested_name(), crate::suite::ext()),
        };
        let start = if self.project_path.is_none() {
            self.module.and_then(|m| self.source_dir(m.id)).filter(|d| d.is_dir()).or(start)
        } else {
            start
        };
        let rx = crate::modules::dialog_thread(ctx, move || {
            let mut d = crate::ui::files::Dialog::new()
                .add_filter(format!("{} file", crate::suite::window_title()), &[crate::suite::ext()])
                .set_file_name(name);
            if let Some(dir) = start {
                d = d.set_directory(dir);
            }
            d.save_file()
        });
        self.dlg = Some((Dlg::SaveAs(after, self.module), rx));
    }

    pub(super) fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some((_, rx)) = &self.dlg else { return };
        let res = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                return;
            }
            Err(_) => None,
        };
        let Some((kind, _)) = self.dlg.take() else { return };
        let Some(p) = res else {
            // Save As was cancelled while closing for an update: a later ordinary quit must not restart Kiln.
            if matches!(kind, Dlg::SaveAs(Some(Act::Close), _)) {
                crate::update::cancel_relaunch();
            }
            return;
        };
        match kind {
            Dlg::Open => self.open_file(p, ctx),
            Dlg::SaveAs(after, target) => {
                let p = if crate::suite::is_project(&p) { p } else { p.with_extension(crate::suite::ext()) };
                let ok = match target {
                    Some(m) => self.with_module(m, |s| s.save_to(p)),
                    None => self.save_to(p),
                };
                if ok {
                    match after {
                        Some(a @ (Act::Close | Act::Recover(_) | Act::Project(_))) => self.request(a, ctx),
                        Some(a) => self.perform(a, ctx),
                        None => {}
                    }
                }
            }
        }
    }

    pub(super) fn save_project(&mut self, ctx: &egui::Context, as_new: bool) -> bool {
        match (&self.project_path, as_new) {
            (Some(p), false) => {
                let p = p.clone();
                self.save_to(p)
            }
            (None, false) => match self.save_into_project() {
                Some(done) => done,
                None => {
                    self.begin_save_dialog(ctx, None);
                    false
                }
            },
            _ => {
                self.begin_save_dialog(ctx, None);
                false
            }
        }
    }

    /// File > Save as single file: saves, then writes a self-contained copy where the person picks.
    pub(super) fn save_single_copy(&mut self, ctx: &egui::Context) {
        let Some(from) = self.project_path.clone() else { return };
        if !self.save_project(ctx, false) {
            return;
        }
        let name = from.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        crate::ui::files::save(
            move || crate::ui::files::Dialog::new().outside_projects().set_title("Save as single file").set_file_name(name),
            move |to| {
                crate::project::pack::export_single(&from, to)?;
                Ok(format!("Saved a single-file copy at {}", to.display()))
            },
        );
    }

    /// Writes a copy of the file at `path` into the project's private `.kiln/overwritten` folder and says where.
    fn set_aside(&self, path: &Path, write: impl FnOnce(&Path) -> anyhow::Result<()>) -> anyhow::Result<PathBuf> {
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let folder = self
            .ws
            .current
            .clone()
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default())
            .join(".kiln")
            .join("overwritten");
        let kept = folder.join(format!("{stamp}-{name}"));
        if let Some(private) = folder.parent() {
            let _ = std::fs::create_dir_all(private);
            if !private.join(".gitignore").exists() {
                let _ = std::fs::write(private.join(".gitignore"), "*\n");
            }
        }
        std::fs::create_dir_all(&folder)?;
        write(&kept)?;
        Ok(kept)
    }

    // The next save writes only what Kiln can load, so a removed module's part is kept in a copy of the whole file.
    pub(super) fn keep_removed_parts(&self, path: &Path, all: &HashMap<String, Vec<u8>>) {
        let gone: Vec<&str> =
            suite::REMOVED_TYPES.iter().filter(|t| all.keys().any(|k| k.split('/').any(|part| part == t.1))).map(|t| t.2).collect();
        if gone.is_empty() {
            return;
        }
        let gone = gone.join(", ");
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match self.set_aside(path, |kept| project::pack::export_single(path, kept)) {
            Ok(kept) => notify(
                Level::Warn,
                format!("{name} holds {gone} work, which Kiln no longer has. A copy of the whole file is kept in {}", kept.display()),
            ),
            Err(e) => notify(
                Level::Error,
                format!("{name} holds {gone} work, which saving would lose, and it could not be copied ({e}). Copy the file first"),
            ),
        }
    }

    pub(super) fn save_to(&mut self, path: PathBuf) -> bool {
        let t = Instant::now();
        let (mut entries, texs) = self.collect_entries();
        entries.extend(encode_shared(texs));
        if !self.unsavable.is_empty() {
            notify(
                Level::Error,
                format!("Not saved: {} hit an internal error. The file on disk was left as it was", self.unsavable.join(", ")),
            );
            return false;
        }
        if let (Some(known), Some(now)) = (self.live_seen.get(&path).copied(), file_time(&path))
            && known != now
        {
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            match self.set_aside(&path, |kept| Ok(std::fs::copy(&path, kept).map(|_| ())?)) {
                Ok(kept) => notify(
                    Level::Warn,
                    format!(
                        "{name} was changed outside Kiln (a pull, or another program) since you opened it. Your version is saved; the other one is kept in {}",
                        kept.display()
                    ),
                ),
                Err(e) => {
                    notify(
                        Level::Error,
                        format!("Not saved: {name} changed outside Kiln and a copy of that version could not be made ({e})"),
                    );
                    return false;
                }
            }
        }
        project::keep_backup(&path);
        match project::save_doc(&path, &entries) {
            Ok(_) => {
                if let Some(t) = file_time(&path) {
                    self.live_seen.insert(path.clone(), t);
                }
                self.live_told.remove(&path);
                if let Some(root) = self.ws.current.clone() {
                    let _ = crate::auto_export::forget_missing(&root);
                }
                self.export_after_save(&path);
                if !self.quiet_save {
                    notify(
                        Level::Success,
                        format!(
                            "Saved {} ({:.0} ms)",
                            path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()),
                            t.elapsed().as_secs_f64() * 1000.0
                        ),
                    );
                }
                if let Some(m) = self.module {
                    self.remember_file(m.id, &path);
                }
                self.project_path = Some(path);
                crate::modules::set_project_path(self.project_path.clone());
                self.mark_clean_soon();
                self.thumb_at = self.frame + 2;
                self.poll_autosave(true);
                if self.dirty_modules().is_empty() {
                    self.remove_own_autosave();
                }
                for i in self.scope() {
                    let mut cx = cx!(self, 0.0);
                    let tab = &mut self.tabs[i];
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.after_save(&mut cx))).is_err() {
                        notify(
                            Level::Error,
                            format!("{}: post-save step failed (internal error) - the project itself was saved", tab_title(tab.id())),
                        );
                    }
                }
                true
            }
            Err(e) => {
                notify(Level::Error, format!("Save failed: {e}"));
                false
            }
        }
    }

    pub(super) fn open_project(&mut self, p: &Path, reset: bool) -> bool {
        let t = Instant::now();
        let _ = project::take_damage();
        let (mut all, version) = match project::pack::load(p) {
            Ok(l) => (l.entries, l.version),
            Err(e) => {
                notify(Level::Error, format!("Could not open {}: {e}", p.display()));
                return false;
            }
        };
        for (k, b) in &all {
            if k.ends_with(".json") && serde_json::from_slice::<serde::de::IgnoredAny>(b).is_err() {
                project::note_damage(k.clone());
            }
        }
        if let Some(v) = version {
            if crate::update::newer(&v, crate::update::VERSION) {
                notify(
                    Level::Warn,
                    format!(
                        "{} was saved by Kiln {v}, this is {}. Update Kiln: nodes of it may not load",
                        p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()),
                        crate::update::VERSION
                    ),
                );
            }
        }
        self.keep_removed_parts(p, &all);
        let scope = self.scope();
        if reset {
            self.reset_tabs(&scope);
        }
        if crate::sfx::bank().rev == 0 && all.contains_key("sounds.json") {
            crate::sfx::bank().load_entries(&all);
        }
        let alone = self.alone();
        let replace = reset && alone && renumber::textures_clash(&self.shared, &all);
        if !replace {
            renumber::renumber(&self.shared, &mut all);
        }
        self.load_shared(&all, replace);
        self.load_tabs(&scope, &all);
        if let Some(t) = suite::tab_for(p)
            && let Some(&i) = scope.iter().find(|&&i| self.tabs[i].id() == t)
        {
            self.cur = i;
        }
        if !self.quiet_save {
            notify(
                Level::Info,
                format!(
                    "Opened {} ({:.0} ms)",
                    p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()),
                    t.elapsed().as_secs_f64() * 1000.0
                ),
            );
        }
        let damage = project::take_damage();
        if !damage.is_empty() {
            // What was lost, one line each, under the short notice.
            crate::modules::notify_detail(
                Level::Error,
                format!(
                    "{} is damaged: some of it could not be read. To keep the original safe, Save will ask for a new file name",
                    p.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()),
                ),
                Some(damage.join("\n")),
            );
            self.project_path = None;
            if let Some(m) = self.module {
                self.remember_file(m.id, p);
            }
            return true;
        }
        if let Some(t) = file_time(p) {
            self.live_seen.insert(p.to_path_buf(), t);
        }
        self.project_path = Some(p.to_path_buf());
        if let Some(m) = self.module {
            self.remember_file(m.id, p);
        }
        self.mark_clean_soon();
        self.thumb_at = self.frame + 24;
        true
    }

    pub(super) fn load_shared(&mut self, all: &HashMap<String, Vec<u8>>, replace: bool) {
        let Some(m) = all.get("shared.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) else { return };
        if replace {
            self.shared.reset();
        }
        self.shared.next_id = self.shared.next_id.max(m["next_id"].as_u64().unwrap_or(0) as u32);
        for t in m["textures"].as_array().cloned().unwrap_or_default() {
            let id = t["id"].as_u64().unwrap_or(0) as u32;
            if self.shared.textures.iter().any(|x| x.id == id) {
                continue;
            }
            match all.get(&format!("shared/{id}.png")).and_then(|b| crate::imgfmt::decode_rgba(b)) {
                Some((w, h, px)) => self.shared.textures.push(SharedTex {
                    id,
                    name: t["name"].as_str().unwrap_or("tex").into(),
                    w,
                    h,
                    rgba: Arc::new(px),
                    rev: 1,
                    tags: serde_json::from_value(t["tags"].clone()).unwrap_or_default(),
                }),
                None => project::note_damage(format!("shared/{id}.png")),
            }
        }
        self.shared.next_id = self.shared.next_id.max(self.shared.textures.iter().map(|t| t.id).max().unwrap_or(0));
        self.shared.load_file_entries(all);
        self.shared.sync_events();
    }

    pub(super) fn load_tabs(&mut self, scope: &[usize], all: &HashMap<String, Vec<u8>>) {
        self.sundo.retain(|i, _| !scope.contains(i));
        for &i in scope {
            let id = self.tabs[i].id();
            let prefix = format!("{id}/");
            let mut mine: HashMap<String, Vec<u8>> =
                all.iter().filter_map(|(k, v)| k.strip_prefix(&prefix).map(|r| (r.to_string(), v.clone()))).collect();
            if mine.is_empty() && matches!(id, "model" | "level") {
                mine = all.iter().filter_map(|(k, v)| k.strip_prefix("build/").map(|r| (r.to_string(), v.clone()))).collect();
            }
            if id == "model" && !mine.is_empty() && !mine.contains_key("animate.json") {
                if let Some(old) = all.get("animate/state.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) {
                    let mut state = old;
                    state["open"] = serde_json::Value::Bool(true);
                    if let Ok(bytes) = serde_json::to_vec(&state) {
                        mine.insert("animate.json".into(), bytes);
                    }
                }
            }
            if !mine.is_empty() {
                let mut cx = cx!(self, 0.0);
                let tab = &mut self.tabs[i];
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.load_entries(&mine, &mut cx))).is_err() {
                    notify(Level::Error, format!("{id}: this part of the file is damaged and could not be loaded"));
                    self.tabs[i] = self.fresh_tab(i);
                }
            }
        }
        self.shared.sync_events();
    }
}
