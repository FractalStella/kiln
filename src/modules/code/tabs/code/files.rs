use super::{Code, tree};
use crate::ui::theme;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const ROW_H: f32 = 22.0;

pub fn badge_of(name: &str) -> (&'static str, Color32) {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "dockerfile" | ".dockerignore" | "docker-compose.yml" | "docker-compose.yaml" => return ("DK", theme::GROUP_6),
        ".gitignore" | ".gitattributes" | ".gitmodules" => return ("GIT", theme::GROUP_2),
        ".editorconfig" => return ("EC", theme::GROUP_3),
        "cargo.toml" | "cargo.lock" => return ("CG", theme::GROUP_2),
        "license" | "license.md" | "license.txt" => return ("LIC", theme::TEXT_SECONDARY),
        "makefile" | "cmakelists.txt" => return ("MK", theme::GROUP_3),
        "readme.md" | "readme" => return ("MD", theme::GROUP_8),
        _ => {}
    }
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "cs" | "csx" => ("C#", theme::GROUP_7),
        "csproj" | "fsproj" | "vbproj" | "props" | "targets" => ("PRJ", theme::GROUP_6),
        "sln" | "slnx" => ("SLN", theme::GROUP_7),
        "json" | "jsonc" | "json5" => ("{}", theme::GROUP_2),
        "xml" | "xaml" | "axaml" | "config" | "resx" | "plist" | "svg" => ("<>", theme::GROUP_5),
        "html" | "htm" | "razor" | "cshtml" => ("<>", theme::GROUP_2),
        "css" | "scss" | "sass" | "less" => ("#", theme::GROUP_6),
        "js" | "mjs" | "cjs" | "jsx" => ("JS", theme::GROUP_2),
        "ts" | "tsx" => ("TS", theme::GROUP_6),
        "py" | "pyw" | "pyi" => ("PY", theme::GROUP_6),
        "rs" => ("RS", theme::GROUP_2),
        "go" => ("GO", theme::GROUP_6),
        "c" | "h" => ("C", theme::GROUP_6),
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => ("C++", theme::GROUP_6),
        "java" | "kt" | "kts" => ("JV", theme::GROUP_2),
        "gd" | "gdshader" | "gdshaderinc" => ("GD", theme::GROUP_6),
        "kn" => ("KN", theme::GROUP_2),
        "tscn" | "scn" | "tres" | "res" => ("SC", theme::GROUP_6),
        "md" | "markdown" | "mdx" => ("MD", theme::GROUP_8),
        "txt" | "log" | "rtf" => ("TXT", theme::TEXT_MUTED),
        "yml" | "yaml" => ("YML", theme::GROUP_1),
        "toml" | "ini" | "cfg" | "conf" | "env" => ("CFG", theme::GROUP_3),
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => ("SH", theme::GROUP_4),
        "sql" => ("SQL", theme::GROUP_2),
        "db" | "sqlite" | "sqlite3" | "mdb" => ("DB", theme::GROUP_1),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tga" | "psd" | "tif" | "tiff" => {
            ("IMG", theme::GROUP_4)
        }
        "wav" | "ogg" | "mp3" | "flac" | "opus" => ("SND", theme::GROUP_5),
        "mp4" | "webm" | "mov" | "avi" | "mkv" => ("VID", theme::GROUP_1),
        "glb" | "gltf" | "obj" | "fbx" | "blend" | "dae" => ("3D", theme::GROUP_7),
        "zip" | "tar" | "gz" | "7z" | "rar" | "nupkg" => ("ZIP", theme::GROUP_3),
        "dll" | "exe" | "so" | "pdb" | "o" | "a" | "lib" => ("BIN", theme::TEXT_MUTED),
        "lock" => ("LK", theme::TEXT_MUTED),
        "pdf" => ("PDF", theme::GROUP_2),
        _ => ("·", theme::TEXT_MUTED),
    }
}

pub fn folder_colour(name: &str) -> Color32 {
    match name.to_ascii_lowercase().as_str() {
        "src" | "source" | "lib" => theme::GROUP_6,
        "test" | "tests" | "spec" | "specs" => theme::GROUP_4,
        "docs" | "doc" => theme::GROUP_8,
        "assets" | "images" | "img" | "resources" | "res" | "content" => theme::GROUP_7,
        "properties" | "config" | "configs" | "settings" => theme::GROUP_3,
        "controllers" | "services" | "helpers" | "models" | "database" | "migrations" | "data" | "scripts" => {
            theme::GROUP_2
        }
        _ => theme::GROUP_2,
    }
}

pub fn git_state(root: &Path) -> HashMap<PathBuf, char> {
    let mut out = HashMap::new();
    let Some(work) = crate::platform::git::toplevel(root).and_then(|w| w.canonicalize().ok()) else { return out };
    let Ok(status) = crate::platform::git::status(&work) else { return out };
    for c in status.changes {
        let either = |x: char| c.staged == Some(x) || c.unstaged == Some(x);
        let mark = if either('A') || either('?') {
            'A'
        } else if c.conflicted {
            '!'
        } else if either('D') {
            'D'
        } else {
            'M'
        };
        out.insert(work.join(&c.path), mark);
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

    pub(super) fn tree_panel(&mut self, ui: &mut egui::Ui) {
        self.take_git_state();
        if self.git_job.is_none() && self.git_at.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(4)) {
            self.refresh_git_state();
        }
        let mut pick: Option<(PathBuf, bool, &'static str)> = None;
        let root = self.root.clone().unwrap_or_default();
        // Changed-file colours, gutter marks and blame need git: say so in a git folder.
        if root.join(".git").exists() {
            crate::forge_ui::git_missing(ui);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if theme::tinted_icon_button(ui, "plus", theme::GROUP_4, "New file in the folder", "").clicked() {
                pick = Some((root.clone(), true, "new_file"));
            }
            if theme::tinted_icon_button(ui, "open", theme::GROUP_6, "New folder", "").clicked() {
                pick = Some((root.clone(), true, "new_folder"));
            }
            if theme::tinted_icon_button(ui, "loop", theme::GROUP_2, "Read the folder again", "").clicked() {
                self.refresh_tree();
                self.refresh_git_state();
            }
            if theme::tinted_icon_button(ui, "up", theme::TEXT_SECONDARY, "Close every folder", "").clicked() {
                self.expanded.clear();
            }
            if theme::tinted_icon_button(ui, "select", theme::GROUP_5, "Find the open file in the tree", "")
                .clicked()
            {
                self.reveal_current();
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.tree_filter).hint_text("Filter files").desired_width(f32::INFINITY));
        ui.add_space(2.0);
        let errors: HashSet<PathBuf> = self.problems().into_iter().filter(|r| !r.warn).map(|r| r.file).collect();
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
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
                    let p = ui.painter();
                    if here {
                        p.rect_filled(rect, 3.0, theme::CARD_SEL);
                    } else if resp.hovered() {
                        p.rect_filled(rect, 3.0, theme::CARD_HOVER);
                    }
                    let x = rect.left() + 4.0 + depth as f32 * 14.0;
                    let mid = rect.center().y;
                    let state = if e.dir { dir_has(c.git, &e.path) } else { c.git.get(&e.path).copied() };
                    let bad = if e.dir { c.errors.iter().any(|f| f.starts_with(&e.path)) } else { c.errors.contains(&e.path) };
                    let mut ink = if here { theme::BONE } else { theme::BONE2 };
                    match state {
                        Some('M') => ink = theme::GOLD,
                        Some('A') => ink = theme::MOSS,
                        Some('D') | Some('!') => ink = theme::RUST,
                        _ => {}
                    }
                    if bad {
                        ink = theme::DANGER;
                    }
                    let text_x;
                    if e.dir {
                        p.text(
                            pos2(x + 5.0, mid),
                            egui::Align2::CENTER_CENTER,
                            if is_open { "▾" } else { "▸" },
                            FontId::proportional(crate::theme::text::SMALL),
                            theme::BONE3,
                        );
                        paint_folder(p, pos2(x + 13.0, mid - 7.0), folder_colour(&e.name), is_open);
                        text_x = x + 33.0;
                    } else {
                        let (label, col) = badge_of(&e.name);
                        paint_badge(p, pos2(x + 12.0, mid - 7.0), label, col);
                        text_x = x + 45.0;
                    }
                    let right = rect.right() - 14.0;
                    let font = FontId::proportional(crate::theme::text::BODY);
                    let shown = crate::theme::elide(p, &e.name, &font, (right - text_x).max(20.0), false);
                    p.text(pos2(text_x, mid), egui::Align2::LEFT_CENTER, shown, font, ink);
                    if let Some(m) = state {
                        let col = match m {
                            'A' => theme::MOSS,
                            'M' => theme::GOLD,
                            _ => theme::RUST,
                        };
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
                    resp.context_menu(|ui| {
                        for (id, label) in [
                            ("new_file", "New file"),
                            ("new_folder", "New folder"),
                            ("rename", "Rename"),
                            ("copy_path", "Copy path"),
                            ("reveal", "Open in the file explorer"),
                            ("terminal_here", "Open a terminal here"),
                            ("delete", "Delete"),
                        ] {
                            if id == "delete" {
                                ui.separator();
                            }
                            let text = if id == "delete" { theme::danger(label) } else { RichText::new(label) };
                            if crate::theme::btn_any(ui, text).clicked() {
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
            rest.context_menu(|ui| {
                for (id, label) in [("new_file", "New file"), ("new_folder", "New folder")] {
                    if crate::theme::btn_any(ui, label).clicked() {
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
#[path = "../../../../../tests/unit/modules/code/tabs/code/files_tests.rs"]
mod tests;
