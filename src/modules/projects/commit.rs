use super::vcs::{self, FileState};
use crate::{
    tabs::{Level, notify},
    theme,
};
use eframe::egui::{self, Color32, RichText, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

const WATCH_EVERY: Duration = Duration::from_millis(1500);
const GREEN: Color32 = Color32::from_rgb(130, 196, 100);
const AMBER: Color32 = Color32::from_rgb(232, 180, 80);
const RED: Color32 = Color32::from_rgb(230, 105, 90);

enum Preview {
    Picture(egui::TextureHandle, [usize; 2]),
    Diff(Vec<String>),
    Text(String),
    Note(String),
}

#[derive(Clone)]
pub(super) enum Danger {
    Discard(String),
    ResetAll,
    ResetTo { hash: String, subject: String },
    Revert { hash: String, subject: String },
}

#[derive(Default)]
pub(super) struct Commit {
    project: PathBuf,
    files: Vec<FileState>,
    pub(super) summary: String,
    pub(super) body: String,
    with: Vec<String>,
    picked: Option<String>,
    preview: Option<Preview>,
    watch: Option<mpsc::Receiver<Vec<FileState>>>,
    looked: Option<Instant>,
    ask: Option<Danger>,
}

pub(super) fn full_message(summary: &str, body: &str) -> String {
    if body.trim().is_empty() { summary.trim().to_string() } else { format!("{}\n\n{}", summary.trim(), body.trim()) }
}

pub(super) fn with_people(message: &str, team: &crate::team::Team, with: &[String]) -> String {
    let lines: Vec<String> =
        with.iter().filter_map(|n| team.who(n)).map(|m| format!("Co-authored-by: {} <{}>", m.name.trim(), m.email.trim())).collect();
    if lines.is_empty() { message.to_string() } else { format!("{message}\n\n{}", lines.join("\n")) }
}

fn letter(f: &FileState) -> char {
    if f.conflicted { '!' } else { f.unstaged.or(f.staged).unwrap_or('M') }
}

fn look(ctx: &egui::Context, project: &Path, file: &FileState) -> Preview {
    let full = project.join(&file.path);
    let ext = full.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if crate::imgfmt::is_ext(&ext)
        && let Ok(img) = crate::imgfmt::open(&full)
    {
        let size = [img.width() as usize, img.height() as usize];
        let side = ctx.input(|i| i.max_texture_side).min(1600) as u32;
        let img = if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img };
        let rgba = img.to_rgba8();
        return Preview::Picture(
            crate::ui::texture::upload(
                ctx,
                "projects_preview",
                [rgba.width() as usize, rgba.height() as usize],
                &rgba,
                egui::TextureOptions::LINEAR,
            ),
            size,
        );
    }
    let length = std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
    if length > 1_500_000 {
        return Preview::Note(format!("A large file ({:.1} MB), not shown", length as f64 / 1_048_576.0));
    }
    let mut patch = vcs::diff(project, &file.path, false).unwrap_or_default();
    if patch.trim().is_empty() {
        patch = vcs::diff(project, &file.path, true).unwrap_or_default();
    }
    if patch.contains('\0') {
        return Preview::Note(format!("Not a text file ({length} bytes)"));
    }
    if !patch.trim().is_empty() {
        return Preview::Diff(patch.lines().take(1500).map(String::from).collect());
    }
    match std::fs::read(&full) {
        Ok(bytes) if !bytes.contains(&0) => Preview::Text(String::from_utf8_lossy(&bytes).chars().take(60_000).collect()),
        Ok(bytes) => Preview::Note(format!("Not a text file ({} bytes)", bytes.len())),
        Err(_) => Preview::Note("This file was deleted".into()),
    }
}

impl Commit {
    pub(super) fn open(&mut self, project: &Path) {
        if self.project != project {
            *self = Commit { project: project.to_path_buf(), ..Default::default() };
        }
        self.take(vcs::file_states(project));
        self.looked = Some(Instant::now());
    }

    fn take(&mut self, files: Vec<FileState>) {
        if files != self.files {
            self.preview = None;
        }
        self.files = files;
        if self.picked.as_ref().is_some_and(|p| !self.files.iter().any(|f| &f.path == p)) {
            self.picked = None;
        }
    }

    fn watch(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        if let Some(rx) = &self.watch {
            match rx.try_recv() {
                Ok(files) => {
                    changed = files != self.files;
                    self.take(files);
                    self.watch = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.watch = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let back = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))));
        if self.watch.is_none() && (back || self.looked.is_none_or(|at| at.elapsed() >= WATCH_EVERY)) {
            let (tx, rx) = mpsc::channel();
            let project = self.project.clone();
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(vcs::file_states(&project));
                wake.request_repaint();
            });
            self.watch = Some(rx);
            self.looked = Some(Instant::now());
            if back {
                self.preview = None;
            }
        }
        ctx.request_repaint_after(WATCH_EVERY);
        changed
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui, suggest: &mut bool) -> bool {
        let mut changed = self.watch(ui.ctx());
        let ready = self.files.iter().filter(|f| f.staged.is_some()).count();
        let project = self.project.clone();
        let mut did: Option<Result<(), String>> = None;
        ui.horizontal(|ui| {
            theme::section(ui, &format!("{} changed · {ready} in the commit", self.files.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.files.is_empty()
                    && theme::quiet_button(ui, "Discard all…", "Put every file back to the last commit (git reset --hard)").clicked()
                {
                    self.ask = Some(Danger::ResetAll);
                }
                if ready > 0
                    && theme::quiet_button(ui, "Unstage all", "Take everything out of the commit; your files are not touched").clicked()
                {
                    did = Some(self.files.iter().filter(|f| f.staged.is_some()).try_for_each(|f| vcs::unstage(&project, &f.path)));
                }
                if self.files.iter().any(|f| f.unstaged.is_some())
                    && theme::quiet_button(ui, "Stage all", "Put every change into the commit").clicked()
                {
                    did = Some(vcs::stage_all(&project));
                }
            });
        });
        let mut click = None;
        egui::ScrollArea::vertical().id_salt("commit_files").max_height(230.0).auto_shrink([false, true]).show_rows(
            ui,
            24.0,
            self.files.len(),
            |ui, range| {
                for f in &self.files[range] {
                    ui.horizontal(|ui| {
                        let mut on = f.staged.is_some();
                        let part = f.staged.is_some() && f.unstaged.is_some();
                        if ui
                            .add(egui::Checkbox::new(&mut on, "").indeterminate(part))
                            .on_hover_text(if part {
                                "Changed again after it was added: tick to add the newest version"
                            } else {
                                "In the commit"
                            })
                            .changed()
                        {
                            did = Some(if on || part { vcs::stage(&project, &f.path) } else { vcs::unstage(&project, &f.path) });
                        }
                        let c = letter(f);
                        ui.label(RichText::new(c.to_string()).monospace().color(match c {
                            'A' => GREEN,
                            'D' | '!' => RED,
                            _ => AMBER,
                        }))
                        .on_hover_text(match c {
                            'A' => "New file",
                            'D' => "Deleted",
                            'R' => "Renamed",
                            '!' => "Conflict",
                            _ => "Changed",
                        });
                        let row = ui
                            .add(
                                egui::Button::selectable(
                                    self.picked.as_deref() == Some(f.path.as_str()),
                                    RichText::new(&f.path).color(theme::BONE2),
                                )
                                .truncate(),
                            )
                            .on_hover_text("Click to look at it");
                        if row.clicked() {
                            click = Some(f.path.clone());
                        }
                        row.context_menu(|ui| {
                            if ui.button(RichText::new("Discard changes to this file…").color(theme::DANGER)).clicked() {
                                self.ask = Some(Danger::Discard(f.path.clone()));
                                ui.close();
                            }
                        });
                    });
                }
            },
        );
        if self.files.is_empty() {
            ui.label(RichText::new("Everything is committed.").color(theme::BONE3));
        }
        if let Some(path) = click {
            self.picked = if self.picked.as_ref() == Some(&path) { None } else { Some(path) };
            self.preview = None;
        }
        if let Some(path) = self.picked.clone()
            && let Some(file) = self.files.iter().find(|f| f.path == path).cloned()
        {
            if self.preview.is_none() {
                self.preview = Some(look(ui.ctx(), &project, &file));
            }
            ui.add_space(6.0);
            egui::Frame::new().fill(theme::INK0).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(RichText::new(&path).strong().color(theme::BONE)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::icon_btn(ui, "close", "").on_hover_text("Close the preview").clicked() {
                            self.picked = None;
                        }
                    });
                });
                match &self.preview {
                    Some(Preview::Picture(t, size)) => {
                        let s = t.size_vec2();
                        let k = (ui.available_width() / s.x).min(320.0 / s.y).min(1.0);
                        ui.add(egui::Image::new(t).fit_to_exact_size(vec2(s.x * k, s.y * k)));
                        ui.label(RichText::new(format!("{} × {} px", size[0], size[1])).small().color(theme::BONE3));
                    }
                    Some(Preview::Diff(lines)) => {
                        egui::ScrollArea::both().id_salt("commit_diff").max_height(320.0).auto_shrink([false, true]).show_rows(
                            ui,
                            15.0,
                            lines.len(),
                            |ui, range| {
                                for l in &lines[range] {
                                    let col = match l.chars().next() {
                                        Some('+') => GREEN,
                                        Some('-') => RED,
                                        _ => theme::BONE3,
                                    };
                                    ui.add(egui::Label::new(RichText::new(l).monospace().size(12.0).color(col)).extend());
                                }
                            },
                        );
                    }
                    Some(Preview::Text(text)) => {
                        egui::ScrollArea::both().id_salt("commit_text").max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(text).monospace().size(12.0).color(theme::BONE2)).extend());
                        });
                    }
                    Some(Preview::Note(note)) => {
                        ui.label(RichText::new(note).color(theme::BONE3));
                    }
                    None => {}
                }
            });
        }
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.summary)
                .id(egui::Id::new("commit_summary"))
                .desired_width(f32::INFINITY)
                .hint_text("Summary: what changed, in one line"),
        );
        ui.add(
            egui::TextEdit::multiline(&mut self.body)
                .id(egui::Id::new("commit_body"))
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("Description (optional): why, and anything else worth knowing"),
        );
        ui.horizontal(|ui| {
            if theme::quiet_button(ui, "Suggest summary", "Write a line from the changes").clicked() {
                *suggest = true;
            }
            let team = crate::team::load();
            self.with.retain(|n| team.who(n).is_some());
            if !team.names().is_empty() {
                let label = if self.with.is_empty() { "Made with…".to_string() } else { format!("With {}", self.with.join(", ")) };
                ui.menu_button(label, |ui| {
                    for name in team.names() {
                        let mut on = self.with.contains(&name);
                        if ui.checkbox(&mut on, &name).changed() {
                            if on {
                                self.with.push(name);
                            } else {
                                self.with.retain(|n| n != &name);
                            }
                        }
                    }
                })
                .response
                .on_hover_text(
                    "Teammates who also worked on this; they are added to the commit as co-authors (people come from the Team module)",
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can = ready > 0 && !self.summary.trim().is_empty();
                let label = format!("Commit {ready} file{}", if ready == 1 { "" } else { "s" });
                crate::theme::enabled_group(ui, can, "Tick files and write a message first", |ui| {
                    if theme::primary_button(
                        ui,
                        "",
                        &label,
                        if ready == 0 { "Tick the files to put in the commit, or press Stage all" } else { "Commit the ticked files" },
                    )
                    .clicked()
                    {
                        match vcs::commit_staged(&project, &with_people(&full_message(&self.summary, &self.body), &team, &self.with), false)
                        {
                            Ok(hash) => {
                                notify(Level::Success, format!("Committed {hash}"));
                                self.summary.clear();
                                self.body.clear();
                                self.with.clear();
                                did = Some(Ok(()));
                            }
                            Err(e) => did = Some(Err(e)),
                        }
                    }
                });
                if ready == 0 && !self.files.is_empty() {
                    ui.label(RichText::new("Nothing ticked yet").small().color(theme::BONE3));
                }
            });
        });
        if let Some(result) = did {
            if let Err(e) = result {
                notify(Level::Error, e);
            }
            self.open(&project);
            changed = true;
        }
        changed
    }

    pub(super) fn ask(&mut self, danger: Danger) {
        self.ask = Some(danger);
    }

    pub(super) fn confirm_window(&mut self, ctx: &egui::Context) -> bool {
        let Some(danger) = self.ask.clone() else { return false };
        let (title, warning, button) = match &danger {
            Danger::Discard(file) => ("Discard changes?".to_string(), format!("{file} goes back to how it was in the last commit. New files are deleted. This cannot be undone."), "Discard"),
            Danger::ResetAll => ("Discard all changes?".to_string(), "Every changed file goes back to the last commit (git reset --hard). New files that were never staged are kept. This cannot be undone.".to_string(), "Discard everything"),
            Danger::ResetTo { hash, subject } => (format!("Reset to {hash}?"), format!("The branch moves back to “{subject}” and the files match it (git reset --hard). Later commits leave this branch and uncommitted changes are lost."), "Reset hard"),
            Danger::Revert { hash, subject } => (format!("Revert {hash}?"), format!("A new commit is made that undoes “{subject}”. History is kept."), "Revert"),
        };
        let (mut go, mut close) = (false, false);
        let window = egui::Modal::new(egui::Id::new("commit_confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(title);
            ui.label(warning);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new(button).color(if matches!(danger, Danger::Revert { .. }) { theme::BONE } else { theme::DANGER }))
                    .clicked()
                {
                    go = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
        if go {
            let project = self.project.clone();
            let result = match &danger {
                Danger::Discard(file) => {
                    if self.files.iter().any(|f| &f.path == file && f.staged.is_some()) {
                        let _ = vcs::unstage(&project, file);
                    }
                    vcs::discard(&project, file).map(|_| "Discarded".to_string())
                }
                Danger::ResetAll => vcs::reset_hard(&project, "HEAD").map(|_| "All changes discarded".to_string()),
                Danger::ResetTo { hash, .. } => vcs::reset_hard(&project, hash).map(|_| format!("Reset to {hash}")),
                Danger::Revert { hash, .. } => vcs::revert_commit(&project, hash).map(|new| format!("Reverted in {new}")),
            };
            match result {
                Ok(message) => notify(Level::Success, message),
                Err(e) => notify(Level::Error, e),
            }
            self.ask = None;
            self.open(&project);
            return true;
        }
        if close || window.should_close() {
            self.ask = None;
        }
        false
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/commit/tests.rs"]
mod tests;
