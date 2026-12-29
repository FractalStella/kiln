//! What is left of projects here: the game of a project, its list of files, shared libraries and the project menu. The
//! project itself, the list of projects and the open documents are in `project/`.
use crate::suite;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

// Part 3 of Projects (its game) moves this.
impl Workspace {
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
