use super::Code;
use crate::ui::background::{self, Pending, done};
use crate::ui::code::text::hash_of;
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::theme;
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

pub const KEEP: usize = 50;
/// The window of a comparison: two columns of code are read in it.
const VIEW_W: f32 = 780.0;
const VIEW_H: f32 = 520.0;
/// The list of earlier versions: wide enough for "12 minutes ago".
const VERSIONS_W: f32 = 170.0;

#[derive(Default)]
pub struct Views {
    pub split: Option<PathBuf>,
    pub diff: Option<(String, String, String)>,
    /// The committed text and the text now, for `diff`, while git is asked.
    asked_diff: Option<Pending<(Option<String>, String)>>,
    pub history_for: Option<PathBuf>,
    pub history_sel: usize,
    /// What Earlier versions shows, so the disk is not read and the texts not compared every frame.
    shown: Option<Shown>,
}

struct Shown {
    path: PathBuf,
    versions: Vec<(i64, PathBuf)>,
    /// The version picked and the text now that `rows` compares.
    of: (usize, u64),
    rows: Vec<(char, String)>,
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
        self.views.asked_diff = Some(background::start(move || (crate::ui::code::git::head_text(&path), now)));
    }

    pub(super) fn views_windows(&mut self, ctx: &egui::Context) {
        match done(&mut self.views.asked_diff).flatten() {
            Some((Some(head), now)) => self.views.diff = Some(("Changes since the last commit".into(), head, now)),
            Some((None, _)) => self.say("This file is not in a git commit yet"),
            None => {}
        }
        if let Some((title, old, new)) = self.views.diff.clone() {
            let form = Dialog::new(title).id("code_diff").cancel("Close").width(VIEW_W).height(VIEW_H);
            let rows = unified(&old, &new);
            if !form.show(ctx, |ui, _| diff_body(ui, &rows)).waiting() {
                self.views.diff = None;
            }
        }
        let Some(path) = self.views.history_for.clone() else {
            self.views.shown = None;
            return;
        };
        let mut shown = match self.views.shown.take() {
            Some(shown) if shown.path == path => shown,
            _ => Shown { path: path.clone(), versions: list(&path), of: (usize::MAX, 0), rows: vec![] },
        };
        let now_text = self.docs.iter().find(|d| d.path == path).map(|d| d.text.as_str()).unwrap_or_default();
        let sel = self.views.history_sel.min(shown.versions.len().saturating_sub(1));
        let of = (sel, hash_of(&now_text));
        if shown.of != of {
            let old = shown.versions.get(sel).map(|v| std::fs::read_to_string(&v.1).unwrap_or_default());
            shown.rows = old.map(|old| unified(&old, now_text)).unwrap_or_default();
            shown.of = of;
        }
        let versions = &shown.versions;
        let form = Dialog::new("Earlier versions").main("Restore this version").cancel("Close").width(VIEW_W).height(VIEW_H);
        let answer = form.show(ctx, |ui, buttons| {
            if versions.is_empty() {
                buttons.no_main();
                ui.label(RichText::new("No earlier versions yet. Each save keeps one.").color(theme::TEXT_MUTED));
                return;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(VERSIONS_W);
                    egui::ScrollArea::vertical().id_salt("code_versions").show(ui, |ui| {
                        for (i, (ms, _)) in versions.iter().enumerate() {
                            let label = crate::util::time::ago(ms / 1000, super::now_unix());
                            if crate::theme::kit::selectable_label(ui, i == sel, label).clicked() {
                                self.views.history_sel = i;
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| diff_body(ui, &shown.rows));
            });
        });
        if answer == Answer::Main
            && let Some(old) = versions.get(sel).and_then(|v| std::fs::read_to_string(&v.1).ok())
            && let Some(d) = self.docs.iter_mut().find(|d| d.path == path)
        {
            d.text = old;
        }
        if !answer.waiting() {
            self.views.history_for = None;
        }
        self.views.shown = Some(shown);
    }
}

fn diff_body(ui: &mut egui::Ui, lines: &[(char, String)]) {
    crate::theme::bars_beside(ui);
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        if lines.is_empty() {
            ui.label(RichText::new("No differences").color(theme::TEXT_MUTED));
        }
        for (k, text) in lines {
            let (mark, ink, bg) = match *k {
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
