use super::Code;
use crate::ui::code::text::hash_of;
use crate::ui::theme;
use eframe::egui::{self, Key, RichText, vec2};
use std::path::{Path, PathBuf};

pub const KEEP: usize = 50;

#[derive(Default)]
pub struct Views {
    pub split: Option<PathBuf>,
    pub diff: Option<(String, String, String)>,
    pub history_for: Option<PathBuf>,
    pub history_sel: usize,
}

fn base() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_CODE_HISTORY") {
        return Some(PathBuf::from(p));
    }
    if cfg!(test) {
        return None;
    }
    crate::shell::data_dir(false).map(|d| d.join("code").join("history"))
}

pub fn dir_for(path: &Path) -> Option<PathBuf> {
    Some(base()?.join(format!("{:016x}", hash_of(&path.display().to_string()))))
}

pub fn keep(path: &Path, old: &str) {
    if old.is_empty() {
        return;
    }
    let Some(dir) = dir_for(path) else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let _ = std::fs::write(dir.join("path.txt"), path.display().to_string());
    let _ = std::fs::write(dir.join(format!("{ms}.txt")), old);
    let mut all = list(path);
    while all.len() > KEEP {
        if let Some((_, p)) = all.pop() {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn list(path: &Path) -> Vec<(i64, PathBuf)> {
    let Some(dir) = dir_for(path) else { return Vec::new() };
    let mut out: Vec<(i64, PathBuf)> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| {
                    let p = e.path();
                    let ms: i64 = p.file_stem()?.to_str()?.parse().ok()?;
                    Some((ms, p))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

pub fn unified(old: &str, new: &str) -> Vec<(char, String)> {
    let mut out = Vec::new();
    let Ok(patch) = git2::Patch::from_buffers(old.as_bytes(), None, new.as_bytes(), None, Some(git2::DiffOptions::new().context_lines(3)))
    else {
        return out;
    };
    for h in 0..patch.num_hunks() {
        let Ok((hunk, n)) = patch.hunk(h) else { continue };
        out.push(('@', format!("line {}", hunk.new_start())));
        for l in 0..n {
            if let Ok(line) = patch.line_in_hunk(h, l) {
                let text = String::from_utf8_lossy(line.content()).trim_end_matches('\n').to_string();
                out.push((line.origin(), text));
            }
        }
    }
    out
}

impl Code {
    pub(super) fn show_diff_head(&mut self) {
        let Some(d) = self.current() else { return };
        let (path, now) = (d.path.clone(), d.text.clone());
        match crate::ui::code::git::head_text(&path) {
            Some(head) => self.views.diff = Some(("Changes since the last commit".into(), head, now)),
            None => self.output.push("This file is not in a git commit yet".into()),
        }
    }

    pub(super) fn views_windows(&mut self, ctx: &egui::Context) {
        if let Some((title, old, new)) = self.views.diff.clone() {
            let mut open = true;
            egui::Window::new(title).open(&mut open).default_size(vec2(760.0, 520.0)).show(ctx, |ui| {
                diff_body(ui, &old, &new);
            });
            if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.views.diff = None;
            }
        }
        let Some(path) = self.views.history_for.clone() else { return };
        let versions = list(&path);
        let now_text = self.docs.iter().find(|d| d.path == path).map(|d| d.text.clone()).unwrap_or_default();
        let mut open = true;
        let mut restore: Option<String> = None;
        egui::Window::new("Earlier versions").open(&mut open).default_size(vec2(820.0, 520.0)).show(ctx, |ui| {
            if versions.is_empty() {
                ui.label(RichText::new("No earlier versions yet. Each save keeps one.").color(theme::BONE3));
                return;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    for (i, (ms, _)) in versions.iter().enumerate() {
                        let label = crate::ui::code::git::ago(ms / 1000, super::now_unix());
                        if ui.selectable_label(i == self.views.history_sel, label).clicked() {
                            self.views.history_sel = i;
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    let sel = self.views.history_sel.min(versions.len() - 1);
                    let old = std::fs::read_to_string(&versions[sel].1).unwrap_or_default();
                    if crate::theme::btn(ui, "Restore this version").clicked() {
                        restore = Some(old.clone());
                    }
                    diff_body(ui, &old, &now_text);
                });
            });
        });
        if let Some(text) = restore {
            if let Some(d) = self.docs.iter_mut().find(|d| d.path == path) {
                d.text = text;
            }
            open = false;
        }
        if !open {
            self.views.history_for = None;
        }
    }
}

fn diff_body(ui: &mut egui::Ui, old: &str, new: &str) {
    let lines = unified(old, new);
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        if lines.is_empty() {
            ui.label(RichText::new("No differences").color(theme::BONE3));
        }
        for (k, text) in lines {
            let (mark, ink, bg) = match k {
                '+' => ("+", theme::MOSS, theme::MOSS.gamma_multiply(0.10)),
                '-' => ("-", theme::RUST, theme::RUST.gamma_multiply(0.10)),
                '@' => ("", theme::BONE3, egui::Color32::TRANSPARENT),
                _ => (" ", theme::BONE2, egui::Color32::TRANSPARENT),
            };
            let label = RichText::new(format!("{mark} {text}")).monospace().size(12.0).color(ink).background_color(bg);
            ui.label(label);
        }
    });
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/code/history_tests.rs"]
mod tests;
