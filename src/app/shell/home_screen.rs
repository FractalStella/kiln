// The shell side of Home: gathers what Home shows (wall, recent files, project counts),
// draws it, and applies the Acts Home returns.
use super::*;

impl Shell {
    pub(super) fn home_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, dt: f32) {
        self.home_undo_keys(ctx);
        let wall: Vec<&'static Module> =
            self.prefs.wall.iter().filter_map(|w| suite::module(w)).filter(|m| suite::built(m.id) && !suite::is_panel(m.id)).collect();
        // The project's files, read once per frame: they feed the recent list and the module counts.
        let here = self.ws.current.clone().map(|folder| self.project_files(&folder));
        let recent: Vec<(std::time::SystemTime, PathBuf, &'static Module)> = match &here {
            Some(files) => files.clone(),
            None => {
                let mut r: Vec<_> =
                    wall.iter().flat_map(|m| self.recent_here(m.id).into_iter().map(move |f| (mtime(&f), f, *m))).collect();
                r.sort_by(|a, b| b.0.cmp(&a.0));
                r.truncate(12);
                r
            }
        };
        self.home.workspace = self.ws.clone();
        self.home.hidden_widgets = self.prefs.hidden_widgets.clone();
        self.home.group_order = self.prefs.group_order.clone();
        {
            let jam = self.ws.active().map_or_else(String::new, |p| p.about.jam.clone());
            let folder = self.ws.current.clone();
            self.home.overview.tick(folder.as_deref(), &jam, ctx);
        }
        self.home.used.clear();
        self.home.last_used.clear();
        if let (Some(files), Some(folder)) = (here, self.ws.current.clone()) {
            for (t, _, m) in files {
                *self.home.used.entry(m.id).or_default() += 1;
                let newest = self.home.last_used.entry(m.id).or_insert(t);
                *newest = (*newest).max(t);
            }
            let games = self.games_here(&folder);
            if !games.is_empty() {
                *self.home.used.entry("engine").or_default() += 1;
                // A game has no Kiln file: its folder's time stands for when it last changed.
                if let Some(t) = games.iter().map(|g| mtime(g)).max() {
                    self.home.last_used.insert("engine", t);
                }
            }
            if self.ws_files.busy() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        self.home.embers = !self.prefs.still;
        self.home.pins = self.prefs.pins.clone();
        self.home.thumbs =
            self.data_dir.as_ref().map(|d| d.join("thumbs")).or_else(|| crate::dev_env("KILN_SHOT_THUMBS").ok().map(PathBuf::from));
        let mut acts = vec![];
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BACKGROUND)).show(ui, |ui| {
            self.home.examples = self.example_ids();
            acts = self.home.ui(ui, &wall, &recent);
        });
        let before = self.wall_state();
        for a in acts {
            match a {
                home::Act::Open(m) => self.switch_to(Some(m)),
                home::Act::Example(m) => {
                    self.switch_to(Some(m));
                    self.request(Act::Example, ctx);
                }
                home::Act::SetPins(v) => self.prefs.pins = Some(v),
                home::Act::SignIn => crate::github_login::ask(self.home.overview.needs_sign_in.as_deref().unwrap_or("")),
                home::Act::Pull => self.home.overview.pull(ctx),
                home::Act::Fetch => self.home.overview.fetch(ctx),
                home::Act::Widgets(hidden) => self.prefs.hidden_widgets = hidden,
                home::Act::WelcomeSeen => self.home.overview.welcome = None,
                home::Act::MoveGroup(group, step) => {
                    let mut order: Vec<String> = home::ordered_groups(&self.prefs.group_order).into_iter().map(String::from).collect();
                    if let Some(at) = order.iter().position(|g| g == group) {
                        let used: Vec<usize> = (0..order.len())
                            .filter(|k| *k == at || wall.iter().any(|m| m.group == order[*k]))
                            .collect();
                        let here = used.iter().position(|k| *k == at).unwrap_or(0) as i32;
                        if let Some(other) = used.get((here + step).max(0) as usize) {
                            order.swap(at, *other);
                            self.prefs.group_order = order;
                        }
                    }
                }
                home::Act::Move(from, to) => {
                    move_on_wall(&mut self.prefs.wall, from.id, to.id);
                }
                home::Act::RemoveMany(ids) => {
                    self.prefs.wall.retain(|w| !ids.iter().any(|i| i == w));
                    self.prefs.off_wall.extend(ids.iter().map(|i| i.to_string()));
                }
                home::Act::OpenCode(p, line) => {
                    if let Some(m) = suite::module("engine") {
                        self.switch_to(Some(m));
                        tabs::mailbox::post("engine_code", "open", format!("{line}\n{}", p.display()));
                    }
                }
                home::Act::OpenFile(m, p) => {
                    self.switch_to(Some(m));
                    if self.project_path.as_deref() != Some(p.as_path()) {
                        self.request(Act::Open(p), ctx);
                    }
                }
                home::Act::Add(m) => {
                    self.prefs.off_wall.retain(|w| w != m.id);
                    if !self.prefs.wall.iter().any(|w| w == m.id) {
                        self.prefs.wall.push(m.id.to_string());
                    }
                }
                home::Act::Remove(m) => {
                    self.prefs.off_wall.push(m.id.to_string());
                    self.prefs.wall.retain(|w| w != m.id);
                }
                home::Act::OpenDialog => self.open_dialog(ctx),
                home::Act::Project(ask) => self.project_ask(ask, ctx),
            }
        }
        let after = self.wall_state();
        self.home_undo.changed(before, &after);
        self.popped_windows(ctx, dt);
        self.palette_window(ctx);
        self.prefs_window(ctx);
        self.sheet_window(ctx);
        self.about_window(ctx);
        self.help_window(ctx);
        self.session_windows(ctx);
        crate::ui::files::place::window_for(ctx, |asked| !self.popped.iter().any(|p| suite::base_id(p.m.id) == asked));
        self.library_inbox(ctx);
        crate::platform::blender::ui::window(ctx);
        self.project_windows(ctx);
        self.switching_screen(ctx);
        self.toasts(ctx);
        self.remember_window(ctx);
        self.autosave_tick();
        self.poll_dialog(ctx);
        if self.data_dir.is_some() {
            self.update_title(ctx);
        }
        if self.auto_shot.is_some() {
            ctx.request_repaint();
        }
    }

    // Ctrl+Z / Ctrl+Shift+Z (or Ctrl+Y) on Home undo and redo wall changes.
    fn home_undo_keys(&mut self, ctx: &egui::Context) {
        // Home's search box keeps the focus, so an empty search still lets Ctrl+Z undo the wall;
        // while there is text, Ctrl+Z belongs to the text.
        // Other boxes (Add a module search, project dialogs) keep their own Ctrl+Z.
        let own_box = ctx.memory(|m| m.focused()) == Some(home::find_id());
        if ctx.text_edit_focused() && (!own_box || !self.home.find.is_empty()) {
            return;
        }
        let redo = take_key(ctx, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
            || take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Y);
        let undo = !redo && take_key(ctx, egui::Modifiers::COMMAND, egui::Key::Z);
        let now = self.wall_state();
        let back = if undo {
            self.home_undo.undo(now)
        } else if redo {
            self.home_undo.redo(now)
        } else {
            None
        };
        if let Some(s) = back {
            self.set_wall_state(s);
        }
        self.home.can_undo = self.home_undo.can_undo();
    }

    fn wall_state(&self) -> home::WallState {
        home::WallState {
            wall: self.prefs.wall.clone(),
            off_wall: self.prefs.off_wall.clone(),
            pins: self.prefs.pins.clone(),
            group_order: self.prefs.group_order.clone(),
        }
    }

    fn set_wall_state(&mut self, s: home::WallState) {
        self.prefs.wall = s.wall;
        self.prefs.off_wall = s.off_wall;
        self.prefs.pins = s.pins;
        self.prefs.group_order = s.group_order;
    }
}
