use crate::ui::dialog::{self, Dialog};
use crate::{theme, workspace};
use eframe::egui::{self, RichText};
use std::{
    collections::{HashMap, VecDeque},
    path::{Component, Path, PathBuf},
    sync::{Mutex, mpsc},
    thread::ThreadId,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Path(PathBuf),
    Library(PathBuf),
    Elsewhere,
    Cancel,
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub project: PathBuf,
    pub title: String,
    pub name: String,
    pub extensions: Vec<String>,
    pub folder_only: bool,
    /// The games in the project.
    pub games: Vec<PathBuf>,
    /// A module's own file, saved, and no export.
    pub own_file: bool,
    pub library: bool,
    pub module: String,
    pub folder: String,
    pub suggestions: Vec<(String, String)>,
    key: String,
    kinds: Vec<(&'static str, String)>,
}

struct Waiting {
    ask: Ask,
    reply: mpsc::Sender<Answer>,
}
struct Form {
    name: String,
    folder: String,
}

static QUEUE: Mutex<VecDeque<Waiting>> = Mutex::new(VecDeque::new());
static FORM: Mutex<Option<Form>> = Mutex::new(None);
static LAST: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn memory_file() -> Option<PathBuf> {
    // The last folder per project, module and file type is kept as a kind, so editing project folders still applies.
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("save_folders.json"))
}
fn remembered(key: &str) -> Option<String> {
    let mut last = LAST.lock().ok()?;
    last.get_or_insert_with(|| {
        memory_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    })
    .get(key)
    .cloned()
}
fn remember(key: String, value: String) {
    let _ = remembered(&key);
    if let Ok(mut last) = LAST.lock() {
        let all = last.get_or_insert_with(HashMap::new);
        all.insert(key, value);
        if let Some(file) = memory_file()
            && let Ok(bytes) = serde_json::to_vec(all)
        {
            let _ = crate::util::files::save_file(&file, &bytes);
        }
    }
}
static SCREEN_THREAD: Mutex<Option<ThreadId>> = Mutex::new(None);

pub fn on_screen_thread() {
    if let Ok(mut t) = SCREEN_THREAD.lock() {
        *t = Some(std::thread::current().id());
    }
}
pub fn is_screen_thread() -> bool {
    SCREEN_THREAD.lock().ok().and_then(|t| *t) == Some(std::thread::current().id())
}

pub fn slug(title: &str) -> String {
    crate::util::text::slug(title, "_", "files")
}

pub use super::layout::asset_base;

pub fn relative(project: &Path, folder: &Path) -> Option<String> {
    let rest = folder.strip_prefix(project).ok()?;
    if rest.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return None;
    }
    Some(rest.to_string_lossy().replace('\\', "/").trim_matches('/').to_string())
}

pub fn inside(project: &Path, folder: &str) -> anyhow::Result<PathBuf> {
    let folder = folder.trim().replace('\\', "/");
    if folder.starts_with('/') || folder.contains(':') {
        return Err(anyhow::anyhow!("Type a folder inside the project. For a folder somewhere else, use Somewhere else"));
    }
    let mut out = project.to_path_buf();
    for part in folder.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." {
            return Err(anyhow::anyhow!("The folder has to stay inside the project"));
        }
        out.push(part);
    }
    Ok(out)
}

pub fn with_extension(name: &str, extensions: &[String]) -> String {
    let lower = name.to_lowercase();
    match extensions.iter().find(|e| *e != "*") {
        Some(first) if !extensions.iter().any(|e| lower.ends_with(&format!(".{}", e.to_lowercase()))) => format!("{name}.{first}"),
        _ => name.to_string(),
    }
}

pub fn target(ask: &Ask, folder: &str, name: &str) -> anyhow::Result<PathBuf> {
    let dir = inside(&ask.project, folder)?;
    if ask.folder_only {
        return Ok(dir);
    }
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
        return Err(anyhow::anyhow!("Give the file a name without slashes"));
    }
    Ok(dir.join(with_extension(name, &ask.extensions)))
}

/// `path`, or beside it the first free one with a number: "hero.png", "hero_2.png".
pub fn free_file(path: &Path, gap: &str) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, rest) = match name.rfind('.') {
        Some(k) if k > 0 => name.split_at(k),
        _ => (name.as_str(), ""),
    };
    let taken = |stem: &str| path.with_file_name(format!("{stem}{rest}")).exists();
    path.with_file_name(format!("{}{rest}", crate::util::text::numbered_name(stem, gap, taken)))
}

pub fn describe(
    project: &Path,
    title: &str,
    name: &str,
    extensions: Vec<String>,
    folder_only: bool,
    wanted: Option<&Path>,
    module: &str,
) -> Ask {
    let extension = extensions
        .first()
        .filter(|e| *e != "*")
        .cloned()
        .or_else(|| name.rsplit_once('.').map(|p| p.1.to_string()))
        .unwrap_or_default()
        .to_lowercase();
    let extension = if folder_only { String::new() } else { extension };
    let own = super::layout::overrides(project);
    let kinds: Vec<(&'static str, String)> = super::layout::candidates(module, &extension, title, folder_only)
        .into_iter()
        .map(|key| (key, super::layout::folder(project, key, &own)))
        .collect();
    let own_file = !extension.is_empty() && crate::suite::MODULES.iter().any(|m| m.ext == extension);
    let key = format!("{}|{}|{}", project.display(), slug(module), if folder_only { "folder" } else { extension.as_str() });
    let last = remembered(&key).and_then(|saved| match saved.split_once(':') {
        Some(("kind", k)) => kinds.iter().find(|c| c.0 == k).map(|c| c.1.clone()),
        Some(("path", p)) => Some(p.to_string()),
        _ => None,
    });
    let asked = wanted.and_then(|w| relative(project, w)).filter(|w| !(own_file && w.is_empty()));
    let fallback = kinds.first().map_or_else(|| super::layout::folder(project, "docs", &own).replace("docs", ""), |k| k.1.clone());
    let folder = asked.or(last).unwrap_or(fallback);
    let mut suggestions: Vec<(String, String)> =
        kinds.iter().filter_map(|(k, f)| super::layout::kind(k).map(|found| (found.label.to_string(), f.clone()))).collect();
    suggestions.extend(super::layout::own_kinds(project));
    suggestions.push(("Project folder".to_string(), String::new()));
    if !suggestions.iter().any(|s| s.1 == folder) {
        suggestions.insert(0, (folder.clone(), folder.clone()));
    }
    let library = !own_file && module != "assets" && crate::suite::built("assets");
    Ask {
        module: module.to_string(),
        own_file,
        library,
        games: workspace::games_in(project),
        project: project.to_path_buf(),
        title: title.to_string(),
        name: name.to_string(),
        extensions,
        folder_only,
        folder,
        suggestions,
        key,
        kinds,
    }
}

pub fn request(ask: Ask) -> mpsc::Receiver<Answer> {
    let (reply, answer) = mpsc::channel();
    if let Ok(mut q) = QUEUE.lock() {
        q.push_back(Waiting { ask, reply });
    }
    if let Some(ctx) = super::ctx() {
        ctx.request_repaint();
    }
    answer
}

fn finish(answer: Answer, folder: &str) {
    let Some(done) = QUEUE.lock().ok().and_then(|mut q| q.pop_front()) else { return };
    if matches!(answer, Answer::Path(_)) {
        let value = done.ask.kinds.iter().find(|k| k.1 == folder).map_or_else(|| format!("path:{folder}"), |k| format!("kind:{}", k.0));
        remember(done.ask.key.clone(), value);
    }
    let _ = done.reply.send(answer);
    if let Ok(mut f) = FORM.lock() {
        *f = None;
    }
}

pub fn pending() -> Option<Ask> {
    QUEUE.lock().ok().and_then(|q| q.front().map(|w| w.ask.clone()))
}

#[cfg(test)]
pub fn window(ctx: &egui::Context) {
    window_for(ctx, |_| true);
}

pub fn window_for(ctx: &egui::Context, here: impl Fn(&str) -> bool) {
    let Some(ask) = pending().filter(|a| here(&a.module)) else { return };
    let Ok(mut slot) = FORM.lock() else { return };
    let form = slot.get_or_insert_with(|| Form { name: ask.name.clone(), folder: ask.folder.clone() });
    let project = ask.project.file_name().map_or_else(|| ask.project.display().to_string(), |n| n.to_string_lossy().into_owned());
    let mut answer: Option<Answer> = None;
    /// The buttons beside the main one.
    enum Extra {
        Elsewhere,
        Library,
        Replace,
    }
    // Where it would go, and whether a file is there.
    let mut place: Option<(PathBuf, bool)> = None;
    let mut extras = Vec::new();
    let title = match (ask.own_file, ask.games.is_empty()) {
        (true, _) => "Save as",
        (_, true) => "Save into project",
        _ => "Export",
    };
    let said = Dialog::new(title).id("kiln_save_into_project").wide().room(theme::ROW_H).show(ctx, |ui, buttons| {
        let what = if ask.title.is_empty() { format!("Into {project}") } else { format!("{} · {project}", ask.title) };
        ui.add(egui::Label::new(RichText::new(what).color(theme::TEXT_SECONDARY)).wrap());
        ui.add_space(8.0);
        if !ask.folder_only {
            ui.label(RichText::new("Name").small().color(theme::TEXT_MUTED));
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut form.name).id(egui::Id::unique("kiln_save_name")).desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
        }
        ui.label(RichText::new("Folder in the project").small().color(theme::TEXT_MUTED));
        ui.add(
            crate::theme::kit::TextEdit::singleline(&mut form.folder)
                .id(egui::Id::unique("kiln_save_folder"))
                .hint_text("the project folder itself")
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui| {
            for (label, at) in &ask.suggestions {
                let shown = if at.is_empty() { "the project folder itself" } else { at.as_str() };
                if crate::ui::usage::as_one("Folder row", || crate::theme::kit::selectable_label(ui, form.folder == *at, label.as_str()))
                    .on_hover_text(shown)
                    .clicked()
                {
                    form.folder = at.clone();
                }
            }
        });
        ui.label(RichText::new("Set where each kind of file goes in Project settings, under Folders.").small().color(theme::TEXT_MUTED));
        ui.add_space(8.0);
        let made = target(&ask, &form.folder, &form.name);
        let (exists, full) = match &made {
            Ok(path) => (!ask.folder_only && path.exists(), Some(path.clone())),
            Err(why) => {
                ui.add(egui::Label::new(RichText::new(format!("{why:#}")).color(theme::WARNING)).wrap());
                (false, None)
            }
        };
        if let Some(path) = &full {
            let shown = relative(&ask.project, path).unwrap_or_default();
            ui.add(
                egui::Label::new(RichText::new(format!("{project}/{shown}")).monospace().size(crate::theme::text::BODY).color(theme::TEXT))
                    .wrap(),
            );
            if exists {
                ui.add(egui::Label::new(RichText::new("A file with this name is already there.").color(theme::WARNING)).wrap());
            } else if ask.folder_only && std::fs::read_dir(path).is_ok_and(|mut d| d.next().is_some()) {
                ui.add(
                    egui::Label::new(
                        RichText::new("This folder has files. Any with the same names are replaced.").color(theme::TEXT_MUTED),
                    )
                    .wrap(),
                );
            }
        }
        let folder = full.as_deref().and_then(|path| if ask.folder_only { Some(path) } else { path.parent() });
        let in_game = folder.is_some_and(|folder| super::layout::in_a_game(&ask.project, &ask.games, folder));
        buttons.main(match (exists, in_game, ask.folder_only) {
            (true, ..) => "Keep both",
            (_, true, _) => "Add to Forge",
            (_, _, true) => "Save here",
            _ => "Save",
        });
        buttons.off_when(full.is_none(), "This name or folder cannot be used");
        let mut extra = |label, tip, what| {
            buttons.other(label, tip);
            extras.push(what);
        };
        let elsewhere = if ask.own_file { "Save to computer…" } else { "Export to computer…" };
        extra(elsewhere, "Pick any place on this computer", Extra::Elsewhere);
        if ask.library && full.is_some() {
            extra("Save to assets library", "Keeps it in this project's Assets, not as a loose file", Extra::Library);
        }
        if exists {
            extra("Replace", "Write over the file that is there", Extra::Replace);
        }
        place = full.map(|path| (path, exists));
    });
    match (said, place) {
        (dialog::Answer::Cancel, _) => answer = Some(Answer::Cancel),
        (dialog::Answer::Main, Some((path, true))) => answer = Some(Answer::Path(free_file(&path, "_"))),
        (dialog::Answer::Main, Some((path, false))) => answer = Some(Answer::Path(path)),
        (dialog::Answer::Other(i), place) => match (&extras[i], place) {
            (Extra::Elsewhere, _) => answer = Some(Answer::Elsewhere),
            (Extra::Library, _) => match super::inbox::open(&ask.project) {
                Ok(stage) => {
                    let path = target(&ask, "", &form.name).ok().and_then(|p| p.file_name().map(|n| stage.join(n)));
                    answer = Some(Answer::Library(if ask.folder_only { stage } else { path.unwrap_or(stage) }));
                }
                Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
            },
            (Extra::Replace, Some((path, _))) => answer = Some(Answer::Path(path)),
            _ => {}
        },
        _ => {}
    }
    let folder = form.folder.clone();
    drop(slot);
    if let Some(a) = answer {
        let hide = match &a {
            Answer::Path(path) => {
                super::layout::newly_made_outside_the_game(&ask.project, if ask.folder_only { path } else { path.parent().unwrap_or(path) })
            }
            _ => None,
        };
        if let Answer::Path(path) = &a
            && let Some(parent) = if ask.folder_only { Some(path.as_path()) } else { path.parent() }
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            crate::modules::notify(crate::modules::Level::Error, format!("Could not make {}: {e}", parent.display()));
            return;
        }
        if let Some(top) = hide {
            let _ = std::fs::write(top.join(".gdignore"), "");
        }
        finish(a, &folder);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/files/place/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/ui/files/place/window_test.rs"]
mod window_test;
