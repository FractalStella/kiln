use super::*;
use crate::project::histories;
use crate::theme::kit::{self, form_row};
use crate::ui::dialog::{Answer, Dialog};
use crate::workspace::{self, Ask, Session};

pub const SOURCE_FOLDER: &str = "kiln";
/// What Git says while it downloads.
/// Project settings: the names' column, and room for the two answers about Git side by side.

#[derive(Default)]
pub(super) struct ProjectUi {
    pub(super) games: Option<(Instant, PathBuf, Vec<PathBuf>)>,
    pub(super) backing_up: Option<std::sync::mpsc::Receiver<anyhow::Result<PathBuf>>>,
    pub(super) old_kiln: Option<super::pinned_version::OldKilnJob>,
    pub(super) story_ready: Option<String>,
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
        let path = crate::ui::files::place::free_file(&first, "_");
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
                notify(Level::Info, format!("{}: saving did not change the game. Use its Export button, then “Add to Forge”", m.title));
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
                ("The dialogue addon", "res://addons/kiln_dialogue/".to_string()),
                ("The text box that shows it", "res://addons/kiln_narration/".to_string()),
                ("The windows it uses", "res://addons/kiln_base/".to_string()),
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
    fn export_results(&mut self, ctx: &egui::Context) {
        self.story_ready_window(ctx);
        for done in crate::auto_export::finished() {
            match done.result {
                Ok(report) => {
                    for dir in &done.kit {
                        if let Err(e) = crate::project::godot::retire_plugin(&done.game, dir) {
                            notify(
                                Level::Warn,
                                format!(
                                    "Could not switch off the old plugin {dir} in the game: {e}. Check that game.kgame and the addons folder are not read-only, then save again"
                                ),
                            );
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
    pub(super) fn project_windows(&mut self, ctx: &egui::Context) {
        if self.frame < 3 {
            workspace::announce(&self.ws);
        }
        crate::github_login::window(ctx);
        self.version_window(ctx);
        self.rename_window(ctx);
        if let Some(folder) = crate::ui::files::take("workspace_root") {
            self.ws.save_root = Some(folder.clone());
            self.save_workspace();
            notify(Level::Success, format!("New files will go in {}", folder.display()));
        }
        for (kind, payload) in crate::modules::mailbox::take("workspace") {
            match kind.as_str() {
                "home" => {
                    self.switch_to(None);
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
    /// Whether `get` has a list for this folder. A later look keeps the last list until the new one is there.
    pub(super) fn has_read(&self, folder: &std::path::Path) -> bool {
        self.have.as_ref().is_some_and(|c| c.1 == folder)
    }
    // Something changed on disk: list again on the next look.
    pub(super) fn stale(&mut self) {
        self.dirty = true;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/projects_ui.rs"]
mod tests;
