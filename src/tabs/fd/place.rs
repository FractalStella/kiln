use crate::{theme, workspace};
use eframe::egui::{self, RichText};
use std::{collections::{HashMap, VecDeque}, path::{Component, Path, PathBuf}, sync::{mpsc, Mutex}, thread::ThreadId};

#[derive(Clone, Debug, PartialEq)]
pub enum Answer { Path(PathBuf), Elsewhere, Cancel }

#[derive(Clone, Debug)]
pub struct Ask {
    pub project: PathBuf,
    pub title: String,
    pub name: String,
    pub extensions: Vec<String>,
    pub folder_only: bool,
    pub game: bool,
    pub folder: String,
    pub suggestions: Vec<(String, String)>,
    key: String,
    kinds: Vec<(&'static str, String)>,
}

struct Waiting { ask: Ask, reply: mpsc::Sender<Answer> }
struct Form { name: String, folder: String, focus: bool }

static QUEUE: Mutex<VecDeque<Waiting>> = Mutex::new(VecDeque::new());
static FORM: Mutex<Option<Form>> = Mutex::new(None);
static LAST: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn memory_file() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test)).map(|d| d.join("save_folders.json")) }
fn remembered(key: &str) -> Option<String> {
    let mut last = LAST.lock().ok()?;
    last.get_or_insert_with(|| memory_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()).get(key).cloned()
}
fn remember(key: String, value: String) {
    let _ = remembered(&key);
    if let Ok(mut last) = LAST.lock() {
        let all = last.get_or_insert_with(HashMap::new); all.insert(key, value);
        if let Some(file) = memory_file() && let Ok(bytes) = serde_json::to_vec(all) { let _ = crate::project::write_bytes_atomic(&file, &bytes); }
    }
}
static SCREEN_THREAD: Mutex<Option<ThreadId>> = Mutex::new(None);

pub fn on_screen_thread() { if let Ok(mut t) = SCREEN_THREAD.lock() { *t = Some(std::thread::current().id()); } }
pub fn is_screen_thread() -> bool { SCREEN_THREAD.lock().ok().and_then(|t| *t) == Some(std::thread::current().id()) }

pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() { if c.is_ascii_alphanumeric() { out.push(c.to_ascii_lowercase()); } else if !out.is_empty() && !out.ends_with('_') { out.push('_'); } }
    let out = out.trim_end_matches('_').to_string(); if out.is_empty() { "files".into() } else { out }
}

pub use super::layout::asset_base;

pub fn relative(project: &Path, folder: &Path) -> Option<String> {
    let rest = folder.strip_prefix(project).ok()?;
    if rest.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) { return None; }
    Some(rest.to_string_lossy().replace('\\', "/").trim_matches('/').to_string())
}

pub fn inside(project: &Path, folder: &str) -> Result<PathBuf, String> {
    let folder = folder.trim().replace('\\', "/");
    if folder.starts_with('/') || folder.contains(':') { return Err("Type a folder inside the project. For a folder somewhere else, use Somewhere else".into()); }
    let mut out = project.to_path_buf();
    for part in folder.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." { return Err("The folder has to stay inside the project".into()); }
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

pub fn target(ask: &Ask, folder: &str, name: &str) -> Result<PathBuf, String> {
    let dir = inside(&ask.project, folder)?;
    if ask.folder_only { return Ok(dir); }
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) { return Err("Give the file a name without slashes".into()); }
    Ok(dir.join(with_extension(name, &ask.extensions)))
}

pub fn numbered(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, rest) = match name.rfind('.') { Some(k) if k > 0 => name.split_at(k), _ => (name.as_str(), "") };
    (2..10_000).map(|n| path.with_file_name(format!("{stem}_{n}{rest}"))).find(|p| !p.exists()).unwrap_or_else(|| path.to_path_buf())
}

pub fn describe(project: &Path, title: &str, name: &str, extensions: Vec<String>, folder_only: bool, wanted: Option<&Path>, module: &str) -> Ask {
    let extension = extensions.first().filter(|e| *e != "*").cloned().or_else(|| name.rsplit_once('.').map(|p| p.1.to_string())).unwrap_or_default().to_lowercase();
    let extension = if folder_only { String::new() } else { extension };
    let own = super::layout::overrides(project);
    let kinds: Vec<(&'static str, String)> = super::layout::candidates(module, &extension, title, folder_only).into_iter().map(|key| (key, super::layout::folder(project, key, &own))).collect();
    let module_file = !extension.is_empty() && crate::suite::MODULES.iter().any(|m| m.ext == extension);
    let key = format!("{}|{}|{}", project.display(), slug(module), if folder_only { "folder" } else { extension.as_str() });
    let last = remembered(&key).and_then(|saved| match saved.split_once(':') {
        Some(("kind", k)) => kinds.iter().find(|c| c.0 == k).map(|c| c.1.clone()),
        Some(("path", p)) => Some(p.to_string()),
        _ => None,
    });
    let asked = wanted.and_then(|w| relative(project, w)).filter(|w| !(module_file && w.is_empty()));
    let fallback = kinds.first().map_or_else(|| super::layout::folder(project, "docs", &own).replace("docs", ""), |k| k.1.clone());
    let folder = asked.or(last).unwrap_or(fallback);
    let mut suggestions: Vec<(String, String)> = kinds.iter().filter_map(|(k, f)| super::layout::kind(k).map(|found| (found.label.to_string(), f.clone()))).collect();
    suggestions.push(("Project folder".to_string(), String::new()));
    if !suggestions.iter().any(|s| s.1 == folder) { suggestions.insert(0, (folder.clone(), folder.clone())); }
    Ask { game: !workspace::games_in(project).is_empty(), project: project.to_path_buf(), title: title.to_string(), name: name.to_string(), extensions, folder_only, folder, suggestions, key, kinds }
}

pub fn request(ask: Ask) -> mpsc::Receiver<Answer> {
    let (reply, answer) = mpsc::channel();
    if let Ok(mut q) = QUEUE.lock() { q.push_back(Waiting { ask, reply }); }
    if let Some(ctx) = super::ctx() { ctx.request_repaint(); }
    answer
}

fn finish(answer: Answer, folder: &str) {
    let Some(done) = QUEUE.lock().ok().and_then(|mut q| q.pop_front()) else { return };
    if matches!(answer, Answer::Path(_)) {
        let value = done.ask.kinds.iter().find(|k| k.1 == folder).map_or_else(|| format!("path:{folder}"), |k| format!("kind:{}", k.0));
        remember(done.ask.key.clone(), value);
    }
    let _ = done.reply.send(answer);
    if let Ok(mut f) = FORM.lock() { *f = None; }
}

pub fn pending() -> Option<Ask> { QUEUE.lock().ok().and_then(|q| q.front().map(|w| w.ask.clone())) }

pub fn window(ctx: &egui::Context) {
    let Some(ask) = pending() else { return };
    let Ok(mut slot) = FORM.lock() else { return };
    let form = slot.get_or_insert_with(|| Form { name: ask.name.clone(), folder: ask.folder.clone(), focus: true });
    let project = ask.project.file_name().map_or_else(|| ask.project.display().to_string(), |n| n.to_string_lossy().into_owned());
    let mut answer: Option<Answer> = None;
    egui::Modal::new(egui::Id::new("kiln_save_into_project")).show(ctx, |ui| {
        theme::window_heat(ui);
        ui.set_width((ctx.content_rect().width() - 80.0).clamp(300.0, 480.0));
        let game = ask.game;
        ui.heading(if game { "Export" } else { "Save into project" });
        let what = if ask.title.is_empty() { format!("Into {project}") } else { format!("{} · {project}", ask.title) };
        ui.add(egui::Label::new(RichText::new(what).color(theme::BONE2)).wrap());
        ui.add_space(8.0);
        if !ask.folder_only {
            ui.label(RichText::new("Name").small().color(theme::BONE3));
            let name = ui.add(egui::TextEdit::singleline(&mut form.name).id(egui::Id::new("kiln_save_name")).desired_width(f32::INFINITY));
            if form.focus { name.request_focus(); }
            ui.add_space(6.0);
        }
        form.focus = false;
        ui.label(RichText::new("Folder in the project").small().color(theme::BONE3));
        ui.add(egui::TextEdit::singleline(&mut form.folder).id(egui::Id::new("kiln_save_folder")).hint_text("the project folder itself").desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| { for (label, at) in &ask.suggestions { let shown = if at.is_empty() { "the project folder itself" } else { at.as_str() }; if ui.selectable_label(form.folder == *at, label.as_str()).on_hover_text(shown).clicked() { form.folder = at.clone(); } } });
        ui.label(RichText::new("Set where each kind of file goes in Project settings, under Folders.").small().color(theme::BONE3));
        ui.add_space(8.0);
        let made = target(&ask, &form.folder, &form.name);
        let (exists, full) = match &made {
            Ok(path) => (!ask.folder_only && path.exists(), Some(path.clone())),
            Err(why) => { ui.add(egui::Label::new(RichText::new(why).color(theme::WARN)).wrap()); (false, None) }
        };
        if let Some(path) = &full {
            let shown = relative(&ask.project, path).unwrap_or_default();
            ui.add(egui::Label::new(RichText::new(format!("{project}/{shown}")).monospace().size(11.5).color(theme::EMBER_HI)).wrap());
            if exists { ui.add(egui::Label::new(RichText::new("A file with this name is already there.").color(theme::WARN)).wrap()); }
            else if ask.folder_only && std::fs::read_dir(path).is_ok_and(|mut d| d.next().is_some()) { ui.add(egui::Label::new(RichText::new("This folder has files. Any with the same names are replaced.").color(theme::BONE3)).wrap()); }
        }
        ui.add_space(10.0);
        let enter = theme::enter_ctx(ui.ctx()) && full.is_some();
        ui.horizontal_wrapped(|ui| {
            if let Some(path) = &full {
                if exists {
                    if ui.add(crate::theme::main_button("Keep both")).on_hover_text("Save under a new numbered name (Enter)").clicked() || enter { answer = Some(Answer::Path(numbered(path))); }
                    if ui.button(RichText::new("Replace").color(theme::DANGER)).on_hover_text("Write over the file that is there").clicked() { answer = Some(Answer::Path(path.clone())); }
                } else if ui.button(RichText::new(if game { format!("Add to Forge: {project}") } else if ask.folder_only { "Save here".to_string() } else { "Save".to_string() }).strong()).on_hover_text("Puts it in the folder shown above (Enter)").clicked() || enter { answer = Some(Answer::Path(path.clone())); }
            }
            if ui.button("Export to computer…").on_hover_text("Pick any place on this computer").clicked() { answer = Some(Answer::Elsewhere); }
            if ui.button("Cancel").clicked() || theme::esc_pressed(ui.ctx()) { answer = Some(Answer::Cancel); }
        });
    });
    let folder = form.folder.clone();
    drop(slot);
    if let Some(a) = answer {
        let hide = match &a { Answer::Path(path) => super::layout::newly_made_outside_the_game(&ask.project, if ask.folder_only { path } else { path.parent().unwrap_or(path) }), _ => None };
        if let Answer::Path(path) = &a && let Some(parent) = if ask.folder_only { Some(path.as_path()) } else { path.parent() } && let Err(e) = std::fs::create_dir_all(parent) { crate::tabs::notify(crate::tabs::Level::Error, format!("Could not make {}: {e}", parent.display())); return; }
        if let Some(top) = hide { let _ = std::fs::write(top.join(".gdignore"), ""); }
        finish(a, &folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-place-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }

    #[test] fn exports_go_by_kind_and_module_files_to_source() {
        let project = temp("plain");
        let ask = describe(&project, "Export", "art.png", vec!["png".into()], false, None, "paint");
        assert_eq!(ask.folder, "assets/sprites"); assert!(ask.suggestions.iter().any(|s| s == &("UI".to_string(), "assets/ui".to_string())));
        assert_eq!(target(&ask, &ask.folder, "art.png").unwrap(), project.join("assets/sprites/art.png"));
        assert_eq!(describe(&project, "", "x.kpaint", vec!["kpaint".into()], false, Some(&project), "paint").folder, "source/art");
        std::fs::create_dir_all(project.join("art/mine")).unwrap();
        assert_eq!(describe(&project, "", "x.kpaint", vec!["kpaint".into()], false, Some(&project.join("art/mine")), "paint").folder, "art/mine", "Save As beside the open file stays beside it");
        let _ = std::fs::remove_dir_all(project);
    }
    #[test] fn a_project_with_a_game_keeps_assets_where_the_game_can_see_them() {
        let project = temp("game"); std::fs::create_dir_all(project.join("MyGame")).unwrap(); std::fs::write(project.join("MyGame/project.godot"), "config_version=5\n").unwrap();
        assert_eq!(describe(&project, "", "a.png", vec![], false, None, "paint").folder, "MyGame/assets/sprites");
        assert_eq!(super::super::res_prefix(&project.join("MyGame/assets/sprites")), "res://assets/sprites/");
        assert_eq!(describe(&project, "", "", vec![], true, Some(&project.join("MyGame")), "scenes").folder, "MyGame");
        assert_eq!(describe(&project, "", "", vec![], true, Some(Path::new("/somewhere/else")), "particles").folder, "MyGame/assets/effects", "a folder outside the project is ignored");
        let _ = std::fs::remove_dir_all(project);
    }
    #[test] fn names_and_folders_stay_inside_the_project() {
        let project = temp("safe"); let ask = describe(&project, "", "", vec!["png".into(), "jpg".into()], false, None, "paint");
        for bad in ["../out", "a/../../out", "/etc", "C:/Windows"] { assert!(inside(&project, bad).is_err(), "{bad}"); }
        for bad in ["", "..", "a/b", "a\\b"] { assert!(target(&ask, "art", bad).is_err(), "{bad:?}"); }
        assert_eq!(target(&ask, "art//x/", "photo.JPG").unwrap(), project.join("art/x/photo.JPG"));
        assert_eq!(target(&ask, "", "photo").unwrap(), project.join("photo.png"));
        assert_eq!(with_extension("story.kmus.json", &[]), "story.kmus.json");
        let _ = std::fs::remove_dir_all(project);
    }
    #[test] fn nothing_is_replaced_without_asking() {
        let d = temp("num"); std::fs::write(d.join("a.png"), "1").unwrap(); std::fs::write(d.join("a_2.png"), "2").unwrap();
        assert_eq!(numbered(&d.join("a.png")), d.join("a_3.png"));
        std::fs::write(d.join("dialogue.ink"), "x").unwrap(); assert_eq!(numbered(&d.join("dialogue.ink")), d.join("dialogue_2.ink"));
        let _ = std::fs::remove_dir_all(d);
    }
}

#[cfg(test)]
mod window_test {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    #[test] #[ignore] fn e2e_save_window_puts_files_in_the_project() {
        let project = std::env::temp_dir().join(format!("kiln-savewin-{}", std::process::id())); let _ = std::fs::remove_dir_all(&project); std::fs::create_dir_all(&project).unwrap();
        struct Reset; impl Drop for Reset { fn drop(&mut self) { crate::workspace::announce(&Default::default()); } } let _reset = Reset;
        crate::workspace::announce(&crate::workspace::Workspace { current: Some(project.clone()), ..Default::default() });
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 600.0)).build_ui(|ui| window(ui.ctx()));
        let ask = || std::thread::spawn(|| crate::tabs::fd::Dialog::new().set_title("Export the picture").set_file_name("art.png").add_filter("PNG", &["png"]).save_file());
        let shown = |h: &mut Harness| { for _ in 0..200 { h.run_steps(2); if h.query_all_by_label("Export to computer…").next().is_some() { return; } std::thread::sleep(std::time::Duration::from_millis(10)); } panic!("the window did not open"); };
        let first = ask(); shown(&mut h); h.run_steps(3);
        assert!(h.query_all_by_label_contains("/assets/").next().is_some(), "the full place is shown");
        h.get_by_label("Save").click(); h.run_steps(4);
        let path = first.join().unwrap().expect("saved"); assert!(path == project.join("assets/sprites/art.png"), "{}", path.display()); assert!(path.parent().unwrap().is_dir());
        std::fs::write(&path, "first").unwrap();
        let second = ask(); shown(&mut h); h.run_steps(3);
        assert!(h.query_all_by_label("Save").next().is_none(), "a plain Save is not offered over a file"); h.get_by_label("Keep both").click(); h.run_steps(4);
        assert_eq!(second.join().unwrap().unwrap(), path.with_file_name("art_2.png")); assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
        let third = ask(); shown(&mut h); h.run_steps(3); h.get_by_label("Replace").click(); h.run_steps(4); assert_eq!(third.join().unwrap(), Some(path.clone()));
        let fourth = ask(); shown(&mut h); h.run_steps(3); h.get_by_label("Cancel").click(); h.run_steps(4); assert_eq!(fourth.join().unwrap(), None);
        let folder = std::thread::spawn(|| crate::tabs::fd::Dialog::new().set_title("Folder for the sheet").export_folder()); shown(&mut h); h.run_steps(3); h.get_by_label("Project folder").click(); h.run_steps(3); h.get_by_label("Save here").click(); h.run_steps(4); assert_eq!(folder.join().unwrap(), Some(project.clone()));
        assert!(pending().is_none()); let _ = std::fs::remove_dir_all(project);
    }
}
