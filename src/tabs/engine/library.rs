use super::kind_glyphs;
use super::kinds::{self, Glyph};
use super::*;
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Stroke, StrokeKind, TextureId};

pub(super) const CHIPS: [(&str, &str); 9] = [
    ("All", "Everything in the project"),
    ("Scenes", "Scenes to open or place"),
    ("Pictures", "Sprites, backgrounds and textures"),
    ("Models", "3D models"),
    ("Sounds", "Music and sound effects"),
    ("Scripts", "Ember, GDScript and shaders"),
    ("Cast", "Character cards"),
    ("Moments", "CGs, scenes and cutscenes"),
    ("Maps", "Scenes that are maps"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FileClass {
    Other,
    Scene,
    Picture,
    Model,
    Sound,
    Script,
}

fn file_class(path: &Path) -> FileClass {
    match path.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "tscn" | "scn" => FileClass::Scene,
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" | "exr" | "hdr" => FileClass::Picture,
        "glb" | "gltf" | "fbx" | "obj" | "dae" | "vrm" => FileClass::Model,
        "ogg" | "wav" | "mp3" => FileClass::Sound,
        "gd" | "kn" | "cs" | "gdshader" | "gdshaderinc" | "shader" => FileClass::Script,
        _ => FileClass::Other,
    }
}

fn glyph_for(class: FileClass) -> Glyph {
    match class {
        FileClass::Scene => Glyph::Scene,
        FileClass::Picture => Glyph::Sprite,
        FileClass::Model => Glyph::Mesh,
        FileClass::Sound => Glyph::Sound,
        FileClass::Script => Glyph::Script,
        FileClass::Other => Glyph::Document,
    }
}

fn wild(pattern: &[char], text: &[char]) -> bool {
    let (mut p, mut t, mut star, mut mark): (usize, usize, usize, usize) = (0, 0, usize::MAX, 0);
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = p;
            mark = t;
            p += 1;
        } else if star != usize::MAX {
            p = star + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

pub(super) fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern_lower: String = pattern.trim().to_lowercase();
    let text_lower: String = text.to_lowercase();
    if pattern_lower.is_empty() {
        return true;
    }
    if !pattern_lower.contains('*') && !pattern_lower.contains('?') {
        return text_lower.contains(&pattern_lower);
    }
    let name: &str = text_lower.rsplit('/').next().unwrap_or(&text_lower);
    let subject: &str = if pattern_lower.contains('/') { &text_lower } else { name };
    wild(&pattern_lower.chars().collect::<Vec<char>>(), &subject.chars().collect::<Vec<char>>())
}

struct Entry {
    payload: String,
    title: String,
    sub: String,
    glyph: Glyph,
    thumb: Option<String>,
    path: Option<PathBuf>,
    class: FileClass,
    hot: bool,
}

fn first_text(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| value[*key].as_str().filter(|text| !text.is_empty()).map(|text| text.to_string()))
}

fn thumb(ctx: &egui::Context, project: &Path, relative: &str, budget: &mut u32) -> Option<TextureId> {
    let id: egui::Id = egui::Id::new(("lib_thumb", relative));
    if let Some(cached) = ctx.data(|data| data.get_temp::<Option<egui::TextureHandle>>(id)) {
        return cached.map(|handle| handle.id());
    }
    if *budget == 0 {
        ctx.request_repaint();
        return None;
    }
    *budget -= 1;
    let path: PathBuf = project.join(relative.trim_start_matches("res://"));
    let handle: Option<egui::TextureHandle> = image::open(&path).ok().map(|picture| {
        let small = picture.thumbnail(256, 256).to_rgba8();
        ctx.load_texture(format!("lib:{relative}"), egui::ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw()), egui::TextureOptions::LINEAR)
    });
    let texture: Option<TextureId> = handle.as_ref().map(|loaded| loaded.id());
    ctx.data_mut(|data| data.insert_temp(id, handle));
    texture
}

pub(super) fn new_scene_menu(ui: &mut egui::Ui, dir: &Path, acts: &mut Vec<Act>) {
    for (index, (label, tip)) in [("Flat scene", "A 2D world"), ("3D scene", "A 3D world"), ("Screen scene", "Menus and HUDs"), ("Empty scene", "Just a root part")].iter().enumerate() {
        if ui.button(*label).on_hover_text(*tip).clicked() {
            acts.push(Act::Dlg(Dlg::NewScene { dir: dir.to_path_buf(), name: "new_scene".into(), root: index }));
            ui.close();
        }
    }
}

impl Engine {
    fn library_entries(&mut self, project: &Path) -> Vec<Entry> {
        let chip: usize = self.xf.lib_tab as usize;
        let query: String = self.xf.lib_q.clone();
        let mut entries: Vec<Entry> = Vec::new();
        if chip == 6 || chip == 7 {
            if self.hub.is_none() {
                self.open_hub();
            }
            let Some(hub) = self.hub.as_ref() else { return entries };
            if chip == 6 {
                for card in &hub.cast {
                    let id: String = first_text(card, &["id"]).unwrap_or_default();
                    let title: String = first_text(card, &["name", "id"]).unwrap_or_default();
                    if !glob_match(&query, &title) {
                        continue;
                    }
                    entries.push(Entry { payload: format!("cast:{id}"), title, sub: "character".into(), glyph: Glyph::Mover, thumb: first_text(card, &["portrait", "image", "sprite", "thumb"]), path: None, class: FileClass::Other, hot: false });
                }
            } else {
                for moment in &hub.moments {
                    let id: String = first_text(moment, &["id"]).unwrap_or_default();
                    let title: String = first_text(moment, &["title", "id"]).unwrap_or_default();
                    if !glob_match(&query, &title) {
                        continue;
                    }
                    let picture: Option<String> = first_text(moment, &["thumb", "path"]);
                    let hot: bool = picture.as_ref().is_some_and(|rel| self.xf.heat.hot.iter().any(|entry| entry.0 == rel.trim_start_matches("res://")));
                    entries.push(Entry { payload: format!("moment:{id}"), title, sub: first_text(moment, &["tier"]).unwrap_or_else(|| "moment".into()), glyph: Glyph::Sprite, thumb: picture, path: None, class: FileClass::Other, hot });
                }
            }
            return entries;
        }
        for (path, _, is_dir) in &self.files {
            if *is_dir {
                continue;
            }
            if path.extension().is_some_and(|ext| ext == "import" || ext == "uid") {
                continue;
            }
            let class: FileClass = file_class(path);
            let wanted: bool = match chip {
                1 => class == FileClass::Scene,
                2 => class == FileClass::Picture,
                3 => class == FileClass::Model,
                4 => class == FileClass::Sound,
                5 => class == FileClass::Script,
                8 => class == FileClass::Scene && path.to_string_lossy().to_lowercase().contains("map"),
                _ => true,
            };
            if !wanted {
                continue;
            }
            let relative: String = res_path(project, path);
            if !glob_match(&query, relative.trim_start_matches("res://")) {
                continue;
            }
            if query.trim().is_empty() && (relative.starts_with("res://addons/") || relative.starts_with("res://builds/")) {
                continue;
            }
            let short: &str = relative.trim_start_matches("res://");
            let hot: bool = self.xf.heat.hot.iter().any(|entry| entry.0 == short);
            let title: String = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let sub: String = short.rsplit_once('/').map(|(folder, _)| folder.to_string()).unwrap_or_default();
            let thumb: Option<String> = if class == FileClass::Picture { Some(relative.clone()) } else { None };
            entries.push(Entry { payload: relative, title, sub, glyph: glyph_for(class), thumb, path: Some(path.clone()), class, hot });
        }
        entries
    }

    pub(super) fn library_tab(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(project) = self.project() else { return };
        let content: bool = self.content_installed();
        if (!content && matches!(self.xf.lib_tab, 6 | 7)) || self.xf.lib_tab == 8 { self.xf.lib_tab = 0; }
        let mut query: String = self.xf.lib_q.clone();
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut query).hint_text("Find: name, *.png, folder/...").desired_width(190.0));
            for (index, (name, tip)) in CHIPS.iter().enumerate() {
                if (matches!(index, 6 | 7) && !content) || index == 8 { continue; }
                if ui.selectable_label(self.xf.lib_tab as usize == index, *name).on_hover_text(*tip).clicked() {
                    self.xf.lib_tab = index as u8;
                }
            }
            ui.separator();
            ui.menu_button("+ New", |ui| { new_scene_menu(ui, &project, acts); ui.separator(); if ui.button("Script...").on_hover_text("Write a new script in Ember or GDScript").clicked() { acts.push(Act::NewScript(None)); ui.close(); } });
            if theme::quiet_button(ui, "Import", "Import new pictures and sounds").clicked() {
                acts.push(Act::Reimport);
            }
            if theme::quiet_button(ui, "Rescan", "Look at the folder again").clicked() {
                acts.push(Act::RefreshFiles);
            }
            if theme::quiet_button(ui, "Search text", "Find text in every script and scene  Ctrl+Shift+F").clicked() {
                acts.push(Act::Dlg(Dlg::FindFiles { q: String::new(), results: vec![] }));
            }
            ui.separator();
            ui.selectable_value(&mut self.xf.lib_view, 0, "Grid");
            ui.selectable_value(&mut self.xf.lib_view, 1, "List");
            if self.xf.lib_view == 0 {
                ui.add(egui::Slider::new(&mut self.xf.lib_size, 56.0..=200.0).show_value(false)).on_hover_text("Size of the pictures  Ctrl+scroll");
            }
        });
        self.xf.lib_q = query;
        let entries: Vec<Entry> = self.library_entries(&project);
        if entries.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(if self.xf.lib_q.is_empty() { "No files. Import pictures and sounds, or create a scene." } else { "Nothing matches that search." }).color(theme::BONE3));
            return;
        }
        self.take_dropped_files(ui, acts);
        let show_import: bool = self.file_sel.as_ref().is_some_and(|picked| !super::assets::params_for(picked).is_empty());
        if show_import {
            egui::Panel::right("lib_import").default_size(250.0).size_range(200.0..=380.0).frame(theme::card()).show_inside(ui, |ui| {
                self.import_card(ui, acts);
            });
        }
        let grid: bool = self.xf.lib_view == 0;
        let cell: f32 = self.xf.lib_size;
        if ui.rect_contains_pointer(ui.max_rect()) {
            let zoom: f32 = ui.input(|input| if input.modifiers.command { input.smooth_scroll_delta.y } else { 0.0 });
            if zoom != 0.0 {
                self.xf.lib_size = (self.xf.lib_size + zoom * 0.2).clamp(56.0, 200.0);
            }
        }
        let width: f32 = ui.available_width();
        let columns: usize = if grid { ((width / (cell + 8.0)).floor() as usize).max(1) } else { 1 };
        let row_height: f32 = if grid { cell + 26.0 } else { 24.0 };
        let total_rows: usize = entries.len().div_ceil(columns);
        let selected: Option<PathBuf> = self.file_sel.clone();
        let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        let mut budget: u32 = 3;
        let ctx: egui::Context = ui.ctx().clone();
        egui::ScrollArea::vertical().id_salt("eng_library").auto_shrink([false, false]).show_rows(ui, row_height, total_rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                    for column in 0..columns {
                        let Some(entry) = entries.get(row * columns + column) else { break };
                        let size: egui::Vec2 = if grid { vec2(cell, row_height - 2.0) } else { vec2(ui.available_width(), row_height - 2.0) };
                        let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                        let painter: egui::Painter = ui.painter().clone();
                        let is_selected: bool = entry.path.is_some() && entry.path == selected;
                        let fill: Color32 = if is_selected { theme::INK3 } else if response.hovered() { theme::INK2 } else { theme::INK1 };
                        painter.rect_filled(rect, 6.0, fill);
                        if is_selected {
                            painter.rect_stroke(rect, 6.0, Stroke::new(1.2, theme::EMBER), StrokeKind::Inside);
                        }
                        let tint: Color32 = kinds::family_color(kinds::Family::Other);
                        if grid {
                            let picture: Rect = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, rect.height() - 26.0));
                            let texture: Option<TextureId> = entry.thumb.as_ref().and_then(|relative| thumb(&ctx, &project, relative, &mut budget));
                            match texture {
                                Some(id) => {
                                    painter.rect_filled(picture, 4.0, Color32::from_rgb(24, 20, 19));
                                    painter.image(id, picture.shrink(1.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                }
                                None => {
                                    painter.rect_filled(picture, 4.0, theme::INK0);
                                    kind_glyphs::paint(&painter, picture.center(), entry.glyph, tint);
                                }
                            }
                            painter.text(rect.left_bottom() + vec2(6.0, -12.0), Align2::LEFT_CENTER, &entry.title, FontId::proportional(11.5), theme::BONE);
                            if !entry.sub.is_empty() {
                                painter.text(rect.left_bottom() + vec2(6.0, -2.0), Align2::LEFT_CENTER, &entry.sub, FontId::proportional(9.5), theme::BONE3);
                            }
                        } else {
                            kind_glyphs::paint(&painter, rect.left_center() + vec2(16.0, 0.0), entry.glyph, tint);
                            painter.text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, &entry.title, FontId::proportional(12.5), theme::BONE);
                            painter.text(rect.right_center() + vec2(-8.0, 0.0), Align2::RIGHT_CENTER, &entry.sub, FontId::proportional(10.5), theme::BONE3);
                        }
                        if entry.hot {
                            painter.circle_filled(rect.right_top() + vec2(-8.0, 8.0), 3.5, theme::EMBER);
                        }
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &entry.title));
                        if response.drag_started() {
                            response.dnd_set_drag_payload(entry.payload.clone());
                        }
                        if response.clicked() {
                            if let Some(path) = &entry.path {
                                acts.push(Act::FileSel(path.clone()));
                            }
                        }
                        if response.double_clicked() {
                            if let Some(path) = &entry.path {
                                match entry.class {
                                    FileClass::Scene => acts.push(Act::OpenScene(res_path(&project, path))),
                                    FileClass::Script => acts.push(Act::OpenFile(path.clone())),
                                    _ if Engine::asset_has_editor(path) => acts.push(Act::EditAsset(path.clone())),
                                    _ => acts.push(Act::FileSel(path.clone())),
                                }
                            }
                        }
                        let tip: String = match (&entry.path, entry.class) {
                            (Some(path), FileClass::Picture) => {
                                let size: String = image::image_dimensions(path).map(|(w, h)| format!("{w} x {h} px")).unwrap_or_default();
                                let bytes: u64 = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
                                format!("{}\n{}   {} KB", entry.payload, size, bytes / 1024)
                            }
                            (Some(_), _) => entry.payload.clone(),
                            _ => format!("{}: drag it into the scene", entry.title),
                        };
                        let response: egui::Response = response.on_hover_text(tip);
                        response.context_menu(|ui| {
                            let relative: String = entry.payload.clone();
                            match entry.class {
                                FileClass::Scene => {
                                    if ui.button("Open").clicked() {
                                        acts.push(Act::OpenScene(relative.clone()));
                                        ui.close();
                                    }
                                    if ui.button("Play this scene").clicked() {
                                        acts.push(Act::PlayPath(relative.clone()));
                                        ui.close();
                                    }
                                    if ui.button("New variant of this scene").on_hover_text("A scene that inherits this one and can change it").clicked() {
                                        if let Some(path) = &entry.path { acts.push(Act::NewVariant(path.clone())); }
                                        ui.close();
                                    }
                                    if ui.button("Add to this scene").clicked() {
                                        acts.push(Act::Call("instance", json!([parent.clone(), relative.clone()]), Rk::Mut));
                                        ui.close();
                                    }
                                }
                                FileClass::Picture => {
                                    if ui.button("Add as a sprite").clicked() {
                                        acts.push(Act::Call("add_image", json!([parent.clone(), relative.clone()]), Rk::Mut));
                                        ui.close();
                                    }
                                }
                                FileClass::Model => {
                                    if ui.button("Add as a 3D model").clicked() {
                                        acts.push(Act::Call("instance", json!([parent.clone(), relative.clone()]), Rk::Mut));
                                        ui.close();
                                    }
                                }
                                FileClass::Script => {
                                    if let Some(path) = &entry.path {
                                        if ui.button("Open").clicked() {
                                            acts.push(Act::OpenFile(path.clone()));
                                            ui.close();
                                        }
                                    }
                                }
                                _ => {
                                    if entry.path.is_none() {
                                        if let Some(picture) = &entry.thumb {
                                            if ui.button("Add its picture to the scene").clicked() {
                                                acts.push(Act::Call("add_image", json!([parent.clone(), format!("res://{}", picture.trim_start_matches("res://"))]), Rk::Mut));
                                                ui.close();
                                            }
                                        }
                                    }
                                }
                            }
                            if entry.path.is_some() && ui.button("Find where it is used").clicked() {
                                acts.push(Act::FindUses(relative.clone()));
                                ui.close();
                            }
                            if let Some(path) = &entry.path {
                                if ui.button("Copy the res:// path").clicked() {
                                    ui.ctx().copy_text(relative.clone());
                                    ui.close();
                                }
                                if ui.button("Rename...").clicked() {
                                    acts.push(Act::Dlg(Dlg::RenameFile { path: path.clone(), name: entry.title.clone() }));
                                    ui.close();
                                }
                                if ui.button("Delete...").clicked() {
                                    acts.push(Act::Dlg(Dlg::DeleteFile(path.clone())));
                                    ui.close();
                                }
                                if ui.button("Show in the file manager").clicked() {
                                    super::panels::open_path(path.parent().unwrap_or(path));
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_a_substring_search() {
        assert!(glob_match("hero", "res://chars/Hero_idle.png"));
        assert!(glob_match("", "anything"));
        assert!(!glob_match("villain", "res://chars/Hero_idle.png"));
    }

    #[test]
    fn globs_match_file_names_and_paths() {
        assert!(glob_match("*.png", "chars/hero.PNG"));
        assert!(!glob_match("*.png", "chars/hero.jpg"));
        assert!(glob_match("hero_*", "chars/hero_idle.png"));
        assert!(glob_match("h?ro*", "chars/hero_idle.png"));
        assert!(glob_match("chars/*.png", "chars/hero.png"));
        assert!(!glob_match("maps/*.png", "chars/hero.png"));
    }

    #[test]
    fn files_sort_into_classes() {
        assert_eq!(file_class(Path::new("a/b.tscn")), FileClass::Scene);
        assert_eq!(file_class(Path::new("a/b.WEBP")), FileClass::Picture);
        assert_eq!(file_class(Path::new("a/b.glb")), FileClass::Model);
        assert_eq!(file_class(Path::new("a/b.ogg")), FileClass::Sound);
        assert_eq!(file_class(Path::new("a/b.kn")), FileClass::Script);
        assert_eq!(file_class(Path::new("a/b.json")), FileClass::Other);
    }
}
