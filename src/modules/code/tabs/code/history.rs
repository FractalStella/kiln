use super::Code;
use crate::ui::code::text::hash_of;
use crate::ui::theme;
use crate::ui::window;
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

/// A unified diff as rows: '@' hunk headers, then ' ' context, '-' removed and '+' added lines; 3 lines of context.
pub fn unified(old: &str, new: &str) -> Vec<(char, String)> {
    const CONTEXT: usize = 3;
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let mut out = Vec::new();
    let Some(hunks) = crate::util::textmerge::line_hunks(&a, &b) else { return out };
    // Hunks closer than twice the context share one block, as diff tools do.
    let mut i = 0;
    while i < hunks.len() {
        let mut j = i;
        while j + 1 < hunks.len() && hunks[j + 1].old.start - hunks[j].old.end <= 2 * CONTEXT {
            j += 1;
        }
        let start = hunks[i].old.start.saturating_sub(CONTEXT);
        let new_start = hunks[i].new.start - (hunks[i].old.start - start);
        out.push(('@', format!("line {}", new_start + 1)));
        let mut at = start;
        for h in &hunks[i..=j] {
            out.extend(a[at..h.old.start].iter().map(|l| (' ', l.to_string())));
            out.extend(a[h.old.clone()].iter().map(|l| ('-', l.to_string())));
            out.extend(b[h.new.clone()].iter().map(|l| ('+', l.to_string())));
            at = h.old.end;
        }
        out.extend(a[at..(at + CONTEXT).min(a.len())].iter().map(|l| (' ', l.to_string())));
        i = j + 1;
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
            window::Window::new(title).open(&mut open).default_size(vec2(760.0, 520.0)).show(ctx, |ui| {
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
        window::Window::new("Earlier versions").open(&mut open).default_size(vec2(820.0, 520.0)).show(ctx, |ui| {
            if versions.is_empty() {
                ui.label(RichText::new("No earlier versions yet. Each save keeps one.").color(theme::TEXT_MUTED));
                return;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    for (i, (ms, _)) in versions.iter().enumerate() {
                        let label = crate::util::time::ago(ms / 1000, super::now_unix());
                        if crate::theme::kit::selectable_label(ui, i == self.views.history_sel, label).clicked() {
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
            ui.label(RichText::new("No differences").color(theme::TEXT_MUTED));
        }
        for (k, text) in lines {
            let (mark, ink, bg) = match k {
                '+' => ("+", theme::SUCCESS, theme::SUCCESS.gamma_multiply(0.10)),
                '-' => ("-", theme::DANGER, theme::DANGER.gamma_multiply(0.10)),
                '@' => ("", theme::TEXT_MUTED, egui::Color32::TRANSPARENT),
                _ => (" ", theme::TEXT_SECONDARY, egui::Color32::TRANSPARENT),
            };
            let label = RichText::new(format!("{mark} {text}")).monospace().size(crate::theme::text::BODY).color(ink).background_color(bg);
            ui.label(label);
        }
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/history/tests.rs"]
mod tests;
