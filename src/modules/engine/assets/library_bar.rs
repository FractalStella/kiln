use super::library::CHIPS;
use super::*;
use eframe::egui::{Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

const CHIP_ORDER: [u8; 9] = [0, 2, 1, 3, 4, 5, 6, 7, 9];

pub(super) fn checker(painter: &egui::Painter, area: Rect) {
    painter.rect_filled(area, 4.0, theme::INK0);
    let side = (area.width() / 10.0).clamp(7.0, 14.0);
    let inner = area.shrink(2.0);
    let (columns, rows) = ((inner.width() / side).ceil() as usize, (inner.height() / side).ceil() as usize);
    for row in 0..rows.min(24) {
        for column in 0..columns.min(24) {
            if (row + column) % 2 != 0 {
                continue;
            }
            let cell = Rect::from_min_size(inner.min + vec2(column as f32 * side, row as f32 * side), vec2(side, side)).intersect(inner);
            painter.rect_filled(cell, 0.0, theme::INK2);
        }
    }
}

pub(super) fn picture_size(path: &Path) -> Option<(u32, u32)> {
    type Seen = std::collections::HashMap<PathBuf, (std::time::SystemTime, Option<(u32, u32)>)>;
    static SEEN: std::sync::LazyLock<std::sync::Mutex<Seen>> = std::sync::LazyLock::new(Default::default);
    let modified = super::libx::modified(path);
    let mut seen = SEEN.lock().ok()?;
    if let Some((when, size)) = seen.get(path) {
        if *when == modified {
            return *size;
        }
    }
    if seen.len() > 4000 {
        seen.clear();
    }
    let size = image::image_dimensions(path).ok();
    seen.insert(path.to_path_buf(), (modified, size));
    size
}

pub(super) fn users_of(files: &[(PathBuf, usize, bool)], target: &Path, resource: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for (path, _, is_dir) in files {
        if *is_dir || path == target {
            continue;
        }
        if !path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e, "tscn" | "tres" | "gd" | "cs" | "kn" | "gdshader" | "godot"))
        {
            continue;
        }
        if std::fs::metadata(path).map_or(true, |meta| meta.len() > 2_000_000) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        if text.contains(&format!("\"{resource}\"")) || text.contains(&format!("'{resource}'")) {
            let name = if path.extension().is_some_and(|e| e == "godot") {
                "the game settings".to_string()
            } else {
                path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if names.len() >= 40 {
            break;
        }
    }
    names
}

fn view_toggle(ui: &mut egui::Ui, view: &mut u8) {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
    let grid = *view == 0;
    let text = if grid { "Show as a list" } else { "Show as a grid" };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if grid { "List" } else { "Grid" }));
    let painter = ui.painter();
    painter.rect_filled(rect, 5.0, if response.hovered() { theme::INK3 } else { theme::INK2 });
    let colour = theme::BONE2;
    if grid {
        for x in [-3.5, 3.5] {
            for y in [-3.5, 3.5] {
                painter.rect_stroke(
                    Rect::from_center_size(rect.center() + vec2(x, y), vec2(5.0, 5.0)),
                    1.0,
                    Stroke::new(1.3, colour),
                    StrokeKind::Middle,
                );
            }
        }
    } else {
        for y in [-4.0, 0.0, 4.0] {
            painter.circle_filled(rect.center() + vec2(-5.0, y), 1.2, colour);
            painter.line_segment([rect.center() + vec2(-2.0, y), rect.center() + vec2(6.0, y)], Stroke::new(1.3, colour));
        }
    }
    if response.on_hover_text(text).clicked() {
        *view = u8::from(grid);
    }
}

impl Engine {
    fn library_back(&mut self, ui: &mut egui::Ui) {
        let can = !self.xf.x.lib.back.is_empty() || !self.xf.x.lib_dir.is_empty();
        if ui
            .add_enabled(can, egui::Button::new("‹").min_size(vec2(28.0, 26.0)))
            .on_disabled_hover_text("Nothing to go back to")
            .on_hover_text("Back to the folder before")
            .clicked()
        {
            if let Some(dir) = self.xf.x.lib.back.pop() {
                let here = std::mem::replace(&mut self.xf.x.lib_dir, dir);
                self.xf.x.lib.forward.push(here);
            } else {
                let up = self.xf.x.lib_dir.rsplit_once('/').map(|(parent, _)| parent.to_string()).unwrap_or_default();
                self.library_go(&up);
            }
        }
    }

    fn library_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, project: &Path) {
        ui.menu_button("⋯", |ui| {
            if ui
                .add_enabled(!self.xf.x.lib.forward.is_empty(), egui::Button::new("Forward again"))
                .on_disabled_hover_text("Nothing to go forward to")
                .clicked()
            {
                if let Some(dir) = self.xf.x.lib.forward.pop() {
                    let here = std::mem::replace(&mut self.xf.x.lib_dir, dir);
                    self.xf.x.lib.back.push(here);
                }
                ui.close();
            }
            self.load_favorites(project);
            let favorites = self.xf.x.lib.favorites.clone();
            ui.menu_button("★ Favourites", |ui| {
                if favorites.is_empty() {
                    ui.label("Right-click a file or folder to add it here");
                }
                for resource in &favorites {
                    if crate::theme::btn_any(ui, resource.trim_start_matches("res://")).clicked() {
                        self.library_show(project, resource, acts);
                        ui.close();
                    }
                }
            });
            ui.separator();
            if crate::theme::btn(ui, "Search text…").on_hover_text("Find text in every script and scene  Ctrl+Shift+F").clicked() {
                acts.push(Act::Dlg(Dlg::FindFiles { q: String::new(), results: vec![] }));
                ui.close();
            }
            if crate::theme::btn(ui, "Asset library…")
                .on_hover_text("Browse community add-ons and install them into this project")
                .clicked()
            {
                self.xf.x.assets.open = true;
                ui.close();
            }
            ui.separator();
            ui.menu_button("Sort by", |ui| {
                for (index, name) in super::libx::SORTS.iter().enumerate() {
                    if ui.radio(self.xf.x.lib.sort as usize == index, *name).clicked() {
                        self.xf.x.lib.sort = index as u8;
                        self.xf.x.lib_cache = None;
                        ui.close();
                    }
                }
            });
            ui.checkbox(&mut self.xf.x.lib_tree, "Folders beside the files");
            let mut internal: bool = super::library::SHOW_INTERNAL.load(std::sync::atomic::Ordering::Relaxed);
            if ui
                .checkbox(&mut internal, "Show Kiln's own files")
                .on_hover_text("The kiln folder and story sources (.kdlg) are Kiln's working files, hidden unless you want them")
                .changed()
            {
                super::library::SHOW_INTERNAL.store(internal, std::sync::atomic::Ordering::Relaxed);
            }
            if self.xf.lib_view == 0 {
                ui.horizontal(|ui| {
                    ui.label("Picture size");
                    ui.add(egui::Slider::new(&mut self.xf.lib_size, 56.0..=200.0).show_value(false))
                        .on_hover_text("Ctrl+scroll does this too");
                });
            }
        })
        .response
        .on_hover_text("Search text, asset library, sorting and more");
    }

    fn library_new(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, here: &Path) {
        let button = egui::Button::new(RichText::new("+ New").font(FontId::new(12.0, theme::semibold())).color(theme::BONE))
            .fill(theme::INK3)
            .min_size(vec2(0.0, 26.0));
        egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            super::library::new_scene_menu(ui, here, acts);
            ui.separator();
            if crate::theme::btn(ui, "Folder...").clicked() {
                acts.push(Act::Dlg(Dlg::NewFolder { dir: here.to_path_buf(), name: "folder".into() }));
                ui.close();
            }
            self.add_editor_menu(ui);
            if crate::theme::btn(ui, "Script...").on_hover_text("Write a new script in Ember or GDScript").clicked() {
                acts.push(Act::NewScript(None));
                ui.close();
            }
            if crate::theme::btn(ui, "Shader (code)").on_hover_text("A text shader with a live preview").clicked() {
                if let Some(file) = self.new_text_shader(here) {
                    acts.push(Act::OpenFile(file));
                }
                ui.close();
            }
            if crate::theme::btn(ui, "Visual shader (nodes)").on_hover_text("Build a shader by wiring nodes").clicked() {
                self.new_visual_shader(here);
                ui.close();
            }
        });
    }

    fn library_chips(&mut self, ui: &mut egui::Ui, content: bool) {
        let items: Vec<(u8, &str, &str)> = CHIP_ORDER
            .iter()
            .filter(|index| content || !matches!(**index, 6 | 7))
            .map(|index| (*index, CHIPS[*index as usize].0, CHIPS[*index as usize].1))
            .collect();
        theme::segmented(ui, &mut self.xf.lib_tab, &items);
    }

    pub(super) fn library_toolbar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, project: &Path, content: bool, here: &Path) {
        let mut query = self.xf.lib_q.clone();
        let wide = ui.available_width() >= if content { 1180.0 } else { 1040.0 };
        let crumbs = !matches!(self.xf.lib_tab, 6 | 7 | 9);
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.library_new(ui, acts, here);
                if theme::quiet_button(ui, "Import", "Import new pictures and sounds").clicked() {
                    acts.push(Act::Reimport);
                }
                self.library_more(ui, acts, project);
                view_toggle(ui, &mut self.xf.lib_view);
                if wide {
                    self.library_chips(ui, content);
                }
                let room = if wide { 160.0 } else { (ui.available_width() * 0.45).clamp(70.0, 220.0) };
                ui.add(egui::TextEdit::singleline(&mut query).hint_text("Find files: name, *.png").desired_width(room));
                if ui.available_width() > 90.0 {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        self.library_back(ui);
                        if crumbs {
                            egui::ScrollArea::horizontal()
                                .id_salt("lib_crumb_scroll")
                                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                .stick_to_right(true)
                                .show(ui, |ui| ui.horizontal(|ui| self.library_crumbs(ui, acts)));
                        }
                    });
                }
            });
        });
        if !wide {
            self.library_chips(ui, content);
        }
        self.xf.lib_q = query;
        ui.add_space(2.0);
    }

    pub(super) fn library_show(&mut self, project: &Path, resource: &str, acts: &mut Vec<Act>) {
        let relative = resource.trim_start_matches("res://").to_string();
        let target = project.join(&relative);
        if target.is_dir() {
            self.library_go(&relative);
        } else {
            let parent = relative.rsplit_once('/').map(|parts| parts.0.to_string()).unwrap_or_default();
            self.library_go(&parent);
            acts.push(Act::FileSel(target));
        }
    }

    fn uses_cached(&mut self, path: &Path, resource: &str) -> Vec<String> {
        if let Some((cached, stamp, names)) = &self.xf.x.lib_uses {
            if cached == resource && stamp.elapsed() < Duration::from_secs(8) {
                return names.clone();
            }
        }
        let names = users_of(&self.files, path, resource);
        self.xf.x.lib_uses = Some((resource.to_string(), Instant::now(), names.clone()));
        names
    }

    pub(super) fn library_details(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        project: &Path,
        path: &Path,
        texture: Option<egui::TextureId>,
        shape: Option<egui::Vec2>,
        class_name: &str,
    ) {
        let resource = res_path(project, path);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let uses = self.uses_cached(path, &resource);
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        egui::ScrollArea::vertical().id_salt("lib_details_scroll").auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width();
            let tall = if ui.clip_rect().height() < 190.0 { 0.0 } else { (ui.clip_rect().height() * 0.3).clamp(48.0, 120.0) };
            let (preview, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
            if tall > 0.0 {
                checker(ui.painter(), preview);
            }
            let size = picture_size(path).or(shape.map(|s| (s.x as u32, s.y as u32)));
            match texture.filter(|_| tall > 0.0) {
                Some(id) => {
                    let inner = preview.shrink(6.0);
                    let (w, h) = size.map(|(w, h)| (w as f32, h as f32)).unwrap_or((1.0, 1.0));
                    let scale = (inner.width() / w).min(inner.height() / h);
                    ui.painter().image(
                        id,
                        Rect::from_center_size(inner.center(), vec2(w * scale, h * scale)),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None if tall > 0.0 => {
                    ui.painter().text(
                        preview.center(),
                        egui::Align2::CENTER_CENTER,
                        extension.to_uppercase(),
                        FontId::new(16.0, theme::semibold()),
                        theme::BONE3,
                    );
                }
                None => {}
            }
            ui.add(egui::Label::new(RichText::new(&name).font(FontId::new(13.0, theme::semibold())).color(theme::BONE)).truncate());
            let bytes = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
            let weight =
                if bytes >= 1_048_576 { format!("{:.1} MB", bytes as f32 / 1_048_576.0) } else { format!("{} KB", bytes.div_ceil(1024)) };
            let facts = match size {
                Some((w, h)) => format!("{w} × {h} · {weight}"),
                None => format!("{class_name} · {weight}"),
            };
            ui.label(RichText::new(facts).size(12.0).color(theme::BONE2));
            ui.add_space(2.0);
            let wide = |ui: &mut egui::Ui, text: &str, tip: &str, primary: bool| -> bool {
                let rich =
                    RichText::new(text).font(FontId::new(12.0, theme::semibold())).color(if primary { theme::INK0 } else { theme::BONE });
                ui.add_sized(
                    vec2(ui.available_width(), 27.0),
                    egui::Button::new(rich).fill(if primary { theme::EMBER } else { theme::INK2 }).truncate(),
                )
                .on_hover_text(tip)
                .clicked()
            };
            let open_scene = self.scene.is_some();
            match extension.as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "svg" => {
                    if open_scene && wide(ui, "Add to scene", "Add it as a sprite under the selected node", true) {
                        acts.push(Act::Call("add_image", json!([parent.clone(), resource.clone()]), Rk::Mut));
                    }
                }
                "glb" | "gltf" | "fbx" => {
                    if open_scene && wide(ui, "Add to scene", "Place the model under the selected node", true) {
                        acts.push(Act::Call("instance", json!([parent.clone(), resource.clone()]), Rk::Mut));
                    }
                }
                "tscn" | "scn" => {
                    if wide(ui, "Open", "Open this scene", true) {
                        acts.push(Act::OpenScene(resource.clone()));
                    }
                    if open_scene && wide(ui, "Add to scene", "Place a copy under the selected node", false) {
                        acts.push(Act::Call("instance", json!([parent.clone(), resource.clone()]), Rk::Mut));
                    }
                }
                "ogg" | "wav" | "mp3" => {
                    if wide(ui, "Listen", "Play this sound", true) {
                        acts.push(Act::Call("audio_preview", json!([resource.clone()]), Rk::Toast));
                    }
                    if wide(ui, "Stop listening", "Stop the sound", false) {
                        acts.push(Act::Call("audio_preview", json!([""]), Rk::Quiet));
                    }
                    if open_scene && wide(ui, "Add to scene", "Add a sound player under the selected node", false) {
                        acts.push(Act::Call("add_sound", json!([parent.clone(), resource.clone()]), Rk::Mut));
                    }
                }
                "gd" | "cs" | "kn" | "gdshader" => {
                    if wide(ui, "Open", "Open in the code editor", true) {
                        acts.push(Act::OpenFile(path.to_path_buf()));
                    }
                    if extension != "gdshader" && open_scene && wide(ui, "Attach to node", "Give the selected node this script", false) {
                        acts.push(Act::SetProp("script".into(), resource.clone()));
                    }
                }
                _ => {}
            }
            if let Some((title, _, _)) = super::embed::editor_for(path) {
                if wide(ui, &format!("Edit in {title}"), "Open it in a Kiln editor", false) {
                    acts.push(Act::EditAsset(path.to_path_buf()));
                }
            }
            let used = match uses.len() {
                0 => "Not used yet".to_string(),
                1 => format!("Used in {}", uses[0]),
                2 => format!("Used in {} and {}", uses[0], uses[1]),
                n => format!("Used in {}, {} and {} more", uses[0], uses[1], n - 2),
            };
            if ui
                .add(egui::Label::new(RichText::new(used).size(12.0).color(theme::BONE3)).wrap().sense(Sense::click()))
                .on_hover_text("Click to see every place")
                .clicked()
            {
                acts.push(Act::FindUses(resource.clone()));
            }
            if !super::assets::params_for(path).is_empty() {
                ui.add_space(6.0);
                ui.separator();
                self.import_card(ui, acts);
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/library_bar/tests.rs"]
mod tests;

pub(super) fn module_badge(painter: &egui::Painter, at: egui::Pos2, size: f32, path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let module = if ext == "kdlg" { crate::suite::module("story") } else { crate::suite::module_for(path) };
    let Some(m) = module.filter(|m| m.id != "engine") else { return false };
    let glaze = crate::app::hearth::glaze(m.id);
    painter.circle_filled(at, size, theme::INK0);
    painter.circle_stroke(at, size, egui::Stroke::new(1.0, glaze));
    crate::app::hearth::mark(painter, m.id, at, size * 0.045, glaze);
    true
}

type Owners = std::sync::Mutex<std::collections::HashMap<PathBuf, Option<Option<(String, i64)>>>>;
static OWNERS: std::sync::LazyLock<Owners> = std::sync::LazyLock::new(Default::default);

fn last_change(file: &Path) -> Option<(String, i64)> {
    let repo = git2::Repository::discover(file).ok()?;
    let root = repo.workdir()?.to_path_buf();
    let rel =
        file.strip_prefix(std::fs::canonicalize(&root).unwrap_or(root.clone())).or_else(|_| file.strip_prefix(&root)).ok()?.to_path_buf();
    let mut walk = repo.revwalk().ok()?;
    walk.push_head().ok()?;
    for id in walk.flatten().take(400) {
        let commit = repo.find_commit(id).ok()?;
        let tree = commit.tree().ok()?;
        let mine = tree.get_path(&rel).ok().map(|e| e.id());
        let before = commit.parent(0).ok().and_then(|p| p.tree().ok()).and_then(|t| t.get_path(&rel).ok().map(|e| e.id()));
        if mine.is_some() && mine != before {
            let team = crate::team::load();
            let (name, email) = (commit.author().name().unwrap_or("").to_string(), commit.author().email().unwrap_or("").to_string());
            let who = team
                .who(&email)
                .or_else(|| team.who(&name))
                .map_or(name, |m| if m.name == team.me { "you".to_string() } else { m.name.clone() });
            return Some((who, commit.time().seconds()));
        }
    }
    None
}

pub(super) fn owner_line(ui: &mut egui::Ui, file: &Path) {
    let key = file.to_path_buf();
    let known = OWNERS.lock().ok().and_then(|o| o.get(&key).cloned());
    match known {
        None => {
            if let Ok(mut o) = OWNERS.lock() {
                o.insert(key.clone(), None);
            }
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let found = last_change(&key);
                if let Ok(mut o) = OWNERS.lock() {
                    o.insert(key, Some(found));
                }
                ctx.request_repaint();
            });
        }
        Some(Some(Some((who, at)))) => {
            let when = crate::home::ago(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at.max(0) as u64));
            ui.label(RichText::new(format!("Last changed by {who}, {when}")).small().color(theme::BONE2));
        }
        _ => {}
    }
}

pub(super) fn forget_owners() {
    if let Ok(mut o) = OWNERS.lock() {
        o.clear();
    }
}
