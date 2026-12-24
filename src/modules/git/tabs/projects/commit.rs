//! Everything about the next commit: which files go in it, its message and who it is by. Git Tracker shows it as the
//! Changes panel with the diff beside it; Forge's git dock shows the two together (`ui`).
use super::vcs::{self, FileState};
use crate::{
    modules::{Level, notify},
    theme::{self, size},
    ui::{menu, tree_list},
};
use eframe::egui::{self, Color32, RichText, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

mod ask;
mod conflicts;
mod diff;
pub(super) use ask::Danger;
use conflicts::Draft;
use diff::Preview;
#[cfg(test)]
use diff::diff_rows;

const WATCH_EVERY: Duration = Duration::from_millis(1500);
/// The most of a file's row its folder may take, so the name stays readable.
const FOLDER_SHARE: f32 = 0.45;
/// The height of the diff under the files, where there is no room beside them.
const NARROW_DIFF_H: f32 = 340.0;

pub(super) fn dot(ui: &mut egui::Ui, m: &crate::team::Member) {
    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 9.0, Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]));
    let initials: String = m.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        initials.to_uppercase(),
        egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
        crate::theme::TEXT,
    );
}

#[derive(Default)]
pub(crate) struct Commit {
    project: PathBuf,
    files: Vec<FileState>,
    pub(crate) summary: String,
    pub(super) body: String,
    with: Vec<String>,
    skip: std::collections::BTreeSet<String>,
    merging: bool,
    profile: Option<mpsc::Receiver<anyhow::Result<crate::team::Member>>>,
    pub(crate) branch: String,
    picked: Option<String>,
    preview: Option<Preview>,
    /// The diff shows the old and the new text beside each other.
    side_by_side: bool,
    /// The commit replaces the last one instead of following it.
    amend: bool,
    /// The commit that `amend` was switched on for, and its message.
    amend_of: (Option<String>, String),
    /// The note of "Store changes for later" while it is asked for.
    store: Option<String>,
    watch: Option<mpsc::Receiver<(Vec<FileState>, Option<String>)>>,
    looked: Option<Instant>,
    ask: Option<Danger>,
    /// The clashing files that are being fixed by hand, by their path.
    drafts: std::collections::BTreeMap<String, Draft>,
    /// Why git would refuse a commit for lack of a name or e-mail.
    unnamed: Option<String>,
    /// Shown outside Git Tracker (Forge's dock), where there is no Push button.
    elsewhere: bool,
}

fn unnamed(project: &Path) -> Option<String> {
    vcs::author(project).err().map(|e| e.to_string())
}

/// What to say after a commit. It names the button of the headline that shares it.
fn committed(hash: &str, has_remote: bool, elsewhere: bool) -> String {
    let at = if elsewhere { " in Git Tracker" } else { "" };
    if !has_remote {
        format!("Committed {hash}. Press Publish to GitHub{at} to share it")
    } else {
        format!("Committed {hash}. Press Push{at} to share it")
    }
}

pub(super) fn full_message(summary: &str, body: &str) -> String {
    if body.trim().is_empty() { summary.trim().to_string() } else { format!("{}\n\n{}", summary.trim(), body.trim()) }
}

pub(super) fn with_people(message: &str, team: &crate::team::Team, with: &[String]) -> String {
    let lines: Vec<String> =
        with.iter().filter_map(|n| team.who(n)).map(|m| format!("Co-authored-by: {} <{}>", m.name.trim(), m.email.trim())).collect();
    if lines.is_empty() { message.to_string() } else { format!("{message}\n\n{}", lines.join("\n")) }
}

/// A row of the file list.
#[derive(Debug, PartialEq)]
enum Line {
    /// The heading over the files that go in the commit (`ready`), or over the others.
    Head { ready: bool, count: usize },
    /// A file, by its place in the list.
    File(usize),
}

/// The files that go in the commit, then the ones that do not, each group under its heading. An empty group has none.
fn lines(files: &[FileState], skip: &std::collections::BTreeSet<String>) -> Vec<Line> {
    let mut out = vec![];
    for ready in [true, false] {
        let group: Vec<usize> = (0..files.len()).filter(|i| skip.contains(&files[*i].path) != ready).collect();
        if !group.is_empty() {
            out.push(Line::Head { ready, count: group.len() });
            out.extend(group.into_iter().map(Line::File));
        }
    }
    out
}

fn letter(f: &FileState) -> char {
    if f.conflicted { '!' } else { f.unstaged.or(f.staged).unwrap_or('M') }
}

/// The link that says who commits, while nobody is picked.
const WHO: &str = "Who are you?";

/// The heading of a group of files, with the way to move all of them to the other one. True when that was pressed.
fn group_head(ui: &mut egui::Ui, ready: bool, count: usize, merging: bool) -> bool {
    let (title, long, short, tip) = if ready {
        ("Ready to commit", "Leave out all", "None", "Untick every file")
    } else {
        ("Not included", "Include all", "All", "Tick every file")
    };
    let font = egui::FontId::new(egui::TextStyle::Body.resolve(ui.style()).size, theme::semibold());
    let title_w = ui.painter().layout_no_wrap(title.to_string(), font, theme::TEXT).size().x;
    let count = RichText::new(count.to_string()).color(theme::TEXT_MUTED);
    // Room for the count and the gaps beside the title.
    let count_w = size::ICON + 2.0 * size::GAP_M;
    // In a narrow panel the button says it in one word, or is only its icon, so the heading is never cut for it.
    let fits = |label: &str| title_w + count_w + theme::button_width(ui, label) <= ui.available_width();
    let button = [long, short].into_iter().find(|label| fits(label));
    let line = vec2(ui.available_width(), size::ROW);
    ui.allocate_ui_with_layout(line, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let press = |ui: &mut egui::Ui| match button {
            Some(label) => theme::quiet_button(ui, label, tip),
            None => theme::icon_btn(ui, if ready { "none" } else { "checkbox" }, tip),
        };
        let pressed = !merging && press(ui).clicked();
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let room = (ui.available_width() - count_w).max(0.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                theme::section(ui, title);
            });
            ui.label(count);
        });
        pressed
    })
    .inner
}

/// A changed file: `tick`, its name, its folder and what happened to it.
fn file_row(ui: &mut egui::Ui, id: egui::Id, f: &FileState, selected: bool, mut tick: impl FnMut(&mut egui::Ui)) -> egui::Response {
    let (folder, name) = f.path.rsplit_once('/').unwrap_or(("", &f.path));
    let letter = letter(f);
    let word = match letter {
        'A' => "New file",
        'D' => "Deleted",
        '!' => "Conflict: both sides changed it",
        'R' => "Renamed",
        _ => "Changed",
    };
    let row = tree_list::Row::new(id, name).height(size::ROW).selected(selected);
    let shown = row.show(ui, |ui, part| match part {
        tree_list::Part::Picture => tick(ui),
        tree_list::Part::Marks => {
            ui.label(RichText::new(letter).monospace().strong().color(theme::Change::of(letter).colour())).on_hover_text(word);
            let font = egui::FontId::proportional(theme::text::SMALL);
            let folder = theme::elide(ui.painter(), folder, &font, ui.available_width() * FOLDER_SHARE, true);
            ui.label(RichText::new(folder).font(font).color(theme::TEXT_MUTED));
        }
        tree_list::Part::Eye | tree_list::Part::Name => {}
    });
    shown.row.on_hover_text(&f.path)
}

impl Commit {
    // Used by Forge's git dock only.
    #[cfg(feature = "m-engine")]
    pub(crate) fn picked(&self) -> Option<&str> {
        self.picked.as_deref()
    }

    #[cfg(feature = "m-engine")]
    pub(crate) fn follow(&mut self, project: &Path) {
        if self.project != project {
            self.open(project);
        }
        self.elsewhere = true;
    }

    pub(crate) fn open(&mut self, project: &Path) {
        if self.project != project {
            *self = Commit { project: project.to_path_buf(), ..Default::default() };
        }
        let mut files = vcs::file_states(project);
        if files.iter().any(|f| f.conflicted && vcs::can_combine(&f.path)) && vcs::auto_combine(project) > 0 {
            notify(Level::Success, "Combined: everyone's work is kept");
            files = vcs::file_states(project);
        }
        self.take(files);
        self.unnamed = unnamed(project);
        self.looked = Some(Instant::now());
    }

    fn take(&mut self, files: Vec<FileState>) {
        self.merging = !self.project.as_os_str().is_empty() && vcs::in_merge(&self.project);
        if files != self.files {
            self.preview = None;
        }
        self.files = files;
        self.drop_old_amend();
        self.drafts.retain(|p, _| self.files.iter().any(|f| f.conflicted && &f.path == p));
        // One file is always picked while there are any, so the work area never says that nothing changed.
        if !self.picked.as_ref().is_some_and(|p| self.files.iter().any(|f| &f.path == p)) {
            self.picked = self.files.first().map(|f| f.path.clone());
            self.preview = None;
        }
    }

    fn watch(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        if let Some(rx) = &self.watch {
            match rx.try_recv() {
                Ok((files, unnamed)) => {
                    self.unnamed = unnamed;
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
                let _ = tx.send((vcs::file_states(&project), unnamed(&project)));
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

    /// The files, the commit form and the diff in one panel (Forge's git dock). True when something changed.
    #[cfg(any(test, feature = "m-engine"))]
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let changed = self.keep_up(ui.ctx());
        let mut did: Option<anyhow::Result<()>> = None;
        let full = ui.available_width();
        let room = ui.clip_rect().bottom() - ui.cursor().top() - 6.0;
        // Too short to stack the commit fields under the files (Forge's bottom dock): put them side by side.
        let short = room < 420.0 && full >= 760.0;
        // Otherwise never less than the pinned commit area and a few files.
        let height = room.clamp(if short { 180.0 } else { 300.0 }, 4000.0);
        if short {
            ui.horizontal_top(|ui| {
                let (list, form) = ((full * 0.22).clamp(220.0, 320.0), (full * 0.26).clamp(260.0, 360.0));
                let column = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.allocate_ui_with_layout(vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(width);
                        ui.set_max_height(height);
                        add(ui);
                    });
                    ui.add_space(6.0);
                };
                column(ui, list, &mut |ui| {
                    // The conflict list needs its own scroll; without one the file list is the only scroll.
                    if self.merging {
                        egui::ScrollArea::vertical()
                            .id_salt("commit_side")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.changed_files(ui, true));
                    } else {
                        self.changed_files(ui, false);
                    }
                });
                column(ui, form, &mut |ui| {
                    // The button stays put; only the fields above it scroll.
                    crate::theme::edge_bar(ui, "commit_button", false, |ui| self.commit_button(ui, &mut did));
                    egui::ScrollArea::vertical().id_salt("commit_form").auto_shrink([false, false]).show(ui, |ui| self.fields(ui));
                });
                let rest = ui.available_width();
                column(ui, rest, &mut |ui| self.look_at(ui));
            });
        } else if full >= 660.0 {
            ui.horizontal_top(|ui| {
                let left = (full * 0.34).clamp(290.0, 400.0);
                ui.allocate_ui_with_layout(vec2(left, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(left);
                    self.side(ui, false, &mut did);
                });
                ui.add_space(6.0);
                let right = ui.available_width();
                ui.allocate_ui_with_layout(vec2(right, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(right);
                    self.look_at(ui);
                });
            });
        } else {
            ui.allocate_ui_with_layout(vec2(full, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(full);
                self.side(ui, true, &mut did);
            });
        }
        self.settle(did) || changed
    }

    /// The Changes panel of Git Tracker. True when something changed.
    pub(super) fn changes_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut did = None;
        self.side(ui, false, &mut did);
        self.settle(did)
    }

    pub(super) fn count(&self) -> usize {
        self.files.len()
    }

    /// Follows the files on disk; call it once a frame. True when they changed.
    pub(super) fn keep_up(&mut self, ctx: &egui::Context) -> bool {
        let changed = self.watch(ctx);
        self.skip.retain(|p| self.files.iter().any(|f| &f.path == p));
        changed
    }

    /// Says what went wrong and reads the files again after a commit was tried. True when one was.
    fn settle(&mut self, did: Option<anyhow::Result<()>>) -> bool {
        let Some(result) = did else { return false };
        if let Err(e) = result {
            notify(Level::Error, format!("{e:#}"));
        }
        self.preview = None;
        self.open(&self.project.clone());
        true
    }

    /// The commit fields stay pinned at the foot; everything above them scrolls. `narrow` puts the diff there too.
    fn side(&mut self, ui: &mut egui::Ui, narrow: bool, did: &mut Option<anyhow::Result<()>>) {
        theme::inset_foot(ui, "commit_foot", |ui| self.foot(ui, did));
        egui::ScrollArea::vertical().id_salt("commit_side").auto_shrink([false, false]).show(ui, |ui| {
            self.changed_files(ui, narrow);
            if narrow {
                ui.add_space(8.0);
                let size = vec2(ui.available_width(), NARROW_DIFF_H);
                ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| self.look_at(ui));
            }
        });
    }

    fn changed_files(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let merging = self.merging;
        if merging {
            self.skip.clear();
            self.conflict_panel(ui);
        }
        if self.files.is_empty() {
            ui.label(RichText::new("No changed files").color(theme::TEXT_MUTED));
            return;
        }
        let lines = lines(&self.files, &self.skip);
        let (mut click, mut tick, mut all) = (None, None, None);
        let list_height = if narrow { 200.0 } else { ui.available_height() };
        let base = ui.scope_id().with("git_file");
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("commit_files")
                .max_height(list_height.max(90.0))
                .min_scrolled_height(90.0)
                .auto_shrink([false, false])
                .show_rows(ui, size::ROW, lines.len(), |ui, range| {
                    for line in &lines[range] {
                        match line {
                            Line::Head { ready, count } => {
                                if group_head(ui, *ready, *count, merging) {
                                    all = Some(!ready);
                                }
                            }
                            Line::File(i) => {
                                let f = &self.files[*i];
                                let row = file_row(ui, base.with(&f.path), f, self.picked.as_ref() == Some(&f.path), |ui| {
                                    let mut on = !self.skip.contains(&f.path);
                                    if ui
                                        .add_enabled(!merging, theme::kit::Checkbox::new(&mut on, ""))
                                        .on_hover_text("Ticked files go in the commit")
                                        .on_disabled_hover_text("While finishing a merge every file goes in the commit")
                                        .changed()
                                    {
                                        tick = Some((f.path.clone(), on));
                                    }
                                });
                                if row.clicked() {
                                    click = Some(f.path.clone());
                                }
                                if !merging {
                                    menu::right_click(&row, |ui| {
                                        if menu::item(ui, "delete", "Discard changes to this file…").clicked() {
                                            self.ask = Some(Danger::Discard(f.path.clone()));
                                            ui.close();
                                        }
                                    });
                                }
                            }
                        }
                    }
                });
        });
        match all {
            Some(true) => self.skip.clear(),
            Some(false) => self.skip = self.files.iter().map(|f| f.path.clone()).collect(),
            None => {}
        }
        match tick {
            Some((path, true)) => {
                self.skip.remove(&path);
            }
            Some((path, false)) => {
                self.skip.insert(path);
            }
            None => {}
        }
        if let Some(path) = click {
            self.picked = Some(path);
            self.preview = None;
        }
    }

    fn foot(&mut self, ui: &mut egui::Ui, did: &mut Option<anyhow::Result<()>>) {
        self.fields(ui);
        self.commit_button(ui, did);
    }

    fn fields(&mut self, ui: &mut egui::Ui) {
        let team = crate::team::load();
        ui.add(
            crate::theme::kit::TextEdit::singleline(&mut self.summary)
                .id(egui::Id::unique("commit_summary"))
                .desired_width(f32::INFINITY)
                .hint_text("Summary: what changed"),
        );
        ui.add(
            crate::theme::kit::TextEdit::multiline(&mut self.body)
                .id(egui::Id::unique("commit_body"))
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("Description (optional)"),
        );
        self.identity(ui, &team);
        self.with.retain(|n| team.who(n).is_some() && *n != team.me);
        let others: Vec<String> = team.names().into_iter().filter(|n| *n != team.me).collect();
        if others.is_empty() {
            return;
        }
        let label = if self.with.is_empty() { "Co-authors".to_string() } else { format!("{} co-authors", self.with.len()) };
        theme::kit::menu_button(ui, label, |ui| {
            for name in others {
                let mut on = self.with.contains(&name);
                if menu::check(ui, &mut on, &name).changed() {
                    if on {
                        self.with.push(name);
                    } else {
                        self.with.retain(|n| n != &name);
                    }
                }
            }
        })
        .response
        .on_hover_text("Teammates who also worked on this commit");
    }

    /// The one way to commit.
    fn commit_button(&mut self, ui: &mut egui::Ui, did: &mut Option<anyhow::Result<()>>) {
        let merging = self.merging;
        let ticked = self.files.iter().filter(|f| !self.skip.contains(&f.path)).count();
        let conflicts = self.files.iter().filter(|f| f.conflicted).count();
        let team = crate::team::load();
        let why = if conflicts > 0 {
            "Solve the conflicts above first".to_string()
        } else if let Some(missing) = &self.unnamed {
            if team.mine().is_none() { "Set your name to commit first".to_string() } else { missing.clone() }
        } else if ticked == 0 && !self.amend {
            "Tick the files to put in the commit".to_string()
        } else {
            "Write a summary first".to_string()
        };
        let written = !self.summary.trim().is_empty();
        // A merge can always be finished: it may leave no file changed, and it needs no message of its own.
        let can = conflicts == 0 && self.unnamed.is_none() && (merging || written && (ticked > 0 || self.amend));
        let label = if merging {
            "Finish the merge".to_string()
        } else if self.amend {
            "Change the last commit".to_string()
        } else {
            crate::util::text::pl(format!("Commit {ticked} file(s)"))
        };
        let on = if self.branch.is_empty() { String::new() } else { format!(" on {}", self.branch) };
        let tip = format!("Save the ticked files as one step in the history{on}");
        let width = ui.available_width();
        let button = |ui: &mut egui::Ui| theme::primary_button_wide(ui, &label, &tip, width);
        if theme::enabled_group(ui, can, &why, button).inner.clicked() {
            *did = Some(self.commit_now(&team));
        }
    }

    fn changes_menu(&mut self, ui: &mut egui::Ui) {
        let tip = "Adds the ticked files and this message to your last commit (git commit --amend). Only for one you have not pushed";
        if menu::tick(ui, self.amend, "Change the last commit instead").on_hover_text(tip).clicked() {
            self.set_amend(!self.amend);
            ui.close();
        }
        let some = !self.files.is_empty();
        // Only Git Tracker lists what is stored, so only it stores.
        if !self.elsewhere
            && menu::item_if(ui, some, "archive", "Store changes for later…")
                .on_hover_text("Set them aside and get them back when you like (git stash)")
                .on_disabled_hover_text("Nothing has changed")
                .clicked()
        {
            self.store = Some(String::new());
            ui.close();
        }
        ui.separator();
        if menu::item_if(ui, some, "delete", "Discard all changes…")
            .on_hover_text("Put every file back to the last commit. You are asked first")
            .on_disabled_hover_text("Nothing has changed")
            .clicked()
        {
            self.ask = Some(Danger::ResetAll);
            ui.close();
        }
    }

    /// Switching it on puts the last commit's message in the empty fields; switching it off takes it out again.
    fn set_amend(&mut self, on: bool) {
        self.amend = on;
        if on {
            self.amend_of = (crate::platform::git::commit_id(&self.project, "HEAD"), vcs::amend_message(&self.project));
        }
        let last = self.amend_of.1.clone();
        let written = full_message(&self.summary, &self.body);
        if on && written.is_empty() {
            let (summary, body) = last.split_once('\n').unwrap_or((&last, ""));
            self.summary = summary.trim().to_string();
            self.body = body.trim().to_string();
        } else if !on && written == last {
            self.summary.clear();
            self.body.clear();
        }
    }

    /// Switches the change of the last commit off once that is another commit (a switch of branch, a pull, a reset), so
    /// it never replaces one the user did not mean. True when it did.
    fn drop_old_amend(&mut self) -> bool {
        let old = self.amend && crate::platform::git::commit_id(&self.project, "HEAD") != self.amend_of.0;
        if old {
            self.set_amend(false);
        }
        old
    }

    fn commit_now(&mut self, team: &crate::team::Team) -> anyhow::Result<()> {
        if self.drop_old_amend() {
            anyhow::bail!("The last commit is another one now, so nothing was changed. Look at the message, then commit again");
        }
        let mut message = full_message(&self.summary, &self.body);
        if self.merging && message.is_empty() {
            message = "Merge".into();
        }
        let hash = self.commit_ticked(&with_people(&message, team, &self.with))?;
        let has_remote = crate::platform::git::remote_url(&self.project, "origin").is_some();
        notify(Level::Success, committed(&hash, has_remote, self.elsewhere));
        self.summary.clear();
        self.body.clear();
        self.with.clear();
        self.skip.clear();
        self.amend = false;
        Ok(())
    }

    fn commit_ticked(&self, message: &str) -> anyhow::Result<String> {
        let p = &self.project;
        vcs::stage_all(p)?;
        if vcs::in_merge(p) {
            return vcs::finish_merge(p, message);
        }
        let done = self
            .files
            .iter()
            .filter(|f| self.skip.contains(&f.path))
            .try_for_each(|f| vcs::unstage(p, &f.path))
            .and_then(|_| vcs::commit_staged(p, message, self.amend));
        if done.is_err() {
            for f in vcs::file_states(p).iter().filter(|f| f.staged.is_some()) {
                let _ = vcs::unstage(p, &f.path);
            }
        }
        done
    }

    fn identity(&mut self, ui: &mut egui::Ui, team: &crate::team::Team) {
        if let Some(rx) = &self.profile {
            match rx.try_recv() {
                Ok(done) => {
                    self.profile = None;
                    match done {
                        Ok(me) => {
                            let mut team = team.clone();
                            let at = team.add(me);
                            team.me = team.members[at].name.clone();
                            let saved = crate::team::set_identity(Some(&team.members[at])).and_then(|_| crate::team::store(&team));
                            match saved {
                                Err(e) => notify(Level::Error, format!("{e:#}")),
                                Ok(()) => {
                                    self.unnamed = unnamed(&self.project);
                                    notify(Level::Success, format!("Connected to GitHub as {}", team.members[at].name));
                                }
                            }
                        }
                        Err(e) => {
                            if !crate::github_login::ask_if_auth(&format!("{:#}", e)) {
                                notify(Level::Error, format!("{e:#}"));
                            }
                        }
                    }
                }
                Err(_) => ui.ctx().request_repaint_after(Duration::from_millis(250)),
            }
        }
        let mine = team.mine().cloned();
        let mut pick: Option<String> = None;
        let mut connect = false;
        let mut open_team = false;
        let people = |ui: &mut egui::Ui, pick: &mut Option<String>, connect: &mut bool, open_team: &mut bool| {
            for m in team.members.iter().filter(|m| !m.name.trim().is_empty()) {
                if crate::ui::menu::choice(ui, m.name == team.me, &format!("I am {}", m.name)).clicked() {
                    *pick = Some(m.name.clone());
                    ui.close();
                }
            }
            if crate::ui::menu::item(ui, "git", "Connect GitHub").on_hover_text("Fills in your name, e-mail and handle").clicked() {
                *connect = true;
                ui.close();
            }
            if crate::ui::menu::item(ui, "team", "Manage people…").clicked() {
                *open_team = true;
                ui.close();
            }
        };
        let tip = "Your commits carry this person's name and e-mail";
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.merging {
                    menu::icon(ui, "dots", "More to do with the changes", |ui| self.changes_menu(ui));
                }
                let wrapped = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
                ui.with_layout(wrapped, |ui| {
                    if let Some(m) = &mine {
                        dot(ui, m);
                        let label = RichText::new(format!("Committing as {}", m.name)).color(theme::TEXT);
                        crate::theme::kit::menu_button(ui, label, |ui| people(ui, &mut pick, &mut connect, &mut open_team))
                            .response
                            .on_hover_text(tip);
                    } else {
                        // A plain line with a link: it is something to do, not a warning or a second button.
                        let say = if self.unnamed.is_some() { "Set your name to commit" } else { "Nobody picked yet" };
                        let link_w = theme::button_width(ui, WHO);
                        // Beside the link only where both fit on the line.
                        if ui.available_width() >= link_w + theme::button_width(ui, say) {
                            ui.label(RichText::new(say).color(theme::TEXT_SECONDARY));
                        }
                        let link = crate::theme::kit::link(ui, WHO).on_hover_text(tip);
                        menu::of(&link).stays_open().show(|ui| people(ui, &mut pick, &mut connect, &mut open_team));
                    }
                    if self.profile.is_some() {
                        ui.spinner();
                    }
                });
            });
        });
        if let Some(name) = pick {
            let mut team = team.clone();
            team.me = name;
            let saved = crate::team::set_identity(team.mine()).and_then(|_| crate::team::store(&team));
            if let Err(e) = saved {
                notify(Level::Error, format!("{e:#}"));
            }
            self.unnamed = unnamed(&self.project);
        }
        if connect || crate::github_login::ready("git_connect") {
            let token = super::net::load().token;
            if token.is_empty() {
                crate::github_login::ask_then("Sign in to fill in your name, e-mail and handle", "git_connect");
            } else {
                let (tx, rx) = mpsc::channel();
                self.profile = Some(rx);
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(super::remote::my_profile(&token));
                    ctx.request_repaint();
                });
            }
        }
        if open_team {
            crate::modules::mailbox::post("workspace", "module", "team".to_string());
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/commit/tests.rs"]
mod tests;
