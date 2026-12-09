use super::{Code, tree};
use crate::ui::theme;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const ROW_H: f32 = 22.0;

pub fn badge_of(name: &str) -> (&'static str, Color32) {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "dockerfile" | ".dockerignore" | "docker-compose.yml" | "docker-compose.yaml" => return ("DK", Color32::from_rgb(96, 160, 232)),
        ".gitignore" | ".gitattributes" | ".gitmodules" => return ("GIT", Color32::from_rgb(240, 120, 70)),
        ".editorconfig" => return ("EC", Color32::from_rgb(190, 170, 140)),
        "cargo.toml" | "cargo.lock" => return ("CG", Color32::from_rgb(226, 120, 70)),
        "license" | "license.md" | "license.txt" => return ("LIC", Color32::from_rgb(206, 189, 175)),
        "makefile" | "cmakelists.txt" => return ("MK", Color32::from_rgb(170, 200, 120)),
        "readme.md" | "readme" => return ("MD", Color32::from_rgb(232, 214, 190)),
        _ => {}
    }
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "cs" | "csx" => ("C#", Color32::from_rgb(190, 150, 230)),
        "csproj" | "fsproj" | "vbproj" | "props" | "targets" => ("PRJ", Color32::from_rgb(120, 170, 240)),
        "sln" | "slnx" => ("SLN", Color32::from_rgb(170, 130, 240)),
        "json" | "jsonc" | "json5" => ("{}", Color32::from_rgb(232, 182, 94)),
        "xml" | "xaml" | "axaml" | "config" | "resx" | "plist" | "svg" => ("<>", Color32::from_rgb(63, 196, 178)),
        "html" | "htm" | "razor" | "cshtml" => ("<>", Color32::from_rgb(240, 130, 90)),
        "css" | "scss" | "sass" | "less" => ("#", Color32::from_rgb(100, 170, 240)),
        "js" | "mjs" | "cjs" | "jsx" => ("JS", Color32::from_rgb(235, 210, 90)),
        "ts" | "tsx" => ("TS", Color32::from_rgb(90, 150, 230)),
        "py" | "pyw" | "pyi" => ("PY", Color32::from_rgb(110, 175, 240)),
        "rs" => ("RS", Color32::from_rgb(226, 110, 70)),
        "go" => ("GO", Color32::from_rgb(90, 200, 220)),
        "c" | "h" => ("C", Color32::from_rgb(120, 160, 220)),
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => ("C++", Color32::from_rgb(120, 160, 220)),
        "java" | "kt" | "kts" => ("JV", Color32::from_rgb(230, 140, 90)),
        "gd" | "gdshader" | "gdshaderinc" => ("GD", Color32::from_rgb(90, 190, 200)),
        "kn" => ("KN", Color32::from_rgb(255, 122, 46)),
        "tscn" | "scn" | "tres" | "res" => ("SC", Color32::from_rgb(120, 190, 230)),
        "md" | "markdown" | "mdx" => ("MD", Color32::from_rgb(232, 214, 190)),
        "txt" | "log" | "rtf" => ("TXT", Color32::from_rgb(170, 160, 150)),
        "yml" | "yaml" => ("YML", Color32::from_rgb(220, 120, 140)),
        "toml" | "ini" | "cfg" | "conf" | "env" => ("CFG", Color32::from_rgb(190, 170, 140)),
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => ("SH", Color32::from_rgb(150, 214, 110)),
        "sql" => ("SQL", Color32::from_rgb(220, 150, 100)),
        "db" | "sqlite" | "sqlite3" | "mdb" => ("DB", Color32::from_rgb(200, 130, 130)),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tga" | "psd" | "tif" | "tiff" => {
            ("IMG", Color32::from_rgb(150, 214, 110))
        }
        "wav" | "ogg" | "mp3" | "flac" | "opus" => ("SND", Color32::from_rgb(63, 196, 178)),
        "mp4" | "webm" | "mov" | "avi" | "mkv" => ("VID", Color32::from_rgb(214, 96, 150)),
        "glb" | "gltf" | "obj" | "fbx" | "blend" | "dae" => ("3D", Color32::from_rgb(190, 150, 230)),
        "zip" | "tar" | "gz" | "7z" | "rar" | "nupkg" => ("ZIP", Color32::from_rgb(200, 170, 110)),
        "dll" | "exe" | "so" | "pdb" | "o" | "a" | "lib" => ("BIN", Color32::from_rgb(130, 120, 115)),
        "lock" => ("LK", Color32::from_rgb(130, 120, 115)),
        "pdf" => ("PDF", Color32::from_rgb(226, 84, 60)),
        _ => ("·", Color32::from_rgb(150, 130, 119)),
    }
}

pub fn folder_colour(name: &str) -> Color32 {
    match name.to_ascii_lowercase().as_str() {
        "src" | "source" | "lib" => Color32::from_rgb(120, 170, 240),
        "test" | "tests" | "spec" | "specs" => Color32::from_rgb(150, 214, 110),
        "docs" | "doc" => Color32::from_rgb(232, 214, 190),
        "assets" | "images" | "img" | "resources" | "res" | "content" => Color32::from_rgb(190, 150, 230),
        "properties" | "config" | "configs" | "settings" => Color32::from_rgb(190, 170, 140),
        "controllers" | "services" | "helpers" | "models" | "database" | "migrations" | "data" | "scripts" => {
            Color32::from_rgb(232, 182, 94)
        }
        _ => Color32::from_rgb(222, 160, 100),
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
            if theme::tinted_icon_button(ui, "plus", egui::Color32::from_rgb(110, 205, 130), "New file in the folder", "").clicked() {
                pick = Some((root.clone(), true, "new_file"));
            }
            if theme::tinted_icon_button(ui, "open", egui::Color32::from_rgb(110, 160, 236), "New folder", "").clicked() {
                pick = Some((root.clone(), true, "new_folder"));
            }
            if theme::tinted_icon_button(ui, "loop", egui::Color32::from_rgb(236, 192, 88), "Read the folder again", "").clicked() {
                self.refresh_tree();
                self.refresh_git_state();
            }
            if theme::tinted_icon_button(ui, "up", egui::Color32::from_rgb(160, 165, 178), "Close every folder", "").clicked() {
                self.expanded.clear();
            }
            if theme::tinted_icon_button(ui, "select", egui::Color32::from_rgb(78, 176, 186), "Find the open file in the tree", "")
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
