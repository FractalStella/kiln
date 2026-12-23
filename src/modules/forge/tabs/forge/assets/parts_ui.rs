use super::parts::{self, Dep, NodeInfo, Part, PullStatus};
use super::*;
use crate::ui::window;
use eframe::egui::{Color32, RichText};
use std::collections::BTreeSet;

static PENDING_EXPORT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static PENDING_BRANCH: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);

#[derive(Clone, Debug)]
pub(super) enum PartCmd {
    SaveScene(String),
    SaveScript(String),
    Add(String, Option<String>),
    Pull(String),
    Push(String),
    Delete(String),
    Restore(String, u32),
    Export(String),
    Import,
    SaveBranch(String),
    SaveFolder(String),
}

struct SaveDlg {
    name: String,
    description: String,
    tags: String,
    scene: Option<String>,
    scripts: Vec<String>,
    nodes: Vec<NodeInfo>,
    excluded_nodes: BTreeSet<String>,
    excluded_files: BTreeSet<String>,
    placeholders: bool,
    update_of: Option<String>,
    candidate: Option<Part>,
    note: String,
    deps: Vec<Dep>,
    requires: Vec<String>,
    warnings: Vec<String>,
    error: String,
    stale: bool,
}
struct PullDlg {
    slug: String,
    part: Part,
    items: Vec<parts::PullItem>,
    theirs: BTreeSet<String>,
    error: String,
}
struct PushDlg {
    slug: String,
    part: Part,
    items: Vec<parts::PushItem>,
    skip: BTreeSet<String>,
    note: String,
    error: String,
}

#[derive(Default)]
pub(crate) struct PartsUi {
    save: Option<Box<SaveDlg>>,
    pull: Option<Box<PullDlg>>,
    push: Option<Box<PushDlg>>,
}

fn amber() -> Color32 {
    crate::theme::DECORATION
}
fn label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
}

impl SaveDlg {
    fn spec(&self, project_name: &str) -> parts::SaveSpec {
        parts::SaveSpec {
            name: self.name.clone(),
            description: self.description.clone(),
            tags: self.tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
            scene: self.scene.clone(),
            scripts: self.scripts.clone(),
            excluded_nodes: self.excluded_nodes.clone(),
            excluded_files: self.excluded_files.clone(),
            placeholders: self.placeholders,
            update_of: self.update_of.clone(),
            note: self.note.clone(),
            project_name: project_name.into(),
        }
    }
    fn recompute(&mut self, project: &Path) {
        let spec = self.spec("");
        match parts::plan_files(project, &spec) {
            Ok((deps, kits, _)) => {
                self.requires = kits;
                self.error.clear();
                let mut w = vec![];
                if let Some(sc) = &self.scene {
                    if let Ok(text) = std::fs::read_to_string(parts::res_file(project, sc)) {
                        let full = parts::parse_tscn(&text);
                        w.extend(parts::node_warnings(project, &full, &self.excluded_nodes));
                    }
                }
                let included: Vec<String> = deps.iter().map(|d| d.res.clone()).collect();
                w.extend(parts::file_warnings(project, &included, &self.excluded_files));
                self.warnings = w;
                self.deps = deps;
            }
            Err(e) => self.error = format!("{e:#}"),
        }
        self.stale = false;
    }
}

fn is_under(path: &str, set: &BTreeSet<String>) -> bool {
    set.iter().any(|e| e != "." && (path == e || path.starts_with(&format!("{e}/"))))
}

fn kind_hint(kind: &str) -> bool {
    matches!(kind, "model" | "picture" | "sound")
}

impl Engine {
    pub(super) fn parts_store(&self) -> Option<PathBuf> {
        parts::store_dir()
    }
    fn project_title(&self) -> String {
        self.project().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default()
    }

    pub(super) fn part_cmd(&mut self, cmd: PartCmd) {
        let Some(project) = self.project() else { return };
        let Some(store) = self.parts_store() else {
            notify(Level::Error, "No data folder for the saved assets");
            return;
        };
        match cmd {
            PartCmd::SaveFolder(folder) => {
                let dir = project.join(folder.trim_start_matches("res://"));
                let mut found = crate::util::files::source_files(&dir, &["gd", "cs", "kn"]);
                found.sort();
                let scripts: Vec<String> = found
                    .iter()
                    .map(|f| format!("res://{}", f.strip_prefix(&project).unwrap_or(f).to_string_lossy().replace('\\', "/")))
                    .collect();
                let Some(first) = scripts.first().cloned() else {
                    notify(Level::Info, "That folder has no scripts");
                    return;
                };
                self.part_cmd(PartCmd::SaveScript(first));
                if let Some(dlg) = self.xf.parts.save.as_mut() {
                    dlg.scripts = scripts;
                    dlg.name =
                        Path::new(&folder).file_name().map(|n| n.to_string_lossy().replace(['_', '-'], " ")).unwrap_or(dlg.name.clone());
                }
            }
            PartCmd::SaveScene(res) | PartCmd::SaveScript(res) => {
                let is_scene = res.ends_with(".tscn");
                if is_scene && self.scene.as_ref().is_some_and(|s| s.path == res && s.dirty) {
                    notify(Level::Info, "Save the scene first (Ctrl+S): unsaved changes are not included");
                    return;
                }
                let title = Path::new(&res).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let mut dlg = SaveDlg {
                    name: title.replace(['_', '-'], " "),
                    description: String::new(),
                    tags: String::new(),
                    scene: is_scene.then(|| res.clone()),
                    scripts: if is_scene { vec![] } else { vec![res.clone()] },
                    nodes: vec![],
                    excluded_nodes: BTreeSet::new(),
                    excluded_files: BTreeSet::new(),
                    placeholders: true,
                    update_of: None,
                    candidate: None,
                    note: String::new(),
                    deps: vec![],
                    requires: vec![],
                    warnings: vec![],
                    error: String::new(),
                    stale: true,
                };
                if is_scene {
                    if let Ok(text) = std::fs::read_to_string(parts::res_file(&project, &res)) {
                        dlg.nodes = parts::nodes(&parts::parse_tscn(&text));
                    }
                }
                let rel = res.trim_start_matches("res://");
                let me = self.project_title();
                dlg.candidate = parts::list(&store).into_iter().find(|p| {
                    p.source == me && (if is_scene { p.scene == rel } else { p.kind == "scripts" && p.files.iter().any(|f| f.rel == rel) })
                });
                if let Some(c) = dlg.candidate.clone() {
                    dlg.name = c.name.clone();
                    dlg.description = c.description.clone();
                    dlg.tags = c.tags.join(", ");
                    dlg.excluded_nodes = c.excluded_nodes.iter().cloned().collect();
                    dlg.excluded_files = c.excluded_files.iter().cloned().collect();
                    dlg.placeholders = c.placeholders;
                    dlg.update_of = Some(c.id.clone());
                }
                self.xf.parts.save = Some(Box::new(dlg));
            }
            PartCmd::Add(id, parent) => match parts::install(&project, &store, &id) {
                Ok(inst) => {
                    self.scan_files();
                    notify(
                        Level::Success,
                        format!(
                            "Added to this game in {}{}",
                            inst.root,
                            if parts::get(&store, &id).is_some_and(|p| !p.requires.is_empty()) {
                                ". Plugins it needs were switched on: restart the engine"
                            } else {
                                ""
                            }
                        ),
                    );
                    if let Some(par) = parent {
                        if !inst.scene.is_empty() {
                            self.call("instance", json!([par, inst.scene]), Rk::Mut);
                        }
                    }
                }
                Err(e) => {
                    if let Some((_, inst)) = parts::installed_for(&project, &id) {
                        if let Some(par) = parent {
                            if !inst.scene.is_empty() {
                                self.call("instance", json!([par, inst.scene]), Rk::Mut);
                                return;
                            }
                        }
                    }
                    notify(Level::Error, format!("{e:#}"));
                }
            },
            PartCmd::Pull(slug) => match parts::plan_pull(&project, &store, &slug) {
                Ok((items, part)) => {
                    let theirs = BTreeSet::new();
                    self.xf.parts.pull = Some(Box::new(PullDlg { slug, part, items, theirs, error: String::new() }));
                }
                Err(e) => notify(Level::Error, format!("{e:#}")),
            },
            PartCmd::Push(slug) => match (
                parts::plan_push(&project, &store, &slug),
                parts::registry(&project).get(&slug).and_then(|i| parts::get(&store, &i.id)),
            ) {
                (Ok(items), Some(part)) => {
                    self.xf.parts.push =
                        Some(Box::new(PushDlg { slug, part, items, skip: BTreeSet::new(), note: String::new(), error: String::new() }));
                }
                (Err(e), _) => notify(Level::Error, format!("{e:#}")),
                _ => notify(Level::Error, "The saved asset is gone from the library"),
            },
            PartCmd::Restore(id, version) => {
                match parts::restore_version(&store, &id, version) {
                    Ok(p) => notify(Level::Success, format!("{} is back at version {version} (saved as version {})", p.name, p.version)),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
                self.xf.x.lib_cache = None;
            }
            PartCmd::Export(id) => {
                let name = parts::get(&store, &id).map(|p| parts::slug(&p.name)).unwrap_or_else(|| id.clone());
                if let Ok(mut g) = PENDING_EXPORT.lock() {
                    *g = Some(id);
                }
                crate::ui::files::ask_save("kasset_export", move || {
                    crate::ui::files::Dialog::new()
                        .outside_projects()
                        .set_file_name(format!("{name}.kasset"))
                        .add_filter("Kiln asset", &["kasset"])
                });
            }
            PartCmd::Import => {
                crate::ui::files::pick("kasset_import", || {
                    crate::ui::files::Dialog::new().outside_projects().add_filter("Kiln asset", &["kasset"])
                });
            }
            PartCmd::SaveBranch(res) => {
                if let Ok(mut g) = PENDING_BRANCH.lock() {
                    *g = Some((res, std::time::Instant::now()));
                }
            }
            PartCmd::Delete(id) => {
                match parts::delete_part(&store, &id) {
                    Ok(_) => notify(Level::Info, "Removed from the library. Games that already added it keep their copy"),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
                self.xf.x.lib_cache = None;
            }
        }
    }

    pub(super) fn part_ready(&mut self, id: &str) -> Option<String> {
        let project = self.project()?;
        let store = self.parts_store()?;
        if let Some((_, inst)) = parts::installed_for(&project, id) {
            return Some(inst.scene).filter(|s| !s.is_empty());
        }
        match parts::install(&project, &store, id) {
            Ok(inst) => {
                self.scan_files();
                Some(inst.scene).filter(|s| !s.is_empty())
            }
            Err(e) => {
                notify(Level::Error, format!("{e:#}"));
                None
            }
        }
    }

    pub(super) fn parts_windows(&mut self, ctx: &egui::Context) {
        if let (Some(target), Some(store)) = (crate::ui::files::take("kasset_export"), self.parts_store()) {
            if let Some(id) = PENDING_EXPORT.lock().ok().and_then(|mut g| g.take()) {
                match parts::export_kasset(&store, &id, &target) {
                    Ok(()) => notify(Level::Success, format!("Exported {}", target.display())),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
            }
        }
        if let (Some(file), Some(store)) = (crate::ui::files::take("kasset_import"), self.parts_store()) {
            match parts::import_kasset(&store, &file) {
                Ok(p) => notify(Level::Success, format!("Added {} (version {}) to your library", p.name, p.version)),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.xf.x.lib_cache = None;
        }
        let waiting = PENDING_BRANCH.lock().ok().and_then(|g| g.clone());
        if let (Some((res, since)), Some(project)) = (waiting, self.project()) {
            if project.join(res.trim_start_matches("res://")).is_file() {
                if let Ok(mut g) = PENDING_BRANCH.lock() {
                    *g = None;
                }
                self.part_cmd(PartCmd::SaveScene(res));
            } else if since.elapsed().as_secs() > 8 {
                if let Ok(mut g) = PENDING_BRANCH.lock() {
                    *g = None;
                }
                notify(Level::Error, "The branch could not be saved as a scene");
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        let Some(project) = self.project() else { return };
        let Some(store) = self.parts_store() else { return };
        let title = self.project_title();
        if let Some(mut dlg) = self.xf.parts.save.take() {
            if dlg.stale {
                dlg.recompute(&project);
            }
            let mut open = true;
            let mut done = false;
            let mut saved: Option<Part> = None;
            window::Window::new("Save as a reusable asset").room(theme::ROW_H).open(&mut open).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(640.0).show(ctx, |ui| { theme::dialog_look(ui);
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Untick anything that only belongs to this game.");
                if let Some(c) = dlg.candidate.clone() { theme::row(ui, |ui| { if crate::theme::kit::radio(ui, dlg.update_of.is_some(), format!("Update \"{}\" (v{} to v{})", c.name, c.version, c.version + 1)).clicked() { dlg.update_of = Some(c.id.clone()); } if crate::theme::kit::radio(ui, dlg.update_of.is_none(), "Save as a new asset").clicked() { dlg.update_of = None; } }); }
                theme::row(ui, |ui| { label(ui, "Name"); ui.add(crate::theme::kit::TextEdit::singleline(&mut dlg.name).desired_width(220.0)); label(ui, "Tags"); ui.add(crate::theme::kit::TextEdit::singleline(&mut dlg.tags).desired_width(180.0).hint_text("player, 3d, movement")); });
                theme::row(ui, |ui| { label(ui, "What it does"); ui.add(crate::theme::kit::TextEdit::singleline(&mut dlg.description).desired_width(460.0)); });
                let mut changed = false;
                if dlg.scene.is_some() {
                    theme::section(ui, "Untick what is specific to this game");
                    if crate::forge_ui::toggle(ui, &mut dlg.placeholders, "Leave an empty placeholder where something is unticked", "The node keeps its name and position, so scripts that use it still work. You fill it in for each game.") { changed = true; }
                    egui::ScrollArea::vertical().id_salt("part_nodes").max_height(190.0).show(ui, |ui| {
                        for n in dlg.nodes.clone() {
                            let under = is_under(&n.path, &dlg.excluded_nodes) && !dlg.excluded_nodes.contains(&n.path); let mut on = !is_under(&n.path, &dlg.excluded_nodes);
                            ui.horizontal(|ui| { ui.add_space(n.depth as f32 * 16.0); let r = crate::forge_ui::tip(ui.add_enabled(n.path != "." && !under, crate::theme::kit::Checkbox::new(&mut on, RichText::new(if n.path == "." { format!("{} (root)", n.name) } else { n.name.clone() }).size(crate::theme::text::BODY))).on_disabled_hover_text("The root is always included, and a node follows the parent you left out"), &n.name, if n.path == "." { "The root of the scene always stays." } else if under { "Left out because a node above it is left out." } else { "Tick to keep this in the asset, untick to leave it out." });
                                if r.changed() { if on { dlg.excluded_nodes.remove(&n.path); } else { dlg.excluded_nodes.insert(n.path.clone()); } changed = true; }
                                ui.label(RichText::new(&n.class).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED)); if n.script.is_some() { crate::forge_ui::tip(crate::theme::kit::chip(ui, "script", crate::forge_ui::Tone::Ember), "Has a script", "The script comes with the asset unless you leave this node out."); } if n.visual { crate::forge_ui::tip(crate::theme::kit::chip(ui, "often game-specific", crate::forge_ui::Tone::Gold), "Often specific to one game", "Meshes, sprites and models usually belong to one game. Untick them to leave a placeholder instead."); } });
                        }
                    });
                }
                theme::section(ui, &format!("Files that come with it ({})", dlg.deps.len()));
                egui::ScrollArea::vertical().id_salt("part_files").max_height(150.0).show(ui, |ui| {
                    for d in dlg.deps.clone() { let mut on = !dlg.excluded_files.contains(&d.res); ui.horizontal(|ui| { if ui.add_enabled(Some(&d.res) != dlg.scene.as_ref(), crate::theme::kit::Checkbox::new(&mut on, RichText::new(d.res.trim_start_matches("res://")).size(crate::theme::text::BODY))).on_disabled_hover_text("The saved scene itself is always included").changed() { if on { dlg.excluded_files.remove(&d.res); } else { dlg.excluded_files.insert(d.res.clone()); } changed = true; } ui.label(RichText::new(d.kind).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED)); if kind_hint(d.kind) { crate::forge_ui::tip(crate::theme::kit::chip(ui, "often game-specific", crate::forge_ui::Tone::Gold), "Often specific to one game", "Pictures, models and sounds are usually particular to one game. Untick them if the asset should work without them."); } }); }
                    for e in dlg.excluded_files.clone() { if !dlg.deps.iter().any(|d| d.res == e) { let mut on = false; ui.horizontal(|ui| { if crate::theme::kit::checkbox(ui, &mut on, RichText::new(e.trim_start_matches("res://")).size(crate::theme::text::BODY).color(theme::TEXT_MUTED)).changed() { dlg.excluded_files.remove(&e); changed = true; } ui.label(RichText::new("left out").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED)); }); } }
                });
                if !dlg.requires.is_empty() { crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, &format!("Needs plugins: {}. They are switched on in any game that adds the asset.", dlg.requires.join(", "))); }
                for w in &dlg.warnings { crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, w); }
                if dlg.update_of.is_some() { theme::row(ui, |ui| { label(ui, "What changed"); ui.add(crate::theme::kit::TextEdit::singleline(&mut dlg.note).desired_width(440.0).hint_text("Optional note for the version history")); }); }
                if !dlg.error.is_empty() { ui.colored_label(crate::theme::DANGER, &dlg.error); }
                window::footer(ui, |ui| {
                    if theme::primary_button(ui, "", if dlg.update_of.is_some() { "Save the new version" } else { "Save asset" }, "Stores this asset in your library so any game can add it").clicked() { match parts::save_part(&project, &store, &dlg.spec(&title)) { Ok(p) => { saved = Some(p); done = true; } Err(e) => dlg.error = format!("{e:#}") } }
                    if theme::quiet_button(ui, "Cancel", "Close without saving").clicked() { done = true; }
                });
                if changed { dlg.stale = true; }
            });
            if let Some(p) = saved {
                notify(Level::Success, format!("Saved \"{}\" (v{}) saved", p.name, p.version));
                self.xf.x.lib_cache = None;
            }
            if theme::esc_pressed(ctx) || theme::pressed_outside_windows(ctx) {
                done = true;
            }
            if open && !done {
                self.xf.parts.save = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.xf.parts.pull.take() {
            let mut open = true;
            let mut done = false;
            let mut applied: Option<usize> = None;
            window::Window::new("Update this game's copy").room(theme::ROW_H).open(&mut open).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(560.0).show(ctx, |ui| { theme::dialog_look(ui);
                ui.label(RichText::new(format!("\"{}\" is at v{} in your library. Files you have not touched update by themselves. Files changed in both places are combined (scenes node by node, scripts line by line) when they do not clash; otherwise yours is kept unless you pick the library's version. Your old file is saved next to the result as .mine.", dlg.part.name, dlg.part.version)).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                egui::ScrollArea::vertical().id_salt("pull_items").max_height(260.0).show(ui, |ui| {
                    for it in dlg.items.clone() { ui.horizontal(|ui| {
                        let (text, color) = match it.status { PullStatus::Same => ("up to date", theme::TEXT_MUTED), PullStatus::Update => ("will update", crate::theme::SUCCESS), PullStatus::KeepMine => ("yours is newer: kept", theme::TEXT_SECONDARY), PullStatus::Merge => ("will be combined", crate::theme::SUCCESS), PullStatus::Conflict => ("changed in both", amber()), PullStatus::New => ("new: will be added", crate::theme::SUCCESS), PullStatus::Gone => ("removed from the asset", theme::TEXT_MUTED) };
                        ui.label(RichText::new(&it.rel).size(crate::theme::text::BODY).color(theme::TEXT)); let tone = if color == amber() { crate::forge_ui::Tone::Gold } else if color == crate::theme::SUCCESS { crate::forge_ui::Tone::Moss } else { crate::forge_ui::Tone::Plain }; crate::forge_ui::tip(crate::theme::kit::chip(ui, if it.note.is_empty() { text } else { &it.note }, tone), text, match it.status { PullStatus::Merge => "Changed here and in the library: the two versions are combined and your old file is kept as .mine.", PullStatus::Conflict => "Changed in both places in a way that cannot be combined. Yours is kept unless you tick the box.", PullStatus::Update => "You have not touched this file, so it simply takes the library's version.", PullStatus::KeepMine => "Only you changed it, so your file stays.", PullStatus::New => "A file the library added.", PullStatus::Gone => "The library removed this file.", PullStatus::Same => "Identical to the library." });
                        if matches!(it.status, PullStatus::Conflict | PullStatus::Merge) { let mut t = dlg.theirs.contains(&it.rel); if crate::forge_ui::toggle(ui, &mut t, "use the library's instead", "") { if t { dlg.theirs.insert(it.rel.clone()); } else { dlg.theirs.remove(&it.rel); } } } }); }
                });
                if !dlg.error.is_empty() { ui.colored_label(crate::theme::DANGER, &dlg.error); }
                window::footer(ui, |ui| { if theme::primary_button(ui, "", "Update", "Brings the library's newer version into this game").clicked() { match parts::apply_pull(&project, &store, &dlg.slug, &dlg.theirs) { Ok(n) => { applied = Some(n); done = true; } Err(e) => dlg.error = format!("{e:#}") } } if ui.add(crate::theme::kit::Button::new("Cancel")).clicked() { done = true; } });
            });
            if let Some(n) = applied {
                notify(Level::Success, format!("Updated {n} file(s) from the library. Reload the scene to see them"));
                self.scan_files();
            }
            if open && !done {
                self.xf.parts.pull = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.xf.parts.push.take() {
            let mut open = true;
            let mut done = false;
            let mut pushed: Option<Part> = None;
            window::Window::new("Update the saved asset").room(theme::ROW_H).open(&mut open).collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(560.0).show(ctx, |ui| { theme::dialog_look(ui);
                ui.label(RichText::new(format!("Sends this game's improvements back to \"{}\" in your library (v{} to v{}). Other games get them when you press Update there. What you left out stays an empty placeholder.", dlg.part.name, dlg.part.version, dlg.part.version + 1)).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                if dlg.items.is_empty() { crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Nothing has changed since this game got the asset."); }
                egui::ScrollArea::vertical().id_salt("push_items").max_height(240.0).show(ui, |ui| { for it in dlg.items.clone() { let mut on = !dlg.skip.contains(&it.rel); ui.horizontal(|ui| { if crate::theme::kit::checkbox(ui, &mut on, RichText::new(&it.rel).size(crate::theme::text::BODY)).changed() { if on { dlg.skip.remove(&it.rel); } else { dlg.skip.insert(it.rel.clone()); } } ui.label(RichText::new(match it.change { "new" => "new file", "removed" => "deleted: will be removed from the asset", _ => "changed" }).size(crate::theme::text::SMALL).color(if it.change == "removed" { amber() } else { theme::TEXT_SECONDARY })); }); } });
                theme::row(ui, |ui| { label(ui, "What changed"); ui.add(crate::theme::kit::TextEdit::singleline(&mut dlg.note).desired_width(420.0).hint_text("Optional note for the version history")); });
                if !dlg.error.is_empty() { ui.colored_label(crate::theme::DANGER, &dlg.error); }
                window::footer(ui, |ui| { if theme::primary_button(ui, "", "Update the saved asset", "Sends this game's improvements back to the library").clicked() { match parts::push(&project, &store, &dlg.slug, &dlg.skip, &dlg.note, &title) { Ok(p) => { pushed = Some(p); done = true; } Err(e) => dlg.error = format!("{e:#}") } } if ui.add(crate::theme::kit::Button::new("Cancel")).clicked() { done = true; } });
            });
            if let Some(p) = pushed {
                notify(Level::Success, format!("\"{}\" is now v{} in your library", p.name, p.version));
                self.xf.x.lib_cache = None;
            }
            if open && !done {
                self.xf.parts.push = Some(dlg);
            }
        }
    }

    pub(super) fn part_entries(&self, project: &Path, query: &str) -> Vec<(String, String, String, bool)> {
        let Some(store) = self.parts_store() else { return vec![] };
        let reg = parts::registry(project);
        parts::list(&store)
            .into_iter()
            .filter(|p| {
                query.trim().is_empty()
                    || p.name.to_lowercase().contains(&query.trim().to_lowercase())
                    || p.tags.iter().any(|t| t.to_lowercase().contains(&query.trim().to_lowercase()))
            })
            .map(|p| {
                let here = reg.values().find(|i| i.id == p.id);
                let newer = here.is_some_and(|i| i.version < p.version);
                let sub = match here {
                    Some(i) if newer => format!("v{} (this game has v{})", p.version, i.version),
                    Some(_) => format!("v{} · in this game", p.version),
                    None => format!("v{} · {} files", p.version, p.files.len()),
                };
                (p.id.clone(), p.name.clone(), sub, newer)
            })
            .collect()
    }
}

pub(super) fn part_menu(ui: &mut egui::Ui, id: &str, project: &Path, acts: &mut Vec<Act>) {
    let store = parts::store_dir();
    let part = store.as_ref().and_then(|s| parts::get(s, id));
    let here = parts::installed_for(project, id);
    if here.is_none() && crate::ui::menu::item(ui, "plus", "Add to this game").clicked() {
        acts.push(Act::Part(PartCmd::Add(id.into(), None)));
        ui.close();
    }
    if here.is_none() && crate::ui::menu::item(ui, "plus", "Add to this game and place it in the scene").clicked() {
        acts.push(Act::Part(PartCmd::Add(id.into(), Some(".".into()))));
        ui.close();
    }
    if let Some((slug, inst)) = here {
        if !inst.scene.is_empty() && crate::ui::menu::item(ui, "duplicate", "Place another copy in the scene").clicked() {
            acts.push(Act::Call("instance", json!([".", inst.scene.clone()]), Rk::Mut));
            ui.close();
        }
        if part.as_ref().is_some_and(|p| p.version > inst.version) && crate::ui::menu::item(ui, "loop", "Get asset update").clicked() {
            acts.push(Act::Part(PartCmd::Pull(slug.clone())));
            ui.close();
        }
        if crate::ui::menu::item(ui, "export", "Send changes to asset")
            .on_hover_text("Send this game's improvements back to the saved asset")
            .clicked()
        {
            acts.push(Act::Part(PartCmd::Push(slug)));
            ui.close();
        }
    }
    if let Some(store) = &store {
        let versions = parts::history_versions(store, id);
        if !versions.is_empty() {
            crate::ui::menu::sub(ui, "undo", "Restore an older version", |ui| {
                for v in versions.iter().rev() {
                    if crate::ui::menu::item(ui, "", &format!("Version {v}")).clicked() {
                        acts.push(Act::Part(PartCmd::Restore(id.into(), *v)));
                        ui.close();
                    }
                }
            });
        }
    }
    if crate::ui::menu::item(ui, "export", "Export as a .kasset file…")
        .on_hover_text("One file with the asset and its history, for another computer")
        .clicked()
    {
        acts.push(Act::Part(PartCmd::Export(id.into())));
        ui.close();
    }
    if crate::ui::menu::item(ui, "import", "Import a .kasset file…").clicked() {
        acts.push(Act::Part(PartCmd::Import));
        ui.close();
    }
    ui.separator();
    if crate::ui::menu::item(ui, "delete", "Remove from the library").on_hover_text("Games that already added it keep their copy").clicked()
    {
        acts.push(Act::Part(PartCmd::Delete(id.into())));
        ui.close();
    }
}

pub(super) fn scene_part_items(ui: &mut egui::Ui, project: &Path, res: &str, acts: &mut Vec<Act>) {
    if let Some((slug, _)) = parts::part_of_path(project, res) {
        if crate::ui::menu::item(ui, "export", "Send changes to asset")
            .on_hover_text("Updates the saved asset in your library from this game's copy")
            .clicked()
        {
            acts.push(Act::Part(PartCmd::Push(slug.clone())));
            ui.close();
        }
        if crate::ui::menu::item(ui, "loop", "Get asset update").on_hover_text("Get the latest version of the asset").clicked() {
            acts.push(Act::Part(PartCmd::Pull(slug)));
            ui.close();
        }
    }
    if crate::ui::menu::item(ui, "library", "Save as a reusable asset…")
        .on_hover_text("Keep this scene and its scripts in your library to reuse in other games")
        .clicked()
    {
        acts.push(Act::Part(if res.ends_with(".tscn") { PartCmd::SaveScene(res.into()) } else { PartCmd::SaveScript(res.into()) }));
        ui.close();
    }
}
