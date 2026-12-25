use super::{Code, Row, tree};
use crate::theme::size;
use crate::ui::theme;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const ROW_H: f32 = 22.0;

/// The icon of an open file's tab.
pub fn tab_glyph(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
    if theme::Thing::of_ext(&ext) == theme::Thing::Effect { "shaders" } else { "note" }
}

/// The short name on a file's badge; its colour is that of its kind.
pub fn badge_of(name: &str) -> (&'static str, Color32) {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    (badge_name(&lower, ext), theme::Thing::of_ext(ext).colour())
}

fn badge_name(lower: &str, ext: &str) -> &'static str {
    match lower {
        "dockerfile" | ".dockerignore" | "docker-compose.yml" | "docker-compose.yaml" => return "DK",
        ".gitignore" | ".gitattributes" | ".gitmodules" => return "GIT",
        ".editorconfig" => return "EC",
        "cargo.toml" | "cargo.lock" => return "CG",
        "license" | "license.md" | "license.txt" => return "LIC",
        "makefile" | "cmakelists.txt" => return "MK",
        "readme.md" | "readme" => return "MD",
        _ => {}
    }
    match ext {
        "cs" | "csx" => "C#",
        "csproj" | "fsproj" | "vbproj" | "props" | "targets" => "PRJ",
        "sln" | "slnx" => "SLN",
        "json" | "jsonc" | "json5" => "{}",
        "xml" | "xaml" | "axaml" | "config" | "resx" | "plist" | "svg" => "<>",
        "html" | "htm" | "razor" | "cshtml" => "<>",
        "css" | "scss" | "sass" | "less" => "#",
        "js" | "mjs" | "cjs" | "jsx" => "JS",
        "ts" | "tsx" => "TS",
        "py" | "pyw" | "pyi" => "PY",
        "rs" => "RS",
        "go" => "GO",
        "c" | "h" => "C",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "C++",
        "java" | "kt" | "kts" => "JV",
        "gd" | "gdshader" | "gdshaderinc" => "GD",
        "kn" => "KN",
        "tscn" | "scn" | "tres" | "res" => "SC",
        "md" | "markdown" | "mdx" => "MD",
        "txt" | "log" | "rtf" => "TXT",
        "yml" | "yaml" => "YML",
        "toml" | "ini" | "cfg" | "conf" | "env" => "CFG",
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => "SH",
        "sql" => "SQL",
        "db" | "sqlite" | "sqlite3" | "mdb" => "DB",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tga" | "psd" | "tif" | "tiff" => "IMG",
        "wav" | "ogg" | "mp3" | "flac" | "opus" => "SND",
        "mp4" | "webm" | "mov" | "avi" | "mkv" => "VID",
        "glb" | "gltf" | "obj" | "fbx" | "blend" | "dae" => "3D",
        "zip" | "tar" | "gz" | "7z" | "rar" | "nupkg" => "ZIP",
        "dll" | "exe" | "so" | "pdb" | "o" | "a" | "lib" => "BIN",
        "lock" => "LK",
        "pdf" => "PDF",
        _ => "·",
    }
}

pub fn git_state(root: &Path) -> HashMap<PathBuf, char> {
    let mut out = HashMap::new();
    let Some(work) = crate::platform::git::toplevel(root).and_then(|w| w.canonicalize().ok()) else { return out };
    let Ok(here) = root.canonicalize() else { return out };
    let Ok(status) = crate::platform::git::status(&work) else { return out };
    for c in status.changes {
        let either = |x: char| c.staged == Some(x) || c.unstaged == Some(x);
        // A conflict first: one where both sides added the file also says A.
        let mark = if c.conflicted {
            '!'
        } else if either('A') || either('?') {
            'A'
        } else if either('D') {
            'D'
        } else {
            'M'
        };
        // Written from the tree's own root: on Windows the canonical form (\\?\) matches nothing in the tree.
        if let Ok(rest) = work.join(&c.path).strip_prefix(&here) {
            out.insert(root.join(rest), mark);
        }
    }
    out
}

pub fn dir_has(state: &HashMap<PathBuf, char>, dir: &Path) -> Option<char> {
    let mut best: Option<char> = None;
    for (p, m) in state {
        if p.starts_with(dir) {
            best = match (best, *m) {
                (Some('!'), _) | (_, '!') => Some('!'),
                (Some('M'), _) | (_, 'M') => Some('M'),
                (_, other) => Some(other),
            };
        }
    }
    best
}

pub fn matches(e: &tree::Entry, filter: &str) -> bool {
    if filter.is_empty() {
        return true;
    }
    let f = filter.to_lowercase();
    e.name.to_lowercase().contains(&f) || (e.dir && e.children.iter().any(|c| matches(c, filter)))
}

fn paint_folder(p: &egui::Painter, at: Pos2, colour: Color32, open: bool) {
    let body = Rect::from_min_size(at + vec2(0.0, 3.0), vec2(15.0, 10.0));
    p.rect_filled(Rect::from_min_size(at + vec2(0.0, 1.0), vec2(6.0, 4.0)), 1.5, colour.gamma_multiply(0.8));
    p.rect_filled(body, 2.0, colour.gamma_multiply(if open { 0.95 } else { 0.7 }));
    if open {
        p.rect_filled(Rect::from_min_size(at + vec2(2.0, 6.0), vec2(15.0, 7.0)), 2.0, colour);
    }
}

fn paint_badge(p: &egui::Painter, at: Pos2, label: &str, colour: Color32) {
    let r = Rect::from_min_size(at, vec2(28.0, 15.0));
    p.rect_filled(r, 3.0, colour.gamma_multiply(0.22));
    p.rect_stroke(r, 3.0, Stroke::new(1.0, colour.gamma_multiply(0.55)), egui::StrokeKind::Inside);
    p.text(r.center(), egui::Align2::CENTER_CENTER, label, FontId::new(crate::theme::text::SMALL, theme::semibold()), colour);
}

impl Code {
    /// Starts reading the git state in the background; [`Self::take_git_state`] picks it up.
    pub(super) fn refresh_git_state(&mut self) {
        self.git_at = Some(std::time::Instant::now());
        let Some(root) = self.root.clone() else {
            self.git_files = HashMap::new();
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.git_job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(git_state(&root));
        });
    }

    fn take_git_state(&mut self) {
        if let Some(found) = self.git_job.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.git_files = found;
            self.git_job = None;
        }
    }

    pub(super) fn reveal_current(&mut self) {
        let Some(path) = self.current().map(|d| d.path.clone()) else { return };
        let mut p = path.parent();
        while let Some(dir) = p {
            if self.root.as_deref().is_some_and(|r| dir.starts_with(r)) {
                self.expanded.insert(dir.to_path_buf());
            }
            p = dir.parent();
        }
        self.reveal = true;
    }

    pub(super) fn tree_panel(&mut self, ui: &mut egui::Ui, problems: &[Row]) {
        self.take_git_state();
        if self.git_job.is_none() && self.git_at.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(4)) {
            self.refresh_git_state();
        }
        let mut pick: Option<(PathBuf, bool, &'static str)> = None;
        let root = self.root.clone().unwrap_or_default();
        // Changed-file colours, gutter marks and blame need git: say so in a git folder.
        if root.join(".git").exists() {
            crate::theme::git_missing(ui);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if theme::icon_btn(ui, "plus", "New file in the folder").clicked() {
                pick = Some((root.clone(), true, "new_file"));
            }
            if theme::icon_btn(ui, "folder", "New folder").clicked() {
                pick = Some((root.clone(), true, "new_folder"));
            }
            if theme::icon_btn(ui, "refresh", "Read the folder again").clicked() {
                self.refresh_tree();
                self.refresh_git_state();
            }
            if theme::icon_btn(ui, "collapse", "Close every folder").clicked() {
                self.expanded.clear();
            }
            if theme::icon_btn(ui, "select", "Find the open file in the tree").clicked() {
                self.reveal_current();
            }
        });
        ui.add(crate::theme::kit::TextEdit::search(&mut self.tree_filter, "Filter files").desired_width(f32::INFINITY));
        ui.add_space(2.0);
        let errors: HashSet<PathBuf> = problems.iter().filter(|r| !r.warn).map(|r| r.file.clone()).collect();
        let current = self.current().map(|d| d.path.clone());
        let mut open: Option<PathBuf> = None;
        let mut toggle: Option<PathBuf> = None;
        let filter = self.tree_filter.trim().to_string();
        let reveal = std::mem::take(&mut self.reveal);
        let entries = self.tree.clone();
        egui::ScrollArea::vertical().id_salt("code_tree_scroll").auto_shrink([false, false]).show(ui, |ui| {
            struct Ctx<'a> {
                expanded: &'a HashSet<PathBuf>,
                git: &'a HashMap<PathBuf, char>,
                errors: &'a HashSet<PathBuf>,
                current: Option<&'a Path>,
                filter: &'a str,
                reveal: bool,
            }
            fn walk(
                ui: &mut egui::Ui,
                entries: &[tree::Entry],
                depth: usize,
                c: &Ctx,
                open: &mut Option<PathBuf>,
                toggle: &mut Option<PathBuf>,
                pick: &mut Option<(PathBuf, bool, &'static str)>,
            ) {
                for e in entries.iter().filter(|e| matches(e, c.filter)) {
                    let is_open = e.dir && (c.expanded.contains(&e.path) || !c.filter.is_empty());
                    let here = c.current == Some(e.path.as_path());
                    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), ROW_H), Sense::click(), "File");
                    let p = ui.painter();
                    crate::theme::look::row(p, rect, crate::theme::look::State::row(here, resp.hovered()));
                    let x = rect.left() + 4.0 + depth as f32 * 14.0;
                    let mid = rect.center().y;
                    let state = if e.dir { dir_has(c.git, &e.path) } else { c.git.get(&e.path).copied() };
                    let bad = if e.dir { c.errors.iter().any(|f| f.starts_with(&e.path)) } else { c.errors.contains(&e.path) };
                    let ink = if here { theme::TEXT } else { theme::TEXT_SECONDARY };
                    let text_x;
                    if e.dir {
                        theme::fold_mark(p, pos2(x + 5.0, mid), is_open, theme::TEXT_MUTED);
                        paint_folder(p, pos2(x + 13.0, mid - 7.0), theme::Thing::Folder.colour(), is_open);
                        text_x = x + 33.0;
                    } else {
                        let (label, col) = badge_of(&e.name);
                        paint_badge(p, pos2(x + 12.0, mid - 7.0), label, col);
                        text_x = x + 45.0;
                    }
                    // Room is kept only for the marks the row has: the rest is the name's.
                    let marks = usize::from(state.is_some()) + usize::from(bad);
                    let right = rect.right() - [size::GAP_S, 14.0 + size::GAP_S, 34.0][marks];
                    let font = FontId::proportional(crate::theme::text::BODY);
                    let shown = crate::theme::elide(p, &e.name, &font, (right - text_x).max(20.0), false);
                    p.text(pos2(text_x, mid), egui::Align2::LEFT_CENTER, shown, font, ink);
                    if let Some(m) = state {
                        let col = theme::Change::of(m).colour();
                        if e.dir {
                            p.circle_filled(pos2(rect.right() - 8.0, mid), 3.0, col);
                        } else {
                            p.text(
                                pos2(rect.right() - 8.0, mid),
                                egui::Align2::CENTER_CENTER,
                                m.to_string(),
                                FontId::monospace(crate::theme::text::SMALL),
                                col,
                            );
                        }
                    }
                    // An error has its own mark: the name keeps its colour, so the open file still reads as chosen.
                    if bad {
                        theme::glyph(p, "warning", pos2(rect.right() - if state.is_some() { 24.0 } else { 8.0 }, mid), theme::DANGER);
                    }
                    if here && c.reveal {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                    if resp.clicked() {
                        if e.dir {
                            *toggle = Some(e.path.clone());
                        } else {
                            *open = Some(e.path.clone());
                        }
                    }
                    let dir = e.dir;
                    let path = e.path.clone();
                    crate::ui::menu::right_click(&resp, |ui| {
                        for (id, icon, label) in [
                            ("new_file", "plus", "New file"),
                            ("new_folder", "folder", "New folder"),
                            ("rename", "rename", "Rename"),
                            ("copy_path", "copy", "Copy path"),
                            ("reveal", "open", "Open in the file explorer"),
                            ("terminal_here", "terminal", "Open a terminal here"),
                            ("delete", "delete", "Delete"),
                        ] {
                            if id == "delete" {
                                ui.separator();
                            }
                            if crate::ui::menu::item(ui, icon, label).clicked() {
                                *pick = Some((path.clone(), dir, id));
                                ui.close();
                            }
                        }
                    });
                    if is_open {
                        walk(ui, &e.children, depth + 1, c, open, toggle, pick);
                    }
                }
            }
            let c = Ctx {
                expanded: &self.expanded,
                git: &self.git_files,
                errors: &errors,
                current: current.as_deref(),
                filter: &filter,
                reveal,
            };
            walk(ui, &entries, 0, &c, &mut open, &mut toggle, &mut pick);
            let rest = ui.allocate_response(ui.available_size().max(vec2(10.0, 40.0)), Sense::click());
            crate::ui::menu::right_click(&rest, |ui| {
                for (id, icon, label) in [("new_file", "plus", "New file"), ("new_folder", "folder", "New folder")] {
                    if crate::ui::menu::item(ui, icon, label).clicked() {
                        pick = Some((root.clone(), true, id));
                        ui.close();
                    }
                }
            });
        });
        if let Some(p) = toggle {
            if !self.expanded.remove(&p) {
                self.expanded.insert(p);
            }
        }
        if let Some((p, dir, id)) = pick {
            let ctx = ui.ctx().clone();
            self.tree_action(&ctx, &p, dir, id);
        }
        if let Some(p) = open {
            if !self.open_file(&p, None) {
                self.output.push(format!("{} is not a text file", p.display()));
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/files/tests.rs"]
mod tests;
