use super::*;

impl Shell {
    pub(super) fn publish_assets(&mut self) {
        for i in 0..self.tabs.len() {
            let tab = &self.tabs[i];
            let id = self.tabs[i].id();
            let rev = tab.revision();
            if rev.is_some_and(|r| self.asset_rev.get(id) == Some(&r)) {
                continue;
            }
            let Ok(list) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.assets())) else { continue };
            let sig = list.iter().map(|a| format!("{}|{}|{:?}", a.name, a.detail, a.kind as u8)).collect::<Vec<_>>().join(";");
            let changed = rev.is_some_and(|r| self.asset_rev.get(id) != Some(&r)) && (!list.is_empty() || self.asset_sig.contains_key(id));
            if let Some(r) = rev {
                self.asset_rev.insert(id, r);
            }
            if changed || self.asset_sig.get(id).map_or(!list.is_empty(), |s| *s != sig) {
                self.asset_sig.insert(id, sig);
                crate::project::assets::provide(id, list);
            }
        }
    }

    pub(super) fn tabs_of(&self, m: &Module) -> Vec<usize> {
        if let Some(v) = self.inst_tabs.get(m.id) {
            return v.clone();
        }
        m.tabs.iter().filter_map(|t| self.tabs.iter().position(|x| x.id() == *t)).collect()
    }

    pub(super) fn new_instance(&mut self, m: &'static Module) {
        let base = suite::module(suite::base_id(m.id)).unwrap_or(m);
        let inst = match self.inst_free.pop() {
            Some(i) if suite::base_id(i.id) == base.id => i,
            other => {
                if let Some(o) = other {
                    self.inst_free.push(o);
                }
                let n = (2..).find(|k| suite::module(&format!("{}:{k}", base.id)).is_none()).unwrap_or(2);
                let id: &'static str = Box::leak(format!("{}:{n}", base.id).into_boxed_str());
                let title: &'static str = Box::leak(format!("{} {n}", base.title).into_boxed_str());
                let inst: &'static Module = Box::leak(Box::new(Module {
                    id,
                    title,
                    group: base.group,
                    tagline: base.tagline,
                    blurb: base.blurb,
                    tabs: base.tabs,
                    ext: base.ext,
                    opens: base.opens,
                    kit: base.kit,
                    reworked: base.reworked,
                }));
                suite::register_instance(inst);
                let idx: Vec<usize> = base
                    .tabs
                    .iter()
                    .map(|t| {
                        self.tabs.push(make_tab_id(t, &self.gpu, &self.rs));
                        self.tab_fp.push(0);
                        self.tabs.len() - 1
                    })
                    .collect();
                self.inst_tabs.insert(id, idx);
                inst
            }
        };
        let at = self.open.iter().rposition(|o| suite::base_id(o.id) == base.id).map_or(self.open.len(), |k| k + 1);
        if !self.open.iter().any(|o| o.id == inst.id) {
            self.open.insert(at, inst);
        }
        self.switch_to(Some(inst));
    }

    pub(super) fn scope(&self) -> Vec<usize> {
        self.module.map(|m| self.tabs_of(m)).unwrap_or_default()
    }

    /// No other module is open or popped out, so nothing else uses the shared textures.
    pub(super) fn alone(&self) -> bool {
        self.popped.is_empty() && self.open.iter().all(|o| self.module.is_some_and(|m| m.id == o.id))
    }

    pub(super) fn fresh_tab(&self, i: usize) -> Box<dyn Tab> {
        make_tab_id(self.tabs[i].id(), &self.gpu, &self.rs)
    }

    pub(super) fn ensure_built(&mut self, m: &Module) {
        for i in self.tabs_of(m) {
            if self.tabs[i].placeholder() {
                self.tabs[i] = self.fresh_tab(i);
            }
        }
    }

    /// Opens the tab something asked for with `modules::request_tab`, from Home as well.
    pub(super) fn go_to_asked_tab(&mut self) {
        let Some(t) = tabs::take_tab_request() else { return };
        let owner = if self.module.is_some_and(|m| m.tabs.contains(&t.as_str())) {
            self.module
        } else {
            suite::MODULES.iter().find(|m| suite::built(m.id) && m.tabs.contains(&t.as_str()))
        };
        if let Some(m) = owner {
            self.switch_to(Some(m));
            if let Some(i) = self.scope().into_iter().find(|i| self.tabs[*i].id() == t) {
                self.cur = i;
            }
        }
    }

    /// Settings on the page it was left on. `modules::settings::open` goes to a certain page.
    pub(super) fn open_settings(&mut self) {
        self.switch_to(suite::module("customize"));
    }

    pub(super) fn switch_to(&mut self, m: Option<&'static Module>) {
        self.change_module(m);
        // Its tabs may be drawn before the next frame says it.
        crate::modules::set_project_path(self.project_path.clone());
    }

    fn change_module(&mut self, m: Option<&'static Module>) {
        // A module whose first file was closed is still open with its others: it shows one of those.
        let m = m.map(|m| if self.open.iter().any(|o| o.id == m.id) { m } else { self.last_file_of(m) });
        if self.module.map(|x| x.id) == m.map(|x| x.id) {
            return;
        }
        if let Some(old) = self.module {
            let unsaved = self.dirty(true);
            self.docs.insert(
                old.id,
                ModDoc {
                    path: self.project_path.take(),
                    baseline: self.baseline,
                    baseline_frame: self.baseline_frame,
                    cur: self.cur,
                    touched: self.touched,
                    unsaved,
                },
            );
        }
        self.module = m;
        if let Some(m) = m {
            self.file_used.insert(suite::base_id(m.id), m.id);
        }
        suite::set_current(m);
        self.crashed = None;
        self.palette = None;
        self.dirty_shown = false;
        let Some(m) = m else {
            self.project_path = None;
            self.baseline = None;
            self.baseline_frame = u64::MAX;
            return;
        };
        if !suite::is_instance(m.id) && !suite::is_panel(m.id) && !self.prefs.wall.iter().chain(&self.prefs.off_wall).any(|w| w == m.id) {
            self.prefs.wall.push(m.id.to_string());
        }
        if !self.open.iter().any(|o| o.id == m.id) {
            self.open.push(m);
        }
        self.ensure_built(m);
        match self.docs.remove(m.id) {
            Some(d) => {
                self.project_path = d.path;
                self.baseline = d.baseline;
                self.baseline_frame = d.baseline_frame;
                self.cur = d.cur;
                self.touched = d.touched;
            }
            None => {
                self.project_path = None;
                self.cur = self.tabs_of(m).first().copied().unwrap_or(0);
                self.mark_clean_soon();
                if let Some(p) = self.file_to_resume(m).filter(|p| self.data_dir.is_some() && self.holder_of(m, p).is_none())
                    && !self.open_project(&p, false)
                {
                    self.forget_last_file(m.id);
                }
            }
        }
    }

    pub(super) fn stash(&mut self) -> ModDoc {
        let unsaved = self.dirty_shown;
        ModDoc {
            path: self.project_path.take(),
            baseline: self.baseline,
            baseline_frame: self.baseline_frame,
            cur: self.cur,
            touched: self.touched,
            unsaved,
        }
    }

    pub(super) fn unstash(&mut self, d: ModDoc) {
        // A popped-out module asks for its own file, not that of the main window.
        crate::modules::set_project_path(d.path.clone());
        self.project_path = d.path;
        self.baseline = d.baseline;
        self.baseline_frame = d.baseline_frame;
        self.cur = d.cur;
        self.touched = d.touched;
    }

    pub(super) fn with_module<R>(&mut self, m: &'static Module, f: impl FnOnce(&mut Self) -> R) -> R {
        if self.module.is_some_and(|x| x.id == m.id) {
            return f(self);
        }
        let (back, thumb) = (self.module, self.thumb_at);
        let mine = self.stash();
        let wall = match back {
            Some(b) => {
                self.docs.insert(b.id, mine);
                None
            }
            None => Some(mine),
        };
        let d = self.docs.remove(m.id).unwrap_or_else(|| ModDoc {
            cur: self.tabs_of(m).first().copied().unwrap_or(0),
            baseline_frame: self.frame + 30,
            ..Default::default()
        });
        self.unstash(d);
        self.module = Some(m);
        suite::set_current(Some(m));
        let r = f(self);
        let d = self.stash();
        self.docs.insert(m.id, d);
        self.module = back;
        suite::set_current(back);
        self.thumb_at = thumb;
        let d = match (back, wall) {
            (Some(b), _) => self.docs.remove(b.id).unwrap_or_default(),
            (None, w) => w.unwrap_or_default(),
        };
        self.unstash(d);
        r
    }

    pub(super) fn is_popped(&self, id: &str) -> bool {
        self.popped.iter().any(|p| p.m.id == id)
    }

    pub(super) fn pop_out(&mut self, m: &'static Module, ctx: &egui::Context) {
        if self.is_popped(m.id) {
            ctx.send_viewport_cmd_to(pop_vid(m.id), egui::ViewportCommand::Focus);
            return;
        }
        if !self.open.iter().any(|o| o.id == m.id) || m.tabs.is_empty() {
            return;
        }
        if !self.docs.contains_key(m.id) && self.module.map(|x| x.id) != Some(m.id) {
            let back = self.module;
            self.switch_to(Some(m));
            self.switch_to(back);
        }
        self.ensure_built(m);
        let size = self.prefs.popped_size.get(m.id).copied().filter(|s| s[0] >= 320.0 && s[1] >= 240.0).unwrap_or([1200.0, 800.0]);
        self.popped.push(Popped {
            m,
            crashed: None,
            dirty_shown: false,
            dirty_at: Instant::now(),
            last_focus: None,
            focus_by_key: false,
            size,
        });
        if self.module.is_some_and(|x| x.id == m.id) {
            let k = self.open.iter().position(|o| o.id == m.id).unwrap_or(0);
            let next =
                self.open.iter().enumerate().filter(|(_, o)| !self.is_popped(o.id)).min_by_key(|(i, _)| i.abs_diff(k)).map(|(_, o)| *o);
            self.switch_to(next);
        }
    }

    pub(super) fn dock(&mut self, id: &str, show: bool) {
        self.popped.retain(|p| p.m.id != id);
        if show && self.unsaved.is_none() {
            if let Some(m) = suite::module(id) {
                self.switch_to(Some(m));
            }
        }
    }

    pub(super) fn live_board(&mut self, ctx: &egui::Context) {
        if self.module.is_none() || self.unsaved.is_some() || !self.recover.is_empty() || self.saving_work.is_some() {
            return;
        }
        // A save changes the file too, and says when only once it is done.
        if self.save_job.is_some() {
            return;
        }
        let Some(path) = self.project_path.clone() else { return };
        if path.extension().and_then(|e| e.to_str()) != Some("kboard") {
            self.live_other(&path);
            return;
        }
        let every = Duration::from_millis(700);
        ctx.request_repaint_after(every);
        if self.live_poll.elapsed() < every {
            return;
        }
        self.live_poll = Instant::now();
        let Some(now) = crate::util::files::written_at(&path) else { return };
        let Some(known) = self.live_seen.get(&path).copied() else {
            self.live_seen.insert(path, now);
            return;
        };
        let outside = now != known;
        let mine = self.dirty(false);
        if mine {
            if outside {
                let aside = path.with_extension("outside-copy.kboard");
                match std::fs::copy(&path, &aside) {
                    Ok(_) => notify(
                        Level::Warn,
                        format!(
                            "The board changed outside Kiln while you were editing it. Your edit was saved. The other version is in {}",
                            aside.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                        ),
                    ),
                    Err(e) => {
                        notify(
                            Level::Error,
                            format!("The board changed outside Kiln and a copy of it could not be made, so nothing was saved over it: {e}"),
                        );
                        return;
                    }
                }
            }
            self.quiet_save = true;
            self.save_to(path);
            self.quiet_save = false;
        } else if outside {
            self.quiet_save = true;
            self.open_project(&path, true);
            self.quiet_save = false;
        }
    }

    fn live_other(&mut self, path: &std::path::Path) {
        if self.live_poll.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.live_poll = Instant::now();
        let Some(now) = crate::util::files::written_at(path) else { return };
        let Some(known) = self.live_seen.get(path).copied() else {
            self.live_seen.insert(path.to_path_buf(), now);
            return;
        };
        if now == known || self.live_told.contains(path) {
            return;
        }
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if self.dirty(false) {
            self.live_told.insert(path.to_path_buf());
            notify(
                Level::Warn,
                format!("{name} was changed outside Kiln (a pull?) while you have unsaved edits. Saving keeps a copy of that version"),
            );
        } else {
            self.quiet_save = true;
            self.open_project(path, true);
            self.quiet_save = false;
            notify(Level::Info, format!("{name} changed outside Kiln, so the new version is loaded"));
        }
    }

    pub(super) fn open_file(&mut self, p: PathBuf, ctx: &egui::Context) {
        // From the command line a path can be relative. Windows resolves `..` here, Linux keeps it.
        let mut p = std::path::absolute(&p).unwrap_or(p);
        if p.components().any(|part| part == std::path::Component::ParentDir) {
            p = std::fs::canonicalize(&p).unwrap_or(p);
        }
        if let Some(folder) = crate::project::workspace::project_at(&p) {
            match self.ws.known(folder).map(|project| project.folder.clone()) {
                Some(known) => self.request(Act::Project(Some(known)), ctx),
                None => self.adopt_folder(folder, ctx),
            }
            return;
        }
        if !suite::is_project(&p) {
            self.open_path(p);
            return;
        }
        let target = suite::module_for(&p)
            .map(|m| match self.module {
                Some(c) if suite::base_id(c.id) == m.id => c,
                _ => self.last_file_of(m),
            })
            .or(self.module)
            .or_else(|| legacy_owner(&p, &self.prefs.wall));
        match target {
            Some(m) => {
                self.switch_to(Some(m));
                self.request(Act::Open(p), ctx);
            }
            None => notify(Level::Warn, format!("Nothing in {} belongs to a module Kiln knows", p.display())),
        }
    }

    /// What the picture of the open file on Home shows: the work itself if its tab says where that is, else the whole tab.
    fn picture_rect(&self) -> Option<egui::Rect> {
        self.tabs.get(self.cur).and_then(|t| t.picture_area()).or(self.content_rect)
    }

    pub(super) fn capture_thumb(&mut self, ctx: &egui::Context) {
        let (Some(file), Some(rect), Some(dir)) =
            (self.project_path.clone(), self.picture_rect(), self.data_dir.as_ref().map(|d| d.join("thumbs")))
        else {
            return;
        };
        self.thumb_last = Instant::now();
        let ppp = ctx.pixels_per_point();
        let out = home::thumb_path(&dir, &file);
        ctx.request_screenshot(move |img| {
            std::thread::spawn(move || {
                let inside =
                    rect.intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(img.size[0] as f32, img.size[1] as f32) / ppp));
                if !inside.is_positive() {
                    return;
                }
                let part = img.region(&inside, Some(ppp));
                let (w, h) = (part.size[0] as u32, part.size[1] as u32);
                if w < 8 || h < 8 {
                    return;
                }
                let px: Vec<u8> = part.pixels.iter().flat_map(|c| c.to_array()).collect();
                let Some(full) = image::RgbaImage::from_raw(w, h, px) else { return };
                let small = image::imageops::resize(&full, 360, (360 * h / w).max(1), image::imageops::FilterType::Triangle);
                if let Ok(b) = crate::imgfmt::png(small.width(), small.height(), small.as_raw(), image::ExtendedColorType::Rgba8) {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = crate::util::files::save_file(&out, &b);
                }
            });
        });
    }
}
