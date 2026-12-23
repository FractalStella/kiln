use super::kind_glyphs;
use super::kinds::{self, Glyph};
use super::*;
use crate::ui::window::StillPanel as _;
use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, StrokeKind, TextureId, pos2, vec2};
use std::collections::BTreeMap;

pub(super) const CHIPS: [(&str, &str); 10] = [
    ("All", "Everything in the project"),
    ("Scenes", "Scenes to open or place"),
    ("Pictures", "Sprites, backgrounds and textures"),
    ("Models", "3D models"),
    ("Sounds", "Music and sound effects"),
    ("Scripts", "Ember, GDScript and shaders"),
    ("Cast", "Character cards"),
    ("Moments", "CGs, scenes and cutscenes"),
    ("Maps", "Scenes that are maps"),
    ("Saved", "Reusable assets you saved from your games: drag one into the scene"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FileClass {
    Other,
    Scene,
    Picture,
    Model,
    Sound,
    Script,
    Folder,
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
        FileClass::Folder => Glyph::Folder,
    }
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
    crate::util::text::wildcard(&pattern_lower, subject)
}

pub(super) fn generated_parent(path: &Path) -> Option<PathBuf> {
    let kn: PathBuf = path.with_extension("kn");
    (path.extension().is_some_and(|e| e == "gd") && kn.is_file()).then_some(kn)
}

pub(super) fn nest_generated(files: Vec<Entry>, open: &std::collections::BTreeSet<PathBuf>) -> Vec<Entry> {
    let parents: std::collections::BTreeSet<PathBuf> = files
        .iter()
        .filter(|e| e.path.as_ref().is_some_and(|p| p.extension().is_some_and(|x| x == "kn")))
        .filter_map(|e| e.path.clone())
        .collect();
    let (mut kids, mut rest): (Vec<Entry>, Vec<Entry>) =
        files.into_iter().partition(|e| e.path.as_deref().and_then(generated_parent).is_some_and(|kn| parents.contains(&kn)));
    let mut out: Vec<Entry> = Vec::with_capacity(rest.len() + kids.len());
    for mut entry in rest.drain(..) {
        let own: Option<PathBuf> = entry.path.clone();
        let mine: Vec<Entry> = match &own {
            Some(p) if parents.contains(p) => {
                let (take, keep): (Vec<Entry>, Vec<Entry>) =
                    kids.drain(..).partition(|k| k.path.as_deref().and_then(generated_parent).as_ref() == Some(p));
                kids = keep;
                take
            }
            _ => vec![],
        };
        entry.kids = mine.len();
        let show: bool = own.as_ref().is_some_and(|p| open.contains(p));
        out.push(entry);
        if show {
            out.extend(mine.into_iter().map(|mut k| {
                k.nested = true;
                k
            }));
        }
    }
    out
}

#[derive(Clone)]
pub(crate) struct Entry {
    payload: String,
    title: String,
    sub: String,
    glyph: Glyph,
    thumb: Option<String>,
    path: Option<PathBuf>,
    class: FileClass,
    hot: bool,
    kids: usize,
    nested: bool,
}

fn first_text(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| value[*key].as_str().filter(|text| !text.is_empty()).map(|text| text.to_string()))
}

#[derive(Clone)]
pub(super) enum ThumbState {
    Pending(std::sync::Arc<std::sync::Mutex<Option<Option<egui::ColorImage>>>>),
    Ready(Option<egui::TextureHandle>),
}

fn thumb_pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new().num_threads(2).thread_name(|i| format!("kiln-thumbs-{i}")).build().expect("thumbnail pool")
    })
}

pub(super) fn thumb(ctx: &egui::Context, project: &Path, relative: &str, budget: &mut u32) -> Option<TextureId> {
    let id: egui::Id =
        egui::Id::unique(("lib_thumb", relative, super::libx::modified(&project.join(relative.trim_start_matches("res://")))));
    match ctx.data(|data| data.get_temp::<ThumbState>(id)) {
        Some(ThumbState::Ready(handle)) => return handle.map(|loaded| loaded.id()),
        Some(ThumbState::Pending(slot)) => {
            if slot.lock().map(|s| s.is_none()).unwrap_or(true) {
                return None;
            }
            if *budget == 0 {
                ctx.request_repaint();
                return None;
            }
            *budget -= 1;
            let decoded: Option<egui::ColorImage> = slot.lock().ok().and_then(|mut s| s.take()).flatten();
            let handle: Option<egui::TextureHandle> =
                decoded.map(|picture| ctx.load_texture(format!("lib:{relative}"), picture, egui::TextureOptions::LINEAR));
            let texture: Option<TextureId> = handle.as_ref().map(|loaded| loaded.id());
            ctx.data_mut(|data| data.insert_temp(id, ThumbState::Ready(handle)));
            return texture;
        }
        None => {}
    }
    let slot: std::sync::Arc<std::sync::Mutex<Option<Option<egui::ColorImage>>>> = std::sync::Arc::new(std::sync::Mutex::new(None));
    let (job, context, path): (_, egui::Context, PathBuf) =
        (slot.clone(), ctx.clone(), project.join(relative.trim_start_matches("res://")));
    thumb_pool().spawn(move || {
        // A broken or enormous picture must not take Kiln down: decoding runs guarded and skips files over 120 MB.
        let image: Option<egui::ColorImage> = std::panic::catch_unwind(|| {
            if path.metadata().map_or(true, |m| m.len() > 120_000_000) {
                return None;
            }
            crate::imgfmt::open_preview(&path, 256).ok().map(|picture| {
                let small = picture.to_rgba8();
                egui::ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw())
            })
        })
        .ok()
        .flatten();
        if let Ok(mut guard) = job.lock() {
            *guard = Some(image);
        }
        context.request_repaint();
    });
    ctx.data_mut(|data| data.insert_temp(id, ThumbState::Pending(slot)));
    None
}

pub(super) fn fitted(ctx: &egui::Context, project: &Path, relative: &str, area: Rect) -> Rect {
    let id: egui::Id =
        egui::Id::unique(("lib_thumb", relative, super::libx::modified(&project.join(relative.trim_start_matches("res://")))));
    let Some(ThumbState::Ready(Some(handle))) = ctx.data(|data| data.get_temp::<ThumbState>(id)) else { return area };
    let [w, h] = handle.size();
    if w == 0 || h == 0 {
        return area;
    }
    let scale: f32 = (area.width() / w as f32).min(area.height() / h as f32);
    Rect::from_center_size(area.center(), vec2(w as f32 * scale, h as f32 * scale))
}

pub(super) fn new_scene_menu(ui: &mut egui::Ui, dir: &Path, acts: &mut Vec<Act>) {
    for (index, (label, tip)) in
        [("Flat scene", "A 2D world"), ("3D scene", "A 3D world"), ("Screen scene", "Menus and HUDs"), ("Empty scene", "Just a root node")]
            .iter()
            .enumerate()
    {
        if crate::ui::menu::item(ui, "", label).on_hover_text(*tip).clicked() {
            acts.push(Act::Dlg(Dlg::NewScene { dir: dir.to_path_buf(), name: "new_scene".into(), root: index }));
            ui.close();
        }
    }
}

/// Kiln's own working files (the kiln folder, story sources) stay out of the file list unless the person asks for them.
pub(super) static SHOW_INTERNAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn show_internal() -> bool {
    SHOW_INTERNAL.load(std::sync::atomic::Ordering::Relaxed)
}

fn hidden_folder(relative: &str) -> bool {
    let first = relative.split('/').next().unwrap_or("");
    matches!(first, "addons" | "builds") || (first == "kiln" && !relative.starts_with("kiln/editors") && !show_internal())
}

// The kiln folder's own README and project.godot are never worth seeing, even with Kiln's own files shown (QA-0107).
// `relative` is the path inside the project, so a project that itself sits in a folder named kiln is not caught.
fn kiln_folder_boilerplate(relative: &str) -> bool {
    relative.strip_prefix("kiln/").is_some_and(|rest| {
        let name = rest.rsplit('/').next().unwrap_or(rest).to_ascii_lowercase();
        name == "project.godot" || name.starts_with("readme")
    })
}

fn internal_file(path: &Path, relative: &str) -> bool {
    kiln_folder_boilerplate(relative)
        || !show_internal()
            && (path.extension().is_some_and(|e| e.eq_ignore_ascii_case("kdlg"))
                || path.file_name().is_some_and(|n| n.to_string_lossy().ends_with(".kiln.json")))
}

fn paint_folder(ctx: &egui::Context, painter: &egui::Painter, area: Rect, color: Color32, emblem: &str) {
    let side: f32 = (area.width().min(area.height()) * 0.62).clamp(18.0, 120.0);
    let body: Rect = Rect::from_center_size(area.center() + vec2(0.0, side * 0.06), vec2(side, side * 0.72));
    let tab: Rect = Rect::from_min_size(body.left_top() - vec2(0.0, side * 0.13), vec2(side * 0.42, side * 0.16));
    painter.rect_filled(tab, 3.0, color.gamma_multiply(0.75));
    painter.rect_filled(body, 4.0, color.gamma_multiply(0.9));
    painter.rect_filled(
        Rect::from_min_max(body.left_top(), pos2(body.right(), body.top() + side * 0.07)),
        2.0,
        crate::theme::a(crate::theme::TEXT, 28),
    );
    if emblem != "Folder" {
        let at: Rect = Rect::from_center_size(body.center() + vec2(0.0, side * 0.04), vec2(side * 0.42, side * 0.42));
        painter.circle_filled(at.center(), at.width() * 0.62, crate::theme::a(crate::theme::SHADOW, 110));
        super::icons::paint(ctx, painter, at, emblem, crate::theme::TEXT);
    }
}

pub(super) fn select_click(
    picked: &mut std::collections::BTreeSet<String>,
    anchor: &mut Option<String>,
    shown: &[String],
    clicked: &str,
    current: Option<&str>,
    toggle: bool,
    range: bool,
) {
    if range {
        let from: Option<String> = anchor.clone().or_else(|| current.map(str::to_string));
        let a: Option<usize> = from.as_ref().and_then(|f| shown.iter().position(|s| s == f));
        let b: Option<usize> = shown.iter().position(|s| s == clicked);
        if let (Some(a), Some(b)) = (a, b) {
            picked.clear();
            picked.extend(shown[a.min(b)..=a.max(b)].iter().cloned());
            *anchor = from;
            return;
        }
    }
    if toggle || range {
        if picked.is_empty() {
            if let Some(first) = current.filter(|c| *c != clicked && shown.iter().any(|s| s == c)) {
                picked.insert(first.to_string());
            }
        }
        if !picked.remove(clicked) {
            picked.insert(clicked.to_string());
        }
    } else {
        picked.clear();
    }
    *anchor = Some(clicked.to_string());
}

pub(super) fn drag_set(picked: &std::collections::BTreeSet<String>, dragged: &str) -> Vec<String> {
    if picked.len() < 2 || !picked.contains(dragged) {
        return vec![dragged.to_string()];
    }
    picked
        .iter()
        .filter(|one| !picked.iter().any(|other| other != *one && one.starts_with(&format!("{}/", other.trim_end_matches('/')))))
        .cloned()
        .collect()
}

enum FolderCmd {
    Color(PathBuf, Option<String>),
    Icon(PathBuf, Option<String>),
    Rename(PathBuf),
    Delete(PathBuf),
    Open(PathBuf),
    Reveal(PathBuf),
    CopyRes(PathBuf),
    CopyFull(PathBuf),
    NewFolder(PathBuf),
    NewScene(PathBuf, usize),
}

fn folder_menu(ui: &mut egui::Ui, path: &Path, has_color: bool, has_icon: bool, current_icon: &str, cmd: &mut Option<FolderCmd>) {
    ui.set_min_width(230.0);
    if crate::ui::menu::item(ui, "plus", "New folder inside…").clicked() {
        *cmd = Some(FolderCmd::NewFolder(path.to_path_buf()));
        ui.close();
    }
    ui.separator();
    for (label, make) in [
        ("Open", FolderCmd::Open as fn(PathBuf) -> FolderCmd),
        ("Show in the file explorer", FolderCmd::Reveal),
        ("Copy the res:// path", FolderCmd::CopyRes),
        ("Copy the full path", FolderCmd::CopyFull),
    ] {
        if crate::ui::menu::item(ui, "", label).clicked() {
            *cmd = Some(make(path.to_path_buf()));
            ui.close();
        }
    }
    crate::ui::menu::sub(ui, "plus", "New scene inside", |ui| {
        for (index, label) in ["Flat scene", "3D scene", "Screen scene", "Empty scene"].iter().enumerate() {
            if crate::ui::menu::item(ui, "", label).clicked() {
                *cmd = Some(FolderCmd::NewScene(path.to_path_buf(), index));
                ui.close();
            }
        }
    });
    ui.separator();
    ui.label(RichText::new("Colour").small().color(theme::TEXT_MUTED));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (name, rgb) in super::icons::FOLDER_PALETTE {
            let color: Color32 = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::click());
            ui.painter().rect_filled(rect, 5.0, color);
            if response.hovered() {
                ui.painter().rect_stroke(rect, 5.0, Stroke::new(1.6, crate::theme::TEXT), StrokeKind::Outside);
            }
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Folder colour {name}")));
            if response.on_hover_text(*name).clicked() {
                *cmd = Some(FolderCmd::Color(path.to_path_buf(), Some(name.to_string())));
                ui.close();
            }
        }
    });
    if has_color && crate::ui::menu::item(ui, "paint", "Default colour").clicked() {
        *cmd = Some(FolderCmd::Color(path.to_path_buf(), None));
        ui.close();
    }
    ui.separator();
    ui.label(RichText::new("Icon").small().color(theme::TEXT_MUTED));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (name, label) in super::icons::FOLDER_ICONS {
            let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
            let on: bool = *name == current_icon;
            theme::look::tile(ui.painter(), rect, theme::look::State::of(&response, on), Color32::TRANSPARENT);
            super::icons::paint(ui.ctx(), ui.painter(), Rect::from_center_size(rect.center(), vec2(18.0, 18.0)), name, crate::theme::TEXT);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Folder icon {label}")));
            if response.on_hover_text(*label).clicked() {
                *cmd = Some(FolderCmd::Icon(path.to_path_buf(), Some(name.to_string())));
                ui.close();
            }
        }
    });
    if has_icon
        && crate::ui::menu::item(ui, "sparkle", "Automatic icon").on_hover_text("Pick the icon from the folder name again").clicked()
    {
        *cmd = Some(FolderCmd::Icon(path.to_path_buf(), None));
        ui.close();
    }
    ui.separator();
    if crate::ui::menu::item(ui, "pen", "Rename...").clicked() {
        *cmd = Some(FolderCmd::Rename(path.to_path_buf()));
        ui.close();
    }
    if crate::ui::menu::item(ui, "delete", "Delete...").clicked() {
        *cmd = Some(FolderCmd::Delete(path.to_path_buf()));
        ui.close();
    }
}

struct TreeRow<'a> {
    path: &'a Path,
    icon: &'static str,
    has_color: bool,
    has_icon: bool,
    label: &'a str,
    depth: usize,
    kids: bool,
    file: bool,
    open: bool,
    current: bool,
    tint: Color32,
}

enum TreeHit {
    None,
    Select,
    Caret,
}

fn tree_row(ui: &mut egui::Ui, row: &TreeRow, target: &str, acts: &mut Vec<Act>, cmd: &mut Option<FolderCmd>) -> TreeHit {
    let (rect, response): (Rect, egui::Response) =
        crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 24.0), egui::Sense::click(), "Folder");
    let painter: egui::Painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let dragging: bool = response.dnd_hover_payload::<String>().is_some_and(|payload| payload.starts_with("res://"));
    crate::theme::look::row(&painter, rect, crate::theme::look::State::row(row.current, response.hovered() || dragging));
    if dragging {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.4, theme::ACCENT), StrokeKind::Inside);
    }
    let indent: f32 = 6.0 + row.depth as f32 * 14.0;
    let caret: Rect = Rect::from_min_size(rect.left_top() + vec2(indent, 0.0), vec2(16.0, rect.height()));
    let color: Color32 = if row.current { theme::TEXT } else { theme::TEXT_SECONDARY };
    if row.kids {
        let c: egui::Pos2 = caret.center();
        let points: Vec<egui::Pos2> = if row.open {
            vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 3.0)]
        } else {
            vec![c + vec2(-2.0, -3.5), c + vec2(3.0, 0.0), c + vec2(-2.0, 3.5)]
        };
        painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }
    let glyph_at: egui::Pos2 = pos2(caret.right() + 9.0, rect.center().y);
    if row.file {
        if !super::library_bar::module_badge(&painter, glyph_at, 7.0, row.path) {
            let class = file_class(row.path);
            kind_glyphs::paint(&painter, glyph_at, glyph_for(class), theme::TEXT_MUTED);
        }
    } else {
        kind_glyphs::paint(&painter, glyph_at, Glyph::Folder, row.tint);
    }
    let mut text_x: f32 = glyph_at.x + 14.0;
    if row.icon != "Folder" && !row.file {
        super::icons::paint(
            ui.ctx(),
            &painter,
            Rect::from_center_size(pos2(glyph_at.x + 18.0, glyph_at.y), vec2(14.0, 14.0)),
            row.icon,
            crate::theme::TEXT,
        );
        text_x += 18.0;
    }
    theme::text_fit(
        &painter,
        pos2(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        row.label,
        FontId::proportional(crate::theme::text::BODY),
        color,
        rect.right() - text_x - 6.0,
        true,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Folder {}", row.label)));
    if !row.file {
        crate::ui::menu::right_click(&response, |ui| folder_menu(ui, row.path, row.has_color, row.has_icon, row.icon, cmd));
    }
    if let Some(payload) = response.dnd_release_payload::<String>() {
        if payload.starts_with("res://") {
            acts.push(Act::MoveFile((*payload).clone(), target.to_string()));
        }
    }
    if response.clicked() {
        let at: Option<egui::Pos2> = response.interact_pointer_pos();
        return if row.kids && at.is_some_and(|point| point.x < caret.right() + 2.0) { TreeHit::Caret } else { TreeHit::Select };
    }
    TreeHit::None
}

impl Engine {
    pub(super) fn move_dragged(&mut self, from_res: &str, to_dir: &str) {
        let set: Vec<String> = drag_set(&self.xf.x.lib.picked, from_res);
        if set.len() < 2 {
            self.move_file(from_res, to_dir);
            return;
        }
        let Some(project) = self.project() else { return };
        let was_quiet: bool = self.xf.x.hist.quiet;
        self.xf.x.hist.quiet = true;
        let mut moved: Vec<(String, String, String)> = vec![];
        for one in &set {
            let from: PathBuf = project.join(one.trim_start_matches("res://"));
            let Some(name) = from.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if !from.exists() {
                continue;
            }
            let from_dir: String = from
                .parent()
                .and_then(|p| p.strip_prefix(&project).ok())
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            self.move_file(one, to_dir);
            let now: PathBuf = if to_dir.is_empty() { project.join(&name) } else { project.join(to_dir).join(&name) };
            if !from.exists() && now.exists() {
                moved.push((name, from_dir, to_dir.to_string()));
            }
        }
        self.xf.x.hist.quiet = was_quiet;
        self.xf.x.lib.picked.clear();
        self.xf.x.lib.anchor = None;
        if moved.is_empty() {
            return;
        }
        let count: usize = moved.len();
        let skipped: usize = set.len() - count;
        if skipped > 0 {
            notify(Level::Warn, format!("Moved {count} of {} items. The rest stayed where they were", set.len()));
        } else {
            notify(Level::Success, format!("Moved {count} items"));
        }
        self.record_step(super::history::Step::MovedMany(moved), format!("Move {count} items"));
    }

    pub(super) fn move_file(&mut self, from_res: &str, to_dir: &str) {
        let Some(project) = self.project() else { return };
        let from: PathBuf = project.join(from_res.trim_start_matches("res://"));
        if from.is_dir() {
            self.move_folder(&project, &from, to_dir);
            return;
        }
        if !from.is_file() {
            return;
        }
        let Some(name) = from.file_name().map(|name| name.to_os_string()) else { return };
        let dest: PathBuf = if to_dir.is_empty() { project.clone() } else { project.join(to_dir) };
        if from.parent() == Some(dest.as_path()) {
            return;
        }
        let to: PathBuf = dest.join(&name);
        if to.exists() {
            notify(Level::Warn, "A file with that name is already in that folder");
            return;
        }
        if std::fs::create_dir_all(&dest).is_err() || std::fs::rename(&from, &to).is_err() {
            notify(Level::Error, "The file could not be moved. It may be open in another program, or you may not have permission");
            return;
        }
        for suffix in [".import", ".uid"] {
            let old: PathBuf = PathBuf::from(format!("{}{}", from.display(), suffix));
            if old.exists() {
                let _ = std::fs::rename(&old, PathBuf::from(format!("{}{}", to.display(), suffix)));
            }
        }
        let moved: usize = super::refs::move_references(&project, from_res, &res_path(&project, &to));
        self.follow_moved_path(&project, &from, &to);
        self.xf.x.last_move = Some((
            res_path(&project, &to),
            from.parent().and_then(|p| p.strip_prefix(&project).ok()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        ));
        {
            let from_dir: String = from
                .parent()
                .and_then(|p| p.strip_prefix(&project).ok())
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            self.record_move(&name.to_string_lossy(), &from_dir, to_dir);
        }
        let shown: String = name.to_string_lossy().into_owned();
        notify(
            Level::Success,
            if moved > 0 { format!("Moved {shown} and updated {moved} file(s) that pointed at it") } else { format!("Moved {shown}") },
        );
        self.scan_files();
    }

    fn move_folder(&mut self, project: &Path, from: &Path, to_dir: &str) {
        let Some(name) = from.file_name().map(|name| name.to_os_string()) else { return };
        let dest: PathBuf = if to_dir.is_empty() { project.to_path_buf() } else { project.join(to_dir) };
        if from.parent() == Some(dest.as_path()) || dest.starts_with(from) {
            return;
        }
        let to: PathBuf = dest.join(&name);
        if to.exists() {
            notify(Level::Warn, "A folder with that name is already there");
            return;
        }
        fn files_in(dir: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path: PathBuf = entry.path();
                if path.is_dir() {
                    files_in(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut inside: Vec<PathBuf> = vec![];
        files_in(from, &mut inside);
        if std::fs::create_dir_all(&dest).is_err() || std::fs::rename(from, &to).is_err() {
            notify(Level::Error, "The folder could not be moved. A file in it may be open in another program");
            return;
        }
        self.fcol.moved(from, &to);
        self.xf.x.last_move = Some((
            res_path(project, &to),
            from.parent().and_then(|p| p.strip_prefix(project).ok()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        ));
        {
            let from_dir: String = from
                .parent()
                .and_then(|p| p.strip_prefix(project).ok())
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            self.record_move(&name.to_string_lossy(), &from_dir, to_dir);
        }
        let mut moved: usize = 0;
        for old in &inside {
            let Ok(relative) = old.strip_prefix(from) else { continue };
            moved += super::refs::move_references(project, &res_path(project, old), &res_path(project, &to.join(relative)));
        }
        self.follow_moved_path(project, from, &to);
        let shown: String = name.to_string_lossy().into_owned();
        notify(
            Level::Success,
            if moved > 0 { format!("Moved folder {shown} and updated {moved} reference(s)") } else { format!("Moved folder {shown}") },
        );
        self.scan_files();
    }

    fn library_scope(&self) -> String {
        self.xf.x.lib_dir.clone()
    }

    fn library_entries(&mut self, project: &Path) -> Vec<Entry> {
        let key: String = format!("{}|{}|{}|{}", self.xf.lib_tab, self.xf.lib_q, self.xf.x.lib_dir, project.display());
        if let Some((at, stamp, k, cached)) = &self.xf.x.lib_cache {
            if *k == key && *stamp == self.files_at && at.elapsed() < Duration::from_millis(900) {
                return cached.clone();
            }
        }
        let fresh: Vec<Entry> = self.library_entries_fresh(project);
        self.xf.x.lib_cache = Some((Instant::now(), self.files_at, key, fresh.clone()));
        fresh
    }

    #[cfg(test)]
    pub(super) fn library_entries_fresh_for_test(&mut self, project: &Path) -> usize {
        self.library_entries_fresh(project).len()
    }

    fn library_entries_fresh(&mut self, project: &Path) -> Vec<Entry> {
        let chip: usize = self.xf.lib_tab as usize;
        let query: String = self.xf.lib_q.clone();
        let mut entries: Vec<Entry> = Vec::new();
        if chip == 9 {
            let store = self.parts_store();
            for (id, title, sub, hot) in self.part_entries(project, &query) {
                let preview = store
                    .as_ref()
                    .map(|st| st.join(&id).join("preview.png"))
                    .filter(|p| p.is_file())
                    .map(|p| p.to_string_lossy().into_owned());
                entries.push(Entry {
                    payload: format!("part:{id}"),
                    title,
                    sub,
                    glyph: Glyph::Scene,
                    thumb: preview,
                    path: None,
                    class: FileClass::Other,
                    hot,
                    kids: 0,
                    nested: false,
                });
            }
            return entries;
        }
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
                    entries.push(Entry {
                        payload: format!("cast:{id}"),
                        title,
                        sub: "character".into(),
                        glyph: Glyph::Mover,
                        thumb: first_text(card, &["portrait", "image", "sprite", "thumb"]),
                        path: None,
                        class: FileClass::Other,
                        hot: false,
                        kids: 0,
                        nested: false,
                    });
                }
            } else {
                for moment in &hub.moments {
                    let id: String = first_text(moment, &["id"]).unwrap_or_default();
                    let title: String = first_text(moment, &["title", "id"]).unwrap_or_default();
                    if !glob_match(&query, &title) {
                        continue;
                    }
                    let picture: Option<String> = first_text(moment, &["thumb", "path"]);
                    let hot: bool = picture
                        .as_ref()
                        .is_some_and(|rel| self.xf.heat.hot.iter().any(|entry| entry.0 == rel.trim_start_matches("res://")));
                    entries.push(Entry {
                        payload: format!("moment:{id}"),
                        title,
                        sub: "moment".into(),
                        glyph: Glyph::Sprite,
                        thumb: picture,
                        path: None,
                        class: FileClass::Other,
                        hot,
                        kids: 0,
                        nested: false,
                    });
                }
            }
            return entries;
        }
        let scope: String = self.library_scope();
        let prefix: String = if scope.is_empty() { String::new() } else { format!("{scope}/") };
        let browse: bool = chip == 0 && query.trim().is_empty();
        let mut folders: BTreeMap<String, usize> = BTreeMap::new();
        let mut files: Vec<Entry> = Vec::new();
        for (path, _, is_dir) in &self.files {
            let relative: String = res_path(project, path);
            let short: &str = relative.trim_start_matches("res://");
            let Some(inner) = short.strip_prefix(prefix.as_str()) else { continue };
            if inner.is_empty() {
                continue;
            }
            if browse {
                if hidden_folder(short) {
                    continue;
                }
                if let Some((first, _)) = inner.split_once('/') {
                    if !*is_dir {
                        *folders.entry(first.to_string()).or_default() += usize::from(
                            !path.extension().is_some_and(|ext| ext == "import" || ext == "uid") && !internal_file(path, short),
                        );
                    }
                    continue;
                }
                if *is_dir {
                    folders.entry(inner.to_string()).or_default();
                    continue;
                }
            } else if *is_dir {
                continue;
            }
            if path.extension().is_some_and(|ext| ext == "import" || ext == "uid") || internal_file(path, short) {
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
            if !glob_match(&query, short) {
                continue;
            }
            if !browse && query.trim().is_empty() && hidden_folder(short) {
                continue;
            }
            let hot: bool = self.xf.heat.hot.iter().any(|entry| entry.0 == short);
            let title: String = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let sub: String = if browse {
                match super::library_bar::picture_size(path).filter(|_| class == FileClass::Picture) {
                    Some((w, h)) => format!("{w} × {h}"),
                    None if path.extension().is_some_and(|e| e == "gd") && path.with_extension("kn").is_file() => {
                        format!("made from {}.kn", path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                    }
                    None => class_label(class).to_string(),
                }
            } else {
                short.rsplit_once('/').map(|(folder, _)| folder.to_string()).unwrap_or_default()
            };
            let thumb: Option<String> = match class {
                FileClass::Picture => Some(relative.clone()),
                FileClass::Scene => super::libx::scene_thumb(project, &relative),
                _ if super::libx::can_preview(path) => {
                    let made: Option<String> = super::libx::scene_thumb(project, &relative);
                    let stale: bool = made.as_ref().is_none_or(|file| {
                        super::libx::modified(&project.join(file.trim_start_matches("res://"))) < super::libx::modified(path)
                    });
                    if stale && !self.xf.x.lib.wanted.contains(&relative) {
                        self.xf.x.lib.wanted.push(relative.clone());
                    }
                    made
                }
                _ => None,
            };
            files.push(Entry {
                payload: relative.clone(),
                title,
                sub,
                glyph: glyph_for(class),
                thumb,
                path: Some(path.clone()),
                class,
                hot,
                kids: 0,
                nested: false,
            });
        }
        for (name, count) in folders {
            let path: PathBuf = project.join(&prefix).join(&name);
            entries.push(Entry {
                payload: format!("res://{prefix}{name}"),
                title: name,
                sub: if count == 1 { "1 file".into() } else { format!("{count} files") },
                glyph: Glyph::Folder,
                thumb: None,
                path: Some(path),
                class: FileClass::Folder,
                hot: false,
                kids: 0,
                nested: false,
            });
        }
        match self.xf.x.lib.sort {
            1 => files.sort_by_key(|entry| (class_label(entry.class), entry.title.to_lowercase())),
            2 => files.sort_by_cached_key(|entry| std::cmp::Reverse(entry.path.as_deref().map(super::libx::modified))),
            _ => files.sort_by_cached_key(|entry| entry.title.to_lowercase()),
        }
        let files: Vec<Entry> = nest_generated(files, &self.xf.x.lib.gen_open);
        entries.extend(files);
        entries
    }

    fn library_dirs(&self, project: &Path) -> Vec<(String, usize, bool, bool)> {
        let mut found: Vec<(String, bool)> = Vec::new();
        for (path, _, is_dir) in &self.files {
            let relative: String = res_path(project, path);
            let short: String = relative.trim_start_matches("res://").to_string();
            let name = short.rsplit('/').next().unwrap_or("");
            if short.is_empty() || hidden_folder(&short) || name.starts_with('.') || name.ends_with(".import") || name.ends_with(".uid") {
                continue;
            }
            found.push((short, !*is_dir));
        }
        let parents: std::collections::HashSet<String> =
            found.iter().filter_map(|(one, _)| one.rsplit_once('/').map(|(parent, _)| parent.to_string())).collect();
        found.retain(|(one, _)| {
            let mut at: &str = one;
            while let Some((parent, _)) = at.rsplit_once('/') {
                if !self.xf.x.lib_open.contains(parent) {
                    return false;
                }
                at = parent;
            }
            true
        });
        found.retain(|(one, is_file)| !*is_file || one.contains('/'));
        found.sort_by_cached_key(|(one, is_file)| {
            let parts: Vec<&str> = one.split('/').collect();
            let last = parts.len() - 1;
            parts.iter().enumerate().map(|(i, p)| (i == last && *is_file, p.to_lowercase())).collect::<Vec<_>>()
        });
        found
            .into_iter()
            .map(|(one, is_file)| {
                let depth = one.matches('/').count() + 1;
                let kids = !is_file && parents.contains(&one);
                (one, depth, kids, is_file)
            })
            .collect()
    }

    fn library_tree(&mut self, ui: &mut egui::Ui, project: &Path, acts: &mut Vec<Act>, cmd: &mut Option<FolderCmd>) {
        let rows: Vec<(String, usize, bool, bool)> = self.library_dirs(project);
        let current: String = self.xf.x.lib_dir.clone();
        let mut go: Option<String> = None;
        self.load_favorites(project);
        let favorites: Vec<String> = self.xf.x.lib.favorites.clone();
        let mut show: Option<String> = None;
        egui::ScrollArea::vertical().id_salt(ui.scope_id().with("lib_tree_scroll")).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let (head, response): (Rect, egui::Response) = crate::theme::kit::hand_drawn(
                ui,
                vec2(ui.available_width(), 24.0),
                egui::Sense::click(),
                "Files and folders you starred from their right-click menu",
            );
            if response.hovered() {
                ui.painter().rect_filled(head, 5.0, theme::DOCK);
            }
            ui.painter().text(
                head.left_center() + vec2(12.0, 0.0),
                Align2::CENTER_CENTER,
                "★",
                FontId::proportional(crate::theme::text::BODY),
                theme::DECORATION,
            );
            theme::text_fit(
                ui.painter(),
                head.left_center() + vec2(26.0, 0.0),
                Align2::LEFT_CENTER,
                "Favourites",
                FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_SECONDARY,
                head.width() - 32.0,
                true,
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Favourites"));
            if response.on_hover_text("Files and folders you starred from their right-click menu").clicked() {
                self.xf.x.lib_favs_open = !self.xf.x.lib_favs_open;
            }
            if self.xf.x.lib_favs_open {
                if favorites.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Right-click a file or folder to add it")
                                .size(crate::theme::text::SMALL)
                                .color(theme::TEXT_MUTED),
                        )
                        .wrap(),
                    );
                }
                for resource in &favorites {
                    let (row, hit): (Rect, egui::Response) =
                        crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 22.0), egui::Sense::click(), "Resource");
                    if hit.hovered() {
                        ui.painter().rect_filled(row, 4.0, theme::DOCK);
                    }
                    let name: &str = resource.trim_start_matches("res://").rsplit('/').next().unwrap_or(resource);
                    theme::text_fit(
                        ui.painter(),
                        row.left_center() + vec2(26.0, 0.0),
                        Align2::LEFT_CENTER,
                        name,
                        FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT_SECONDARY,
                        row.width() - 32.0,
                        true,
                    );
                    if hit.on_hover_text(resource).clicked() {
                        show = Some(resource.clone());
                    }
                }
            }
            let root_tint: Color32 = self.fcol.color_of(project, project);
            let root: TreeRow = TreeRow {
                path: project,
                icon: self.fcol.icon_of(project),
                has_color: self.fcol.has_color_override(project),
                has_icon: self.fcol.has_icon_override(project),
                label: "Project",
                depth: 0,
                kids: false,
                file: false,
                open: true,
                current: current.is_empty(),
                tint: root_tint,
            };
            if !matches!(tree_row(ui, &root, "", acts, cmd), TreeHit::None) {
                go = Some(String::new());
            }
            for (relative, depth, kids, file) in rows {
                let name: &str = relative.rsplit('/').next().unwrap_or(&relative);
                let open: bool = self.xf.x.lib_open.contains(&relative);
                let tint: Color32 = self.fcol.color_of(project, &project.join(&relative));
                let abs: PathBuf = project.join(&relative);
                let row: TreeRow = TreeRow {
                    path: &abs,
                    icon: self.fcol.icon_of(&abs),
                    has_color: self.fcol.has_color_override(&abs),
                    has_icon: self.fcol.has_icon_override(&abs),
                    label: name,
                    depth,
                    kids,
                    file,
                    open,
                    current: current == relative,
                    tint,
                };
                if file {
                    if !matches!(tree_row(ui, &row, &relative, acts, cmd), TreeHit::None) {
                        show = Some(format!("res://{relative}"));
                    }
                    continue;
                }
                match tree_row(ui, &row, &relative, acts, cmd) {
                    TreeHit::Caret => {
                        if !self.xf.x.lib_open.remove(&relative) {
                            self.xf.x.lib_open.insert(relative.clone());
                        }
                    }
                    TreeHit::Select => {
                        if kids {
                            self.xf.x.lib_open.insert(relative.clone());
                        }
                        go = Some(relative.clone());
                    }
                    TreeHit::None => {}
                }
            }
        });
        if let Some(resource) = show {
            self.library_show(project, &resource, acts);
        }
        if let Some(dir) = go {
            self.library_go(&dir);
        }
    }

    pub(super) fn library_go(&mut self, dir: &str) {
        let mut at: &str = dir;
        while let Some((parent, _)) = at.rsplit_once('/') {
            self.xf.x.lib_open.insert(parent.to_string());
            at = parent;
        }
        if self.xf.x.lib_dir != dir {
            self.xf.x.lib.picked.clear();
            self.xf.x.lib.anchor = None;
            let here: String = std::mem::replace(&mut self.xf.x.lib_dir, dir.to_string());
            self.xf.x.lib.back.push(here);
            self.xf.x.lib.forward.clear();
        }
    }

    pub(super) fn library_crumbs(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let dir: String = self.xf.x.lib_dir.clone();
        let mut go: Option<String> = None;
        {
            ui.spacing_mut().item_spacing.x = 5.0;
            let mut crumbs: Vec<(String, String)> = vec![("Project".into(), String::new())];
            let mut acc: String = String::new();
            for part in dir.split('/').filter(|part| !part.is_empty()) {
                acc = if acc.is_empty() { part.to_string() } else { format!("{acc}/{part}") };
                crumbs.push((part.to_string(), acc.clone()));
            }
            let last: usize = crumbs.len() - 1;
            for (index, (name, target)) in crumbs.iter().enumerate() {
                if index > 0 {
                    ui.label(RichText::new("›").color(theme::TEXT_MUTED));
                }
                let response: egui::Response = ui.add(
                    crate::theme::kit::Button::new(
                        RichText::new(name)
                            .color(if index == last { theme::TEXT } else { theme::TEXT_SECONDARY })
                            .size(crate::theme::text::BODY),
                    )
                    .frame(false),
                );
                if response.hovered() && response.dnd_hover_payload::<String>().is_some_and(|payload| payload.starts_with("res://")) {
                    ui.painter().rect_stroke(response.rect, 4.0, Stroke::new(1.2, theme::ACCENT), StrokeKind::Inside);
                }
                if let Some(payload) = response.dnd_release_payload::<String>() {
                    if payload.starts_with("res://") {
                        acts.push(Act::MoveFile((*payload).clone(), target.clone()));
                    }
                }
                if response.clicked() {
                    go = Some(target.clone());
                }
            }
        }
        if let Some(target) = go {
            self.library_go(&target);
        }
    }

    pub(super) fn library_tab(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(project) = self.project() else { return };
        self.fcol.ensure(&project);
        let content: bool = self.content_installed();
        if (!content && matches!(self.xf.lib_tab, 6 | 7)) || self.xf.lib_tab == 8 {
            self.xf.lib_tab = 0;
        }
        if !self.xf.x.lib_dir.is_empty() && !project.join(&self.xf.x.lib_dir).is_dir() {
            self.xf.x.lib_dir.clear();
        }
        let here: PathBuf = if self.xf.x.lib_dir.is_empty() { project.clone() } else { project.join(&self.xf.x.lib_dir) };
        self.library_toolbar(ui, acts, &project, content, &here);
        let entries: Vec<Entry> = self.library_entries(&project);
        self.request_thumbnails();
        let content_chip: bool = matches!(self.xf.lib_tab, 6 | 7);
        if !content_chip && self.xf.x.lib_tree && ui.available_width() >= 430.0 {
            let mut tree_cmd: Option<FolderCmd> = None;
            egui::Panel::left(ui.scope_id().with("lib_tree"))
                .default_size(180.0)
                .size_range(120.0..=320.0)
                .frame(egui::Frame::NONE.fill(theme::BACKGROUND).corner_radius(6).inner_margin(egui::Margin::same(4)))
                .show_still(ui, |ui| {
                    self.library_tree(ui, &project, acts, &mut tree_cmd);
                });
            self.apply_folder_cmd(tree_cmd, acts, ui.ctx());
        }
        let picked: Option<PathBuf> = self.file_sel.clone().filter(|path| path.is_file() && path.starts_with(&project));
        if let Some(path) = picked {
            let narrow: bool = ui.available_width() < 620.0;
            if !narrow || !super::assets::params_for(&path).is_empty() {
                let class: FileClass = file_class(&path);
                let relative: String = res_path(&project, &path);
                let picture: Option<String> = match class {
                    FileClass::Picture => Some(relative.clone()),
                    FileClass::Scene => super::libx::scene_thumb(&project, &relative),
                    _ if super::libx::can_preview(&path) => super::libx::scene_thumb(&project, &relative),
                    _ => None,
                };
                let mut one: u32 = 1;
                let texture: Option<TextureId> = picture.as_ref().and_then(|relative| thumb(ui.ctx(), &project, relative, &mut one));
                let shape: Option<egui::Vec2> = picture
                    .as_ref()
                    .map(|relative| fitted(ui.ctx(), &project, relative, Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 1000.0))).size());
                egui::Panel::right(ui.scope_id().with("lib_details"))
                    .resizable(false)
                    .exact_size(if narrow { 200.0 } else { 250.0 })
                    .frame(egui::Frame::NONE.fill(theme::BACKGROUND).corner_radius(6).inner_margin(egui::Margin::same(10)))
                    .show(ui, |ui| {
                        self.library_details(ui, acts, &project, &path, texture, shape, class_label(class));
                    });
            }
        }
        if entries.is_empty() {
            ui.add_space(8.0);
            let text: &str = if !self.xf.lib_q.is_empty() {
                "Nothing matches that search."
            } else if self.xf.x.lib_dir.is_empty() {
                "No files. Import pictures and sounds, or create a scene."
            } else {
                "This folder is empty. Drag files here from another folder, or use + New."
            };
            ui.label(RichText::new(text).color(theme::TEXT_MUTED));
            if self.xf.lib_q.is_empty() {
                let rest = ui.available_rect_before_wrap();
                let mut cmd: Option<FolderCmd> = None;
                let menu = self.lib_here_menu(&here);
                crate::ui::menu::right_click(
                    &crate::theme::kit::name(
                        ui,
                        ui.interact(rest, ui.scope_id().with("lib_empty_space"), egui::Sense::click()),
                        "Library background",
                    ),
                    |ui| menu(ui, &mut cmd),
                );
                self.apply_folder_cmd(cmd, acts, ui.ctx());
            }
            return;
        }
        let here_menu = self.lib_here_menu(&here);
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
        let row_height: f32 = if grid { cell + 34.0 } else { 24.0 };
        let total_rows: usize = entries.len().div_ceil(columns);
        let selected: Option<PathBuf> = self.file_sel.clone();
        let shown_order: Vec<String> = entries.iter().filter(|e| e.path.is_some()).map(|e| e.payload.clone()).collect();
        let current_pick: Option<String> = selected.as_ref().filter(|p| p.starts_with(&project)).map(|p| res_path(&project, p));
        let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        let mut budget: u32 = 3;
        let mut enter: Option<String> = None;
        let mut folder_cmd: Option<FolderCmd> = None;
        let ctx: egui::Context = ui.ctx().clone();
        egui::ScrollArea::vertical().id_salt(ui.scope_id().with("eng_library")).auto_shrink([false, false]).show_rows(
            ui,
            row_height,
            total_rows,
            |ui, range| {
                // Registered before the files, so a file under the pointer wins and only the empty space opens the
                // folder's own menu (QA-0117).
                let space = ui.max_rect().intersect(ui.clip_rect());
                crate::ui::menu::right_click(&crate::theme::kit::name(
                    ui,
                    ui.interact(space, ui.scope_id().with("lib_space"), egui::Sense::click()),
                    "Library background",
                ), |ui| here_menu(ui, &mut folder_cmd));
                for row in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                        for column in 0..columns {
                            let Some(entry) = entries.get(row * columns + column) else { break };
                            let size: egui::Vec2 =
                                if grid { vec2(cell, row_height - 2.0) } else { vec2(ui.available_width(), row_height - 2.0) };
                            let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                            let painter: egui::Painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                            let is_folder: bool = entry.class == FileClass::Folder;
                            let is_selected: bool = !is_folder && entry.path.is_some() && entry.path == selected;
                            let drop_here: bool =
                                is_folder && response.dnd_hover_payload::<String>().is_some_and(|payload| payload.starts_with("res://"));
                            let many: bool = self.xf.x.lib.picked.contains(&entry.payload);
                            let is_selected: bool = if self.xf.x.lib.picked.is_empty() { is_selected } else { many };
                            let fill: Color32 = if is_selected || drop_here {
                                theme::SELECTED
                            } else if response.hovered() {
                                theme::DOCK
                            } else {
                                Color32::TRANSPARENT
                            };
                            painter.rect_filled(rect, 6.0, fill);
                            if is_selected {
                                painter.rect_stroke(rect, 6.0, Stroke::new(theme::size::SELECTED_EDGE, theme::SELECTED_EDGE), StrokeKind::Inside);
                            }
                            if drop_here {
                                painter.rect_stroke(rect, 6.0, Stroke::new(1.6, theme::ACCENT), StrokeKind::Inside);
                            }
                            let tint: Color32 = entry
                                .path
                                .as_deref()
                                .filter(|_| !is_folder)
                                .map_or_else(|| kinds::family_color(kinds::Family::Other), super::file_kinds::tint);
                            if response.clicked() || response.secondary_clicked() {
                                if let Some(path) = &entry.path {
                                    self.files_pick(path);
                                }
                            }
                            if is_folder && self.xf.x.files_focus && self.xf.x.files_cursor == entry.path {
                                painter.rect_stroke(rect, 6.0, Stroke::new(1.2, theme::ACCENT), StrokeKind::Inside);
                            }
                            let folder_tint: Color32 = if is_folder {
                                entry.path.as_ref().map(|dir| self.fcol.color_of(&project, dir)).unwrap_or(tint)
                            } else {
                                tint
                            };
                            if grid {
                                let picture: Rect =
                                    Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, rect.height() - 34.0));
                                let texture: Option<TextureId> =
                                    entry.thumb.as_ref().and_then(|relative| thumb(&ctx, &project, relative, &mut budget));
                                match texture {
                                    Some(id) => {
                                        super::library_bar::checker(&painter, picture);
                                        painter.image(
                                            id,
                                            entry
                                                .thumb
                                                .as_ref()
                                                .map_or(picture.shrink(1.0), |r| fitted(&ctx, &project, r, picture.shrink(1.0))),
                                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                            crate::theme::TEXT,
                                        );
                                    }
                                    None if is_folder => {
                                        painter.rect_filled(picture, 4.0, theme::BACKGROUND);
                                        paint_folder(
                                            &ctx,
                                            &painter,
                                            picture,
                                            folder_tint,
                                            entry.path.as_ref().map_or("Folder", |dir| self.fcol.icon_of(dir)),
                                        );
                                    }
                                    None if entry
                                        .path
                                        .as_deref()
                                        .is_some_and(|p| super::previews::paint_tile(&ctx, &painter, picture, p, tint)) => {}
                                    None => {
                                        painter.rect_filled(picture, 4.0, theme::BACKGROUND);
                                        match entry
                                            .path
                                            .as_deref()
                                            .and_then(|p| super::file_kinds::head(&ctx, p, 9))
                                            .filter(|t| !t.trim().is_empty())
                                        {
                                            Some(text) => {
                                                let inside = painter.with_clip_rect(picture.shrink(3.0).intersect(painter.clip_rect()));
                                                for (row, line) in text.lines().take(9).enumerate() {
                                                    let y = picture.top() + 7.0 + row as f32 * 7.0;
                                                    let indent = line.chars().take_while(|c| c.is_whitespace()).count() as f32 * 2.0;
                                                    let long = line.trim().chars().count() as f32 * 1.6;
                                                    if long > 0.0 {
                                                        inside.rect_filled(
                                                            Rect::from_min_size(pos2(picture.left() + 6.0 + indent, y), vec2(long, 3.0)),
                                                            1.0,
                                                            if row == 0 {
                                                                tint.gamma_multiply(0.8)
                                                            } else {
                                                                theme::TEXT_MUTED.gamma_multiply(0.7)
                                                            },
                                                        );
                                                    }
                                                }
                                                kind_glyphs::paint(&painter, picture.right_bottom() - vec2(11.0, 11.0), entry.glyph, tint);
                                            }
                                            None => kind_glyphs::paint(&painter, picture.center(), entry.glyph, tint),
                                        }
                                        painter.rect_filled(
                                            Rect::from_min_size(picture.left_bottom() - vec2(0.0, 3.0), vec2(picture.width(), 3.0)),
                                            1.0,
                                            tint,
                                        );
                                    }
                                }
                                if !is_folder && let Some(path) = entry.path.as_deref() {
                                    super::library_bar::module_badge(&painter, picture.left_top() + vec2(13.0, 13.0), 10.0, path);
                                }
                                let room: f32 = rect.width() - 12.0;
                                theme::text_fit(
                                    &painter,
                                    rect.center_bottom() + vec2(0.0, -21.0),
                                    Align2::CENTER_CENTER,
                                    &entry.title,
                                    FontId::proportional(crate::theme::text::BODY),
                                    theme::TEXT,
                                    room,
                                    true,
                                );
                                if !entry.sub.is_empty() {
                                    theme::text_fit(
                                        &painter,
                                        rect.center_bottom() + vec2(0.0, -9.0),
                                        Align2::CENTER_CENTER,
                                        &entry.sub,
                                        FontId::proportional(crate::theme::text::SMALL),
                                        theme::TEXT_MUTED,
                                        room,
                                        false,
                                    );
                                }
                            } else {
                                if is_folder {
                                    kind_glyphs::paint(&painter, rect.left_center() + vec2(16.0, 0.0), Glyph::Folder, folder_tint);
                                    let emblem: &str = entry.path.as_ref().map_or("Folder", |dir| self.fcol.icon_of(dir));
                                    if emblem != "Folder" {
                                        super::icons::paint(
                                            &ctx,
                                            &painter,
                                            Rect::from_center_size(rect.left_center() + vec2(34.0, 0.0), vec2(14.0, 14.0)),
                                            emblem,
                                            crate::theme::TEXT,
                                        );
                                    }
                                } else {
                                    painter.rect_filled(
                                        Rect::from_min_size(rect.left_top() + vec2(1.0, 4.0), vec2(3.0, rect.height() - 8.0)),
                                        1.0,
                                        tint,
                                    );
                                    match entry
                                        .thumb
                                        .as_ref()
                                        .filter(|_| entry.class == FileClass::Picture)
                                        .and_then(|relative| thumb(&ctx, &project, relative, &mut budget))
                                    {
                                        Some(id) => {
                                            let slot = Rect::from_center_size(rect.left_center() + vec2(17.0, 0.0), vec2(20.0, 20.0));
                                            painter.image(
                                                id,
                                                entry.thumb.as_ref().map_or(slot, |r| fitted(&ctx, &project, r, slot)),
                                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                                crate::theme::TEXT,
                                            );
                                        }
                                        None => kind_glyphs::paint(&painter, rect.left_center() + vec2(16.0, 0.0), entry.glyph, tint),
                                    }
                                }
                                let sub_font: FontId = FontId::proportional(crate::theme::text::SMALL);
                                let sub_text: String =
                                    theme::elide(&painter, &entry.sub, &sub_font, (rect.width() * 0.4).min(240.0), false);
                                let sub_width: f32 = painter.layout_no_wrap(sub_text.clone(), sub_font.clone(), theme::TEXT_MUTED).size().x;
                                let dot_room: f32 = if entry.hot { 14.0 } else { 0.0 };
                                painter.text(
                                    rect.right_center() + vec2(-8.0 - dot_room, 0.0),
                                    Align2::RIGHT_CENTER,
                                    sub_text,
                                    sub_font,
                                    theme::TEXT_MUTED,
                                );
                                theme::text_fit(
                                    &painter,
                                    rect.left_center()
                                        + vec2(
                                            if is_folder && self.fcol.icon_of(entry.path.as_deref().unwrap_or(Path::new(""))) != "Folder" {
                                                50.0
                                            } else {
                                                36.0
                                            },
                                            0.0,
                                        ),
                                    Align2::LEFT_CENTER,
                                    &entry.title,
                                    FontId::proportional(crate::theme::text::BODY),
                                    theme::TEXT,
                                    rect.width() - 50.0 - sub_width - dot_room - 22.0,
                                    true,
                                );
                            }
                            if entry.hot {
                                let dot: Pos2 =
                                    if grid { rect.right_top() + vec2(-8.0, 8.0) } else { rect.right_center() + vec2(-9.0, 0.0) };
                                painter.circle_filled(dot, 3.5, theme::ACCENT);
                            }
                            if entry.nested {
                                let x: f32 = rect.left() + 2.0;
                                let stroke = egui::Stroke::new(1.2, theme::TEXT_MUTED);
                                painter.line_segment([pos2(x, rect.top() + 2.0), pos2(x, rect.center().y)], stroke);
                                painter.line_segment([pos2(x, rect.center().y), pos2(x + 5.0, rect.center().y)], stroke);
                            }
                            if entry.kids > 0 {
                                let at: Pos2 = if grid {
                                    rect.left_top() + vec2(12.0, 12.0)
                                } else {
                                    let sub_w: f32 = painter
                                        .layout_no_wrap(
                                            entry.sub.clone(),
                                            FontId::proportional(crate::theme::text::SMALL),
                                            theme::TEXT_MUTED,
                                        )
                                        .size()
                                        .x;
                                    rect.right_center()
                                        + vec2(
                                            -8.0 - (rect.width() * 0.4).min(240.0).min(sub_w) - 16.0 - if entry.hot { 14.0 } else { 0.0 },
                                            0.0,
                                        )
                                };
                                let ar: Rect = Rect::from_center_size(at, vec2(18.0, 18.0));
                                let open_now: bool = entry.path.as_ref().is_some_and(|p| self.xf.x.lib.gen_open.contains(p));
                                let arrow = crate::theme::kit::name(
                                    ui,
                                    ui.interact(ar, ui.scope_id().with(("gen_arrow", &entry.payload)), egui::Sense::click()),
                                    "Generated files",
                                )
                                .on_hover_text(if open_now {
                                    "Hide the generated files"
                                } else {
                                    "Show the generated files (.gd made from this script)"
                                });
                                if arrow.hovered() {
                                    painter.rect_filled(ar, 4.0, theme::CONTROL);
                                }
                                super::icons::paint(
                                    &ctx,
                                    &painter,
                                    ar.shrink(1.0),
                                    if open_now { "GuiTreeArrowDown" } else { "GuiTreeArrowRight" },
                                    theme::TEXT_SECONDARY,
                                );
                                if arrow.clicked() {
                                    if let Some(p) = &entry.path {
                                        let set = &mut self.xf.x.lib.gen_open;
                                        if !set.remove(p) {
                                            set.insert(p.clone());
                                        }
                                    }
                                }
                            }
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    if is_folder { format!("Folder {}", entry.title) } else { entry.title.clone() },
                                )
                            });
                            if response.drag_started() {
                                if !many {
                                    self.xf.x.lib.picked.clear();
                                }
                                response.dnd_set_drag_payload(entry.payload.clone());
                            }
                            if response.clicked() && entry.path.is_some() {
                                let (toggle, range): (bool, bool) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                                let lib = &mut self.xf.x.lib;
                                select_click(
                                    &mut lib.picked,
                                    &mut lib.anchor,
                                    &shown_order,
                                    &entry.payload,
                                    current_pick.as_deref(),
                                    toggle,
                                    range,
                                );
                            }
                            if is_folder {
                                if let Some(payload) = response.dnd_release_payload::<String>() {
                                    if payload.starts_with("res://") {
                                        acts.push(Act::MoveFile(
                                            (*payload).clone(),
                                            entry.payload.trim_start_matches("res://").to_string(),
                                        ));
                                    }
                                }
                                if response.double_clicked() {
                                    enter = Some(entry.payload.trim_start_matches("res://").to_string());
                                }
                            } else if response.clicked() {
                                if let Some(path) = &entry.path {
                                    acts.push(Act::FileSel(path.clone()));
                                }
                            }
                            if !is_folder && response.double_clicked() {
                                if let Some(path) = &entry.path {
                                    match entry.class {
                                        FileClass::Scene => acts.push(Act::OpenScene(res_path(&project, path))),
                                        FileClass::Script => acts.push(Act::OpenFile(path.clone())),
                                        _ if super::file_kinds::module_of(path).is_some() || super::file_kinds::is_text(path) => {
                                            acts.push(Act::OpenFile(path.clone()))
                                        }
                                        _ if Engine::asset_has_editor(path) => acts.push(Act::EditAsset(path.clone())),
                                        _ => acts.push(Act::FileSel(path.clone())),
                                    }
                                }
                            }
                            // The hover text is only worked out when the pointer is on the tile (it reads the picture header and the file size).
                            let base_tip = || -> String {
                                match (&entry.path, entry.class) {
                                    (_, FileClass::Folder) => format!(
                                        "{}
Double-click to open. Drop files on it to move them in.",
                                        entry.payload
                                    ),
                                    (Some(path), FileClass::Picture) => {
                                        let size: String =
                                            image::image_dimensions(path).map(|(w, h)| format!("{w} x {h} px")).unwrap_or_default();
                                        let bytes: u64 = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
                                        format!(
                                            "{}
{}   {} KB",
                                            entry.payload,
                                            size,
                                            bytes / 1024
                                        )
                                    }
                                    (Some(_), _) => entry.payload.clone(),
                                    _ => format!("{}: drag it into the scene", entry.title),
                                }
                            };
                            let preview = entry.path.clone().filter(|_| !is_folder);
                            let picked_count: usize = self.xf.x.lib.picked.len();
                            let tip_of = || -> String {
                                let tip = base_tip();
                                if many && picked_count > 1 {
                                    format!("{tip}\n{picked_count} selected. Drag one to move them all.")
                                } else {
                                    tip
                                }
                            };
                            let response: egui::Response = response.on_hover_ui(|ui| {
                                ui.label(tip_of());
                                if let Some(path) = &preview {
                                    if file_class(path) == FileClass::Picture {
                                        if let Some(id) =
                                            entry.thumb.as_ref().and_then(|relative| thumb(ui.ctx(), &project, relative, &mut 1))
                                        {
                                            let (r, _) = ui.allocate_exact_size(vec2(180.0, 140.0), egui::Sense::hover());
                                            let shown = entry.thumb.as_ref().map_or(r, |t| fitted(ui.ctx(), &project, t, r));
                                            ui.painter().image(
                                                id,
                                                shown,
                                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                                crate::theme::TEXT,
                                            );
                                        }
                                    } else {
                                        super::file_kinds::hover_preview(ui, path);
                                    }
                                    super::library_bar::owner_line(ui, path);
                                }
                            });
                            crate::ui::menu::right_click(&response, |ui| {
                                let relative: String = entry.payload.clone();
                                if let Some(id) = entry.payload.strip_prefix("part:") {
                                    super::parts_ui::part_menu(ui, id, &project, acts);
                                    return;
                                }
                                if relative.ends_with(".tmj") || relative.ends_with(".json") && relative.contains("map") {
                                    if crate::ui::menu::item(ui, "import", "Import as a map")
                                        .on_hover_text(
                                            "Makes a scene with tile layers, spawn points, warps and events from this Tiled map (in maps/)",
                                        )
                                        .clicked()
                                    {
                                        let source = project.join(relative.trim_start_matches("res://"));
                                        let target = super::map_import::default_target(&project, &source);
                                        match super::map_import::import_tiled(&project, &source, &target) {
                                            Ok(n) => {
                                                crate::modules::notify(
                                                    crate::modules::Level::Info,
                                                    format!("Imported {n} tiles and objects into {}", target.display()),
                                                );
                                                acts.push(Act::OpenScene(format!(
                                                    "res://{}",
                                                    target.strip_prefix(&project).unwrap_or(&target).to_string_lossy().replace('\\', "/")
                                                )));
                                            }
                                            Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
                                        }
                                        ui.close();
                                    }
                                    ui.separator();
                                }
                                match entry.class {
                                    FileClass::Folder => {
                                        if crate::ui::menu::item(ui, "open", "Open").clicked() {
                                            enter = Some(relative.trim_start_matches("res://").to_string());
                                            ui.close();
                                        }
                                        if let Some(path) = &entry.path {
                                            ui.separator();
                                            folder_menu(
                                                ui,
                                                path,
                                                self.fcol.has_color_override(path),
                                                self.fcol.has_icon_override(path),
                                                self.fcol.icon_of(path),
                                                &mut folder_cmd,
                                            );
                                            ui.separator();
                                            if crate::ui::menu::item(ui, "library", "Save its scripts as a reusable asset…")
                                                .on_hover_text(
                                                    "Every .gd, .cs and .kn script in this folder, kept together in your library",
                                                )
                                                .clicked()
                                            {
                                                acts.push(Act::Part(super::parts_ui::PartCmd::SaveFolder(relative.clone())));
                                                ui.close();
                                            }
                                            ui.separator();
                                            if crate::ui::menu::item(ui, "plus", "New scene inside...").clicked() {
                                                acts.push(Act::Dlg(Dlg::NewScene { dir: path.clone(), name: "new_scene".into(), root: 0 }));
                                                ui.close();
                                            }
                                            if crate::ui::menu::item(ui, "plus", "New script inside...").clicked() {
                                                acts.push(Act::Dlg(Dlg::NewScript {
                                                    dir: path.clone(),
                                                    name: "new_script".into(),
                                                    attach: None,
                                                    detached: false,
                                                    kind: self.project_language(),
                                                    template: 0,
                                                }));
                                                ui.close();
                                            }
                                        }
                                    }
                                    FileClass::Scene => {
                                        if crate::ui::menu::item(ui, "open", "Open").clicked() {
                                            acts.push(Act::OpenScene(relative.clone()));
                                            ui.close();
                                        }
                                        if crate::ui::menu::item(ui, "play", "Play this scene").clicked() {
                                            acts.push(Act::PlayPath(relative.clone()));
                                            ui.close();
                                        }
                                        if crate::ui::menu::item(ui, "plus", "New inherited scene")
                                            .on_hover_text("A copy that keeps following this one; change only what differs")
                                            .clicked()
                                        {
                                            if let Some(project) = self.project() {
                                                let base = project.join(relative.trim_start_matches("res://"));
                                                let base_res = format!("res://{}", relative.trim_start_matches("res://"));
                                                match super::scene_ops::make_inherited_scene(&base, &base_res) {
                                                    Ok(made) => {
                                                        acts.push(Act::Created(vec![made.clone()]));
                                                        acts.push(Act::RefreshFiles);
                                                        acts.push(Act::OpenScene(super::res_path(&project, &made)));
                                                    }
                                                    Err(why) => notify(Level::Error, format!("{why:#}")),
                                                }
                                            }
                                            ui.close();
                                        }
                                        let is_main: bool = self.main_scene().as_deref() == Some(relative.as_str());
                                        if crate::ui::menu::item_if(ui, !is_main, "play_scene", if is_main { "This is the main scene" } else { "Set as main scene" })
                                        .on_disabled_hover_text("It is already the main scene")
                                        .on_hover_text("The scene Play starts from")
                                        .clicked()
                                        {
                                            acts.push(Act::SetMainScene(relative.clone()));
                                            ui.close();
                                        }
                                        if crate::ui::menu::item(ui, "plus", "New variant of this scene")
                                            .on_hover_text("A scene that inherits this one and can change it")
                                            .clicked()
                                        {
                                            if let Some(path) = &entry.path {
                                                acts.push(Act::NewVariant(path.clone()));
                                            }
                                            ui.close();
                                        }
                                        if crate::ui::menu::item(ui, "plus", "Add to this scene").clicked() {
                                            acts.push(Act::Call("instance", json!([parent.clone(), relative.clone()]), Rk::Mut));
                                            ui.close();
                                        }
                                        super::parts_ui::scene_part_items(ui, &project, &relative, acts);
                                        // Moved here from the File menu (user, 2026-12-21): it works on a scene file.
                                        if crate::ui::menu::item(ui, "export", "Export as MeshLibrary")
                                            .on_hover_text("Turns each MeshInstance3D child of this scene (with its collision) into a tile in a .meshlib file next to it, for GridMap")
                                            .clicked()
                                        {
                                            acts.push(Act::MeshLibrary(relative.clone()));
                                            ui.close();
                                        }
                                    }
                                    FileClass::Picture => {
                                        if crate::ui::menu::item(ui, "plus", "Add as a sprite").clicked() {
                                            acts.push(Act::Call("add_image", json!([parent.clone(), relative.clone()]), Rk::Mut));
                                            ui.close();
                                        }
                                    }
                                    FileClass::Model => {
                                        if crate::ui::menu::item(ui, "plus", "Add as a 3D model").clicked() {
                                            acts.push(Act::Call("instance", json!([parent.clone(), relative.clone()]), Rk::Mut));
                                            ui.close();
                                        }
                                    }
                                    FileClass::Script => {
                                        if let Some(path) = &entry.path {
                                            if crate::ui::menu::item(ui, "open", "Open").clicked() {
                                                acts.push(Act::OpenFile(path.clone()));
                                                ui.close();
                                            }
                                            if path.extension().is_some_and(|e| e == "gd" || e == "cs" || e == "kn") {
                                                super::parts_ui::scene_part_items(ui, &project, &relative, acts);
                                            }
                                        }
                                    }
                                    _ => {
                                        if entry.path.is_none() {
                                            if let Some(picture) = &entry.thumb {
                                                if crate::ui::menu::item(ui, "plus", "Add its picture to the scene").clicked() {
                                                    acts.push(Act::Call(
                                                        "add_image",
                                                        json!([parent.clone(), format!("res://{}", picture.trim_start_matches("res://"))]),
                                                        Rk::Mut,
                                                    ));
                                                    ui.close();
                                                }
                                            }
                                        }
                                    }
                                }
                                if let Some(path) = &entry.path {
                                    if PathBuf::from(format!("{}.import", path.display())).exists()
                                        && crate::ui::menu::item(ui, "gear", "Import settings…").clicked()
                                    {
                                        acts.push(Act::ImportOpen(relative.clone()));
                                        ui.close();
                                    }
                                }
                                if let Some(path) = &entry.path {
                                    let is_theme: bool = matches!(path.extension().and_then(|e| e.to_str()), Some("tres" | "theme"))
                                        && std::fs::read_to_string(path)
                                            .map(|text| text.lines().next().is_some_and(|line| line.contains("type=\"Theme\"")))
                                            .unwrap_or(false);
                                    if super::vshader::is_visual_shader(path) && crate::ui::menu::item(ui, "nodes", "Edit the shader graph").clicked() {
                                        self.open_visual_shader(relative.clone());
                                        ui.close();
                                    }
                                    if is_theme && crate::ui::menu::item(ui, "paint", "Edit as a Theme").clicked() {
                                        acts.push(Act::ThemeOpen(relative.clone()));
                                        ui.close();
                                    }
                                }
                                if entry.path.is_some()
                                    && entry.class != FileClass::Folder
                                    && crate::ui::menu::item(ui, "search", "Find where it is used").clicked()
                                {
                                    acts.push(Act::FindUses(relative.clone()));
                                    ui.close();
                                }
                                if let Some(path) = &entry.path {
                                    if crate::ui::menu::item(ui, "duplicate", "Copy the res:// path").clicked() {
                                        ui.ctx().copy_text(relative.clone());
                                        ui.close();
                                    }
                                    if entry.class == FileClass::Sound {
                                        if crate::ui::menu::item(ui, "play", "Listen").clicked() {
                                            acts.push(Act::Call("audio_preview", json!([relative]), Rk::Toast));
                                            ui.close();
                                        }
                                        if crate::ui::menu::item(ui, "stop", "Stop listening").clicked() {
                                            acts.push(Act::Call("audio_preview", json!([""]), Rk::Quiet));
                                            ui.close();
                                        }
                                    }
                                    let favorite: bool = self.xf.x.lib.favorites.contains(&relative);
                                    if crate::ui::menu::item(ui, "star", if favorite { "Remove from favorites" } else { "Add to favorites" })
                                        .clicked()
                                    {
                                        self.toggle_favorite(&project, &relative);
                                        ui.close();
                                    }
                                    if entry.class != FileClass::Folder {
                                        if let Some(uid) = super::libx::uid_of(path) {
                                            if crate::ui::menu::item(ui, "duplicate", "Copy UID").on_hover_text(&uid).clicked() {
                                                ui.ctx().copy_text(uid);
                                                ui.close();
                                            }
                                        }
                                        if crate::ui::menu::item(ui, "duplicate", "Duplicate").clicked() {
                                            self.duplicate_file(path);
                                            ui.close();
                                        }
                                        if crate::ui::menu::item(ui, "open", "Open in another program").clicked() {
                                            super::panels::open_path(path);
                                            ui.close();
                                        }
                                    }
                                    if crate::ui::menu::item(ui, "pen", "Rename...").clicked() {
                                        acts.push(Act::Dlg(Dlg::RenameFile { path: path.clone(), name: entry.title.clone() }));
                                        ui.close();
                                    }
                                    if crate::ui::menu::item(ui, "delete", "Delete...")
                                        .clicked()
                                    {
                                        acts.push(Act::Dlg(Dlg::DeleteFile(path.clone())));
                                        ui.close();
                                    }
                                    if crate::ui::menu::item(ui, "open", "Show in the file manager").clicked() {
                                        super::panels::open_path(if entry.class == FileClass::Folder {
                                            path
                                        } else {
                                            path.parent().unwrap_or(path)
                                        });
                                        ui.close();
                                    }
                                }
                            });
                        }
                    });
                }
            },
        );
        if let Some(dir) = enter {
            self.library_go(&dir);
        }
        self.apply_folder_cmd(folder_cmd, acts, ui.ctx());
    }

    /// The menu of the folder the files pane shows, for a right-click on its empty space.
    fn lib_here_menu(&self, dir: &Path) -> impl Fn(&mut egui::Ui, &mut Option<FolderCmd>) + use<> {
        let dir: PathBuf = dir.to_path_buf();
        let (color, icon_set, icon) = (self.fcol.has_color_override(&dir), self.fcol.has_icon_override(&dir), self.fcol.icon_of(&dir));
        move |ui, cmd| folder_menu(ui, &dir, color, icon_set, icon, cmd)
    }

    fn apply_folder_cmd(&mut self, cmd: Option<FolderCmd>, acts: &mut Vec<Act>, ctx: &egui::Context) {
        match cmd {
            Some(FolderCmd::Color(path, name)) => self.fcol.set(&path, name.as_deref()),
            Some(FolderCmd::Icon(path, name)) => self.fcol.set_icon(&path, name.as_deref()),
            Some(FolderCmd::Rename(path)) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                acts.push(Act::Dlg(Dlg::RenameFile { path, name }));
            }
            Some(FolderCmd::Delete(path)) => acts.push(Act::Dlg(Dlg::DeleteFile(path))),
            Some(FolderCmd::Open(path)) => {
                if let Some(project) = self.project() {
                    let relative: String = path.strip_prefix(&project).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                    self.library_go(&relative);
                }
            }
            Some(FolderCmd::Reveal(path)) => super::panels::open_path(&path),
            Some(FolderCmd::CopyRes(path)) => {
                if let Some(project) = self.project() {
                    ctx.copy_text(res_path(&project, &path));
                }
            }
            Some(FolderCmd::CopyFull(path)) => ctx.copy_text(path.display().to_string()),
            Some(FolderCmd::NewFolder(dir)) => acts.push(Act::Dlg(Dlg::NewFolder { dir, name: "folder".into() })),
            Some(FolderCmd::NewScene(dir, root)) => acts.push(Act::Dlg(Dlg::NewScene { dir, name: "new_scene".into(), root })),
            None => {}
        }
    }
}

fn class_label(class: FileClass) -> &'static str {
    match class {
        FileClass::Scene => "scene",
        FileClass::Picture => "picture",
        FileClass::Model => "3D model",
        FileClass::Sound => "sound",
        FileClass::Script => "script",
        FileClass::Folder => "folder",
        FileClass::Other => "file",
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/library/tests.rs"]
mod tests;
