use super::*;
use crate::project::histories;
use crate::theme::kit::{self, form_row};
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::histories::Waiting;
use crate::workspace::{self, Ask, Session};

pub const SOURCE_FOLDER: &str = "kiln";
/// What Git says while it downloads.
const GIT_LOG_H: f32 = 170.0;
/// Project settings: the names' column, and room for the two answers about Git side by side.
const SETTINGS_W: f32 = 520.0;
const SETTINGS_TITLE: &str = "Project settings";

/// What the clone form says when Git could not do it: what to look at first, then Git's own words.
fn clone_failed(why: &str) -> String {
    format!("Could not clone. Check the address or your connection.\n{why}")
}

#[derive(Default)]
pub(super) struct FromGit {
    pub(super) url: String,
    pub(super) error: String,
    pub(super) job: Option<std::sync::mpsc::Receiver<anyhow::Result<PathBuf>>>,
    pub(super) log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

#[derive(Default)]
pub(super) struct ProjectUi {
    pub(super) from_git: Option<FromGit>,
    pub(super) games: Option<(Instant, PathBuf, Vec<PathBuf>)>,
    pub(super) new: Option<(String, PathBuf, bool)>,
    pub(super) settings: Option<PathBuf>,
    pub(super) confirm_off: bool,
    pub(super) backing_up: Option<std::sync::mpsc::Receiver<anyhow::Result<PathBuf>>>,
    pub(super) old_kiln: Option<super::pinned_version::OldKilnJob>,
    pub(super) story_ready: Option<String>,
    /// A stock Godot game picked for import, waiting for the person's yes (its settings file gets renamed).
    pub(super) import_ask: Option<PathBuf>,
    /// The old git history in the game to import.
    pub(super) import_history: Option<Waiting>,
    /// Add-ons to ask about (game, addons folder), see `kit_window`.
    pub(super) kit_ask: Vec<(std::path::PathBuf, &'static str)>,
    /// Add-ons answered "Not now" in this run.
    pub(super) kit_later: Vec<(std::path::PathBuf, &'static str)>,
}

impl Shell {
    pub(super) fn save_workspace(&self) {
        workspace::announce(&self.ws);
        if let Some(d) = &self.data_dir
            && let Err(e) = self.ws.save(d)
        {
            notify(Level::Warn, format!("Could not remember your projects: {e}"));
        }
    }
    pub(super) fn project_ask(&mut self, ask: Ask, ctx: &egui::Context) {
        match ask {
            Ask::Switch(to) => {
                if to != self.ws.current {
                    self.request(Act::Project(to), ctx);
                }
            }
            Ask::New => self.projects_ui.new = Some((String::new(), self.ws.root().join("Projects"), true)),
            Ask::FromGit => {
                self.projects_ui.from_git = Some(FromGit { url: String::new(), error: String::new(), job: None, log: Default::default() })
            }
            Ask::AddFolder => crate::ui::files::pick_folder("workspace_add", || {
                crate::ui::files::Dialog::new().outside_projects().set_title("A folder to use as a project")
            }),
            Ask::ImportGodot => crate::ui::files::pick_folder("workspace_godot", || {
                crate::ui::files::Dialog::new().outside_projects().set_title("The folder of your Godot project")
            }),
            Ask::Import(game) => self.import_godot(&game, ctx),
            Ask::Settings(folder) => self.projects_ui.settings = Some(folder),
            Ask::Pin(folder) => {
                if let Some(p) = self.ws.find_mut(&folder) {
                    p.pinned = !p.pinned;
                }
                self.save_workspace();
            }
            Ask::SaveRoot => {
                let start = self.ws.root();
                crate::ui::files::pick_folder("workspace_root", move || {
                    crate::ui::files::Dialog::new().outside_projects().set_title("Where Kiln should keep your files").set_directory(start)
                });
            }
        }
    }
    fn import_godot(&mut self, picked: &std::path::Path, ctx: &egui::Context) {
        self.projects_ui.import_history = Waiting::about(picked, None);
        // Plain Godot can no longer open the game once its file is renamed: ask once before.
        if crate::workspace::godot_folder(picked).is_ok_and(|game| !crate::project::godot::is_game(&game)) {
            self.projects_ui.import_ask = Some(picked.to_path_buf());
        } else if self.projects_ui.import_history.is_none() {
            self.import_now(picked, ctx);
        }
    }
    fn import_now(&mut self, picked: &std::path::Path, ctx: &egui::Context) {
        let history = self.projects_ui.import_history.take();
        let imported = self.ws.import_godot(picked);
        if let (Ok(game), Some(history)) = (&imported, history)
            && let Err(e) = histories::settle(game, game, history.choice)
        {
            notify(Level::Error, format!("{e:#}"));
        }
        match imported {
            Ok(folder) => {
                self.save_workspace();
                self.home.overview.welcome = Some(folder.clone());
                self.request(Act::Project(Some(folder)), ctx);
            }
            Err(e) => notify(Level::Error, format!("{e:#}")),
        }
    }
    pub(super) fn project_files(&mut self, folder: &std::path::Path) -> Vec<(std::time::SystemTime, PathBuf, &'static Module)> {
        self.ws_files.get(folder)
    }
    fn session_now(&self) -> Session {
        let open = self
            .open
            .iter()
            .map(|m| {
                let path = if self.module.is_some_and(|c| c.id == m.id) {
                    self.project_path.clone()
                } else {
                    self.docs.get(m.id).and_then(|d| d.path.clone())
                };
                (suite::base_id(m.id).to_string(), path)
            })
            .collect();
        Session { open, active: self.module.map(|m| suite::base_id(m.id).to_string()) }
    }
    // Pictures, sounds, animation graphs, 3D scenes, shaders and effect stacks are process-wide: a new global store of project work must be emptied here (checked by nothing_follows_you_into_another_project).
    fn start_clean(&mut self) {
        self.docs.clear();
        self.popped.clear();
        self.sundo.clear();
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id();
            self.tabs[i] = if i < n_tabs() { Box::new(Unbuilt(id)) } else { make_tab_id(id, &self.gpu, &self.rs) };
            self.tab_fp[i] = 0;
        }
        self.shared.reset();
        crate::sfx::bank().reset();
        crate::texgen::anim::store_replace(vec![]);
        crate::gfx::scene3d::forget_scenes();
        crate::gfx::shaderdef::publish_shaders(&[]);
        crate::screenfx::publish_stacks(&[]);
        self.asset_sig.clear();
        self.asset_rev.clear();
        self.shared.sync_events();
    }
    pub(super) fn switch_project(&mut self, to: Option<PathBuf>, ctx: &egui::Context) {
        self.enter_project(to, ctx);
        self.poll_autosave(true);
        self.remove_own_autosave();
        let back = self.ws.session(self.ws.current.as_deref());
        let mut seen = std::collections::HashSet::new();
        for (id, path) in &back.open {
            let Some(m) = suite::module(id).filter(|m| suite::built(m.id)) else { continue };
            if seen.insert(m.id) {
                self.switch_to(Some(m));
            } else {
                self.new_instance(m);
            }
            if let Some(p) = path.as_ref().filter(|p| p.is_file())
                && self.project_path.as_ref() != Some(p)
            {
                self.open_project(p, true);
            }
        }
        if self.ws.current.as_deref().is_some_and(|f| !workspace::games_in(f).is_empty()) {
            self.load_forge();
        }
        self.switch_to(None);
        self.save_workspace();
        self.queue_rebuild();
        match self.ws.active() {
            Some(p) => notify(Level::Info, format!("Working in {}", p.about.name)),
            None => notify(Level::Info, "Working outside a project"),
        }
    }
    pub(super) fn load_forge(&mut self) {
        let Some(m) = suite::module("engine").filter(|m| suite::built(m.id)) else { return };
        if !self.prefs.wall.iter().any(|w| w == m.id) && !self.prefs.off_wall.iter().any(|w| w == m.id) {
            self.prefs.wall.insert(0, m.id.to_string());
        }
        if !self.open.iter().any(|o| o.id == m.id) {
            self.open.insert(0, m);
        }
    }
    fn last_key(&self, module: &str) -> String {
        self.ws.current.as_ref().map_or_else(|| module.to_string(), |f| format!("{module}@{}", f.display()))
    }
    /// The files side by side in one module are remembered as that module's.
    fn file_owner(module: &str) -> &str {
        if suite::file_tabs(module) { suite::base_id(module) } else { module }
    }
    pub(super) fn remember_file(&mut self, module: &str, p: &std::path::Path) {
        let module = Self::file_owner(module);
        self.prefs.add_recent(module, p);
        let key = self.last_key(module);
        if key != module && self.ws.owner(p) == self.ws.current.as_deref() {
            self.prefs.last_by.insert(key, p.display().to_string());
        }
    }
    pub(super) fn source_dir(&self, module: &str) -> Option<PathBuf> {
        Some(self.ws.current.as_ref()?.join(SOURCE_FOLDER).join(crate::suite::base_id(module)))
    }
    pub(super) fn suggested_name(&mut self) -> String {
        let scope = self.scope();
        let own = scope
            .iter()
            .find_map(|i| self.tabs[*i].suggested_name())
            .map(|n| workspace::safe_name(&n))
            .filter(|n| !n.eq_ignore_ascii_case("untitled") && n != "Project");
        let module = self.module.map_or("file", |m| m.title);
        own.unwrap_or_else(|| match self.ws.active() {
            Some(p) => workspace::safe_name(&format!("{} {}", p.about.name, module.to_lowercase())),
            None => format!("my {}", module.to_lowercase()),
        })
    }
    pub(super) fn save_into_project(&mut self) -> Option<bool> {
        let m = self.module.filter(|m| !m.ext.is_empty())?;
        let dir = self.source_dir(m.id)?;
        if let Err(e) = std::fs::create_dir_all(&dir) {
            notify(Level::Error, format!("Could not make {}: {e}", dir.display()));
            return Some(false);
        }
        if let Some(root) = self.ws.current.clone()
            && !workspace::games_in(&root).is_empty()
        {
            let mark = root.join(SOURCE_FOLDER).join(".gdignore");
            if !mark.exists() {
                let _ = std::fs::write(mark, "");
            }
        }
        let first = dir.join(format!("{}.{}", self.suggested_name(), crate::suite::ext()));
        let path = if first.exists() { crate::ui::files::place::numbered(&first) } else { first };
        Some(self.save_to(path))
    }
    pub(super) fn library_inbox(&mut self, ctx: &egui::Context) {
        use crate::ui::files::inbox;
        if !inbox::waiting() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        if self.unsaved.is_some() || self.dlg.is_some() {
            return;
        }
        let items = inbox::ready(self.ws.current.as_deref());
        if !items.is_empty() {
            self.keep_in_library(items);
        }
    }

    pub(super) fn keep_in_library(&mut self, items: Vec<crate::ui::files::inbox::Item>) {
        use crate::ui::files::inbox;
        let Some(m) = suite::module("assets") else { return };
        let quiet = std::mem::replace(&mut self.quiet_save, true);
        let count = items.len();
        let kept = self.with_module(m, |s| {
            s.ensure_built(m);
            if s.project_path.is_none() {
                let found = s.file_to_resume(m).or_else(|| {
                    let mut all: Vec<PathBuf> = std::fs::read_dir(s.source_dir(m.id)?)
                        .ok()?
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|e| e == "kassets"))
                        .collect();
                    all.sort();
                    all.into_iter().next()
                });
                if let Some(p) = found {
                    s.open_project(&p, false);
                    if s.project_path.is_none() {
                        return false;
                    }
                }
            }
            if s.tabs_of(m).is_empty() {
                return false;
            }
            for item in &items {
                let id = s.shared.keep(&item.name, &item.ext, item.bytes.clone(), item.replaces);
                inbox::stored(&item.stage, &item.file, id);
            }
            s.shared.sync_events();
            match s.project_path.clone() {
                Some(p) => s.save_to(p),
                None => s.save_into_project() == Some(true),
            }
        });
        self.quiet_save = quiet;
        if kept {
            notify(
                Level::Success,
                if count == 1 {
                    format!("Added {} to the Assets library", items[0].name)
                } else {
                    crate::util::text::pl(format!("Added {count} file(s) to the Assets library"))
                },
            );
        } else {
            for item in &items {
                inbox::leave(&item.stage);
            }
            notify(Level::Error, format!("The Assets library could not be saved. The files are kept in {}", items[0].stage.display()));
        }
    }

    pub(super) fn games_here(&mut self, folder: &std::path::Path) -> Vec<PathBuf> {
        if !self.projects_ui.games.as_ref().is_some_and(|c| c.1 == folder && c.0.elapsed().as_secs_f32() < 5.0) {
            self.projects_ui.games = Some((Instant::now(), folder.to_path_buf(), workspace::games_in(folder)));
        }
        self.projects_ui.games.as_ref().map(|c| c.2.clone()).unwrap_or_default()
    }
    pub(super) fn begin_rename(&mut self) {
        if let Some(stem) = self.project_path.as_ref().and_then(|p| p.file_stem()) {
            self.renaming = Some((stem.to_string_lossy().into_owned(), String::new()));
        }
    }
    pub(super) fn rename_file(&mut self, name: &str) -> anyhow::Result<()> {
        let Some(old) = self.project_path.clone() else { return Err(anyhow::anyhow!("Save the file first")) };
        let name = name.trim();
        if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || name.starts_with('.') {
            return Err(anyhow::anyhow!("Use a name without slashes or symbols such as : * ?"));
        }
        let extension = old.extension().map_or_else(String::new, |e| e.to_string_lossy().into_owned());
        let new = old.with_file_name(format!("{name}.{extension}"));
        if new == old {
            return Ok(());
        }
        if new.exists() {
            return Err(anyhow::anyhow!("A file with that name is already there"));
        }
        std::fs::rename(&old, &new).map_err(|e| anyhow::anyhow!("The file could not be renamed: {e}"))?;
        let (was, now) = (old.display().to_string(), new.display().to_string());
        for list in self.prefs.recent_by.values_mut() {
            for p in list.iter_mut().filter(|p| **p == was) {
                p.clone_from(&now);
            }
        }
        for p in self.prefs.last_by.values_mut().filter(|p| **p == was) {
            p.clone_from(&now);
        }
        if let Some(t) = self.live_seen.remove(&old) {
            self.live_seen.insert(new.clone(), t);
        }
        self.project_path = Some(new.clone());
        crate::modules::set_project_path(self.project_path.clone());
        self.ws_files.stale();
        if let Some(root) = self.ws.current.clone() {
            match crate::auto_export::rename_source(&root, &old, &new) {
                Ok(moved) if !moved.is_empty() => {
                    notify(Level::Success, format!("Renamed, with {} game file{}", moved.len(), if moved.len() == 1 { "" } else { "s" }))
                }
                Ok(_) => notify(Level::Success, format!("Renamed to {name}")),
                Err(e) => notify(Level::Warn, format!("Renamed, but the game files could not follow: {e}")),
            }
        }
        Ok(())
    }
    pub(super) fn rename_window(&mut self, ctx: &egui::Context) {
        let Some((mut name, mut error)) = self.renaming.take() else { return };
        let answer = Dialog::new("Rename the file").main("Rename").room(theme::ROW_H).show(ctx, |ui, buttons| {
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut name).id(egui::Id::unique("rename_file_name")).desired_width(f32::INFINITY),
            );
            buttons.error(error.clone());
        });
        if answer == Answer::Main {
            match self.rename_file(&name) {
                Ok(()) => return,
                Err(e) => error = format!("{e:#}"),
            }
        }
        if matches!(answer, Answer::Waiting | Answer::Main) {
            self.renaming = Some((name, error));
        }
    }
    /// After a successful save: writes what the saved tabs export, to the game
    /// project when it updates on save, and to folders the user chose.
    pub(super) fn export_after_save(&mut self, source: &std::path::Path) {
        let game = self.ws.current.clone().filter(|root| self.ws.owner(source) == Some(root.as_path())).and_then(|root| {
            let (on, commit) = crate::auto_export::settings(&root);
            let game = if on { self.games_here(&root).into_iter().next() } else { None };
            game.map(|game| (root, game, commit))
        });
        let stem = source.file_stem().map_or_else(|| "kiln".to_string(), |n| n.to_string_lossy().to_string());
        let mut files = vec![];
        for i in self.scope() {
            let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
            let tab = &mut self.tabs[i];
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.export_files(game.is_some(), &stem, &mut cx))) {
                Ok(more) => files.extend(more),
                Err(_) => notify(Level::Warn, format!("{}: could not make its export files", tab_title(tab.id()))),
            }
        }
        let (to_folders, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| f.to.is_some());
        crate::auto_export::write_to_folders(to_folders, !self.quiet_save);
        let Some((root, game, commit)) = game else { return };
        if files.is_empty() {
            let by_hand = self
                .module
                .filter(|m| matches!(m.id, "rig" | "cut") && !self.scope().iter().any(|i| self.tabs[*i].exports_itself_on_save()));
            if let Some(m) = by_hand
                && !self.quiet_save
                && self.told_by_hand.insert(m.id)
            {
                notify(
                    Level::Info,
                    if m.id == "rig" {
                        "Add an animation in Rig and every save after that updates the game".to_string()
                    } else {
                        format!("{} does not update the game on save. Use its Export button, then “Add to Forge”", m.title)
                    },
                );
            }
            return;
        }
        crate::auto_export::queue(crate::auto_export::Job {
            project: root,
            game,
            source: source.to_path_buf(),
            files,
            commit_outputs: commit,
            kit: {
                let mut kit: Vec<&'static str> =
                    self.scope().iter().filter_map(|&i| suite::module(self.tabs[i].id())).flat_map(|m| m.kit.iter().copied()).collect();
                kit.sort_unstable();
                kit.dedup();
                kit
            },
            tell: !self.quiet_save,
        });
    }
    fn story_ready_window(&mut self, ctx: &egui::Context) {
        let Some(sample) = self.projects_ui.story_ready.clone() else { return };
        let name = sample.trim_start_matches("kiln_samples/story/").trim_end_matches(".tscn").to_string();
        let answer = Dialog::new("Your Story is in the game").main("Open it in Forge").cancel("Later").wide().show(ctx, |ui, _| {
            ui.label("Kiln added what the game needs. Every save keeps it up to date.");
            ui.add_space(6.0);
            for (what, at) in [
                ("The conversation", format!("res://dialogue/{name}.inkjson")),
                ("The dialogue plugin", "res://addons/kiln_dialogue/".to_string()),
                ("The text box that shows it", "res://addons/kiln_narration/".to_string()),
                ("A scene that plays it", format!("res://{sample}")),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(what).color(theme::TEXT_SECONDARY));
                    ui.label(egui::RichText::new(at).monospace().color(theme::TEXT));
                });
            }
            ui.add_space(6.0);
            ui.label("Open that scene and press “Play this scene” to hear it.");
        });
        if answer == Answer::Main
            && let Some(m) = suite::module("engine")
        {
            self.switch_to(Some(m));
            crate::modules::mailbox::post("engine_scene", "open", format!("res://{sample}"));
        }
        if !answer.waiting() {
            self.projects_ui.story_ready = None;
        }
    }
    /// Asks to switch on an add-on a module's export relies on (`Module::kit`) that is
    /// in the game but off. Shown after the Story window, one add-on at a time.
    fn kit_window(&mut self, ctx: &egui::Context) {
        if self.projects_ui.story_ready.is_some() {
            return;
        }
        let Some((game, dir)) = self.projects_ui.kit_ask.first().cloned() else { return };
        let who: Vec<&str> = suite::MODULES.iter().filter(|m| m.kit.contains(&dir)).map(|m| m.title).collect();
        let name = crate::project::godot::plugin_name(&game, dir);
        let answer = Dialog::new(format!("Switch on the {name} plugin?")).main("Switch on").cancel("Not now").show(ctx, |ui, _| {
            ui.label(format!("{} needs it to play what it puts in your game.", who.join(", ")));
        });
        if answer == Answer::Main {
            if crate::project::godot::enable_plugin(&game, dir) {
                notify(Level::Success, format!("{name} plugin switched on. Restart the engine in Forge to use it"));
            } else {
                notify(
                    Level::Error,
                    format!(
                        "Could not switch the {name} plugin on: the game's project file could not be changed. Check it is not read-only, then save again"
                    ),
                );
            }
        }
        if answer == Answer::Cancel {
            // Only for this run: the next export after restarting Kiln asks again, so
            // switching it on from Kiln stays possible.
            self.projects_ui.kit_later.push((game.clone(), dir));
        }
        if !answer.waiting() {
            self.projects_ui.kit_ask.remove(0);
        }
    }
    fn import_window(&mut self, ctx: &egui::Context) {
        let Some(picked) = self.projects_ui.import_ask.clone() else { return };
        let name = crate::workspace::godot_folder(&picked)
            .ok()
            .and_then(|game| crate::workspace::godot_name(&game).or_else(|| game.file_name().map(|n| n.to_string_lossy().into_owned())))
            .unwrap_or_default();
        let answer = Dialog::new(format!("Make {name} a Kiln game?")).main("Make it a Kiln game").show(ctx, |ui, _| {
            ui.label("Its files stay where they are. Afterwards it opens in Forge, not in plain Godot.");
            if let Some(history) = &mut self.projects_ui.import_history {
                history.row(ui);
            }
        });
        if !answer.waiting() {
            self.projects_ui.import_ask = None;
        }
        if answer == Answer::Main {
            self.import_now(&picked, ctx);
        } else if answer == Answer::Cancel {
            self.projects_ui.import_history = None;
        }
    }
    /// For a game that is one of Kiln's already, so `import_window` has nothing to ask.
    fn history_window(&mut self, ctx: &egui::Context) {
        if self.projects_ui.import_ask.is_some() {
            return;
        }
        let Some(waiting) = &mut self.projects_ui.import_history else { return };
        match waiting.show(ctx) {
            Answer::Waiting => {}
            Answer::Main => {
                let picked = waiting.picked.clone();
                self.import_now(&picked, ctx);
            }
            _ => self.projects_ui.import_history = None,
        }
    }
    fn export_results(&mut self, ctx: &egui::Context) {
        self.import_window(ctx);
        self.history_window(ctx);
        self.story_ready_window(ctx);
        self.kit_window(ctx);
        for done in crate::auto_export::finished() {
            match done.result {
                Ok(report) => {
                    for &dir in &done.kit {
                        let pair = (done.game.clone(), dir);
                        let asked = self.projects_ui.kit_ask.contains(&pair) || self.projects_ui.kit_later.contains(&pair);
                        if !asked && crate::project::godot::plugin_is_off(&done.game, dir) {
                            self.projects_ui.kit_ask.push((done.game.clone(), dir));
                        }
                    }
                    if let Some(sample) = report.written.iter().find(|p| p.contains("kiln_samples/story/") && p.ends_with(".tscn")) {
                        let at = sample.find("kiln_samples/").unwrap_or(0);
                        self.projects_ui.story_ready = Some(sample[at..].to_string());
                    }
                    if !report.written.is_empty() && done.tell {
                        notify(
                            Level::Success,
                            format!("Updated in Forge: {}", report.written.iter().take(3).cloned().collect::<Vec<_>>().join(", ")),
                        );
                    }
                    if !report.kept.is_empty() {
                        notify(
                            Level::Warn,
                            format!(
                                "Left alone because it was changed outside Kiln: {}. Delete it to let Kiln make it again",
                                report.kept.join(", ")
                            ),
                        );
                    }
                }
                Err(e) => notify(Level::Warn, format!("Could not update the game files for {}: {e}", done.name)),
            }
        }
        if crate::auto_export::waiting() > 0 {
            egui::Area::new(egui::Id::unique("kiln_export_busy"))
                .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12.0, -12.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    theme::card().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Updating the game's files…");
                        });
                    });
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
    pub(super) fn queue_rebuild(&mut self) {
        let Some(root) = self.ws.current.clone() else {
            self.to_rebuild.clear();
            return;
        };
        if let Err(e) = crate::auto_export::forget_missing(&root).and_then(|_| crate::auto_export::keep_godot_ids(&root)) {
            notify(Level::Warn, format!("{e:#}"));
        }
        self.to_rebuild = if crate::auto_export::settings(&root).0 { crate::auto_export::stale(&root) } else { vec![] };
    }
    pub(super) fn rebuild_tick(&mut self, ctx: &egui::Context) {
        self.export_results(ctx);
        if self.rebuild_seen != self.home.overview.changed {
            self.rebuild_seen = self.home.overview.changed;
            self.ws_files.stale();
            self.queue_rebuild();
        }
        if self.ids_checked.elapsed().as_secs() >= 5 {
            self.ids_checked = Instant::now();
            if let Some(root) = self.ws.current.clone() {
                let _ = crate::auto_export::keep_godot_ids(&root);
            }
        }
        let Some(source) = self.to_rebuild.pop() else { return };
        let Some(root) = self.ws.current.clone() else { return };
        let Some(game) = self.games_here(&root).into_iter().next() else {
            self.to_rebuild.clear();
            return;
        };
        let Some(module) = suite::module_for(&source).filter(|m| suite::built(m.id)) else { return };
        let Ok(entries) = project::load_doc(&source) else { return };
        let mut shared = Shared::default();
        if let Some(list) = entries.get("shared.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()) {
            for t in list["textures"].as_array().into_iter().flatten() {
                let id = t["id"].as_u64().unwrap_or(0) as u32;
                if let Some((w, h, px)) = entries.get(&format!("shared/{id}.png")).and_then(|b| crate::imgfmt::decode_rgba(b)) {
                    shared.textures.push(SharedTex {
                        id,
                        name: t["name"].as_str().unwrap_or("tex").into(),
                        w,
                        h,
                        rgba: Arc::new(px),
                        rev: 1,
                        tags: serde_json::from_value(t["tags"].clone()).unwrap_or_default(),
                    });
                }
            }
            shared.next_id = shared.textures.iter().map(|t| t.id).max().unwrap_or(0);
        }
        shared.load_file_entries(&entries);
        let stem = source.file_stem().map_or_else(|| "kiln".to_string(), |n| n.to_string_lossy().to_string());
        let mut files = vec![];
        for id in module.tabs {
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut tab = make_tab_id(id, &self.gpu, &self.rs);
                let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut shared, dt: 0.0 };
                tab.load_entries(&entries, &mut cx);
                // Game files only: a rebuild does not write to folders the user chose.
                tab.export_files(true, &stem, &mut cx).into_iter().filter(|f| f.to.is_none()).collect::<Vec<_>>()
            }));
            if let Ok(more) = made {
                files.extend(more);
            }
        }
        if !files.is_empty() {
            let commit_outputs = crate::auto_export::settings(&root).1;
            crate::auto_export::queue(crate::auto_export::Job {
                project: root,
                game,
                source: source.clone(),
                files,
                commit_outputs,
                tell: false,
                kit: module.kit.to_vec(),
            });
        }
        if self.to_rebuild.is_empty() {
            notify(Level::Info, "The game's files made by Kiln are up to date");
        }
        ctx.request_repaint();
    }
    pub(super) fn recent_here(&self, module: &str) -> Vec<PathBuf> {
        let module = Self::file_owner(module);
        let here = self.ws.current.as_deref();
        self.prefs.recent(module).into_iter().filter(|p| self.ws.owner(p) == here).collect()
    }
    pub(super) fn forget_last_file(&mut self, module: &str) {
        // Another file beside it is still the last one.
        if suite::file_tabs(module) && suite::is_instance(module) {
            return;
        }
        let key = self.last_key(module);
        self.prefs.last_by.remove(&key);
        let here = self.ws.current.as_deref();
        if self.prefs.last_by.get(module).is_some_and(|p| self.ws.owner(std::path::Path::new(p)) == here) {
            self.prefs.last_by.remove(module);
        }
    }
    pub(super) fn file_to_resume(&self, m: &'static Module) -> Option<PathBuf> {
        let here: Option<&std::path::Path> = self.ws.current.as_deref();
        [self.last_key(m.id), m.id.to_string()]
            .iter()
            .filter_map(|key| self.prefs.last_by.get(key))
            .map(PathBuf::from)
            .find(|p| p.is_file() && self.ws.owner(p) == here && Self::openable(p))
    }
    fn openable(p: &std::path::Path) -> bool {
        use crate::project::pack::Ident;
        matches!(crate::project::pack::peek(p), Ok(Ident::Binary { .. } | Ident::Text { .. }))
    }
    pub(super) fn autosave_project(&self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"folder": self.ws.current})).unwrap_or_default()
    }
    pub(super) fn autosaved_in(&self, entries: &std::collections::HashMap<String, Vec<u8>>) -> Option<Option<PathBuf>> {
        let tag: serde_json::Value = serde_json::from_slice(entries.get(AUTOSAVE_PROJECT)?).ok()?;
        let folder: Option<PathBuf> = tag["folder"].as_str().map(PathBuf::from);
        Some(folder.filter(|f| f.is_dir() && self.ws.projects.iter().any(|p| &p.folder == f)))
    }
    pub(super) fn project_name(&self, folder: Option<&std::path::Path>) -> Option<String> {
        let f = folder?;
        self.ws.projects.iter().find(|p| p.folder == f).map(|p| p.about.name.clone())
    }
    pub(super) fn enter_project(&mut self, to: Option<PathBuf>, ctx: &egui::Context) {
        if let Some(root) = self.ws.current.clone() {
            let _ = crate::auto_export::keep_godot_ids(&root);
        }
        let leaving = self.session_now();
        self.ws.set_session(leaving);
        for id in self.open.iter().map(|m| m.id).collect::<Vec<_>>() {
            self.perform(Act::CloseTab(id), ctx);
        }
        self.switch_to(None);
        self.start_clean();
        self.ws.current = to.filter(|f| f.is_dir() && self.ws.projects.iter().any(|p| &p.folder == f));
    }
    fn from_git_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.projects_ui.from_git.take() else { return };
        let parent = self.ws.root().join("Projects");
        if let Some(rx) = &form.job
            && let Ok(done) = rx.try_recv()
        {
            form.job = None;
            match done {
                Ok(folder) => match self.ws.adopt(&folder) {
                    Ok(f) => {
                        if let Some(name) = workspace::godot_name(&f)
                            && let Some(p) = self.ws.find_mut(&f)
                        {
                            p.about.name = name;
                        }
                        self.save_workspace();
                        self.home.overview.welcome = Some(f.clone());
                        self.request(Act::Project(Some(f)), ctx);
                        return;
                    }
                    Err(e) => form.error = format!("{e:#}"),
                },
                Err(e) => {
                    crate::github_login::ask_if_auth(&format!("{:#}", e));
                    form.error = clone_failed(&format!("{e:#}"));
                }
            }
        }
        let url = form.url.trim().to_string();
        let name = crate::modules::git::tabs::projects::net::repo_name(&url);
        let target = parent.join(workspace::safe_name(&name));
        let problem = if url.is_empty() {
            None
        } else if !crate::modules::git::tabs::projects::net::clone_ok(&url) {
            Some(crate::modules::git::tabs::projects::net::CLONE_RULE.to_string())
        } else if name.is_empty() {
            Some("That address has no repository name".to_string())
        } else if target.exists() && std::fs::read_dir(&target).is_ok_and(|mut d| d.next().is_some()) {
            Some(format!("{} already has files in it", target.display()))
        } else {
            None
        };
        let busy = form.job.is_some();
        let main = if form.error.is_empty() { "Clone" } else { "Try again" };
        let dialog = Dialog::new("Clone from Git").main(main).tip("Download it into your projects folder and open it");
        let answer = dialog.wide().room(4.0 * theme::ROW_H).show(ctx, |ui, buttons| {
            form_row(ui, "Address", "", |ui| {
                ui.add_enabled(
                    !busy,
                    kit::TextEdit::singleline(&mut form.url)
                        .id(egui::Id::unique("from_git_url"))
                        .hint_text(crate::modules::git::tabs::projects::net::CLONE_HINT)
                        .desired_width(f32::INFINITY),
                )
                .on_disabled_hover_text("Wait until the current job is done");
            });
            if !url.is_empty() && problem.is_none() {
                ui.add(
                    egui::Label::new(egui::RichText::new(format!("Goes in {}", target.display())).small().color(theme::TEXT_MUTED)).wrap(),
                );
            }
            if let Some(p) = &problem {
                ui.add(egui::Label::new(egui::RichText::new(p).color(theme::WARNING)).wrap());
            }
            if !form.error.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(&form.error).color(theme::DANGER)).wrap());
            }
            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Downloading… a large project can take a few minutes");
                });
            }
            // Its place is there from the start, so the first line of the download moves nothing.
            let lines = form.log.lock().map(|l| l.clone()).unwrap_or_default();
            theme::terminal(ui, "from_git_terminal", &lines, "What Git says shows here", GIT_LOG_H);
            buttons.off_when(busy || url.is_empty() || problem.is_some(), "Paste a Git address first, or wait for the download");
            if busy {
                buttons.cancel("Hide");
            }
        });
        if answer == Answer::Main {
            form.error.clear();
            let (tx, rx) = std::sync::mpsc::channel();
            form.job = Some(rx);
            if let Ok(mut l) = form.log.lock() {
                l.clear();
            }
            let lines = form.log.clone();
            let ctx = ctx.clone();
            let _ = std::fs::create_dir_all(&parent);
            std::thread::spawn(move || {
                let wake = ctx.clone();
                let log = move |line: String| {
                    if let Ok(mut l) = lines.lock() {
                        l.push(line);
                    }
                    wake.request_repaint();
                };
                let done =
                    crate::modules::git::tabs::projects::net::clone_logged(&url, &target, &log).map_err(|e| anyhow::anyhow!("{e:#}"));
                if let Err(e) = &done {
                    log(format!("fatal: {e}"));
                }
                let _ = tx.send(done.map(|_| target));
                ctx.request_repaint();
            });
        }
        if form.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if answer != Answer::Cancel {
            self.projects_ui.from_git = Some(form);
        }
    }
    pub(super) fn project_windows(&mut self, ctx: &egui::Context) {
        if self.frame < 3 {
            workspace::announce(&self.ws);
        }
        if let Some(folder) = crate::ui::files::take("workspace_add") {
            match self.ws.adopt(&folder) {
                Ok(f) => {
                    self.save_workspace();
                    self.home.overview.welcome = Some(f.clone());
                    self.request(Act::Project(Some(f)), ctx);
                }
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        crate::github_login::window(ctx);
        self.version_window(ctx);
        self.from_git_window(ctx);
        self.rename_window(ctx);
        if let Some(folder) = crate::ui::files::take("workspace_godot") {
            self.import_godot(&folder, ctx);
        }
        if let Some(folder) = crate::ui::files::take("workspace_root") {
            self.ws.save_root = Some(folder.clone());
            self.save_workspace();
            notify(Level::Success, format!("New files will go in {}", folder.display()));
        }
        if let Some(folder) = crate::ui::files::take("workspace_parent")
            && let Some(new) = &mut self.projects_ui.new
        {
            new.1 = folder;
        }
        for (kind, payload) in crate::modules::mailbox::take("workspace") {
            match kind.as_str() {
                "home" => {
                    self.switch_to(None);
                    continue;
                }
                "new" => {
                    self.switch_to(None);
                    self.project_ask(Ask::New, ctx);
                    continue;
                }
                "import" if !payload.is_empty() => {
                    self.project_ask(Ask::Import(std::path::PathBuf::from(&payload)), ctx);
                    continue;
                }
                "import" => {
                    self.project_ask(Ask::ImportGodot, ctx);
                    continue;
                }
                "link" => {
                    let (tab, path) = payload.split_once('\t').map_or((None, payload.as_str()), |(t, p)| (Some(t), p));
                    self.open_linked(std::path::PathBuf::from(path), tab, ctx);
                    continue;
                }
                "module" => {
                    if let Some(m) = suite::module(&payload) {
                        self.switch_to(Some(m));
                    }
                    if let Some(i) = self.tabs.iter().position(|t| t.id() == payload) {
                        self.cur = i;
                    }
                    continue;
                }
                "animate" => {
                    let file = std::path::PathBuf::from(&payload);
                    if let Some(m) = suite::module("model") {
                        self.switch_to(Some(m));
                    }
                    if let Some(i) = self.tabs.iter().position(|t| t.id() == "model") {
                        self.cur = i;
                        self.open_path(file);
                        notify(Level::Info, "The clip is in Model as a new figure. Press Animate to edit its keys");
                    }
                    continue;
                }
                "jam" => {}
                _ => continue,
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) else { continue };
            let (name, url) = (v["name"].as_str().unwrap_or("Jam game"), v["url"].as_str().unwrap_or(""));
            if let Some(p) = self.ws.projects.iter().find(|p| !url.is_empty() && p.about.jam == url) {
                let f = p.folder.clone();
                self.request(Act::Project(Some(f)), ctx);
                continue;
            }
            match self.ws.create(name, &self.ws.root().join("Projects"), true) {
                Ok(f) => {
                    if let Some(p) = self.ws.find_mut(&f) {
                        p.about.jam = url.to_string();
                        let about = p.about.clone();
                        let _ = self.ws.write_about(&f, &about);
                    }
                    self.save_workspace();
                    self.request(Act::Project(Some(f)), ctx);
                }
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        if let Some((mut name, parent, git)) = self.projects_ui.new.clone() {
            let answer = Dialog::new("New project").main("Create").show(ctx, |ui, buttons| {
                ui.label(egui::RichText::new("One folder for a game and all its files.").color(theme::TEXT_SECONDARY));
                form_row(ui, "Name", "", |ui| {
                    ui.add(kit::TextEdit::singleline(&mut name).id(egui::Id::unique("new_project_name")).desired_width(f32::INFINITY));
                });
                form_row(ui, "Folder", "Where the project's own folder is made", |ui| {
                    if crate::theme::btn(ui, "Change").clicked() {
                        let start = parent.clone();
                        crate::ui::files::pick_folder("workspace_parent", move || {
                            crate::ui::files::Dialog::new().outside_projects().set_directory(start)
                        });
                    }
                    let goes = parent.join(workspace::safe_name(&name)).display().to_string();
                    ui.add(egui::Label::new(egui::RichText::new(goes).small().color(theme::TEXT_MUTED)).truncate());
                });
                buttons.off_when(name.trim().is_empty(), "Type a name first");
            });
            if let Some(new) = &mut self.projects_ui.new {
                new.0 = name.clone();
            }
            if answer == Answer::Main {
                match self.ws.create(&name, &parent, git) {
                    Ok(f) => {
                        self.projects_ui.new = None;
                        self.save_workspace();
                        self.request(Act::Project(Some(f)), ctx);
                    }
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
            } else if answer == Answer::Cancel {
                self.projects_ui.new = None;
            }
        }
        self.settings_window(ctx);
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.projects_ui.settings.clone() else { return };
        let Some(p) = self.ws.projects.iter().find(|p| p.folder == folder).cloned() else {
            self.projects_ui.settings = None;
            return;
        };
        // Asked in a window of its own, so this one never grows.
        if self.projects_ui.confirm_off {
            self.take_off_list(&p, ctx);
            return;
        }
        let mut about = p.about.clone();
        let (mut pinned, mut colour, mut notes) = (p.pinned, p.colour, p.notes.clone());
        // Every change is kept at once, so there is nothing to cancel.
        let form = Dialog::new(SETTINGS_TITLE)
            .main("Done")
            .cancel("")
            .other("Remove from list…", "You are asked first. The folder and its files are not touched");
        let answer = form.width(SETTINGS_W).show(ctx, |ui, _| {
            form_row(ui, "Name", "", |ui| {
                ui.add(kit::TextEdit::singleline(&mut about.name).desired_width(f32::INFINITY));
            });
            form_row(ui, "Colour", "", |ui| crate::ui::colour::choice(ui, &workspace::COLOURS, &mut colour));
            form_row(ui, "Jam", "", |ui| {
                let hint = "itch.io jam link, if this is a jam game";
                ui.add(kit::TextEdit::singleline(&mut about.jam).hint_text(hint).desired_width(f32::INFINITY));
            });
            form_row(ui, "Notes", "", |ui| {
                ui.add(kit::TextEdit::multiline(&mut notes).desired_rows(3).desired_width(f32::INFINITY));
            });
            ui.label(egui::RichText::new("Colour and notes stay on this computer").size(theme::text::SMALL).color(theme::TEXT_MUTED));
            form_row(ui, "Pinned", "", |ui| kit::switch(ui, &mut pinned, "", "Pin this project"));
            let mut auto = !about.no_auto_export;
            let help = "Update the game's assets when you save in Kiln. Needs a Forge game in the project";
            form_row(ui, "Update on save", help, |ui| {
                if kit::switch(ui, &mut auto, "", "Update the game's assets when I save in Kiln").changed() {
                    about.no_auto_export = !auto;
                }
            });
            form_row(ui, "Keep game files in Git", "The files Kiln makes for the game", |ui| {
                crate::theme::enabled_group(ui, auto, "Turn on updating the game's assets first", |ui| {
                    kit::radio_value(ui, &mut about.commit_exports, false, "No, rebuild on each computer").on_hover_text(
                        "Git skips the files Kiln makes. Their Godot IDs and import settings are saved in kiln/godot_ids.json, which stays in Git. Kiln rebuilds the files after a pull",
                    );
                    kit::radio_value(ui, &mut about.commit_exports, true, "Yes")
                        .on_hover_text("Safest when someone builds or edits the game without Kiln");
                });
            });
            kit::Fold::new("Folders: where each kind of file is saved").id_salt("project_folders").show(ui, |ui| {
                folder_rows(ui, &folder, &mut about);
            });
            ui.add(egui::Label::new(egui::RichText::new(folder.display().to_string()).small().color(theme::TEXT_MUTED)).truncate());
        });
        if about != p.about || pinned != p.pinned || colour != p.colour || notes != p.notes {
            if about != p.about
                && let Err(e) = self.ws.write_about(&folder, &about)
            {
                notify(Level::Warn, format!("{e:#}"));
            }
            if about.commit_exports != p.about.commit_exports
                && let Err(e) = crate::auto_export::ignore(&folder, about.commit_exports)
            {
                notify(Level::Warn, format!("{e:#}"));
            }
            if let Some(x) = self.ws.find_mut(&folder) {
                x.about = about;
                x.pinned = pinned;
                x.colour = colour;
                x.notes = notes;
            }
            self.save_workspace();
        }
        match answer {
            Answer::Waiting => {}
            Answer::Other(_) => self.projects_ui.confirm_off = true,
            _ => self.projects_ui.settings = None,
        }
    }

    /// Asks before a project leaves the list. Cancel goes back to its settings.
    fn take_off_list(&mut self, project: &workspace::Project, ctx: &egui::Context) {
        let folder = project.folder.as_path();
        let mut form = Dialog::new(remove_question(&project.about.name)).main("Remove from list");
        // Notes are kept only on the list, so removing a project that has some does lose something.
        if !project.notes.trim().is_empty() {
            form = form.destroys();
        }
        let answer = form.show(ctx, |ui, _| {
            ui.label("Its folder and files stay on your computer. Its colour, pin and notes are forgotten.");
        });
        if answer.waiting() {
            return;
        }
        self.projects_ui.confirm_off = false;
        if answer == Answer::Main {
            self.projects_ui.settings = None;
            if self.ws.current.as_deref() == Some(folder) {
                self.request(Act::Project(None), ctx);
            }
            self.ws.forget(folder);
            self.save_workspace();
        }
    }
}

fn remove_question(name: &str) -> String {
    format!("Remove {name} from the list?")
}

/// Where each kind of file is saved in the project, and the user's own kinds.
fn folder_rows(ui: &mut egui::Ui, folder: &std::path::Path, about: &mut workspace::About) {
    ui.add(
        egui::Label::new(egui::RichText::new("Empty uses the folder shown. Saved files are not moved.").small().color(theme::TEXT_MUTED))
            .wrap(),
    );
    let usable = |at: &str| at.trim().is_empty() || crate::ui::files::place::inside(folder, at.trim().trim_matches('/')).is_ok();
    let outside = "This has to be a folder inside the project. It is ignored until then";
    // What the rest of the dialog takes, so the list scrolls before the window leaves the screen.
    let room = (ui.ctx().content_rect().height() - 460.0).clamp(140.0, 360.0);
    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
        for k in &crate::ui::files::layout::KINDS {
            let mut value = about.folders.get(k.key).cloned().unwrap_or_default();
            let fine = usable(&value);
            form_row(ui, k.label, "", |ui| {
                let field = kit::TextEdit::singleline(&mut value)
                    .id(egui::Id::unique(("project_folder", k.key)))
                    .hint_text(crate::ui::files::layout::default_folder(folder, k.key))
                    .desired_width(f32::INFINITY);
                let field = ui.add(if fine { field } else { field.text_color(theme::WARNING) });
                if !fine {
                    field.on_hover_text(outside);
                }
            });
            if value.trim().is_empty() {
                about.folders.remove(k.key);
            } else {
                about.folders.insert(k.key.to_string(), value);
            }
        }
    });
    if !about.folders.is_empty() && crate::theme::btn(ui, "Use the usual folders again").clicked() {
        about.folders.clear();
    }
    ui.add_space(theme::SPACE_S);
    ui.label(egui::RichText::new("Your own kinds").small().color(theme::TEXT_MUTED));
    let mut drop_kind = None;
    for (i, (name, at)) in about.own_kinds.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add(kit::TextEdit::singleline(name).id(egui::Id::unique(("own_kind_name", i))).hint_text("Name").desired_width(120.0));
            let fine = usable(at);
            let field = kit::TextEdit::singleline(at)
                .id(egui::Id::unique(("own_kind_folder", i)))
                .hint_text("Folder in the project")
                .desired_width(220.0);
            let field = ui.add(if fine { field } else { field.text_color(theme::WARNING) });
            if !fine {
                field.on_hover_text(outside);
            }
            if crate::theme::icon_btn(ui, "delete", "Remove this kind. Its files are not touched").clicked() {
                drop_kind = Some(i);
            }
        });
    }
    if let Some(i) = drop_kind {
        about.own_kinds.remove(i);
    }
    if crate::theme::btn(ui, "Add a kind").on_hover_text("It shows as a choice when you save into the project").clicked() {
        about.own_kinds.push(Default::default());
    }
}

type ProjectFile = (std::time::SystemTime, PathBuf, &'static Module);

// The project's Kiln files, listed on a worker thread so a big folder never holds up a frame.
// Until the first list arrives Home shows none; after that it shows the last list while a new one is made.
#[derive(Default)]
pub(super) struct FileScan {
    have: Option<(Instant, PathBuf, Vec<ProjectFile>)>,
    running: Option<std::sync::mpsc::Receiver<(PathBuf, Vec<ProjectFile>)>>,
    // Set by stale(): the next look lists again, even if a list was being made when the change came.
    dirty: bool,
}

impl FileScan {
    const EVERY_S: f32 = 2.0;
    pub(super) fn get(&mut self, folder: &std::path::Path) -> Vec<ProjectFile> {
        if let Some(rx) = &self.running {
            match rx.try_recv() {
                Ok((at, list)) => {
                    self.have = Some((Instant::now(), at, list));
                    self.running = None;
                }
                // The worker died (a panic): forget it so the next look tries again instead of waiting forever.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.running = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let fresh = !self.dirty && self.have.as_ref().is_some_and(|c| c.1 == folder && c.0.elapsed().as_secs_f32() < Self::EVERY_S);
        if !fresh && self.running.is_none() {
            self.dirty = false;
            let (tx, rx) = std::sync::mpsc::channel();
            let at = folder.to_path_buf();
            std::thread::spawn(move || {
                let list = workspace::files(&at);
                let _ = tx.send((at, list));
            });
            self.running = Some(rx);
        }
        self.have.as_ref().filter(|c| c.1 == folder).map(|c| c.2.clone()).unwrap_or_default()
    }
    pub(super) fn busy(&self) -> bool {
        self.running.is_some()
    }
    // Something changed on disk: list again on the next look.
    pub(super) fn stale(&mut self) {
        self.dirty = true;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/projects_ui.rs"]
mod tests;
