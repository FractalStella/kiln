use crate::suite;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const MARK: &str = "project.kproject";
pub const COLOURS: [[u8; 3]; 8] =
    [[232, 132, 72], [92, 160, 232], [130, 196, 100], [214, 96, 150], [236, 186, 72], [72, 170, 180], [168, 120, 220], [220, 100, 80]];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct About {
    /// Names the project in its documents, so a document found elsewhere can say where its data lives.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub jam: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_auto_export: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub commit_exports: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub folders: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own_kinds: Vec<(String, String)>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kiln_version: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Project {
    #[serde(flatten)]
    pub about: About,
    pub folder: PathBuf,
    pub pinned: bool,
    pub colour: [u8; 3],
    pub notes: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Session {
    pub open: Vec<(String, Option<PathBuf>)>,
    pub active: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Workspace {
    pub save_root: Option<PathBuf>,
    pub projects: Vec<Project>,
    pub current: Option<PathBuf>,
    pub sessions: BTreeMap<String, Session>,
}

fn unreadable(folder: &Path, why: &dyn std::fmt::Display) -> anyhow::Error {
    anyhow::anyhow!("{} can't be read ({why}). Fix or delete that file, then open the project again", folder.join(MARK).display())
}

/// The project that a file manager or the command line means: its project.kproject, or its folder.
pub fn project_at(path: &Path) -> Option<&Path> {
    if path.file_name().is_some_and(|name| name == MARK) {
        return path.parent();
    }
    path.join(MARK).is_file().then_some(path)
}

/// The user's own folder.
pub fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// project.kproject in canonical JSON, saying what it is first.
pub fn write_about(folder: &Path, about: &About) -> anyhow::Result<()> {
    let mut about = about.clone();
    if about.id.is_empty() {
        about.id = super::store::random_hex()?;
    }
    let mut v = serde_json::to_value(&about)?;
    v["kiln"] = serde_json::json!(KIND);
    v["format"] = serde_json::json!(1);
    crate::util::files::save_file(folder.join(MARK), super::canonical::to_vec(&v)).map_err(anyhow::Error::from)
}

pub const KIND: &str = "kiln/project";

/// The project's id, given to it now if it has none yet.
pub fn project_id(folder: &Path) -> Option<String> {
    let about: About = serde_json::from_slice(&std::fs::read(folder.join(MARK)).ok()?).ok()?;
    if !about.id.is_empty() {
        return Some(about.id);
    }
    write_about(folder, &about).ok()?;
    serde_json::from_slice::<About>(&std::fs::read(folder.join(MARK)).ok()?).ok().map(|a| a.id)
}

pub fn safe_name(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '_' }).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "Project".into() } else { s.chars().take(60).collect() }
}

fn session_key(folder: Option<&Path>) -> String {
    folder.map_or_else(String::new, |f| f.display().to_string())
}

impl Workspace {
    pub fn load(data: &Path) -> Workspace {
        std::fs::read(data.join("workspace.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, data: &Path) -> anyhow::Result<()> {
        crate::util::files::save_json(data.join("workspace.json"), self)
    }
    pub fn root(&self) -> PathBuf {
        self.save_root.clone().unwrap_or_else(|| {
            let docs = home().join("Documents");
            if docs.is_dir() { docs.join("Kiln") } else { home().join("Kiln") }
        })
    }
    pub fn active(&self) -> Option<&Project> {
        let f = self.current.as_ref()?;
        self.projects.iter().find(|p| &p.folder == f)
    }
    pub fn owner(&self, file: &Path) -> Option<&Path> {
        self.projects.iter().map(|p| p.folder.as_path()).filter(|f| file.starts_with(f)).max_by_key(|f| f.as_os_str().len())
    }
    /// The project in this folder, also when the path is written another way (a link, `..`).
    pub fn known(&self, folder: &Path) -> Option<&Project> {
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let wanted = real(folder);
        self.projects.iter().find(|p| p.folder == folder || real(&p.folder) == wanted)
    }
    pub fn find_mut(&mut self, folder: &Path) -> Option<&mut Project> {
        self.projects.iter_mut().find(|p| p.folder == folder)
    }
    pub fn save_dir(&self, module_title: &str) -> PathBuf {
        match self.active() {
            Some(p) => p.folder.clone(),
            None => self.root().join(safe_name(module_title)),
        }
    }

    pub fn create(&mut self, name: &str, parent: &Path, git: bool) -> anyhow::Result<PathBuf> {
        let folder = parent.join(safe_name(name));
        if folder.join(MARK).exists() {
            return Err(anyhow::anyhow!("{} is already a project", folder.display()));
        }
        std::fs::create_dir_all(&folder).map_err(|e| anyhow::anyhow!("Could not make {}: {e}", folder.display()))?;
        let about = About { name: name.trim().to_string(), ..Default::default() };
        self.write_about(&folder, &about)?;
        if git {
            crate::platform::git::track(&folder).map_err(|e| anyhow::anyhow!("{e:#}"))?;
            let ignore = folder.join(".gitignore");
            if !ignore.exists() {
                let _ = std::fs::write(ignore, "*.bak\n.godot/\n.kiln/\n");
            }
        }
        let colour = self.next_colour();
        self.remember(Project { about, folder: folder.clone(), colour, ..Default::default() });
        Ok(folder)
    }
    pub fn import_godot(&mut self, picked: &Path) -> anyhow::Result<PathBuf> {
        let game = godot_folder(picked)?;
        crate::project::godot::adopt_godot_game(&game)?;
        let known = self.projects.iter().any(|p| p.folder == game);
        let marked = game.join(MARK).exists();
        let folder = self.adopt(&game)?;
        if !known
            && !marked
            && let Some(name) = godot_name(&folder)
            && let Some(p) = self.find_mut(&folder)
        {
            p.about.name = name;
            let about = p.about.clone();
            self.write_about(&folder, &about)?;
        }
        Ok(folder)
    }
    pub fn adopt(&mut self, folder: &Path) -> anyhow::Result<PathBuf> {
        if !folder.is_dir() {
            return Err(anyhow::anyhow!("{} is not a folder", folder.display()));
        }
        let about = match std::fs::read(folder.join(MARK)) {
            // Never written over: it may only hold the marks of a merge.
            Ok(bytes) => serde_json::from_slice::<About>(&bytes).map_err(|e| unreadable(folder, &e))?,
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(unreadable(folder, &e)),
            Err(_) => {
                let a = About {
                    name: folder.file_name().map_or_else(|| "Project".into(), |n| n.to_string_lossy().to_string()),
                    ..Default::default()
                };
                self.write_about(folder, &a)?;
                a
            }
        };
        let project = match self.projects.iter().find(|p| p.folder == folder) {
            Some(known) => Project { about, ..known.clone() },
            None => Project { about, folder: folder.to_path_buf(), colour: self.next_colour(), ..Default::default() },
        };
        self.remember(project);
        Ok(folder.to_path_buf())
    }
    fn next_colour(&self) -> [u8; 3] {
        COLOURS[self.projects.len() % COLOURS.len()]
    }
    fn remember(&mut self, project: Project) {
        match self.find_mut(&project.folder) {
            Some(p) => *p = project,
            None => self.projects.push(project),
        }
    }
    pub fn write_about(&self, folder: &Path, about: &About) -> anyhow::Result<()> {
        write_about(folder, about)
    }
    pub fn forget(&mut self, folder: &Path) {
        self.projects.retain(|p| p.folder != folder);
        self.sessions.remove(&session_key(Some(folder)));
        if self.current.as_deref() == Some(folder) {
            self.current = None;
        }
    }
    pub fn set_session(&mut self, session: Session) {
        let key = session_key(self.current.as_deref());
        self.sessions.insert(key, session);
    }
    pub fn session(&self, folder: Option<&Path>) -> Session {
        self.sessions.get(&session_key(folder)).cloned().unwrap_or_default()
    }
    pub fn listed(&self) -> Vec<Project> {
        let mut v = self.projects.clone();
        v.sort_by_key(|p| (!p.pinned, p.about.name.to_lowercase()));
        v
    }
}

pub const MOST_FILES: usize = 5000;
pub fn files(folder: &Path) -> Vec<(SystemTime, PathBuf, &'static suite::Module)> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<(SystemTime, PathBuf, &'static suite::Module)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || out.len() >= MOST_FILES {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if depth < 12 && !matches!(name.as_ref(), "addons" | "target" | "node_modules" | "build" | "export") {
                    walk(&path, depth + 1, out);
                }
            } else if name != MARK
                && let Some(module) = suite::module_for(&path)
            {
                out.push((entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), path, module));
            }
        }
    }
    let mut out = vec![];
    walk(folder, 0, &mut out);
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

static OPEN: std::sync::Mutex<(Option<PathBuf>, Vec<PathBuf>)> = std::sync::Mutex::new((None, Vec::new()));
pub fn announce(ws: &Workspace) {
    if let Ok(mut o) = OPEN.lock() {
        *o = (ws.current.clone(), ws.projects.iter().map(|p| p.folder.clone()).collect());
    }
}
pub fn library_for(project: &Path, shared: &Path, kind: &str) -> PathBuf {
    let own = project.join("kiln").join("library").join(kind);
    if !own.exists() && shared.is_dir() {
        let temporary = project.join("kiln").join("library").join(format!(".{kind}.copying"));
        let _ = std::fs::remove_dir_all(&temporary);
        if crate::util::files::copy_folder(shared, &temporary, &|_| false).is_ok() {
            let _ = std::fs::rename(&temporary, &own);
        }
        if !own.exists() {
            return shared.to_path_buf();
        }
    }
    own
}

pub fn library_dir(shared: Option<PathBuf>, kind: &str) -> Option<PathBuf> {
    let shared = shared?;
    match current_folder() {
        Some(project) if !cfg!(test) && project.is_dir() => Some(library_for(&project, &shared, kind)),
        _ => Some(shared),
    }
}

pub fn current_folder() -> Option<PathBuf> {
    OPEN.lock().ok().and_then(|o| o.0.clone())
}
pub fn folders() -> Vec<PathBuf> {
    OPEN.lock().map(|o| o.1.clone()).unwrap_or_default()
}

pub enum Ask {
    Switch(Option<PathBuf>),
    New,
    FromGit,
    AddFolder,
    ImportGodot,
    Import(PathBuf),
    Settings(PathBuf),
    Pin(PathBuf),
    SaveRoot,
}

pub fn games_in(folder: &Path) -> Vec<PathBuf> {
    games_with(folder, crate::project::godot::GAME_FILE)
}

/// Stock Godot games (project.godot) in a folder: not Kiln games until Import from Godot renames their file.
pub fn stock_games_in(folder: &Path) -> Vec<PathBuf> {
    games_with(folder, crate::project::godot::GODOT_FILE)
}

fn games_with(folder: &Path, file: &str) -> Vec<PathBuf> {
    if folder.join(file).is_file() {
        return vec![folder.to_path_buf()];
    }
    let mut found = crate::project::repo::folder::folders_with(folder, file);
    found.sort();
    found
}

/// The game folder picked for Import from Godot: a stock Godot game (project.godot) or a Kiln game (game.kgame).
pub fn godot_folder(picked: &Path) -> anyhow::Result<PathBuf> {
    use crate::project::godot::{GAME_FILE, GODOT_FILE};
    if picked.file_name().is_some_and(|n| n == GODOT_FILE || n == GAME_FILE) && picked.is_file() {
        return picked.parent().map(Path::to_path_buf).ok_or_else(|| "That file has no folder".to_string()).map_err(anyhow::Error::msg);
    }
    let mut games = games_with(picked, GAME_FILE);
    games.extend(games_with(picked, GODOT_FILE));
    games.sort();
    games.dedup();
    match games.len() {
        0 => Err(anyhow::anyhow!("{} has no game in it. Pick the game's own folder", picked.display())),
        1 => Ok(games[0].clone()),
        n => Err(anyhow::anyhow!("{} holds {n} Godot projects. Pick the folder of the one you want", picked.display())),
    }
}

/// The name a game gives itself, from game.kgame or, for a stock Godot game not imported yet, project.godot.
pub fn godot_name(folder: &Path) -> Option<String> {
    let text = std::fs::read_to_string(folder.join(crate::project::godot::GAME_FILE))
        .or_else(|_| std::fs::read_to_string(folder.join(crate::project::godot::GODOT_FILE)))
        .ok()?;
    text.lines()
        .find_map(|l| l.trim().strip_prefix("config/name="))
        .map(|v| v.trim().trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
}

pub fn menu(ui: &mut egui::Ui, ws: &Workspace) -> Option<Ask> {
    let mut ask = None;
    ui.set_min_width(260.0);
    if crate::theme::icon_text_button(
        ui,
        "open",
        "No project",
        ws.current.is_none(),
        "For quick one-off work. New files go into the general Kiln folder",
    )
    .clicked()
    {
        ask = Some(Ask::Switch(None));
        ui.close();
    }
    let list = ws.listed();
    if !list.is_empty() {
        ui.separator();
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for p in &list {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.5, rgb(p.colour));
                    let on = ws.current.as_ref() == Some(&p.folder);
                    if crate::ui::usage::as_one("Project row", || {
                        ui.add(crate::theme::kit::Button::selectable(on, p.about.name.as_str()).truncate().min_size(egui::vec2(180.0, 0.0)))
                    })
                    .on_hover_text(p.folder.display().to_string())
                    .clicked()
                    {
                        ask = Some(Ask::Switch(Some(p.folder.clone())));
                        ui.close();
                    }
                    if crate::theme::icon_text_button(
                        ui,
                        if p.pinned { "unpin" } else { "pin" },
                        "",
                        p.pinned,
                        if p.pinned { "Unpin" } else { "Pin to the front" },
                    )
                    .clicked()
                    {
                        ask = Some(Ask::Pin(p.folder.clone()));
                    }
                });
            }
        });
    }
    ui.separator();
    // Short labels of the same shape (QA-0002): the tooltips carry the explanation.
    if crate::ui::menu::item(ui, "plus", "New project…").on_hover_text("Starts an empty project in the default folder").clicked() {
        ask = Some(Ask::New);
        ui.close();
    }
    if crate::ui::menu::item(ui, "import", "Clone from Git…").on_hover_text("Downloads a repository and opens it as a project").clicked()
    {
        ask = Some(Ask::FromGit);
        ui.close();
    }
    if crate::ui::menu::item(ui, "open", "Open folder…").on_hover_text("Makes a folder of work you already have a project").clicked() {
        ask = Some(Ask::AddFolder);
        ui.close();
    }
    if let Some(more) = menu_more(ui, ws) {
        ask = Some(more);
    }
    ask
}

/// The rarer project actions: the end of the project menu, and the More menu beside Home's project list.
pub fn menu_more(ui: &mut egui::Ui, ws: &Workspace) -> Option<Ask> {
    let mut ask = None;
    if crate::ui::menu::item(ui, "open", "Open Godot game…")
        .on_hover_text("Pick the game's folder: it becomes a Kiln game where it is")
        .clicked()
    {
        ask = Some(Ask::ImportGodot);
        ui.close();
    }
    crate::theme::kit::menu_button(ui, "Godot games found", |ui| {
        let id = egui::Id::unique("kiln_found_games");
        let found: Vec<PathBuf> = ui
            .data(|d| d.get_temp::<(f64, Vec<PathBuf>)>(id))
            .filter(|(at, _)| ui.input(|i| i.time) - at < 5.0)
            .map(|c| c.1)
            .unwrap_or_else(|| {
                let list = crate::project::repo::folder::any_godot_games();
                let now = ui.input(|i| i.time);
                ui.data_mut(|d| d.insert_temp(id, (now, list.clone())));
                list
            });
        let new: Vec<&PathBuf> = found.iter().filter(|g| !ws.projects.iter().any(|p| g.starts_with(&p.folder))).collect();
        ui.set_min_width(240.0);
        if new.is_empty() {
            ui.label(egui::RichText::new("Every game found is already a project").color(crate::theme::TEXT_MUTED));
        }
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for game in new {
                let name =
                    godot_name(game).unwrap_or_else(|| game.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()));
                if crate::ui::menu::item(ui, "", &name).on_hover_text(game.display().to_string()).clicked() {
                    ask = Some(Ask::Import(game.clone()));
                    ui.close();
                }
            }
        });
    });
    if let Some(p) = ws.active()
        && crate::ui::menu::item(ui, "gear", "Project settings…").clicked()
    {
        ask = Some(Ask::Settings(p.folder.clone()));
        ui.close();
    }
    if crate::ui::menu::item(ui, "folder", "Change default folder…")
        .on_hover_text(format!("Change where files outside a project, and new projects, go. Now: {}", ws.root().display()))
        .clicked()
    {
        ask = Some(Ask::SaveRoot);
        ui.close();
    }
    ask
}

pub use crate::ui::egui_util::rgb;

#[cfg(test)]
#[path = "../../tests/unit/project/workspace/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/project/workspace/library.rs"]
mod library_tests;
