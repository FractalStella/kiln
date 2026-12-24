use super::*;
use crate::modules::forge::tabs::forge::library::CHIPS;
use eframe::egui::{FontId, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

const CHIP_ORDER: [u8; 9] = [0, 2, 1, 3, 4, 5, 6, 7, 9];

pub(super) fn checker(painter: &egui::Painter, area: Rect) {
    painter.rect_filled(area, 4.0, theme::BACKGROUND);
    let side = (area.width() / 10.0).clamp(7.0, 14.0);
    let inner = area.shrink(2.0);
    let (columns, rows) = ((inner.width() / side).ceil() as usize, (inner.height() / side).ceil() as usize);
    for row in 0..rows.min(24) {
        for column in 0..columns.min(24) {
            if (row + column) % 2 != 0 {
                continue;
            }
            let cell = Rect::from_min_size(inner.min + vec2(column as f32 * side, row as f32 * side), vec2(side, side)).intersect(inner);
            painter.rect_filled(cell, 0.0, theme::DOCK);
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
            .is_some_and(|e| matches!(e, "tscn" | "tres" | "gd" | "cs" | "kn" | "gdshader" | "kgame"))
        {
            continue;
        }
        if std::fs::metadata(path).map_or(true, |meta| meta.len() > 2_000_000) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        if text.contains(&format!("\"{resource}\"")) || text.contains(&format!("'{resource}'")) {
            let name = if path.extension().is_some_and(|e| e == "kgame") {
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
    painter.rect_filled(rect, 5.0, if response.hovered() { theme::CONTROL } else { theme::DOCK });
    let colour = theme::TEXT_SECONDARY;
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
    /// Back and forward through the folders looked at.
    fn library_steps(&mut self, ui: &mut egui::Ui) {
        let can = !self.xf.x.lib.back.is_empty() || !self.xf.x.lib_dir.is_empty();
        if crate::theme::icon_btn_if(ui, can, "left", "Back to the folder before").on_disabled_hover_text("Nothing to go back to").clicked()
        {
            if let Some(dir) = self.xf.x.lib.back.pop() {
                let here = std::mem::replace(&mut self.xf.x.lib_dir, dir);
                self.xf.x.lib.forward.push(here);
            } else {
                let up = self.xf.x.lib_dir.rsplit_once('/').map(|(parent, _)| parent.to_string()).unwrap_or_default();
                self.library_go(&up);
            }
        }
        let on = !self.xf.x.lib.forward.is_empty();
        if crate::theme::icon_btn_if(ui, on, "right", "Forward again").on_disabled_hover_text("Nothing to go forward to").clicked()
            && let Some(dir) = self.xf.x.lib.forward.pop()
        {
            let here = std::mem::replace(&mut self.xf.x.lib_dir, dir);
            self.xf.x.lib.back.push(here);
        }
    }

    fn library_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, project: &Path) {
        crate::ui::menu::of(&crate::theme::icon_btn(ui, "dots", "More: favourites, search text, asset library, sorting")).show(|ui| {
            self.load_favorites(project);
            let favorites = self.xf.x.lib.favorites.clone();
            crate::ui::menu::sub(ui, "star", "Favourites", |ui| {
                if favorites.is_empty() {
                    ui.label("Right-click a file or folder to add it here");
                }
                for resource in &favorites {
                    if crate::ui::menu::item(ui, "", &resource.trim_start_matches("res://")).clicked() {
                        self.library_show(project, resource, acts);
                        ui.close();
                    }
                }
            });
            ui.separator();
            if crate::ui::menu::item(ui, "search", "Search text…")
                .on_hover_text("Find text in every script and scene  Ctrl+Shift+F")
                .clicked()
            {
                acts.push(Act::FindInFiles);
                ui.close();
            }
            if crate::ui::menu::item(ui, "library", "Asset library…")
                .on_hover_text("Browse community add-ons and install them into this project")
                .clicked()
            {
                self.xf.x.assets.open = true;
                ui.close();
            }
            ui.separator();
            crate::ui::menu::sub(ui, "sort", "Sort by", |ui| {
                for (index, name) in super::libx::SORTS.iter().enumerate() {
                    if crate::ui::menu::choice(ui, self.xf.x.lib.sort as usize == index, &name).clicked() {
                        self.xf.x.lib.sort = index as u8;
                        self.xf.x.lib_cache = None;
                        ui.close();
                    }
                }
            });
            crate::ui::menu::check(ui, &mut self.xf.x.lib_tree, "Folders beside the files");
            let mut internal: bool = super::library::SHOW_INTERNAL.load(std::sync::atomic::Ordering::Relaxed);
            if crate::ui::menu::check(ui, &mut internal, "Show Kiln's own files")
                .on_hover_text("The kiln folder and story sources (.kdlg) are Kiln's working files, hidden unless you want them")
                .changed()
            {
                super::library::SHOW_INTERNAL.store(internal, std::sync::atomic::Ordering::Relaxed);
            }
        });
    }

    fn library_new(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, here: &Path) {
        let button = crate::theme::kit::Button::new(
            RichText::new("+ New").font(FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT),
        )
        .fill(theme::CONTROL)
        .min_size(vec2(0.0, crate::theme::size::CONTROL));
        crate::theme::kit::MenuButton::from_button(button).ui(ui, |ui| {
            super::library::new_scene_menu(ui, here, acts);
            ui.separator();
            if crate::ui::menu::item(ui, "folder", "Folder...").clicked() {
                acts.push(Act::Dlg(Dlg::NewFolder { dir: here.to_path_buf(), name: "folder".into() }));
                ui.close();
            }
            self.add_editor_menu(ui);
            if crate::ui::menu::item(ui, "plus", "Resource…").on_hover_text("Make a new resource file").clicked() {
                self.new_resource(acts);
                ui.close();
            }
            if crate::ui::menu::item(ui, "script", "Script...").on_hover_text("Write a new script in Ember or GDScript").clicked() {
                acts.push(Act::NewScript(None));
                ui.close();
            }
            if crate::ui::menu::item(ui, "shaders", "Shader (code)").on_hover_text("A text shader with a live preview").clicked() {
                if let Some(file) = self.new_text_shader(here) {
                    acts.push(Act::OpenFile(file));
                }
                ui.close();
            }
            if crate::ui::menu::item(ui, "nodes", "Visual shader (nodes)").on_hover_text("Build a shader by wiring nodes").clicked() {
                self.new_visual_shader(here);
                ui.close();
            }
        });
    }

    /// Asks which kind of resource to make, once the engine has listed them.
    fn new_resource(&mut self, acts: &mut Vec<Act>) {
        match self.resclasses.get("Resource") {
            Some(list) => acts.push(Act::Ops(super::scene_ops::Cmd::Ask(super::scene_ops::Ask::Pick {
                title: "New resource".into(),
                items: list.clone(),
                q: String::new(),
                kind: super::scene_ops::Pk::NewResFile,
            }))),
            None => {
                acts.push(Act::Call("resclasses", json!(["Resource"]), Rk::ResClasses("Resource".into())));
                notify(Level::Info, "Reading the resource types: choose New resource again");
            }
        }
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
                if self.xf.lib_view == 0 {
                    // Beside the pictures it sizes.
                    ui.spacing_mut().slider_width = 70.0;
                    ui.add(crate::theme::kit::Slider::new(&mut self.xf.lib_size, 56.0..=200.0).show_value(false).named("Picture size"))
                        .on_hover_text("Picture size. Ctrl+scroll does this too");
                }
                if wide {
                    self.library_chips(ui, content);
                }
                let room = if wide { 160.0 } else { (ui.available_width() * 0.45).clamp(70.0, 220.0) };
                ui.add(crate::theme::kit::TextEdit::search(&mut query, "Find files: name, *.png").desired_width(room));
                if ui.available_width() > 90.0 {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        self.library_steps(ui);
                        if crumbs {
                            crate::theme::bars_beside(ui);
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
                        crate::theme::TEXT,
                    );
                }
                None if tall > 0.0 => {
                    ui.painter().text(
                        preview.center(),
                        egui::Align2::CENTER_CENTER,
                        extension.to_uppercase(),
                        FontId::new(crate::theme::text::HEADING, theme::semibold()),
                        theme::TEXT_MUTED,
                    );
                }
                None => {}
            }
            ui.add(
                egui::Label::new(RichText::new(&name).font(FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT))
                    .truncate(),
            );
            let bytes = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
            let weight =
                if bytes >= 1_048_576 { format!("{:.1} MB", bytes as f32 / 1_048_576.0) } else { format!("{} KB", bytes.div_ceil(1024)) };
            let facts = match size {
                Some((w, h)) => format!("{w} × {h} · {weight}"),
                None => format!("{class_name} · {weight}"),
            };
            ui.label(RichText::new(facts).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            ui.add_space(2.0);
            let wide = |ui: &mut egui::Ui, text: &str, tip: &str, primary: bool| -> bool {
                let rich = RichText::new(text).font(FontId::new(crate::theme::text::BODY, theme::semibold())).color(theme::TEXT);
                ui.add(
                    crate::theme::kit::Button::new(rich)
                        .fill(if primary { theme::CONTROL } else { theme::DOCK })
                        .truncate()
                        .wide(ui.available_width()),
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
            for (title, tab, _) in super::embed::editors_for(path) {
                if wide(ui, &format!("Edit in {title}"), &format!("Open it in Kiln's {title}"), false) {
                    acts.push(Act::EditAssetIn(path.to_path_buf(), tab));
                }
            }
            let used = match uses.len() {
                0 => "Not used yet".to_string(),
                1 => format!("Used in {}", uses[0]),
                2 => format!("Used in {} and {}", uses[0], uses[1]),
                n => format!("Used in {}, {} and {} more", uses[0], uses[1], n - 2),
            };
            if ui
                .add(
                    egui::Label::new(RichText::new(used).size(crate::theme::text::BODY).color(theme::TEXT_MUTED))
                        .wrap()
                        .sense(Sense::click()),
                )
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/library_bar/tests.rs"]
mod tests;

pub(super) fn module_badge(painter: &egui::Painter, at: egui::Pos2, size: f32, path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let module = if ext == "kdlg" { crate::suite::module("story") } else { crate::suite::module_for(path) };
    let Some(m) = module.filter(|m| m.id != "engine") else { return false };
    let glaze = crate::app::hearth::glaze(m.id);
    painter.circle_filled(at, size, theme::BACKGROUND);
    painter.circle_stroke(at, size, egui::Stroke::new(1.0, glaze));
    crate::app::hearth::mark(painter, m.id, at, size * 0.045, glaze);
    true
}

type Owners = std::sync::Mutex<std::collections::HashMap<PathBuf, Option<Option<(String, i64)>>>>;
static OWNERS: std::sync::LazyLock<Owners> = std::sync::LazyLock::new(Default::default);

fn last_change(file: &Path) -> Option<(String, i64)> {
    let dir = file.parent()?;
    let name = file.file_name()?.to_string_lossy().into_owned();
    let commit = crate::platform::git::log(dir, &["-1", "HEAD", "--", &name]).into_iter().next()?;
    let team = crate::team::load();
    let who = team
        .who(&commit.email)
        .or_else(|| team.who(&commit.author))
        .map_or(commit.author, |m| if m.name == team.me { "you".to_string() } else { m.name.clone() });
    Some((who, commit.when))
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
            let when = crate::util::time::ago(at, crate::util::time::unix_now());
            ui.label(RichText::new(format!("Last changed by {who}, {when}")).small().color(theme::TEXT_SECONDARY));
        }
        _ => {}
    }
}

pub(super) fn forget_owners() {
    if let Ok(mut o) = OWNERS.lock() {
        o.clear();
    }
}
