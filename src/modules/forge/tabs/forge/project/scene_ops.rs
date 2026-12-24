use super::*;
pub(super) use crate::ember::project::{project_files, project_groups};
use crate::ui::window;
use anyhow::Context as _;
use eframe::egui::Key;

#[derive(Clone)]
pub(super) enum Ask {
    Text { title: String, text: String, kind: Tk },
    Confirm { msg: String, kind: Ck },
    Pick { title: String, items: Vec<String>, q: String, kind: Pk },
}
#[derive(Clone)]
pub(super) enum Tk {
    SaveAs,
    SaveBranch(String),
    SaveRes { path: String, sub: Vec<String>, prop: String },
}
/// What the Edit menu and the edit keys do to the picked nodes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NodeEdit {
    Cut,
    Copy,
    Paste,
    Duplicate,
    Delete,
}
#[derive(Clone)]
pub(super) enum Ck {
    Delete(String),
    Close,
    Reload,
}
#[derive(Clone)]
pub(super) enum Pk {
    NewResFile,
    Merge(String),
    LoadRes { path: String, sub: Vec<String>, prop: String },
    EditRes,
    Quick,
    ChangeType(String),
    Instance(String),
}

#[derive(Clone)]
pub(super) enum Cmd {
    Ask(Ask),
    SaveAll,
    Close,
    Reload,
    Open(String),
    Quick,
    EditRes(String),
    CloseRes,
    SaveRes,
    Copy(String),
    Cut(String),
    Delete(String, usize),
    Docs(String),
}

#[derive(Default)]
pub(crate) struct Ops {
    pub(crate) overrides: Option<(String, Value)>,
    ask: Option<Ask>,
    proj: PathBuf,
    recent: Vec<String>,
    last: String,
    res_edit: Option<String>,
    kept_tabs: Option<String>,
}

impl Ops {
    pub(super) fn forget_recent(&mut self, path: &str) {
        self.recent.retain(|r| r != path);
        let _ = std::fs::write(recent_file(&self.proj), serde_json::to_string(&self.recent).unwrap_or_default());
    }
}

const ASSET_EXT: [&str; 14] = ["tres", "res", "png", "jpg", "jpeg", "webp", "svg", "wav", "ogg", "mp3", "glb", "gltf", "ttf", "otf"];
const PRESETS: [(&str, i64); 16] = [
    ("Top left", 0),
    ("Top right", 1),
    ("Bottom left", 2),
    ("Bottom right", 3),
    ("Centre left", 4),
    ("Centre top", 5),
    ("Centre right", 6),
    ("Centre bottom", 7),
    ("Centre", 8),
    ("Left wide", 9),
    ("Top wide", 10),
    ("Right wide", 11),
    ("Bottom wide", 12),
    ("Vertical centre wide", 13),
    ("Horizontal centre wide", 14),
    ("Full rect", 15),
];
const FLAGS: [(&str, i64, &str); 4] = [
    ("Fill", 1, "Stretch to the room it is given"),
    ("Expand", 2, "Take the spare room inside a container"),
    ("Shrink centre", 4, "Stay small, in the middle"),
    ("Shrink end", 8, "Stay small, at the far end"),
];

/// The scene tree row a right-click opened: the node and what the tree knows about its place.
#[derive(Clone, Copy)]
pub(super) struct NodeRow<'a> {
    pub node: &'a Value,
    pub path: &'a str,
    /// Its path as the tree shows it, root name included.
    pub shown_path: &'a str,
    pub name: &'a str,
    pub class: &'a str,
    /// Its place among its siblings, and how many there are.
    pub idx: usize,
    pub count: usize,
}

pub(super) fn descendants(n: &Value) -> usize {
    n["k"].as_array().map_or(0, |k| k.iter().map(|c| 1 + descendants(c)).sum())
}

fn recent_file(proj: &Path) -> PathBuf {
    proj.join(".godot").join("kiln_recent_scenes.json")
}

pub(super) fn disk_path(proj: &Path, res: &str) -> PathBuf {
    proj.join(res.trim_start_matches("res://"))
}

fn scene_ext(text: &str) -> String {
    let t = text.trim();
    let t = if t.starts_with("res://") { t.to_string() } else { format!("res://{}", t.trim_start_matches('/')) };
    if t.ends_with(".tscn") || t.ends_with(".scn") { t } else { format!("{t}.tscn") }
}

fn run(ui: &mut egui::Ui, acts: &mut Vec<Act>, label: &str, enabled: bool, cmd: Cmd) {
    if crate::theme::btn_if(ui, enabled, label)
        .on_disabled_hover_text(if label.starts_with("Reopen") { "No scene was closed" } else { "Open a scene first" })
        .clicked()
    {
        acts.push(Act::Ops(cmd));
        ui.close();
    }
}

impl Engine {
    pub(super) fn ops_cmd(&mut self, c: Cmd) {
        let dirty = self.scene.as_ref().is_some_and(|s| s.dirty);
        match c {
            Cmd::Ask(a) => self.xf.x.ops.ask = Some(a),
            Cmd::Docs(class) => self.show_reference(Some(crate::ember::docs::Target::Class(class))),
            Cmd::SaveAll => {
                if self.scene.as_ref().is_some_and(|s| s.dirty) {
                    self.call("save", json!([]), Rk::Saved(false));
                }
                self.save_code();
                self.flush_embedded();
            }
            Cmd::Close => {
                if dirty {
                    self.xf.x.ops.ask =
                        Some(Ask::Confirm { msg: "The open scene has unsaved changes. Close it and lose them?".into(), kind: Ck::Close });
                } else {
                    self.close_scene();
                }
            }
            Cmd::Reload => {
                if dirty {
                    self.xf.x.ops.ask =
                        Some(Ask::Confirm { msg: "Throw away the unsaved changes and reload the saved scene?".into(), kind: Ck::Reload });
                } else {
                    self.reload_scene();
                }
            }
            Cmd::Open(p) => self.open_scene(p),
            Cmd::Quick => {
                let proj = self.project().unwrap_or_default();
                const KINDS: &[&str] = &[
                    "tscn", "scn", "gd", "kn", "cs", "tres", "res", "gdshader", "png", "jpg", "jpeg", "webp", "svg", "wav", "ogg", "mp3",
                    "glb", "gltf", "json", "md", "txt", "cfg", "ttf", "otf",
                ];
                self.xf.x.ops.ask =
                    Some(Ask::Pick { title: "Quick open".into(), items: project_files(&proj, KINDS), q: String::new(), kind: Pk::Quick });
            }
            Cmd::EditRes(p) => {
                self.call("res_edit", json!([p.clone()]), Rk::Quiet);
                self.sel = format!("@res:{p}");
                self.sub.clear();
                self.need_refresh = true;
                self.xf.x.ops.res_edit = Some(p);
            }
            Cmd::CloseRes => {
                self.call("res_close", json!([]), Rk::Quiet);
                self.xf.x.ops.res_edit = None;
                self.sel = ".".into();
                self.sub.clear();
                self.need_refresh = true;
            }
            Cmd::SaveRes => {
                self.call("res_save_edit", json!([]), Rk::Quiet);
                notify(Level::Success, "Resource saved");
            }
            Cmd::Copy(p) => self.call("copy", json!([[p]]), Rk::Quiet),
            Cmd::Cut(p) => {
                self.call("copy", json!([[p.clone()]]), Rk::Quiet);
                self.call("delete", json!([p]), Rk::Mut);
                self.sel = ".".into();
                self.need_refresh = true;
            }
            Cmd::Delete(p, kids) => {
                if kids == 0 {
                    self.call("delete", json!([p]), Rk::Mut);
                    self.sel = ".".into();
                    self.need_refresh = true;
                } else {
                    self.xf.x.ops.ask =
                        Some(Ask::Confirm { msg: format!("Delete this node and its {kids} descendant node(s)?"), kind: Ck::Delete(p) });
                }
            }
        }
    }

    fn close_scene(&mut self) {
        self.call("close", json!([]), Rk::Quiet);
        if let Some(path) = self.scene.as_ref().map(|s| s.path.clone()) {
            self.xf.tabs.retain(|t| *t != path);
        }
        self.scene = None;
        self.sel = ".".into();
        self.sub.clear();
        self.props.clear();
    }

    pub(super) fn reload_scene(&mut self) {
        if let Some(p) = self.scene.as_ref().map(|s| s.path.clone()) {
            self.call("open", json!([p.clone(), "fresh"]), Rk::Open(p));
        }
    }

    fn ops_track(&mut self) {
        let Some(proj) = self.project() else { return };
        let cur: String = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default();
        let o = &mut self.xf.x.ops;
        if o.proj != proj {
            o.proj = proj.clone();
            o.last.clear();
            o.recent = std::fs::read_to_string(recent_file(&proj)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            o.kept_tabs = None;
        }
        self.keep_scene_tabs(&proj);
        let o = &mut self.xf.x.ops;
        if cur == o.last {
            return;
        }
        if !cur.is_empty() {
            o.recent.retain(|r| *r != cur);
            o.recent.insert(0, cur.clone());
            o.recent.truncate(12);
            let _ = std::fs::create_dir_all(proj.join(".godot"));
            let _ = std::fs::write(recent_file(&proj), serde_json::to_string(&o.recent).unwrap_or_default());
        }
        o.last = cur;
    }

    fn keep_scene_tabs(&mut self, project: &Path) {
        let file: PathBuf = project.join(".kiln").join("open_scenes.txt");
        let Some(kept) = self.xf.x.ops.kept_tabs.clone() else {
            let stored: String = std::fs::read_to_string(&file).unwrap_or_default();
            if self.xf.x.ep.prefs.restore_scenes {
                for scene in stored.lines().filter(|line| project.join(line.trim_start_matches("res://")).is_file()) {
                    if !self.xf.tabs.iter().any(|tab| tab == scene) {
                        self.xf.tabs.push(scene.to_string());
                    }
                }
            }
            self.xf.x.ops.kept_tabs = Some(stored);
            return;
        };
        let now: String = self.xf.tabs.join("\n");
        if now != kept && !now.is_empty() {
            if let Some(folder) = file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let _ = crate::util::files::save_file(&file, &now);
            self.xf.x.ops.kept_tabs = Some(now);
        }
    }

    fn overrides_window(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some((node, found)) = self.xf.x.ops.overrides.clone() else { return };
        let mut open = true;
        window::Window::new("Changed from the original").open(&mut open).collapsible(false).default_width(520.0).show(ctx, |ui| {
            let file = found["file"].as_str().unwrap_or("").to_string();
            ui.label(egui::RichText::new(&file).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            if crate::theme::btn(ui, "Open the original scene").clicked() {
                acts.push(Act::OpenScene(file.clone()));
            }
            let list = found["list"].as_array().cloned().unwrap_or_default();
            if list.is_empty() {
                ui.label("Nothing differs from the original.");
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (i, change) in list.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        let text = |k: &str| change[k].as_str().unwrap_or("").to_string();
                        ui.horizontal(|ui| {
                            if crate::theme::btn(ui, "Put back").on_hover_text("Use the original value again").clicked() {
                                acts.push(Act::Call(
                                    "override_revert",
                                    json!([node, text("inside"), text("prop")]),
                                    Rk::Overrides(node.clone()),
                                ));
                            }
                            ui.vertical(|ui| {
                                ui.label(format!("{}: {}", text("node"), text("prop")));
                                let values = format!("{}  was  {}", text("now"), text("was"));
                                ui.add(
                                    egui::Label::new(egui::RichText::new(values).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL))
                                        .truncate(),
                                );
                            });
                        });
                    });
                }
            });
        });
        if !open {
            self.xf.x.ops.overrides = None;
        }
    }

    pub(super) fn ops_frame(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        self.ops_track();
        let Some(proj) = self.project() else { return };
        if !self.playing {}
        if self.xf.x.ops.res_edit.is_some() && !self.sel.starts_with("@res:") {
            self.xf.x.ops.res_edit = None;
        }
        if let Some(p) = self.xf.x.ops.res_edit.clone() {
            window::Window::new(format!("Editing {}", p.rsplit('/').next().unwrap_or(&p)))
                .id(egui::Id::unique("ops_res_edit"))
                .anchor(egui::Align2::RIGHT_TOP, [-12.0, 48.0])
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    theme::dialog_look(ui);
                    ui.label(egui::RichText::new(&p).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
                    ui.horizontal(|ui| {
                        if theme::primary_button(ui, "", "Save resource", "").clicked() {
                            acts.push(Act::Ops(Cmd::SaveRes));
                        }
                        if crate::theme::btn(ui, "Close resource").clicked() {
                            acts.push(Act::Ops(Cmd::CloseRes));
                        }
                    });
                });
        }
        self.overrides_window(ctx, acts);
        let Some(mut ask) = self.xf.x.ops.ask.take() else { return };
        let anchor = egui::Align2::CENTER_CENTER;
        let mut done: bool = false;
        let mut keep: bool = true;
        match &mut ask {
            Ask::Text { title, text, kind } => {
                window::Window::new(title.clone()).collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let r = ui.add(crate::theme::kit::TextEdit::singleline(text).desired_width(340.0));
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    window::footer(ui, |ui| {
                        // The button says what happens (docs/design.md), not "OK".
                        let label = match kind {
                            Tk::SaveAs | Tk::SaveBranch(_) | Tk::SaveRes { .. } => "Save",
                        };
                        if (theme::primary_button(ui, "", label, "Enter").clicked() || enter) && !text.trim().is_empty() {
                            done = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            keep = false;
                        }
                    });
                    if theme::esc_pressed(ctx) {
                        keep = false;
                    }
                });
            }
            Ask::Confirm { msg, kind } => {
                let yes = match kind {
                    Ck::Delete(_) => "Delete the node and its children",
                    Ck::Close => "Close and lose the changes",
                    Ck::Reload => "Reload the saved scene",
                };
                window::Window::new("Are you sure?").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    ui.label(msg.as_str());
                    window::footer(ui, |ui| {
                        if theme::primary_button(ui, "", yes, "Enter").clicked() || theme::enter_ctx(ctx) {
                            done = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() || theme::esc_pressed(ctx) {
                            keep = false;
                        }
                    });
                });
            }
            Ask::Pick { title, items, q, kind } => {
                let mut chosen: Option<String> = None;
                window::Window::new(title.clone())
                    .min_height(crate::theme::size::CARD_H)
                    .collapsible(false)
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
                    .default_width(480.0)
                    .show(ctx, |ui| {
                        theme::dialog_look(ui);
                        let r = ui.add(crate::theme::kit::TextEdit::singleline(q).hint_text("Type to filter").desired_width(f32::INFINITY));
                        if !r.has_focus() {
                            r.request_focus();
                        }
                        let mut hits: Vec<(i32, &String)> =
                            items.iter().filter_map(|i| crate::util::text::fuzzy_score(q, i).map(|s| (s, i))).collect();
                        hits.sort_by(|a, b| b.0.cmp(&a.0));
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            chosen = hits.first().map(|h| h.1.clone());
                        }
                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                            keep = false;
                        }
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            let mut budget: u32 = 6;
                            for (_, item) in hits.iter().take(80) {
                                let relative: &str = item.as_str();
                                let file: PathBuf = proj.join(relative.trim_start_matches("res://"));
                                let (rect, resp) =
                                    crate::theme::kit::hand_drawn(ui, egui::vec2(ui.available_width(), 42.0), egui::Sense::click(), "File");
                                if !ui.is_rect_visible(rect) {
                                    continue;
                                }
                                let tint = super::file_kinds::tint(&file);
                                let p = ui.painter();
                                if resp.hovered() {
                                    p.rect_filled(rect, 6.0, theme::a(tint, 30));
                                }
                                let tile = egui::Rect::from_min_size(rect.min + egui::vec2(4.0, 4.0), egui::vec2(34.0, 34.0));
                                p.rect_filled(tile, 5.0, theme::BACKGROUND);
                                let ext: String = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                                let is_picture: bool = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga");
                                let texture = if is_picture {
                                    crate::modules::forge::tabs::forge::library::thumb(ctx, &proj, relative, &mut budget)
                                } else {
                                    None
                                };
                                match texture {
                                    Some(id) => {
                                        p.image(
                                            id,
                                            tile.shrink(1.0),
                                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                            crate::theme::TEXT,
                                        );
                                    }
                                    None => {
                                        p.rect_stroke(tile, 5.0, egui::Stroke::new(1.0, theme::a(tint, 120)), egui::StrokeKind::Inside);
                                        p.text(
                                            tile.center(),
                                            egui::Align2::CENTER_CENTER,
                                            ext.to_uppercase().chars().take(4).collect::<String>(),
                                            egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
                                            tint,
                                        );
                                    }
                                }
                                let (folder, name) = relative
                                    .trim_start_matches("res://")
                                    .rsplit_once('/')
                                    .map_or(("", relative.trim_start_matches("res://")), |(a, b)| (a, b));
                                p.text(
                                    rect.left_center() + egui::vec2(48.0, -8.0),
                                    egui::Align2::LEFT_CENTER,
                                    name,
                                    egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                                    theme::TEXT,
                                );
                                p.text(
                                    rect.left_center() + egui::vec2(48.0, 9.0),
                                    egui::Align2::LEFT_CENTER,
                                    if folder.is_empty() { "project root" } else { folder },
                                    egui::FontId::proportional(crate::theme::text::SMALL),
                                    theme::TEXT_MUTED,
                                );
                                if resp.clicked() {
                                    chosen = Some((*item).clone());
                                }
                            }
                        });
                        window::footer(ui, |ui| {
                            if crate::theme::btn(ui, "Cancel").clicked() {
                                keep = false;
                            }
                        });
                    });
                if let Some(item) = chosen {
                    let kind = kind.clone();
                    self.ops_pick(kind, item, &proj, acts);
                    keep = false;
                }
            }
        }
        if done {
            match ask.clone() {
                Ask::Text { text, kind, .. } => self.ops_text(kind, text.trim().to_string(), &proj, acts),
                Ask::Confirm { kind, .. } => self.ops_confirm(kind, acts),
                _ => {}
            }
            keep = false;
        }
        if keep {
            self.xf.x.ops.ask = Some(ask);
        }
    }

    fn ops_confirm(&mut self, kind: Ck, _acts: &mut Vec<Act>) {
        match kind {
            Ck::Delete(p) => {
                self.call("delete", json!([p]), Rk::Mut);
                self.sel = ".".into();
                self.need_refresh = true;
            }
            Ck::Close => {
                self.forget_recovery();
                self.close_scene()
            }
            Ck::Reload => {
                self.forget_recovery();
                self.reload_scene()
            }
        }
    }

    fn ops_pick(&mut self, kind: Pk, item: String, proj: &Path, acts: &mut Vec<Act>) {
        match kind {
            Pk::Quick => {
                if item.ends_with(".tscn") || item.ends_with(".scn") {
                    self.open_scene(item);
                } else if item.ends_with(".tres") {
                    self.ops_cmd(Cmd::EditRes(item));
                } else {
                    acts.push(Act::OpenFile(disk_path(proj, &item)));
                }
            }
            Pk::EditRes => self.ops_cmd(Cmd::EditRes(item)),
            Pk::NewResFile => self.call("new_res_file", json!([item]), Rk::NewResFile),
            Pk::Merge(parent) => self.call("merge", json!([parent, item]), Rk::Mut),
            Pk::LoadRes { path, sub, prop } => self.call("set", json!([path, sub, prop, item]), Rk::Mut),
            Pk::ChangeType(path) => self.call("change_type", json!([path, item]), Rk::Mut),
            Pk::Instance(parent) => self.call("instance", json!([parent, item]), Rk::Mut),
        }
    }

    pub(super) fn ops_text(&mut self, kind: Tk, text: String, proj: &Path, acts: &mut Vec<Act>) {
        match kind {
            Tk::SaveAs => {
                let to = scene_ext(&text);
                if disk_path(proj, &to).exists() && self.scene.as_ref().is_none_or(|s| s.path != to) {
                    notify(Level::Warn, format!("{to} already exists. Pick another name, or delete that file first"));
                    return;
                }
                if let Some(dir) = disk_path(proj, &to).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                self.call("save", json!([to.clone()]), Rk::Saved(false));
                if let Some(s) = &mut self.scene {
                    s.path = to;
                    s.dirty = false;
                }
                acts.push(Act::RefreshFiles);
            }
            Tk::SaveBranch(path) => {
                let to = scene_ext(&text);
                if disk_path(proj, &to).exists() {
                    notify(Level::Warn, format!("{to} already exists. Pick another name, or delete that file first"));
                    return;
                }
                if let Some(dir) = disk_path(proj, &to).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                self.call("save_branch", json!([path, to, true]), Rk::Mut);
                notify(Level::Success, "Branch saved as a scene and put back here as an instance of it");
                acts.push(Act::RefreshFiles);
            }
            Tk::SaveRes { path, sub, prop } => {
                let mut to = if text.starts_with("res://") { text } else { format!("res://{}", text.trim_start_matches('/')) };
                if !to.ends_with(".tres") && !to.ends_with(".res") {
                    to.push_str(".tres");
                }
                if disk_path(proj, &to).exists() {
                    notify(Level::Warn, format!("{to} already exists. Pick another name, or delete that file first"));
                    return;
                }
                if let Some(dir) = disk_path(proj, &to).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                self.call("res_save", json!([path, sub, prop, to]), Rk::Mut);
                acts.push(Act::RefreshFiles);
            }
        }
    }

    pub(super) fn menu_scene_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let (has_scene, path) = self.scene.as_ref().map_or((false, String::new()), |s| (true, s.path.clone()));
        let recent: Vec<String> = self.xf.x.ops.recent.iter().filter(|r| **r != path).cloned().collect();
        let proj_name = |p: &str| p.trim_start_matches("res://").to_string();
        ui.separator();
        if has_scene {
            if let Some(project) = self.project() {
                super::parts_ui::scene_part_items(ui, &project, &path, acts);
            }
        }
        run(
            ui,
            acts,
            "Save scene as…",
            has_scene,
            Cmd::Ask(Ask::Text { title: "Save scene as".into(), text: path.clone(), kind: Tk::SaveAs }),
        );
        run(ui, acts, "Save all", true, Cmd::SaveAll);
        run(ui, acts, "Reload saved scene", has_scene, Cmd::Reload);
        crate::ui::menu::sub(ui, "history", "Open recent", |ui| {
            ui.set_min_width(180.0);
            if recent.is_empty() {
                ui.label("Nothing opened yet");
            }
            for r in &recent {
                if crate::ui::menu::item(ui, "", &proj_name(r)).clicked() {
                    acts.push(Act::Ops(Cmd::Open(r.clone())));
                    ui.close();
                }
            }
        });
        ui.separator();
        // One picker for every project file; the old scene/script/any-file trio was merged (user, 2026-12-21).
        run(ui, acts, "Quick open…  Ctrl+Shift+O", true, Cmd::Quick);
    }

    /// Where Paste puts nodes: into the picked node, or into the scene's root when nothing is picked.
    pub(super) fn paste_parent(&self) -> String {
        if self.sel.is_empty() || self.sel.starts_with("@res:") { ".".into() } else { self.sel.clone() }
    }

    /// The picked nodes the edit commands act on; a resource open in the inspector is not a node.
    fn edit_targets(&self) -> Vec<String> {
        if self.sel.starts_with("@res:") { vec![] } else { self.arrange_targets() }
    }

    /// The one place Cut/Copy/Paste/Duplicate/Delete of the picked nodes turn into host calls: the Edit menu and the keys use it.
    pub(super) fn node_edit(&self, edit: NodeEdit, acts: &mut Vec<Act>) {
        let targets: Vec<String> = self.edit_targets();
        if edit != NodeEdit::Paste && targets.is_empty() {
            return;
        }
        if matches!(edit, NodeEdit::Cut | NodeEdit::Copy) {
            acts.push(Act::Call("copy", json!([targets.clone()]), Rk::Quiet));
        }
        match edit {
            NodeEdit::Paste => acts.push(Act::Call("paste", json!([self.paste_parent()]), Rk::Mut)),
            NodeEdit::Duplicate => {
                for target in &targets {
                    acts.push(Act::Call("dup", json!([target]), Rk::Mut));
                }
            }
            NodeEdit::Cut | NodeEdit::Delete => {
                for target in &targets {
                    acts.push(Act::Call("delete", json!([target]), Rk::Mut));
                }
                acts.push(Act::Select(".".into()));
            }
            NodeEdit::Copy => {}
        }
    }

    /// Cut/Copy/Paste/Duplicate/Delete naming what they act on, greyed when nothing is picked (user, 2026-12-21).
    /// The old Node submenu here acted on the scene root when nothing was selected; right-click and Add a node keep it.
    pub(super) fn menu_edit_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(scene) = &self.scene else { return };
        let targets: Vec<String> = self.edit_targets();
        let leaf = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
        let what: String = match targets.as_slice() {
            [] => String::new(),
            [one] => leaf(one),
            many => crate::util::text::pl(format!("{} node(s)", many.len())),
        };
        let into: String = self.paste_parent();
        let into_name: String = if into == "." { scene.tree["n"].as_str().unwrap_or("the scene").to_string() } else { leaf(&into) };
        let any: bool = !targets.is_empty();
        ui.separator();
        // Cut, Copy and Paste are the system's clipboard keys; Duplicate and Delete can be rebound.
        let duplicate_keys: String = keymap::KEYS.label("duplicate");
        let delete_keys: String = keymap::KEYS.label("delete");
        for (edit, icon, verb, keys) in [
            (NodeEdit::Cut, "cut", "Cut", "Ctrl+X"),
            (NodeEdit::Copy, "copy", "Copy", "Ctrl+C"),
            (NodeEdit::Paste, "paste", "Paste into", "Ctrl+V"),
            (NodeEdit::Duplicate, "duplicate", "Duplicate", duplicate_keys.as_str()),
            (NodeEdit::Delete, "delete", "Delete", delete_keys.as_str()),
        ] {
            let paste: bool = edit == NodeEdit::Paste;
            let text: String = match (paste, any) {
                (true, _) => format!("{verb} {into_name}"),
                (false, true) => format!("{verb} {what}"),
                (false, false) => verb.to_string(),
            };
            if crate::ui::menu::item_if(ui, paste || any, icon, &format!("{text}  {keys}"))
                .on_disabled_hover_text("Select a node first")
                .clicked()
            {
                self.node_edit(edit, acts);
                ui.close();
            }
        }
    }

    /// The right-click menu of a scene tree row: the everyday actions, then everything else under More.
    pub(super) fn node_menu(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, row: &NodeRow) {
        let path = row.path;
        let root: bool = path == ".";
        let keys = |action: &str| keymap::KEYS.label(action);
        if crate::ui::menu::item(ui, "plus", &format!("Add child…  {}", keys("add_node"))).clicked() {
            acts.push(Act::Dlg(Dlg::AddNode { parent: path.to_string(), q: String::new(), name: String::new() }));
            ui.close();
        }
        if crate::ui::menu::item(ui, "rename", &format!("Rename  {}", keys("rename"))).clicked() {
            acts.push(Act::StartRename(path.to_string()));
            ui.close();
        }
        if !root && crate::ui::menu::item(ui, "cut", "Cut  Ctrl+X").clicked() {
            acts.push(Act::Ops(Cmd::Cut(path.into())));
            ui.close();
        }
        if crate::ui::menu::item(ui, "copy", "Copy  Ctrl+C").clicked() {
            acts.push(Act::Ops(Cmd::Copy(path.into())));
            ui.close();
        }
        if crate::ui::menu::item(ui, "paste", "Paste  Ctrl+V").clicked() {
            acts.push(Act::Call("paste", json!([path]), Rk::Mut));
            ui.close();
        }
        if !root && crate::ui::menu::item(ui, "duplicate", &format!("Duplicate  {}", keys("duplicate"))).clicked() {
            acts.push(Act::Call("dup", json!([path]), Rk::Mut));
            ui.close();
        }
        if crate::ui::menu::item(ui, "fit", "Focus in view").clicked() {
            acts.push(Act::Select(path.to_string()));
            acts.push(Act::Call("focus", json!([path]), Rk::Focus));
            ui.close();
        }
        if !root && crate::ui::menu::item(ui, "delete", &format!("Delete  {}", keys("delete"))).clicked() {
            acts.push(Act::Ops(Cmd::Delete(path.into(), descendants(row.node))));
            ui.close();
        }
        ui.separator();
        crate::ui::menu::sub(ui, "dots", "More", |ui| self.node_more_menu(ui, acts, row));
    }

    fn node_more_menu(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, row: &NodeRow) {
        let NodeRow { node, path, shown_path, name, class, idx, count } = *row;
        let root: bool = path == ".";
        let proj = self.project().unwrap_or_default();
        if crate::ui::menu::item(ui, "instance", "Place a scene inside…").clicked() {
            let list = self.placeable(self.project().map(|p| super::panels::scenes_in(&p)).unwrap_or_default());
            acts.push(Act::Dlg(Dlg::Instance { parent: path.to_string(), q: String::new(), list }));
            ui.close();
        }
        if crate::ui::menu::item(ui, "plus", "Add a script…").clicked() {
            acts.push(Act::NewScript(Some((path.to_string(), class.to_string()))));
            ui.close();
        }
        if crate::ui::menu::item(ui, "script", "Use in the open script")
            .on_hover_text("Puts the code that reaches this node at the cursor in Code. Hold Ctrl to make a variable of it")
            .clicked()
        {
            let drop = super::types::NodeDrop {
                path: shown_path.to_string(),
                name: name.to_string(),
                class: class.to_string(),
                from: path.to_string(),
            };
            acts.push(Act::UseInScript(drop));
            ui.close();
        }
        if crate::ui::menu::item(ui, "copy", "Copy node path").clicked() {
            ui.ctx().copy_text(path.to_string());
            ui.close();
        }
        if !root {
            ui.separator();
            if idx > 0 && crate::ui::menu::item(ui, "up", "Move up").clicked() {
                acts.push(Act::Call("move", json!([path, idx - 1]), Rk::Mut));
                ui.close();
            }
            if idx + 1 < count && crate::ui::menu::item(ui, "down", "Move down").clicked() {
                acts.push(Act::Call("move", json!([path, idx + 1]), Rk::Mut));
                ui.close();
            }
            let grouped: bool = node["g"].as_bool() == Some(true);
            if crate::ui::menu::tick(ui, grouped, "Pick as one in the view")
                .on_hover_text("A click on a child of this node in the view picks this node")
                .clicked()
            {
                // The whole selection when this node is part of it, else this node alone.
                let picked = self.arrange_targets();
                let targets = if picked.iter().any(|p| p == path) { picked } else { vec![path.to_string()] };
                acts.push(Act::Call("edit_group", json!([targets, !grouped]), Rk::Mut));
                ui.close();
            }
            if node["k"].as_array().is_some_and(|k| !k.is_empty())
                && crate::ui::menu::item(ui, "ungroup", "Ungroup (move children up)").clicked()
            {
                acts.push(Act::Call("ungroup", json!([path]), Rk::Mut));
                acts.push(Act::Select(".".into()));
                ui.close();
            }
        }
        ui.separator();
        if !root && crate::ui::menu::item(ui, "switch", "Change type…").clicked() {
            let items: Vec<String> = self.classes.iter().map(|c| c.0.clone()).collect();
            acts.push(Act::Ops(Cmd::Ask(Ask::Pick {
                title: "Change node type".into(),
                items,
                q: String::new(),
                kind: Pk::ChangeType(path.into()),
            })));
            ui.close();
        }
        if crate::ui::menu::item(ui, "save", "Save branch as scene…").clicked() {
            let name = path.rsplit('/').next().unwrap_or("branch").trim_matches('.').to_lowercase();
            acts.push(Act::Ops(Cmd::Ask(Ask::Text {
                title: "Save branch as scene".into(),
                text: format!("res://scenes/{}.tscn", if name.is_empty() { "branch" } else { &name }),
                kind: Tk::SaveBranch(path.into()),
            })));
            ui.close();
        }
        if crate::ui::menu::item(ui, "save", "Save branch as a reusable asset…")
            .on_hover_text("Saves this node and its children as their own scene, then opens the asset dialog for it")
            .clicked()
        {
            let name = path.rsplit('/').next().unwrap_or("branch").trim_matches('.').to_lowercase();
            let stem = if name.is_empty() { "branch".to_string() } else { name };
            let mut to = format!("res://scenes/{stem}.tscn");
            if let Some(proj) = self.project() {
                let _ = std::fs::create_dir_all(proj.join("scenes"));
                let mut n = 2;
                while proj.join(to.trim_start_matches("res://")).exists() {
                    to = format!("res://scenes/{stem}_{n}.tscn");
                    n += 1;
                }
            }
            acts.push(Act::Call("save_branch", json!([path, to.clone()]), Rk::Quiet));
            acts.push(Act::Part(super::parts_ui::PartCmd::SaveBranch(to)));
            ui.close();
        }
        if crate::ui::menu::item(ui, "merge", "Merge from scene…").clicked() {
            acts.push(Act::Ops(Cmd::Ask(Ask::Pick {
                title: "Merge nodes from scene".into(),
                items: project_files(&proj, &["tscn", "scn"]),
                q: String::new(),
                kind: Pk::Merge(path.into()),
            })));
            ui.close();
        }
        if !root
            && node["i"].as_bool() != Some(true)
            && crate::ui::menu::item(ui, "up", "Make scene root")
                .on_hover_text("This node becomes the root; the old root moves under it")
                .clicked()
        {
            acts.push(Act::Call("make_root", json!([path]), Rk::Mut));
            acts.push(Act::Select(".".into()));
            ui.close();
        }
        if let Some(file) = node["f"].as_str().filter(|f| !f.is_empty())
            && crate::ui::menu::item(ui, "open", "Open the original scene").on_hover_text(file).clicked()
        {
            acts.push(Act::OpenScene(file.to_string()));
            ui.close();
        }
        if !root && node["i"].as_bool() == Some(true) {
            let mut editable: bool = node["e"].as_bool() == Some(true);
            if crate::ui::menu::check(ui, &mut editable, "Editable children").clicked() {
                acts.push(Act::Call("editable", json!([path, editable]), Rk::Mut));
                ui.close();
            }
            let mut held: bool = node["ph"].as_bool() == Some(true);
            if crate::ui::menu::check(ui, &mut held, "Load as placeholder")
                .on_hover_text("The game loads this one only when a script asks for it")
                .clicked()
            {
                acts.push(Act::Call("placeholder", json!([path, held]), Rk::Mut));
                ui.close();
            }
            if crate::ui::menu::item(ui, "search", "What was changed here")
                .on_hover_text("Values that differ from the original scene")
                .clicked()
            {
                acts.push(Act::Call("overrides", json!([path]), Rk::Overrides(path.to_string())));
                ui.close();
            }
            if crate::ui::menu::item(ui, "unlink", "Make local")
                .on_hover_text("Turn this instance into ordinary nodes of this scene")
                .clicked()
            {
                acts.push(Act::Call("make_local", json!([path]), Rk::Mut));
                ui.close();
            }
        }
        let mut unique: bool = node["u"].as_bool() == Some(true);
        if crate::ui::menu::check(ui, &mut unique, "Unique name (%Name)").clicked() {
            acts.push(Act::Call("set", json!([path, [], "unique_name_in_owner", if unique { "true" } else { "false" }]), Rk::Mut));
            ui.close();
        }
        crate::ui::menu::sub(ui, "group", "Groups", |ui| {
            let id = egui::Id::unique("ops_groups");
            let cached: Option<(Instant, Vec<String>)> = ui.data(|d| d.get_temp(id));
            let all: Vec<String> = match cached {
                Some((at, v)) if at.elapsed() < Duration::from_secs(5) => v,
                _ => {
                    let v = project_groups(&proj);
                    ui.data_mut(|d| d.insert_temp(id, (Instant::now(), v.clone())));
                    v
                }
            };
            let mine: Vec<String> = if path == self.sel {
                self.groups["groups"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default()
            } else {
                vec![]
            };
            let mut names: Vec<String> = all;
            for m in &mine {
                if !names.contains(m) {
                    names.push(m.clone());
                }
            }
            if names.is_empty() {
                ui.label("No groups in the project yet");
            }
            if path != self.sel {
                ui.label(egui::RichText::new("Select the node to see its groups").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            }
            for g in names {
                let mut on = mine.contains(&g);
                if crate::ui::menu::check(ui, &mut on, &g).clicked() {
                    if path != self.sel {
                        acts.push(Act::Select(path.into()));
                    }
                    acts.push(Act::Call("group_set", json!([path, g, on]), Rk::Quiet));
                }
            }
        });
        if super::kinds::is_a(class, "Control") {
            crate::ui::menu::sub(ui, "anchor", "Layout", |ui| self.layout_menu(ui, acts, path));
        }
        if !class.is_empty() && crate::ui::menu::item(ui, "help", "Open Documentation").clicked() {
            acts.push(Act::Ops(Cmd::Docs(class.to_string())));
            ui.close();
        }
    }

    pub(super) fn layout_menu(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, path: &str) {
        crate::ui::menu::sub(ui, "anchor", "Anchor preset", |ui| {
            for (name, id) in PRESETS {
                if crate::ui::menu::item(ui, "", &name).clicked() {
                    acts.push(Act::Call("anchors", json!([path, id]), Rk::Mut));
                    ui.close();
                }
            }
        });
        if path != self.sel {
            ui.label(egui::RichText::new("Select the node to edit size flags").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            return;
        }
        for (axis, prop) in [("Horizontal size", "size_flags_horizontal"), ("Vertical size", "size_flags_vertical")] {
            let cur: Option<i64> = self.props.iter().find(|i| i.n == prop).and_then(|i| i.s.trim().parse().ok());
            crate::ui::menu::sub(ui, "", &axis, |ui| {
                let Some(cur) = cur else {
                    ui.label("Not available");
                    return;
                };
                for (name, bit, tip) in FLAGS {
                    let mut on = cur & bit != 0;
                    if crate::ui::menu::check(ui, &mut on, &name).on_hover_text(tip).clicked() {
                        acts.push(Act::SetProp(prop.into(), (if on { cur | bit } else { cur & !bit }).to_string()));
                    }
                }
            });
        }
    }

    /// What the engine needs to make a resource: an engine class name, or "script:res://…" for a project class_name.
    pub(super) fn newres_arg(&self, class: &str) -> String {
        if !self.db.user_classes.contains_key(class) {
            return class.to_string();
        }
        let Some(project) = self.project() else { return class.to_string() };
        super::class_cache::gdscript_entries(&project)
            .into_iter()
            .find(|e| e.class == class)
            .map_or_else(|| class.to_string(), |e| format!("script:{}", e.path))
    }

    pub(super) fn res_slot_menu(&self, ui: &mut egui::Ui, item: &PropItem, acts: &mut Vec<Act>) {
        let proj = self.project().unwrap_or_default();
        let at = |sel: &str, sub: &[String], prop: &str| json!([sel, sub, prop]);
        let has: bool = !item.res.is_empty();
        // The whole list: Godot 4.8 lists every class a resource property takes ("BoxMesh,...,Mesh").
        let base: String = item.hs.clone();
        if item.h == 17 && !base.is_empty() {
            crate::ui::menu::sub(ui, "plus", "New", |ui| match self.resclasses.get(&base) {
                Some(list) => {
                    egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(240.0).show(ui, |ui| {
                        for class in list {
                            if crate::ui::menu::item(ui, "", &class).clicked() {
                                acts.push(Act::Call(
                                    "newres",
                                    json!([self.sel.clone(), self.sub.clone(), item.n.clone(), self.newres_arg(class)]),
                                    Rk::Mut,
                                ));
                                ui.close();
                            }
                        }
                    });
                }
                None => {
                    ui.label("Loading…");
                    acts.push(Act::Call("resclasses", json!([base.clone()]), Rk::ResClasses(base.clone())));
                }
            });
        }
        if crate::ui::menu::item(ui, "bolt", "Quick load…").on_hover_text("Search the files that fit this slot").clicked() {
            let fits: Vec<&str> = super::panels::class_exts(&item.hs);
            let wanted: &[&str] = if fits.is_empty() { &ASSET_EXT } else { &fits };
            acts.push(Act::Ops(Cmd::Ask(Ask::Pick {
                title: "Quick load".into(),
                items: project_files(&proj, wanted),
                q: String::new(),
                kind: Pk::LoadRes { path: self.sel.clone(), sub: self.sub.clone(), prop: item.n.clone() },
            })));
            ui.close();
        }
        if has && crate::ui::menu::item(ui, "edit", "Edit").on_hover_text("Open this resource in the inspector").clicked() {
            acts.push(Act::PushSub(item.n.clone()));
            ui.close();
        }
        if has && crate::ui::menu::item(ui, "copy", "Copy").clicked() {
            acts.push(Act::Call("res_copy", at(&self.sel, &self.sub, &item.n), Rk::Quiet));
            ui.close();
        }
        if crate::ui::menu::item(ui, "paste", "Paste").clicked() {
            acts.push(Act::Call("res_paste", at(&self.sel, &self.sub, &item.n), Rk::Mut));
            ui.close();
        }
        if has
            && crate::ui::menu::item(ui, "duplicate", "Make unique").on_hover_text("Give this slot its own copy of the resource").clicked()
        {
            acts.push(Act::Call("res_unique", at(&self.sel, &self.sub, &item.n), Rk::Mut));
            ui.close();
        }
        if has && crate::ui::menu::item(ui, "save", "Save as…").clicked() {
            acts.push(Act::Ops(Cmd::Ask(Ask::Text {
                title: "Save resource as".into(),
                text: format!("res://{}.tres", item.n),
                kind: Tk::SaveRes { path: self.sel.clone(), sub: self.sub.clone(), prop: item.n.clone() },
            })));
            ui.close();
        }
        if crate::ui::menu::item(ui, "import", "Load…").clicked() {
            acts.push(Act::Ops(Cmd::Ask(Ask::Pick {
                title: "Load resource".into(),
                items: project_files(&proj, &ASSET_EXT),
                q: String::new(),
                kind: Pk::LoadRes { path: self.sel.clone(), sub: self.sub.clone(), prop: item.n.clone() },
            })));
            ui.close();
        }
        if has
            && item.rp.starts_with("res://")
            && !item.rp.contains("::")
            && crate::ui::menu::item(ui, "edit", "Edit resource file").clicked()
        {
            acts.push(Act::Ops(Cmd::EditRes(item.rp.clone())));
            ui.close();
        }
        if has && crate::ui::menu::item(ui, "clear", "Clear").clicked() {
            acts.push(Act::SetProp(item.n.clone(), String::new()));
            ui.close();
        }
    }
}

pub(super) fn inherited_scene_text(base_res: &str, root_name: &str) -> String {
    let name = root_name.replace(['"', '\\', '/', ':', '.', '@', '%'], "_");
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{base_res}\" id=\"1_base\"]\n\n[node name=\"{name}\" instance=ExtResource(\"1_base\")]\n"
    )
}

pub(super) fn make_inherited_scene(base: &Path, base_res: &str) -> anyhow::Result<PathBuf> {
    let stem = base.file_stem().map(|s| s.to_string_lossy().into_owned()).context("that is not a scene file")?;
    let folder = base.parent().context("that is not a scene file")?;
    let target = (1..1000)
        .map(|n| folder.join(if n == 1 { format!("{stem}_inherited.tscn") } else { format!("{stem}_inherited_{n}.tscn") }))
        .find(|p| !p.exists())
        .context("too many inherited copies already")?;
    let root = std::fs::read_to_string(base)
        .ok()
        .and_then(|text| {
            text.lines().find(|line| line.starts_with("[node name=\"")).and_then(|line| line.split('"').nth(1).map(String::from))
        })
        .unwrap_or_else(|| stem.clone());
    std::fs::write(&target, inherited_scene_text(base_res, &root))?;
    Ok(target)
}

/// `scenes` without the ones that cannot go inside `open`: itself, and any scene that already holds it, directly or
/// through another (that would nest without end). This only filters the list: the engine host refuses loops itself
/// (godot/host/tree.gd). Binary `.scn` files are only checked by name.
pub(super) fn without_loops(project: &Path, open: &str, scenes: Vec<String>) -> Vec<String> {
    fn holds(project: &Path, scene: &str, open: &str, seen: &mut std::collections::HashSet<String>) -> bool {
        if scene == open {
            return true;
        }
        if !scene.ends_with(".tscn") || !seen.insert(scene.to_string()) {
            return false;
        }
        let text = std::fs::read_to_string(project.join(scene.trim_start_matches("res://"))).unwrap_or_default();
        super::parts::parse_tscn(&text)
            .sections
            .iter()
            .filter(|s| s.tag == "ext_resource" && s.unquoted("type").as_deref() == Some("PackedScene"))
            .filter_map(|s| s.unquoted("path"))
            .any(|inner| holds(project, &inner, open, seen))
    }
    if open.is_empty() {
        return scenes;
    }
    scenes.into_iter().filter(|scene| !holds(project, scene, open, &mut Default::default())).collect()
}

impl Engine {
    /// The scenes that may be placed in the open one.
    pub(super) fn placeable(&self, scenes: Vec<String>) -> Vec<String> {
        let open = self.scene.as_ref().map(|s| s.path.as_str()).unwrap_or_default();
        self.project().map_or_else(Vec::new, |project| without_loops(&project, open, scenes))
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/scene_ops/tests.rs"]
mod tests;
