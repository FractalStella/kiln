use super::*;
use crate::workspace::{self, rgb, Ask, Session};

#[derive(Default)]
pub(super) struct ProjectUi { pub(super) new: Option<(String, PathBuf, bool)>, pub(super) settings: Option<PathBuf> }


impl Shell {
    pub(super) fn save_workspace(&self) { workspace::announce(&self.ws); if let Some(d) = &self.data_dir && let Err(e) = self.ws.save(d) { notify(Level::Warn, format!("Could not remember your projects: {e}")); } }
    pub(super) fn project_ask(&mut self, ask: Ask, ctx: &egui::Context) {
        match ask {
            Ask::Switch(to) => if to != self.ws.current { self.request(Act::Project(to), ctx); },
            Ask::New => self.projects_ui.new = Some((String::new(), self.ws.root().join("Projects"), true)),
            Ask::AddFolder => crate::tabs::fd::pick_folder("workspace_add", || crate::tabs::fd::Dialog::new().outside_projects().set_title("A folder to use as a project")),
            Ask::ImportGodot => crate::tabs::fd::pick_folder("workspace_godot", || crate::tabs::fd::Dialog::new().outside_projects().set_title("The folder of your Godot project")),
            Ask::Import(game) => self.import_godot(&game, ctx),
            Ask::Settings(folder) => self.projects_ui.settings = Some(folder),
            Ask::Pin(folder) => { if let Some(p) = self.ws.find_mut(&folder) { p.pinned = !p.pinned; } self.save_workspace(); }
            Ask::SaveRoot => { let start = self.ws.root(); crate::tabs::fd::pick_folder("workspace_root", move || crate::tabs::fd::Dialog::new().outside_projects().set_title("Where Kiln should keep your files").set_directory(start)); }
        }
    }
    fn import_godot(&mut self, picked: &std::path::Path, ctx: &egui::Context) {
        match self.ws.import_godot(picked) { Ok(folder) => { self.save_workspace(); self.request(Act::Project(Some(folder)), ctx); } Err(e) => notify(Level::Error, e) }
    }
    pub(super) fn project_files(&mut self, folder: &std::path::Path) -> Vec<(std::time::SystemTime, PathBuf, &'static Module)> {
        let fresh = self.ws_files.as_ref().is_some_and(|c| c.1 == folder && c.0.elapsed().as_secs_f32() < 2.0);
        if !fresh { self.ws_files = Some((Instant::now(), folder.to_path_buf(), workspace::files(folder))); }
        self.ws_files.as_ref().map(|c| c.2.clone()).unwrap_or_default()
    }
    fn session_now(&self) -> Session {
        let open = self.open.iter().map(|m| { let path = if self.module.is_some_and(|c| c.id == m.id) { self.project_path.clone() } else { self.docs.get(m.id).and_then(|d| d.path.clone()) }; (suite::base_id(m.id).to_string(), path) }).collect();
        Session { open, active: self.module.map(|m| suite::base_id(m.id).to_string()) }
    }
    pub(super) fn switch_project(&mut self, to: Option<PathBuf>, ctx: &egui::Context) {
        let leaving = self.session_now(); self.ws.set_session(leaving);
        for id in self.open.iter().map(|m| m.id).collect::<Vec<_>>() { self.perform(Act::CloseTab(id), ctx); }
        self.switch_to(None);
        self.ws.current = to.filter(|f| f.is_dir() && self.ws.projects.iter().any(|p| &p.folder == f));
        let back = self.ws.session(self.ws.current.as_deref());
        for (id, path) in &back.open {
            let Some(m) = suite::module(id).filter(|m| suite::built(m.id)) else { continue };
            self.switch_to(Some(m));
            if let Some(p) = path.as_ref().filter(|p| p.is_file()) && self.project_path.as_ref() != Some(p) { self.open_project(p, true); }
        }
        self.switch_to(None);
        self.save_workspace();
        match self.ws.active() { Some(p) => notify(Level::Info, format!("Working in {}", p.about.name)), None => notify(Level::Info, "Working outside a project") }
    }
    pub(super) fn file_to_resume(&self, m: &'static Module) -> Option<PathBuf> {
        let last = self.prefs.last_by.get(m.id).map(PathBuf::from).filter(|p| p.is_file());
        match self.ws.active() {
            Some(project) => last.filter(|p| p.starts_with(&project.folder)),
            None => last.filter(|p| !self.ws.projects.iter().any(|x| p.starts_with(&x.folder))),
        }
    }
    pub(super) fn project_windows(&mut self, ctx: &egui::Context) {
        if self.frame < 3 { workspace::announce(&self.ws); }
        if let Some(folder) = crate::tabs::fd::take("workspace_add") { match self.ws.adopt(&folder) { Ok(f) => { self.save_workspace(); self.request(Act::Project(Some(f)), ctx); } Err(e) => notify(Level::Error, e) } }
        if let Some(folder) = crate::tabs::fd::take("workspace_godot") { self.import_godot(&folder, ctx); }
        if let Some(folder) = crate::tabs::fd::take("workspace_root") { self.ws.save_root = Some(folder.clone()); self.save_workspace(); notify(Level::Success, format!("New files will go in {}", folder.display())); }
        if let Some(folder) = crate::tabs::fd::take("workspace_parent") && let Some(new) = &mut self.projects_ui.new { new.1 = folder; }
        for (kind, payload) in crate::tabs::mailbox::take("workspace") {
            match kind.as_str() {
                "home" => { self.switch_to(None); continue; }
                "new" => { self.switch_to(None); self.project_ask(Ask::New, ctx); continue; }
                "import" => { self.project_ask(Ask::ImportGodot, ctx); continue; }
                "jam" => {}
                _ => continue,
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) else { continue };
            let (name, url) = (v["name"].as_str().unwrap_or("Jam game"), v["url"].as_str().unwrap_or(""));
            if let Some(p) = self.ws.projects.iter().find(|p| !url.is_empty() && p.about.jam == url) { let f = p.folder.clone(); self.request(Act::Project(Some(f)), ctx); continue; }
            match self.ws.create(name, &self.ws.root().join("Projects"), true) {
                Ok(f) => { if let Some(p) = self.ws.find_mut(&f) { p.about.jam = url.to_string(); let about = p.about.clone(); let _ = self.ws.write_about(&f, &about); } self.save_workspace(); self.request(Act::Project(Some(f)), ctx); }
                Err(e) => notify(Level::Error, e),
            }
        }
        if let Some((mut name, parent, mut git)) = self.projects_ui.new.clone() {
            let (mut make, mut close) = (false, false);
            let window = egui::Modal::new(egui::Id::new("kiln_new_project")).show(ctx, |ui| { theme::window_heat(ui);
                ui.set_width(440.0); ui.heading("New project");
                ui.label(egui::RichText::new("A folder for everything that belongs together: boards, maps, art, sound, story and the game itself.").color(theme::BONE2));
                ui.add_space(6.0);
                let field = ui.add(egui::TextEdit::singleline(&mut name).id(egui::Id::new("new_project_name")).hint_text("Name").desired_width(f32::INFINITY)); theme::autofocus(&field);
                ui.horizontal(|ui| { if ui.button("In…").clicked() { let start = parent.clone(); crate::tabs::fd::pick_folder("workspace_parent", move || crate::tabs::fd::Dialog::new().outside_projects().set_directory(start)); } ui.add(egui::Label::new(egui::RichText::new(parent.join(workspace::safe_name(&name)).display().to_string()).small().color(theme::BONE3)).truncate()); });
                ui.checkbox(&mut git, "Keep a history of changes (git)").on_hover_text("Every module's files are committed together. Use the Projects module to commit and push");
                ui.add_space(8.0);
                ui.horizontal(|ui| { if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(egui::RichText::new("Create and open").strong())).clicked() || (!name.trim().is_empty() && theme::enter_ctx(ui.ctx())) { make = true; } if ui.button("Cancel").clicked() { close = true; } });
            });
            if let Some(new) = &mut self.projects_ui.new { new.0 = name.clone(); new.2 = git; }
            if make { match self.ws.create(&name, &parent, git) { Ok(f) => { self.projects_ui.new = None; self.save_workspace(); self.request(Act::Project(Some(f)), ctx); } Err(e) => notify(Level::Error, e) } }
            else if close || window.should_close() { self.projects_ui.new = None; }
        }
        if let Some(folder) = self.projects_ui.settings.clone() {
            let Some(p) = self.ws.projects.iter().find(|p| p.folder == folder).cloned() else { self.projects_ui.settings = None; return };
            let mut about = p.about.clone(); let mut pinned = p.pinned; let (mut close, mut forget) = (false, false);
            let window = egui::Modal::new(egui::Id::new("kiln_project_settings")).show(ctx, |ui| { theme::window_heat(ui);
                ui.set_width(460.0); ui.heading("Project settings");
                egui::Grid::new("project_settings").num_columns(2).spacing(egui::vec2(10.0, 8.0)).show(ui, |ui| {
                    ui.label("Name"); ui.add(egui::TextEdit::singleline(&mut about.name).desired_width(320.0)); ui.end_row();
                    ui.label("Colour"); ui.horizontal(|ui| { for c in workspace::COLOURS { let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click()); ui.painter().circle_filled(r.center(), 8.0, rgb(c)); if about.colour == c { ui.painter().circle_stroke(r.center(), 10.0, egui::Stroke::new(2.0, theme::BONE)); } if resp.clicked() { about.colour = c; } } }); ui.end_row();
                    ui.label("Jam"); ui.add(egui::TextEdit::singleline(&mut about.jam).hint_text("itch.io jam link, if this is a jam game").desired_width(320.0)); ui.end_row();
                    ui.label("Notes"); ui.add(egui::TextEdit::multiline(&mut about.notes).desired_rows(3).desired_width(320.0)); ui.end_row();
                    ui.label("Pinned"); ui.checkbox(&mut pinned, ""); ui.end_row();
                });
                ui.add(egui::Label::new(egui::RichText::new(folder.display().to_string()).small().color(theme::BONE3)).truncate());
                ui.add_space(8.0);
                ui.horizontal(|ui| { if ui.button(egui::RichText::new("Done").strong()).clicked() { close = true; }
                    if ui.button("Take off the list").on_hover_text("The folder and its files are not touched. Add it again any time").clicked() { forget = true; } });
            });
            if about != p.about || pinned != p.pinned {
                if about != p.about && let Err(e) = self.ws.write_about(&folder, &about) { notify(Level::Warn, e); }
                if let Some(x) = self.ws.find_mut(&folder) { x.about = about; x.pinned = pinned; }
                self.save_workspace();
            }
            if forget { self.projects_ui.settings = None; if self.ws.current.as_ref() == Some(&folder) { self.request(Act::Project(None), ctx); } self.ws.forget(&folder); self.save_workspace(); }
            else if close || window.should_close() { self.projects_ui.settings = None; }
        }
    }
}
