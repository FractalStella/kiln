use super::*;
use std::time::SystemTime;

pub(super) const SORTS: [&str; 3] = ["Name", "Kind", "Newest first"];

#[derive(Clone, Default)]
pub struct LibState {
    pub sort: u8,
    pub back: Vec<String>,
    pub forward: Vec<String>,
    pub favorites: Vec<String>,
    pub favorites_for: Option<PathBuf>,
    pub wanted: Vec<String>,
    pub asked: HashMap<String, u8>,
    pub asked_at: Option<Instant>,
}

pub(super) fn can_preview(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "tres" | "res" | "material" | "mesh" | "obj" | "glb" | "gltf" | "fbx"))
}

pub(super) fn scene_thumb(project: &Path, relative: &str) -> Option<String> {
    let name: String = format!(".kiln/thumbs/{}.png", relative.trim_start_matches("res://").replace('/', "__"));
    if project.join(&name).is_file() {
        Some(format!("res://{name}"))
    } else {
        None
    }
}

pub(super) fn modified(path: &Path) -> SystemTime {
    path.metadata().and_then(|data| data.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}

fn quoted_uid(text: &str) -> Option<String> {
    let start: usize = text.find("uid=\"uid://")? + 5;
    let length: usize = text[start..].find('"')?;
    Some(text[start..start + length].to_string())
}

pub(super) fn uid_of(path: &Path) -> Option<String> {
    let sidecar: PathBuf = PathBuf::from(format!("{}.uid", path.display()));
    if let Ok(text) = std::fs::read_to_string(sidecar) {
        return Some(text.trim().to_string());
    }
    let imported: PathBuf = PathBuf::from(format!("{}.import", path.display()));
    if let Ok(text) = std::fs::read_to_string(imported) {
        return quoted_uid(&text);
    }
    if !path.extension().is_some_and(|extension| extension == "tscn" || extension == "tres") {
        return None;
    }
    let text: String = std::fs::read_to_string(path).ok()?;
    quoted_uid(text.lines().next()?)
}

pub(super) fn without_header_uid(text: &str) -> String {
    let (head, rest): (&str, &str) = text.split_once('\n').unwrap_or((text, ""));
    let Some(uid) = quoted_uid(head) else { return text.to_string() };
    format!("{}\n{rest}", head.replace(&format!(" uid=\"{uid}\""), ""))
}

pub(super) fn copy_name(path: &Path) -> PathBuf {
    let stem: String = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let extension: String = path.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    (1..1000)
        .map(|n| path.with_file_name(if n == 1 { format!("{stem}_copy{extension}") } else { format!("{stem}_copy{n}{extension}") }))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| path.with_file_name(format!("{stem}_copy_more{extension}")))
}

fn duplicate(path: &Path) -> std::io::Result<PathBuf> {
    let target: PathBuf = copy_name(path);
    if path.extension().is_some_and(|extension| extension == "tscn" || extension == "tres") {
        std::fs::write(&target, without_header_uid(&std::fs::read_to_string(path)?))?;
    } else {
        std::fs::copy(path, &target)?;
        super::scripts::ensure_uid(&target);
    }
    Ok(target)
}

fn favorites_file(project: &Path) -> PathBuf {
    project.join(".kiln").join("favorites.txt")
}

impl Engine {
    pub(super) fn load_favorites(&mut self, project: &Path) {
        if self.xf.x.lib.favorites_for.as_deref() == Some(project) {
            return;
        }
        let text: String = std::fs::read_to_string(favorites_file(project)).unwrap_or_default();
        self.xf.x.lib.favorites = text.lines().filter(|line| !line.is_empty()).map(String::from).collect();
        self.xf.x.lib.favorites_for = Some(project.to_path_buf());
    }

    pub(super) fn toggle_favorite(&mut self, project: &Path, res: &str) {
        self.load_favorites(project);
        let list: &mut Vec<String> = &mut self.xf.x.lib.favorites;
        match list.iter().position(|entry| entry == res) {
            Some(at) => {
                list.remove(at);
            }
            None => list.push(res.to_string()),
        }
        let text: String = list.join("\n");
        let file: PathBuf = favorites_file(project);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Err(error) = std::fs::write(file, text) {
            notify(Level::Error, format!("Could not keep the favorite: {error}"));
        }
    }

    pub(super) fn duplicate_file(&mut self, path: &Path) {
        match duplicate(path) {
            Ok(copy) => {
                self.record_created(&[copy.clone()]);
                self.file_sel = Some(copy);
                self.scan_files();
            }
            Err(error) => notify(Level::Error, format!("Could not copy: {error}")),
        }
    }

    pub(super) fn request_thumbnails(&mut self) {
        if self.xf.x.lib.wanted.is_empty() || self.playing || !self.host.as_ref().is_some_and(|h| h.is_ready()) {
            return;
        }
        if self.xf.x.lib.asked_at.is_some_and(|at| at.elapsed() < Duration::from_millis(900)) {
            return;
        }
        self.xf.x.lib.asked_at = Some(Instant::now());
        let mut batch: Vec<String> = vec![];
        for res in std::mem::take(&mut self.xf.x.lib.wanted) {
            let tries: &mut u8 = self.xf.x.lib.asked.entry(res.clone()).or_insert(0);
            if *tries < 6 && batch.len() < 24 {
                *tries += 1;
                batch.push(res);
            }
        }
        if !batch.is_empty() {
            self.call("make_thumbs", json!([batch]), Rk::Quiet);
        }
    }

    pub(super) fn library_history_buttons(&mut self, ui: &mut egui::Ui, project: &Path) {
        let can_back: bool = !self.xf.x.lib.back.is_empty();
        let can_forward: bool = !self.xf.x.lib.forward.is_empty();
        if ui.add_enabled(can_back, egui::Button::new("‹").min_size(egui::vec2(30.0, 22.0))).on_hover_text("Back to the folder before").clicked() {
            if let Some(dir) = self.xf.x.lib.back.pop() {
                let here: String = std::mem::replace(&mut self.xf.x.lib_dir, dir);
                self.xf.x.lib.forward.push(here);
            }
        }
        if ui.add_enabled(can_forward, egui::Button::new("›").min_size(egui::vec2(30.0, 22.0))).on_hover_text("Forward again").clicked() {
            if let Some(dir) = self.xf.x.lib.forward.pop() {
                let here: String = std::mem::replace(&mut self.xf.x.lib_dir, dir);
                self.xf.x.lib.back.push(here);
            }
        }
        self.load_favorites(project);
        let favorites: Vec<String> = self.xf.x.lib.favorites.clone();
        let mut chosen: Option<String> = None;
        ui.menu_button("★", |ui| {
            if favorites.is_empty() {
                ui.label("Right-click a file or folder to add it here");
            }
            for res in &favorites {
                if ui.button(res.trim_start_matches("res://")).clicked() {
                    chosen = Some(res.clone());
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Favorites");
        if let Some(res) = chosen {
            let relative: String = res.trim_start_matches("res://").to_string();
            let target: PathBuf = project.join(&relative);
            if target.is_dir() {
                self.library_go(&relative);
            } else {
                let parent: String = relative.rsplit_once('/').map(|parts| parts.0.to_string()).unwrap_or_default();
                self.library_go(&parent);
                self.file_sel = Some(target);
            }
            self.xf.lib_q.clear();
            self.xf.lib_tab = 0;
        }
        egui::ComboBox::from_id_salt("lib_sort").selected_text(SORTS[(self.xf.x.lib.sort as usize).min(2)]).width(96.0).show_ui(ui, |ui| {
            for (index, name) in SORTS.iter().enumerate() {
                if ui.selectable_value(&mut self.xf.x.lib.sort, index as u8, *name).clicked() {
                    self.xf.x.lib_cache = None;
                }
            }
        });
    }
}
