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
                library::provide(id, list);
            }
        }
    }

    /// Every Kiln document (any module) inside a collection folder, newest first.
    pub(super) fn shelf_docs(&self, folder: &std::path::Path) -> Vec<(std::time::SystemTime, PathBuf, &'static Module)> {
        fn walk(d: &std::path::Path, out: &mut Vec<PathBuf>, depth: u8) {
            if depth > 5 || out.len() > 400 {
                return;
            }
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with('.') || n == "builds" {
                    continue;
                }
                if p.is_dir() {
                    walk(&p, out, depth + 1);
                } else {
                    out.push(p);
                }
            }
        }
        let mut files = vec![];
        walk(folder, &mut files, 0);
        let mut docs: Vec<(std::time::SystemTime, PathBuf, &'static Module)> = files
            .into_iter()
            .filter_map(|p| {
                let _ext = p.extension()?.to_str()?.to_ascii_lowercase();
                let m = suite::module_for(&p)?;
                Some((mtime(&p), p, m))
            })
            .collect();
        docs.sort_by(|a, b| b.0.cmp(&a.0));
        docs.truncate(60);
        docs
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

    pub(super) fn switch_to(&mut self, m: Option<&'static Module>) {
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
        if !suite::is_instance(m.id) && !self.prefs.wall.iter().any(|w| w == m.id) {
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
                if let Some(p) = self.file_to_resume(m).filter(|_| self.data_dir.is_some()) {
                    self.open_project(&p, false);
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
        if !self.module.is_some_and(|m| m.id == "board") || self.unsaved.is_some() || !self.recover.is_empty() {
            return;
        }
        let Some(path) = self.project_path.clone() else { return };
        if path.extension().and_then(|e| e.to_str()) != Some("kboard") {
            return;
        }
        let every = Duration::from_millis(700);
        ctx.request_repaint_after(every);
        if self.live_poll.elapsed() < every {
            return;
        }
        self.live_poll = Instant::now();
        let Some(now) = file_time(&path) else { return };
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

    pub(super) fn open_file(&mut self, p: PathBuf, ctx: &egui::Context) {
        if !suite::is_project(&p) {
            self.open_path(p);
            return;
        }
        let target = suite::module_for(&p)
            .map(|m| match self.module {
                Some(c) if suite::base_id(c.id) == m.id => c,
                _ => m,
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

    pub(super) fn fetch_module(&mut self, m: &'static Module, ctx: &egui::Context) {
        if suite::built(m.id) || !crate::plugins::separate(m.id) || self.fetching.contains_key(m.id) {
            return;
        }
        let Some(d) = self.data_dir.clone() else {
            notify(Level::Warn, format!("Kiln {} is not part of this build", m.title));
            return;
        };
        self.fetching.insert(m.id, crate::plugins::fetch(m.id, d, ctx.clone()));
    }

    pub(super) fn poll_fetches(&mut self, ctx: &egui::Context) {
        if !self.fetch_tried {
            self.fetch_tried = true;
            let want: Vec<&'static Module> = self
                .prefs
                .wall
                .iter()
                .filter_map(|w| suite::module(w))
                .filter(|m| crate::plugins::separate(m.id) && !suite::built(m.id))
                .collect();
            for m in want {
                self.fetch_module(m, ctx);
            }
        }
        let done: Vec<(&'static str, Result<(), String>)> =
            self.fetching.iter().filter_map(|(id, rx)| rx.try_recv().ok().map(|r| (*id, r))).collect();
        for (id, r) in done {
            self.fetching.remove(id);
            let t = suite::module(id).map_or(id, |m| m.title);
            match r {
                Ok(()) => {
                    if !self.prefs.wall.iter().any(|w| w == id) {
                        self.prefs.wall.push(id.to_string());
                    }
                    notify(Level::Success, format!("Kiln {t} is downloaded and on your wall"));
                }
                Err(e) => notify(Level::Warn, format!("Kiln {t} could not be downloaded: {e}")),
            }
        }
        if !self.fetching.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    pub(super) fn capture_thumb(&mut self, ctx: &egui::Context) {
        let (Some(file), Some(rect), Some(dir)) =
            (self.project_path.clone(), self.content_rect, self.data_dir.as_ref().map(|d| d.join("thumbs")))
        else {
            return;
        };
        self.thumb_last = Instant::now();
        let ppp = ctx.pixels_per_point();
        let out = home::thumb_path(&dir, &file);
        ctx.request_screenshot(move |img| {
            std::thread::spawn(move || {
                let part = img.region(&rect, Some(ppp));
                let (w, h) = (part.size[0] as u32, part.size[1] as u32);
                if w < 8 || h < 8 {
                    return;
                }
                let px: Vec<u8> = part.pixels.iter().flat_map(|c| c.to_array()).collect();
                let Some(full) = image::RgbaImage::from_raw(w, h, px) else { return };
                let small = image::imageops::resize(&full, 360, (360 * h / w).max(1), image::imageops::FilterType::Triangle);
                if let Ok(b) = project::png(small.width(), small.height(), small.as_raw(), image::ExtendedColorType::Rgba8) {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = project::write_bytes_atomic(&out, &b);
                }
            });
        });
    }
}
