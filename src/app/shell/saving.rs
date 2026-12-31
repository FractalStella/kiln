use super::*;

/// Whether an autosave's entry is a part of `tab`, in a module or in another window of one (`copy/<window>/`).
pub(super) fn holds(entry: &str, tab: &str) -> bool {
    let own = entry.strip_prefix("copy/").and_then(|rest| rest.split_once('/')).map_or(entry, |(_, own)| own);
    own.split_once('/').is_some_and(|(id, _)| id == tab)
}

/// Slow entries of a tab, and what goes before their names.
pub(super) type Later = (String, crate::modules::LaterEntries);

/// Makes the slow entries. For the autosave's thread.
pub(super) fn made_later(later: Vec<Later>) -> impl Iterator<Item = (String, Vec<u8>)> {
    later.into_iter().flat_map(|(before, make)| make().into_iter().map(move |(name, bytes)| (format!("{before}{name}"), bytes)))
}

/// A document on its way to its file.
pub(super) struct FileToSave {
    pub(super) path: PathBuf,
    /// When the file was written, as far as Kiln knows.
    pub(super) known: Option<std::time::SystemTime>,
    /// Where a version that someone else wrote is kept.
    pub(super) root: PathBuf,
    pub(super) entries: Vec<(String, Vec<u8>)>,
    pub(super) textures: PendingPng,
    pub(super) later: Vec<Later>,
}

pub(super) struct SavedFile {
    pub(super) path: PathBuf,
    pub(super) at: Option<std::time::SystemTime>,
}

impl FileToSave {
    /// Packs and writes it, on any thread. The error is a message for the person.
    pub(super) fn write(self) -> Result<SavedFile, String> {
        let FileToSave { path, known, root, mut entries, textures, later } = self;
        entries.extend(encode_shared(textures));
        entries.extend(made_later(later));
        if let (Some(known), Some(now)) = (known, crate::util::files::written_at(&path))
            && known != now
        {
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let kept = project::keep_copy(&root, &path)
                .map_err(|e| format!("Not saved: {name} changed outside Kiln and a copy of that version could not be made ({e})"))?;
            notify(
                Level::Warn,
                format!(
                    "{name} was changed outside Kiln (a pull, or another program) since you opened it. Your version is saved; the other one is kept in {}",
                    kept.display()
                ),
            );
        }
        project::keep_backup(&path);
        project::save_doc(&path, &entries).map_err(|e| format!("Save failed: {e}"))?;
        let at = crate::util::files::written_at(&path);
        Ok(SavedFile { path, at })
    }
}

/// See `Shell::save_beside`.
pub(super) struct SaveJob {
    module: &'static Module,
    answer: crate::ui::background::Pending<Result<SavedFile, String>>,
    began: Instant,
    /// What the module held when its entries were collected.
    held: u64,
    nothing_unsaved: bool,
}

/// A save asked for that waits until the tabs have copied what they need for it, some in each frame, as an autosave does.
pub(super) struct SaveWanted {
    module: &'static Module,
    path: PathBuf,
    since: Instant,
    told: bool,
}

impl SaveWanted {
    pub(super) fn is_for(&self, module: Option<&'static Module>, path: &Path) -> bool {
        module.is_some_and(|m| m.id == self.module.id) && self.path == path
    }
}

/// A save begins after this long, also when a tab is still copying.
const SAVE_PATIENCE: Duration = Duration::from_secs(1);

impl Shell {
    pub(super) fn dirty_modules(&mut self) -> Vec<&'static Module> {
        let mut out = vec![];
        if self.data_dir.is_none() {
            return out;
        }
        if let Some(m) = self.module {
            if self.dirty(true) {
                out.push(m);
            }
        }
        let ids: Vec<&'static str> = self.docs.keys().copied().collect();
        for id in ids {
            if self.module_dirty(id) {
                if let Some(m) = suite::module(id) {
                    out.push(m);
                }
            }
        }
        out
    }

    pub(super) fn collect_entries(&mut self) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        let scope = self.scope();
        self.collect_for(&scope)
    }

    pub(super) fn collect_for(&mut self, scope: &[usize]) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        self.collect_with(scope, None)
    }

    /// `collect_for`, with what the tabs leave for later in `later`, each with what goes before its names.
    pub(super) fn collect_with(&mut self, scope: &[usize], later: Option<&mut Vec<Later>>) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        self.collect_held(scope, scope, later)
    }

    /// `collect_with`, with the shared textures of `held_by`'s tabs: an autosave's one list also covers module copies.
    fn collect_held(
        &mut self,
        scope: &[usize],
        held_by: &[usize],
        mut later: Option<&mut Vec<Later>>,
    ) -> (Vec<(String, Vec<u8>)>, PendingPng) {
        self.unsavable.clear();
        let mut entries: Vec<(String, Vec<u8>)> = vec![];
        for &i in scope {
            let mut cx = cx!(self, 0.0);
            let id = self.tabs[i].id();
            let tab = &mut self.tabs[i];
            cx.shared.autosave.later = later.is_some().then(Vec::new);
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.save_entries(&mut cx)));
            if let (Some(all), Some(left)) = (later.as_deref_mut(), cx.shared.autosave.later.take()) {
                all.extend(left.into_iter().map(|make| (format!("{id}/"), make)));
            }
            match made {
                Ok(list) => {
                    for (n, b) in list {
                        entries.push((format!("{id}/{n}"), b));
                    }
                }
                Err(_) => self.unsavable.push(tab_title(tab.id()).to_string()),
            }
        }
        let held = self.file_textures(held_by);
        let meta: Vec<serde_json::Value> =
            held.iter().map(|t| serde_json::json!({"id": t.id, "name": t.name, "w": t.w, "h": t.h, "tags": t.tags})).collect();
        entries.push((
            "shared.json".into(),
            serde_json::to_vec(&serde_json::json!({"textures": meta, "next_id": self.shared.next_id})).unwrap_or_default(),
        ));
        // Shared files (sounds, meshes...) go only where the Library is saved, so
        // that a single Paint document does not carry every sound.
        if scope.iter().any(|&i| self.tabs[i].id() == "library") {
            entries.extend(self.shared.file_entries());
        }
        entries.extend(crate::sfx::bank().save_entries());
        (entries, held.iter().map(|t| (t.id, t.w, t.h, t.rgba.clone())).collect())
    }

    /// The shared textures that go into a file of `scope`'s tabs.
    fn file_textures(&self, scope: &[usize]) -> Vec<&SharedTex> {
        let own: Option<Vec<_>> = scope.iter().map(|&i| self.tabs[i].own_textures()).collect();
        let own = own.filter(|_| !scope.is_empty());
        self.shared.textures.iter().filter(|t| own.as_ref().is_none_or(|sets| sets.iter().any(|s| s.contains(&t.id)))).collect()
    }

    pub(super) fn current_fp(&mut self, full: bool) -> u64 {
        let scope = self.scope();
        self.fp_of(&scope, full)
    }

    /// What `scope`'s tabs hold, without the shared textures: those change by themselves shortly after a stroke.
    fn tabs_fp(&mut self, scope: &[usize], full: bool) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for &i in scope {
            if let Some(r) = self.tabs[i].revision() {
                self.tab_fp[i] = mix64(1, r);
            } else if full {
                let mut cx = cx!(self, 0.0);
                let mut e = self.tabs[i].save_entries(&mut cx);
                let look = self.tabs[i].look_entries();
                e.retain(|(name, _)| !look.contains(&name.as_str()));
                self.tab_fp[i] = canon_fingerprint(&e);
            }
            h = mix64(h, self.tab_fp[i]);
        }
        h
    }

    /// What the current module's file is made of, to tell whether it changed while it was written.
    fn held_now(&mut self) -> u64 {
        use std::hash::{Hash, Hasher};
        let scope = self.scope();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.tabs_fp(&scope, true).hash(&mut h);
        // Any module can rename a picture, and no tab counts that.
        for t in self.file_textures(&scope).into_iter().filter(|t| !crate::gfx::scene3d::is_starter_texture(t)) {
            (t.id, &t.name).hash(&mut h);
        }
        h.finish()
    }

    pub(super) fn fp_of(&mut self, scope: &[usize], full: bool) -> u64 {
        let mut h = self.tabs_fp(scope, full);
        // A file saves its shared textures, whatever its tabs count: unsaved ones must bring up the save prompt.
        // The checkers a new model or level adds by itself are not work.
        use std::hash::{Hash, Hasher};
        for t in self.file_textures(scope).into_iter().filter(|t| !crate::gfx::scene3d::is_starter_texture(t)) {
            let mut one = std::collections::hash_map::DefaultHasher::new();
            (t.id, t.rev, &t.name).hash(&mut one);
            h = mix64(h, one.finish());
        }
        h
    }

    pub(super) fn tab_work(&self, m: &'static Module) -> bool {
        self.tabs_of(m).iter().any(|i| !self.tabs[*i].unsaved_files().is_empty())
    }

    pub(super) fn finish_saving_work(&mut self, ctx: &egui::Context) {
        let Some((act, since)) = self.saving_work.clone() else { return };
        let left = suite::MODULES
            .iter()
            .filter(|m| match act {
                Act::CloseTab(id) | Act::NewIn(id) => m.id == id,
                Act::Close | Act::Recover(_) | Act::Project(_) => true,
                _ => self.module.is_some_and(|c| c.id == m.id),
            })
            .any(|m| self.tab_work(m));
        if !left {
            self.saving_work = None;
            let saving = self.save_job.is_some() || self.save_wanted.is_some();
            self.finish_save();
            if saving && !self.dirty_modules().is_empty() {
                // That save may have failed, and told so: nothing is closed over it.
                return;
            }
            if !matches!(act, Act::Close | Act::Recover(_) | Act::Project(_)) || self.dirty_modules().is_empty() {
                self.perform(act, ctx);
            }
        } else if since.elapsed().as_secs() >= 10 {
            self.saving_work = None;
            notify(Level::Error, "Nothing was closed because a file could not be saved. Check the message above, then save with Save as");
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub(super) fn dirty(&mut self, full: bool) -> bool {
        if self.data_dir.is_some() && self.module.is_some_and(|m| self.tab_work(m)) {
            return true;
        }
        if self.data_dir.is_none() || !self.touched || self.module.is_none() {
            return false;
        }
        let Some(b) = self.baseline else { return false };
        self.current_fp(full) != b
    }

    pub(super) fn mark_clean_soon(&mut self) {
        self.baseline = None;
        self.baseline_frame = self.frame + 30;
        self.touched = false;
    }

    /// The current module's work counts as unsaved until it is saved.
    fn mark_unsaved(&mut self) {
        self.baseline = Some(0);
        self.baseline_frame = u64::MAX;
        self.touched = true;
    }

    pub(super) fn module_dirty(&mut self, id: &str) -> bool {
        if self.module.is_some_and(|m| m.id == id) {
            return self.dirty(true);
        }
        if self.data_dir.is_none() {
            return false;
        }
        if suite::module(id).is_some_and(|m| self.tab_work(m)) {
            return true;
        }
        let Some(m) = suite::module(id) else { return false };
        let Some(b) = self.docs.get(id).filter(|d| d.touched).and_then(|d| d.baseline) else { return false };
        let idx = self.tabs_of(m);
        self.fp_of(&idx, true) != b
    }

    pub(super) fn remove_own_autosave(&self) {
        if let Some(s) = &self.session {
            let _ = std::fs::remove_file(&s.own);
        }
    }

    pub(super) fn autosave(&mut self) {
        self.autosave_now(false);
    }

    pub(super) fn autosave_now(&mut self, force: bool) {
        let Some(path) = self.session.as_ref().map(|s| s.own.clone()) else { return };
        if force {
            self.finish_writing();
        }
        // What is being saved counts as saved, so an autosave would leave it out, or go away, too early.
        if self.autosave_job.is_some() || self.save_job.is_some() || self.save_wanted.is_some() {
            return;
        }
        let dirty = self.dirty_modules();
        if !force && dirty.is_empty() {
            // All of it is saved by now: a crash has nothing to bring back.
            self.remove_own_autosave();
            return;
        }
        let (mut entries, texs, later) = self.autosave_entries();
        if !self.unsavable.is_empty() {
            notify(
                Level::Error,
                format!("Autosave skipped: {} hit an internal error. The last autosave is kept", self.unsavable.join(", ")),
            );
            return;
        }
        // Forge keeps the copies of its scenes itself: with only a scene to save, this one would hold nothing.
        let held = |m: &Module| self.tabs_of(m).iter().any(|i| entries.iter().any(|(name, _)| holds(name, self.tabs[*i].id())));
        if !force && !dirty.iter().any(|m| held(m)) {
            self.remove_own_autosave();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("kiln-autosave".into())
            .spawn(move || {
                let saved = crate::ui::background::aside(|| {
                    entries.extend(encode_shared(texs));
                    entries.extend(made_later(later));
                    project::save_single(&path, &entries).map_err(anyhow::Error::from)
                });
                let _ = tx.send(saved);
            })
            .ok();
        if handle.is_none() {
            notify(Level::Error, "Autosave failed: could not start the worker thread");
            return;
        }
        self.autosave_job = Some(AutosaveJob { rx, handle, outdated: false });
    }

    /// The entries, the shared pictures still to be packed, and what the tabs left to be made on the autosave's thread.
    pub(super) fn autosave_entries(&mut self) -> (Vec<(String, Vec<u8>)>, PendingPng, Vec<Later>) {
        let mut copies: Vec<(&'static str, Vec<usize>)> =
            self.inst_tabs.iter().filter(|(id, _)| self.open.iter().any(|m| m.id == **id)).map(|(id, idx)| (*id, idx.clone())).collect();
        copies.sort_by_key(|c| c.0);
        let (mut extra, mut failed): (Vec<(String, Vec<u8>)>, Vec<String>) = (vec![], vec![]);
        let mut later = vec![];
        let mut held_by: Vec<usize> = (0..n_tabs()).filter(|i| !self.tabs[*i].placeholder()).collect();
        for (id, idx) in copies {
            held_by.extend(&idx);
            let prefixes: Vec<String> = idx.iter().map(|i| format!("{}/", self.tabs[*i].id())).collect();
            let mut left = vec![];
            let (more, _) = self.collect_with(&idx, Some(&mut left));
            later.extend(left.into_iter().map(|(before, make)| (format!("copy/{id}/{before}"), make)));
            failed.append(&mut self.unsavable);
            extra.extend(
                more.into_iter()
                    .filter(|(name, _)| prefixes.iter().any(|p| name.starts_with(p.as_str())))
                    .map(|(name, bytes)| (format!("copy/{id}/{name}"), bytes)),
            );
        }
        let main: Vec<usize> = (0..n_tabs()).filter(|i| !self.tabs[*i].placeholder()).collect();
        let (mut entries, textures) = self.collect_held(&main, &held_by, Some(&mut later));
        self.unsavable.append(&mut failed);
        entries.append(&mut extra);
        entries.push((AUTOSAVE_PROJECT.into(), self.autosave_project()));
        (entries, textures, later)
    }

    pub(super) fn recover_copies(&mut self, all: &HashMap<String, Vec<u8>>) {
        let mut copies: std::collections::BTreeMap<&str, HashMap<String, Vec<u8>>> = Default::default();
        for (name, bytes) in all {
            if let Some((id, rest)) = name.strip_prefix("copy/").and_then(|n| n.split_once('/')) {
                copies.entry(id).or_default().insert(rest.to_string(), bytes.clone());
            }
        }
        for (id, mine) in copies {
            let Some(base) = suite::module(suite::base_id(id)).filter(|m| suite::built(m.id)) else { continue };
            self.new_instance(base);
            let Some(copy) = self.module else { continue };
            let idx = self.tabs_of(copy);
            self.reset_tabs(&idx);
            self.load_tabs(&idx, &mine);
            self.switch_to(None);
            self.docs.insert(
                copy.id,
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
    }

    pub(super) fn poll_autosave(&mut self, wait: bool) {
        let Some(j) = &mut self.autosave_job else { return };
        let r = if wait { j.rx.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { j.rx.try_recv() };
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => notify(Level::Error, format!("Autosave failed: {e}")),
            Err(mpsc::TryRecvError::Disconnected) => notify(Level::Error, "Autosave failed: the worker stopped unexpectedly"),
            Err(mpsc::TryRecvError::Empty) => return,
        }
        if let Some(h) = j.handle.take() {
            let _ = h.join();
        }
        let outdated = j.outdated;
        self.autosave_job = None;
        // Also when something was drawn since: it holds less than the saved file.
        if outdated {
            self.remove_own_autosave();
        }
    }

    /// After everything was saved: takes the autosave away. One still being written is taken away once it is done
    /// (`poll_autosave`), as waiting for it would hold up the window.
    pub(super) fn drop_autosave(&mut self) {
        match &mut self.autosave_job {
            Some(j) => j.outdated = true,
            None => self.remove_own_autosave(),
        }
    }

    /// Saves the current module's file beside the window: only what changed is copied here, the packing and the disk
    /// are for a thread. Asked for again meanwhile, it saves once more when that is done.
    pub(super) fn save_beside(&mut self, path: PathBuf) {
        let Some(module) = self.module else { return };
        if self.save_wanted.as_ref().is_some_and(|w| w.module.id != module.id) {
            self.finish_save();
        }
        self.save_wanted.get_or_insert(SaveWanted { module, path, since: Instant::now(), told: false });
        crate::ui::files::repaint();
    }

    /// Begins the save that is wanted once the tabs are ready for it, or `now`.
    fn begin_wanted(&mut self, now: bool) {
        if self.save_job.is_some() {
            return;
        }
        let Some(wanted) = &mut self.save_wanted else { return };
        let copying = std::mem::take(&mut self.shared.autosave.copying);
        if !now && wanted.since.elapsed() < SAVE_PATIENCE && (copying || !wanted.told) {
            wanted.told = true;
            self.shared.autosave.soon = true;
            crate::ui::files::repaint();
            return;
        }
        let Some(SaveWanted { module, path, since, .. }) = self.save_wanted.take() else { return };
        self.with_module(module, |s| s.begin_save(module, path, since));
        self.shared.autosave.soon = false;
    }

    fn begin_save(&mut self, module: &'static Module, path: PathBuf, began: Instant) {
        let Some(file) = self.file_to_save(path, true) else { return };
        let held = self.held_now();
        self.mark_clean_soon();
        let nothing_unsaved = self.dirty_modules().is_empty();
        let saving = crate::ui::background::saving();
        let answer = crate::ui::background::start(move || {
            let _saving = saving;
            crate::ui::background::aside(|| file.write())
        });
        self.save_job = Some(SaveJob { module, answer, began, held, nothing_unsaved });
    }

    /// Takes the answer of `save_beside`, with `wait` also when it is still at work.
    pub(super) fn poll_save(&mut self, wait: bool) {
        self.begin_wanted(wait);
        let Some(job) = &self.save_job else { return };
        let answer = if wait { job.answer.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { job.answer.try_recv() };
        if matches!(answer, Err(mpsc::TryRecvError::Empty)) {
            return;
        }
        let Some(job) = self.save_job.take() else { return };
        self.with_module(job.module, |s| match answer.unwrap_or_else(|_| Err("Save failed: the worker stopped unexpectedly".into())) {
            Ok(file) => {
                // Before `saved`: what a tab does after a save is not work.
                let edited = s.held_now() != job.held;
                // Told also when it ends inside a save that is quiet.
                let quiet = std::mem::replace(&mut s.quiet_save, false);
                s.saved(file, job.began, job.nothing_unsaved);
                s.quiet_save = quiet;
                if edited {
                    s.mark_unsaved();
                } else {
                    s.mark_clean_soon();
                }
            }
            Err(e) => {
                notify(Level::Error, e);
                s.mark_unsaved();
            }
        });
    }

    /// Waits for the files on their way to the disk, before the documents they belong to change or go away.
    pub(super) fn finish_writing(&mut self) {
        self.finish_save();
        self.poll_autosave(true);
    }

    /// Waits for `save_beside`, also for the save asked for meanwhile.
    pub(super) fn finish_save(&mut self) {
        while self.save_job.is_some() || self.save_wanted.is_some() {
            self.poll_save(true);
        }
    }

    pub(super) fn request(&mut self, a: Act, ctx: &egui::Context) {
        // Whether it is saved is known only then.
        self.finish_save();
        if self.unsaved.is_some() || !self.make_tab_for(&a, ctx) {
            return;
        }
        let dirty = match a {
            Act::Close | Act::Recover(_) | Act::Project(_) => !self.dirty_modules().is_empty(),
            Act::CloseTab(id) | Act::NewIn(id) => self.module_dirty(id),
            _ => self.dirty(true),
        };
        if dirty {
            self.unsaved = Some(a);
        } else {
            self.perform(a, ctx);
        }
    }

    pub(super) fn perform(&mut self, a: Act, ctx: &egui::Context) {
        self.finish_save();
        match a {
            Act::New => {
                self.finish_writing();
                self.reset_scope();
                // Open replaces the shared textures in the same case; without this a new Paint file showed the canvases
                // it was meant to put away.
                if self.alone() {
                    self.shared.reset_textures();
                }
                for i in self.scope() {
                    let mut cx = cx!(self, 0.0);
                    self.tabs[i].started_new(&mut cx);
                }
                self.project_path = None;
                crate::modules::set_project_path(None);
                if let Some(m) = self.module {
                    self.forget_last_file(m.id);
                }
                self.mark_clean_soon();
            }
            Act::NewIn(id) => {
                if let Some(m) = suite::module(id) {
                    self.with_module(m, |s| s.perform(Act::New, ctx));
                }
            }
            Act::Example => {
                self.open_example();
            }
            Act::Open(p) => {
                self.finish_writing();
                if self.open_project(&p, true) {
                    // Another module may still have unsaved work, and this autosave is its only copy.
                    if self.dirty_modules().is_empty() {
                        self.remove_own_autosave();
                    }
                } else if let Some(m) = self.module.filter(|m| self.files_of(m).len() > 1 && self.project_path.is_none()) {
                    // The tab that was made for it.
                    self.perform(Act::CloseTab(m.id), ctx);
                }
            }
            Act::Recover(p) => {
                self.finish_writing();
                if let Some(retired) = self.recover_all(&p, ctx) {
                    if !retired.is_empty() {
                        // The autosave is the only copy of that work, so it stays until the person discards it.
                        notify(
                            Level::Warn,
                            format!(
                                "This autosave also holds work from {}, which Kiln no longer has. The autosave stays until you discard it",
                                retired.join(" and ")
                            ),
                        );
                    } else if let Some(s) = &self.session {
                        if std::fs::rename(&p, &s.own).is_err() {
                            let _ = std::fs::copy(&p, &s.own);
                        }
                        s.forget(&p);
                    }
                    notify(Level::Success, "Recovered unsaved work. Each module it touched shows Unsaved until you save it");
                }
            }
            Act::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Act::Project(to) => {
                if cfg!(test) {
                    self.switch_project(to, ctx);
                } else {
                    self.switching = Some((to, 0));
                    ctx.request_repaint();
                }
            }
            Act::CloseTab(id) => {
                self.links.remove(id);
                // The next file stands for the module in the top bar, so it takes the place in its tab group.
                let heir = suite::module(id).and_then(|m| self.files_of(m).into_iter().find(|o| o.id != id));
                if let Some(heir) = heir {
                    for name in self.prefs.tab_groups.iter_mut().flat_map(|g| g.members.iter_mut()).filter(|n| n.as_str() == id) {
                        *name = heir.id.to_string();
                    }
                }
                crate::wallpaper::module_closed(id);
                let k = self.open.iter().position(|o| o.id == id);
                if self.module.is_some_and(|m| m.id == id) {
                    let near = |k: usize| if k > 0 { self.open.get(k - 1) } else { self.open.get(k + 1) };
                    // Another file of the module first, as its tabs stand side by side.
                    let files: Vec<_> = self.module.map(|m| self.files_of(m)).unwrap_or_default();
                    let at = files.iter().position(|o| o.id == id);
                    let file = at.and_then(|at| files.get(at + 1).or_else(|| at.checked_sub(1).and_then(|b| files.get(b))));
                    let next = file.or_else(|| k.and_then(near)).copied();
                    self.switch_to(next);
                }
                self.open.retain(|o| o.id != id);
                self.docs.remove(id);
                self.popped.retain(|p| p.m.id != id);
                if let Some(m) = suite::module(id) {
                    let idx = self.tabs_of(m);
                    self.reset_tabs(&idx);
                    if suite::is_instance(id) && !self.inst_free.iter().any(|x| x.id == id) {
                        self.inst_free.push(m);
                    }
                }
            }
        }
    }
}
