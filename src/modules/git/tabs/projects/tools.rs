use super::{history, net, remote, vcs};
use crate::theme;
use crate::ui::window;
use eframe::egui::{self, RichText};
use std::{
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};

/// Each page with its name and what it holds. The Git tracker's More menu lists the same names (QA-0094: the
/// "Git tools" button went, the pages stayed, owner decision 2026-12-12).
/// Wide enough for the six page names and the branch in one row.
const WINDOW_W: f32 = 900.0;

pub const PAGES: [(TTab, &str, &str); 6] = [
    (TTab::Files, "Files and stash", "Stage, diff, commit, stash"),
    (TTab::Branches, "Branches and tags", "Branches, tags, rebase, revert"),
    (TTab::Merge, "Merge and conflicts", "Merge and resolve conflicts"),
    (TTab::History, "Rewrite history", "Reorder, rename, join or drop recent commits"),
    (TTab::GitHub, "Issues and pull requests", "Issues, pull requests, reviews, sign in"),
    (TTab::Setup, "Project setup", "Editor, .gitignore, licence, steamcmd"),
];

#[derive(Clone, Copy, PartialEq, Default)]
pub enum TTab {
    #[default]
    Files,
    Branches,
    Merge,
    History,
    GitHub,
    Setup,
}

/// What the Git Tracker shows, read in the background: every read runs the git program.
#[derive(Default)]
struct Snapshot {
    files: Vec<vcs::FileState>,
    stashes: Vec<String>,
    branches: Vec<(String, bool)>,
    tags: Vec<String>,
    merging: bool,
    submodules: Vec<(String, bool)>,
}

impl Snapshot {
    fn read(p: &Path) -> Self {
        Self {
            files: vcs::file_states(p),
            stashes: vcs::stash_list(p),
            branches: vcs::branches(p),
            tags: vcs::tags(p),
            merging: vcs::in_merge(p),
            submodules: history::submodules(p),
        }
    }
}

#[derive(Default)]
pub struct GitTools {
    pub open: bool,
    tab: TTab,
    files: Vec<vcs::FileState>,
    loaded_for: String,
    loaded_at: Option<Instant>,
    snap: Snapshot,
    reading: Option<mpsc::Receiver<Snapshot>>,
    diff: Option<(String, bool, String)>,
    split_view: bool,
    steps: Vec<history::Step>,
    steps_for: String,
    msg: String,
    amend: bool,
    stash_msg: String,
    tag_name: String,
    tag_msg: String,
    branch_new: String,
    rename_to: String,
    rename_from: String,
    merge_with: String,
    out: String,
    conflict: Option<(String, String)>,
    issue_title: String,
    issue_body: String,
    pr_head: String,
    pr_base: String,
    num: String,
    /// The commit hash on the Branches page; kept apart from `num` (the GitHub page's issue number).
    hash: String,
    comment: String,
    verdict: usize,
    net_rx: Option<mpsc::Receiver<anyhow::Result<String>>>,
    device: Option<(remote::Device, std::time::Instant)>,
    dev_rx: Option<mpsc::Receiver<anyhow::Result<remote::Poll>>>,
    dev_state: String,
    ignore_pick: usize,
    license_pick: usize,
    owner: String,
    sure: Option<Sure>,
}

#[derive(Clone)]
pub enum Sure {
    Discard(String),
    DropStash(usize, String),
    DeleteBranch(String),
    DeleteTag(String),
    Side(String, &'static str),
    AbortMerge,
    Rewrite,
}

fn action_name(a: history::Action) -> &'static str {
    match a {
        history::Action::Keep => "Keep",
        history::Action::Rename => "Rename",
        history::Action::Join => "Join up",
        history::Action::Drop => "Drop",
    }
}

fn split_rows(ui: &mut egui::Ui, patch: &str) {
    let half = (ui.available_width() - 12.0) / 2.0;
    for (old, new) in history::side_by_side(patch).into_iter().take(1500) {
        let changed = old != new;
        ui.horizontal(|ui| {
            for (text, colour) in [(old, crate::theme::DANGER), (new, crate::theme::SUCCESS)] {
                let colour = if changed { colour } else { crate::theme::TEXT_MUTED };
                ui.allocate_ui_with_layout(egui::vec2(half, 14.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_width(half);
                    let line = RichText::new(text.unwrap_or_default()).monospace().size(crate::theme::text::SMALL).color(colour);
                    ui.add(egui::Label::new(line).truncate());
                });
            }
        });
    }
}

fn badge(c: Option<char>) -> RichText {
    match c {
        Some(x) => RichText::new(x.to_string()).monospace().color(match x {
            'A' => crate::theme::SUCCESS,
            'D' => crate::theme::DANGER,
            _ => crate::theme::WARNING,
        }),
        None => RichText::new(" ").monospace(),
    }
}

impl GitTools {
    pub fn open_at(&mut self, tab: TTab) {
        self.open = true;
        self.tab = tab;
    }
    fn reload(&mut self, p: &Path) {
        self.loaded_for = p.to_string_lossy().into_owned();
        self.loaded_at = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.reading = Some(rx);
        let p = p.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(Snapshot::read(&p));
        });
    }
    fn take_snapshot(&mut self) {
        if let Some(snap) = self.reading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.files = snap.files.clone();
            self.snap = snap;
            self.reading = None;
        }
    }
    fn run<E: std::fmt::Display>(&mut self, p: &Path, r: Result<String, E>) {
        self.out = match r {
            Ok(m) => m,
            Err(e) => format!("▲ {e:#}"),
        };
        self.reload(p);
    }
    fn bg<E: std::fmt::Display>(&mut self, ctx: &egui::Context, f: impl FnOnce() -> Result<String, E> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.net_rx = Some(rx);
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f().map_err(|e| anyhow::anyhow!("{e:#}")));
            c.request_repaint();
        });
    }

    fn confirm(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(sure) = self.sure.clone() else { return };
        let (title, warning, button) = match &sure {
            Sure::Discard(f) => {
                ("Discard changes?".to_string(), format!("Your edits to {f} are thrown away. New files are deleted."), "Discard")
            }
            Sure::DropStash(_, s) => ("Delete this stash?".to_string(), format!("The changes saved in “{s}” are lost."), "Delete stash"),
            Sure::DeleteBranch(b) => {
                (format!("Delete branch {b}?"), "Commits that are only on this branch can be lost.".to_string(), "Delete branch")
            }
            Sure::DeleteTag(t) => (format!("Delete tag {t}?"), "The commit stays; only the tag goes.".to_string(), "Delete tag"),
            Sure::Side(f, side) => (
                format!("Keep {} version of {f}?", if *side == "ours" { "your" } else { "their" }),
                "The other side's changes to this file are thrown away.".to_string(),
                "Keep this version",
            ),
            Sure::AbortMerge => {
                ("Stop the merge?".to_string(), "Anything you fixed during this merge is lost.".to_string(), "Stop the merge")
            }
            Sure::Rewrite => (
                "Rewrite history?".to_string(),
                "Dropped and joined commits are changed for good. Only do this to commits you have not pushed.".to_string(),
                "Rewrite",
            ),
        };
        let (mut go, mut close) = (false, false);
        let window = window::Modal::new(egui::Id::unique("gt_confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(title);
            ui.label(warning);
            ui.label(RichText::new("This cannot be undone.").color(theme::TEXT_SECONDARY));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, RichText::new(button).color(theme::DANGER)).clicked() {
                    go = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    close = true;
                }
            });
        });
        if go {
            let r = match &sure {
                Sure::Discard(f) => {
                    self.diff = None;
                    vcs::discard(path, f).map(|_| format!("Discarded {f}"))
                }
                Sure::DropStash(i, _) => vcs::stash_drop(path, *i).map(|_| "Dropped".into()),
                Sure::DeleteBranch(b) => vcs::branch_delete(path, b).map(|_| format!("Deleted {b}")),
                Sure::DeleteTag(t) => vcs::tag_delete(path, t).map(|_| "Deleted".into()),
                Sure::Side(f, side) => vcs::resolve(path, f, side).map(|_| format!("Resolved {f}")),
                Sure::AbortMerge => vcs::merge_abort(path).map(|_| "Merge stopped".into()),
                Sure::Rewrite => {
                    let r = history::rewrite(path, &self.steps);
                    if r.is_ok() {
                        self.steps_for.clear();
                    }
                    r
                }
            };
            self.run(path, r);
        }
        if go || close || window.should_close() {
            self.sure = None;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, path: &Path, branch: &str, slug: Option<&str>, cfg: &mut net::Cfg) -> bool {
        if !self.open {
            return false;
        }
        let mut cfg_changed = false;
        let mut open = true;
        let key = path.to_string_lossy().into_owned();
        self.take_snapshot();
        if self.reading.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.loaded_for == key && self.reading.is_none() && self.loaded_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(3)) {
            self.reload(path);
        }
        if self.open {
            ctx.request_repaint_after(Duration::from_secs(3));
        }
        if self.loaded_for != key {
            self.reload(path);
            self.out.clear();
            self.diff = None;
        }
        if let Some(rx) = &self.net_rx {
            if let Ok(r) = rx.try_recv() {
                self.out = match r {
                    Ok(m) => m,
                    Err(e) => format!("▲ {e}"),
                };
                self.net_rx = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if let Some(rx) = &self.dev_rx {
            if let Ok(r) = rx.try_recv() {
                self.dev_rx = None;
                match r {
                    Ok(remote::Poll::Token(t)) => {
                        cfg.token = t.clone();
                        if let Ok(l) = net::login(&t) {
                            cfg.login = l;
                        }
                        net::save(cfg);
                        cfg_changed = true;
                        self.device = None;
                        self.dev_state = "Signed in".into();
                    }
                    Ok(remote::Poll::Wait(s)) => {
                        if let Some(d) = &mut self.device {
                            d.0.interval = s;
                        }
                    }
                    Ok(remote::Poll::Failed(m)) => {
                        self.dev_state = m;
                        self.device = None;
                    }
                    Err(e) => {
                        self.dev_state = format!("{e:#}");
                    }
                }
            }
        }
        if let Some((d, t)) = &self.device {
            if self.dev_rx.is_none() && t.elapsed().as_secs() >= d.interval {
                let (cl, dev) = (
                    cfg.oauth_client.clone(),
                    remote::Device {
                        device_code: d.device_code.clone(),
                        user_code: String::new(),
                        url: String::new(),
                        interval: d.interval,
                        expires: d.expires,
                    },
                );
                let (tx, rx) = mpsc::channel();
                self.dev_rx = Some(rx);
                let c = ctx.clone();
                if let Some(dd) = &mut self.device {
                    dd.1 = std::time::Instant::now();
                }
                std::thread::spawn(move || {
                    let _ = tx.send(remote::device_poll(&cl, &dev));
                    c.request_repaint();
                });
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if crate::theme::esc(ctx) {
            open = false;
        }
        window::Window::new("Git commands").open(&mut open).default_size([WINDOW_W, 520.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                theme::segmented(ui, &mut self.tab, &PAGES);
                ui.label(RichText::new(format!("on {branch}")).color(theme::TEXT_MUTED));
            });
            ui.add_space(6.0);
            match self.tab {
                TTab::Files => {
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Stage all").clicked() {
                            let r = vcs::stage_all(path).map(|_| "Staged everything".into());
                            self.run(path, r);
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("gt_files").max_height(170.0).show(ui, |ui| {
                        let files = self.files.clone();
                        for f in files {
                            ui.horizontal(|ui| {
                                let mut st = f.staged.is_some();
                                if crate::forge_ui::toggle(ui, &mut st, "", "Staged: goes in the next commit") {
                                    let r = if st { vcs::stage(path, &f.path) } else { vcs::unstage(path, &f.path) }.map(|_| String::new());
                                    self.run(path, r);
                                }
                                ui.label(badge(f.staged));
                                ui.label(badge(f.unstaged));
                                if f.conflicted {
                                    ui.label(RichText::new("conflict").color(crate::theme::DANGER).size(crate::theme::text::SMALL));
                                }
                                if crate::theme::kit::selectable_label(ui, self.diff.as_ref().is_some_and(|d| d.0 == f.path), &f.path)
                                    .clicked()
                                {
                                    let staged = f.staged.is_some() && f.unstaged.is_none();
                                    let d = vcs::diff(path, &f.path, staged).unwrap_or_else(|e| format!("{e:#}"));
                                    self.diff = Some((f.path.clone(), staged, d));
                                }
                                if crate::theme::small(ui, crate::theme::danger("Discard"))
                                    .on_hover_text("Throw away your edits to this file")
                                    .clicked()
                                {
                                    self.sure = Some(Sure::Discard(f.path.clone()));
                                }
                            });
                        }
                    });
                    if let Some((f, staged, d)) = &self.diff {
                        ui.label(
                            RichText::new(format!("{f} ({})", if *staged { "staged" } else { "unstaged" }))
                                .color(theme::TEXT_SECONDARY)
                                .size(crate::theme::text::BODY),
                        );
                        crate::forge_ui::toggle(ui, &mut self.split_view, "Side by side", "Old text on the left, new on the right");
                        egui::ScrollArea::vertical().id_salt("gt_diff").max_height(170.0).show(ui, |ui| {
                            if self.split_view {
                                split_rows(ui, d);
                                return;
                            }
                            for l in d.lines() {
                                let c = if l.starts_with('+') {
                                    crate::theme::SUCCESS
                                } else if l.starts_with('-') {
                                    crate::theme::DANGER
                                } else {
                                    theme::TEXT_MUTED
                                };
                                ui.label(RichText::new(l).monospace().size(crate::theme::text::SMALL).color(c));
                            }
                        });
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.stash_msg).hint_text("Stash note").desired_width(180.0));
                        if crate::theme::btn(ui, "Stash changes").clicked() {
                            let r = vcs::stash_save(path, &self.stash_msg).map(|_| "Stashed".into());
                            self.run(path, r);
                        }
                    });
                    for s in self.snap.stashes.clone() {
                        let idx: usize = s.split(':').next().and_then(|n| n.parse().ok()).unwrap_or(0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&s).size(crate::theme::text::BODY));
                            if crate::theme::small(ui, "Pop").clicked() {
                                let r = vcs::stash_pop(path, idx).map(|_| "Applied the stash".into());
                                self.run(path, r);
                            }
                            if crate::theme::small(ui, "Drop").clicked() {
                                self.sure = Some(Sure::DropStash(idx, s.clone()));
                            }
                        });
                    }
                }
                TTab::Branches => {
                    for (b, cur) in self.snap.branches.clone() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if cur { format!("● {b}") } else { format!("  {b}") }).color(if cur {
                                theme::ACCENT
                            } else {
                                theme::TEXT
                            }));
                            if !cur {
                                if crate::theme::small(ui, "Switch").clicked() {
                                    let r = net::checkout(path, &b).map(|_| format!("On {b}"));
                                    self.run(path, r);
                                }
                                if crate::theme::small(ui, crate::theme::danger("Delete")).clicked() {
                                    self.sure = Some(Sure::DeleteBranch(b.clone()));
                                }
                                if crate::theme::small(ui, "Rebase current onto it").clicked() {
                                    let r = vcs::rebase(path, &b);
                                    self.run(path, r);
                                }
                            }
                            if crate::theme::small(ui, "Rename").clicked() {
                                self.rename_from = b.clone();
                                self.rename_to = b.clone();
                            }
                        });
                    }
                    if !self.rename_from.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(format!("Rename {} to", self.rename_from));
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.rename_to).desired_width(140.0));
                            if crate::theme::btn(ui, "Rename").clicked() {
                                let r = vcs::branch_rename(path, &self.rename_from, self.rename_to.trim()).map(|_| "Renamed".into());
                                self.rename_from.clear();
                                self.run(path, r);
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.branch_new).hint_text("new-branch").desired_width(160.0));
                        if crate::theme::btn(ui, "New branch").clicked() {
                            let r = net::new_branch(path, self.branch_new.trim()).map(|_| format!("On {}", self.branch_new.trim()));
                            self.run(path, r);
                        }
                    });
                    ui.separator();
                    theme::section(ui, "Tags");
                    for t in self.snap.tags.clone() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&t).monospace());
                            if crate::theme::small(ui, crate::theme::danger("Delete")).clicked() {
                                self.sure = Some(Sure::DeleteTag(t.clone()));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.tag_name).hint_text("v1.0").desired_width(100.0));
                        ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut self.tag_msg).hint_text("note (optional)").desired_width(200.0),
                        );
                        if crate::theme::btn(ui, "Tag the last commit").clicked() {
                            let r = vcs::tag_create(path, self.tag_name.trim(), &self.tag_msg)
                                .map(|_| format!("Tagged {}", self.tag_name.trim()));
                            self.run(path, r);
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.hash).hint_text("commit hash").desired_width(160.0));
                        if crate::theme::btn(ui, "Revert that commit").clicked() {
                            let r = vcs::revert_commit(path, self.hash.trim()).map(|new| format!("Reverted in {new}"));
                            self.run(path, r);
                        }
                        if crate::theme::btn_icon(ui, "duplicate", crate::theme::INFO, "Copy it here")
                            .on_hover_text("Cherry-pick: adds that commit from another branch to this one")
                            .clicked()
                        {
                            let r = vcs::cherry_pick(path, self.hash.trim()).map(|new| format!("Copied as {new}"));
                            self.run(path, r);
                        }
                    });
                }
                TTab::Merge => {
                    if self.snap.merging {
                        ui.label(RichText::new("A merge is in progress").color(theme::ACCENT));
                    }
                    ui.horizontal(|ui| {
                        crate::theme::kit::ComboBox::from_id_salt("gt_merge")
                            .selected_text(if self.merge_with.is_empty() { "choose branch".into() } else { self.merge_with.clone() })
                            .show_ui(ui, |ui| {
                                for (b, cur) in self.snap.branches.clone() {
                                    if !cur {
                                        crate::theme::kit::selectable_value(ui, &mut self.merge_with, b.clone(), b);
                                    }
                                }
                            });
                        if crate::theme::btn_any(ui, format!("Merge into {branch}")).clicked() && !self.merge_with.is_empty() {
                            let r = vcs::merge(path, &self.merge_with).map(|m| match m {
                                vcs::Merged::UpToDate => "Already up to date".to_string(),
                                vcs::Merged::FastForward => "Fast-forwarded".into(),
                                vcs::Merged::Merged(h) => format!("Merged ({h})"),
                                vcs::Merged::Conflicts(c) => format!("Conflicts in {}: resolve below", c.join(", ")),
                            });
                            self.run(path, r);
                        }
                        if self.snap.merging && crate::theme::btn(ui, "Abort merge").clicked() {
                            self.sure = Some(Sure::AbortMerge);
                        }
                    });
                    let conflicted: Vec<String> = self.files.iter().filter(|f| f.conflicted).map(|f| f.path.clone()).collect();
                    for f in conflicted {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&f).color(crate::theme::DANGER));
                            if crate::theme::small(ui, "Keep mine").clicked() {
                                self.sure = Some(Sure::Side(f.clone(), "ours"));
                            }
                            if crate::theme::small(ui, "Take theirs").clicked() {
                                self.sure = Some(Sure::Side(f.clone(), "theirs"));
                            }
                            if crate::theme::small(ui, "Edit by hand").clicked() {
                                self.conflict = Some((f.clone(), vcs::conflict_text(path, &f)));
                            }
                        });
                    }
                    let mut done = false;
                    if let Some((f, t)) = &mut self.conflict {
                        ui.label(
                            RichText::new(format!("{f}: remove the <<<<<<< ======= >>>>>>> lines you do not want"))
                                .size(crate::theme::text::BODY)
                                .color(theme::TEXT_SECONDARY),
                        );
                        egui::ScrollArea::vertical().id_salt("gt_conf").max_height(200.0).show(ui, |ui| {
                            ui.add(crate::theme::kit::TextEdit::multiline(t).code_editor().desired_width(f32::INFINITY).desired_rows(10));
                        });
                        if crate::theme::btn(ui, "Save and mark resolved").clicked() {
                            let r = crate::util::files::save_file(path.join(&*f), t.as_bytes())
                                .map_err(|e| anyhow::anyhow!("{f} could not be saved, so it is still marked as a conflict: {e}"))
                                .and_then(|_| {
                                    vcs::mark_resolved(path, f).map(|_| format!("Resolved {f}")).map_err(|e| anyhow::anyhow!("{e:#}"))
                                });
                            self.out = match r {
                                Ok(m) => {
                                    done = true;
                                    m
                                }
                                Err(e) => format!("▲ {e}"),
                            };
                        }
                    }
                    if done {
                        self.conflict = None;
                        self.reload(path);
                    }
                    if self.snap.merging {
                        ui.horizontal(|ui| {
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.msg).hint_text("Merge message").desired_width(260.0));
                            if crate::theme::btn(ui, "Finish the merge").clicked() {
                                let m = if self.msg.trim().is_empty() { "Merge".to_string() } else { self.msg.clone() };
                                let r = vcs::finish_merge(path, &m).map(|h| format!("Merge committed ({h})"));
                                self.run(path, r);
                            }
                        });
                    }
                }
                TTab::History => {
                    let key = path.to_string_lossy().into_owned();
                    if self.steps_for != key {
                        self.steps = history::editable(path, 15);
                        self.steps_for = key;
                    }
                    ui.label(
                        RichText::new("Oldest first. Only rewrite commits you have not pushed.")
                            .color(theme::TEXT_SECONDARY)
                            .size(crate::theme::text::BODY),
                    );
                    let count = self.steps.len();
                    let mut moved: Option<(usize, usize)> = None;
                    egui::ScrollArea::vertical().id_salt("gt_history").max_height(300.0).show(ui, |ui| {
                        for (i, step) in self.steps.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                crate::theme::kit::ComboBox::from_id_salt(("gt_step", i))
                                    .width(80.0)
                                    .selected_text(action_name(step.action))
                                    .show_ui(ui, |ui| {
                                        use history::Action;
                                        for a in [Action::Keep, Action::Rename, Action::Join, Action::Drop] {
                                            crate::theme::kit::selectable_value(ui, &mut step.action, a, action_name(a));
                                        }
                                    });
                                if crate::theme::icon_btn_if(ui, i > 0, "up", "Move earlier: it is not the oldest yet").clicked() {
                                    moved = Some((i, i - 1));
                                }
                                if crate::theme::icon_btn_if(ui, i + 1 < count, "down", "Move later: it is not the newest yet").clicked() {
                                    moved = Some((i, i + 1));
                                }
                                ui.label(RichText::new(&step.id[..7]).monospace().size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                                if step.action == history::Action::Rename {
                                    ui.add(crate::theme::kit::TextEdit::singleline(&mut step.message).desired_width(f32::INFINITY));
                                } else {
                                    ui.add(egui::Label::new(step.message.lines().next().unwrap_or("")).truncate());
                                }
                            });
                        }
                    });
                    if let Some((a, b)) = moved {
                        self.steps.swap(a, b);
                    }
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Rewrite history").clicked() {
                            self.sure = Some(Sure::Rewrite);
                        }
                        if crate::theme::btn(ui, "Reload list").clicked() {
                            self.steps_for.clear();
                        }
                    });
                }
                TTab::GitHub => {
                    let tok = cfg.token.clone();
                    ui.label(
                        RichText::new(if cfg.login.is_empty() {
                            "Not signed in".to_string()
                        } else {
                            format!("Signed in as {}", cfg.login)
                        })
                        .color(theme::TEXT_SECONDARY),
                    );
                    ui.horizontal(|ui| {
                        ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut cfg.oauth_client)
                                .hint_text("OAuth app client id")
                                .desired_width(220.0),
                        );
                        if crate::theme::btn(ui, "Sign in with GitHub").on_hover_text("Device login: no token to copy").clicked() {
                            net::save(cfg);
                            match remote::device_start(&cfg.oauth_client) {
                                Ok(d) => {
                                    self.dev_state = format!("Open {} and type {}", d.url, d.user_code);
                                    self.device = Some((d, std::time::Instant::now()));
                                }
                                Err(e) => self.dev_state = format!("{e:#}"),
                            }
                        }
                    });
                    if !self.dev_state.is_empty() {
                        ui.label(RichText::new(&self.dev_state).size(crate::theme::text::BODY).color(theme::TEXT));
                    }
                    ui.separator();
                    let Some(slug) = slug.map(String::from) else {
                        ui.label("This project has no GitHub remote yet: use Publish first.");
                        return;
                    };
                    ui.label(RichText::new(&slug).monospace().color(theme::TEXT_MUTED));
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut self.issue_title).hint_text("Title").desired_width(f32::INFINITY));
                    ui.add(
                        crate::theme::kit::TextEdit::multiline(&mut self.issue_body)
                            .hint_text("Details")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "New issue").clicked() {
                            let (s, t, b, k) = (slug.clone(), self.issue_title.clone(), self.issue_body.clone(), tok.clone());
                            self.bg(ctx, move || remote::create_issue(&k, &s, &t, &b, &[]).map(|u| format!("Created {u}")));
                        }
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.pr_head).hint_text(branch).desired_width(100.0));
                        ui.label("→");
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.pr_base).hint_text("main").desired_width(100.0));
                        if crate::theme::btn(ui, "Open pull request").clicked() {
                            let head = if self.pr_head.is_empty() { branch.to_string() } else { self.pr_head.clone() };
                            let base = if self.pr_base.is_empty() { "main".to_string() } else { self.pr_base.clone() };
                            let (s, t, b, k) = (slug.clone(), self.issue_title.clone(), self.issue_body.clone(), tok.clone());
                            self.bg(ctx, move || remote::create_pr(&k, &s, &t, &b, &head, &base).map(|u| format!("Opened {u}")));
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.num).hint_text("#").desired_width(50.0));
                        ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut self.comment)
                                .hint_text("Comment or review text")
                                .desired_width(280.0),
                        );
                        crate::theme::kit::ComboBox::from_id_salt("gt_verdict")
                            .selected_text(["Comment", "Approve", "Request changes"][self.verdict])
                            .show_ui(ui, |ui| {
                                for (i, n) in ["Comment", "Approve", "Request changes"].iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut self.verdict, i, *n);
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        let n: u64 = self.num.trim().trim_start_matches('#').parse().unwrap_or(0);
                        if crate::theme::btn(ui, "Comment").clicked() {
                            let (s, c, k) = (slug.clone(), self.comment.clone(), tok.clone());
                            self.bg(ctx, move || remote::comment(&k, &s, n, &c).map(|u| format!("Commented {u}")));
                        }
                        if crate::theme::btn(ui, "Submit review").clicked() {
                            let (s, c, k, v) =
                                (slug.clone(), self.comment.clone(), tok.clone(), ["comment", "approve", "changes"][self.verdict]);
                            self.bg(ctx, move || remote::review(&k, &s, n, v, &c).map(|u| format!("Reviewed {u}")));
                        }
                        if crate::theme::btn(ui, "Close issue or pull request").clicked() {
                            let (s, k) = (slug.clone(), tok.clone());
                            self.bg(ctx, move || remote::close_issue(&k, &s, n).map(|_| "Closed".into()));
                        }
                    });
                }
                TTab::Setup => {
                    let modules = self.snap.submodules.clone();
                    if !modules.is_empty() {
                        for (name, present) in &modules {
                            let state = if *present { "fetched" } else { "not fetched yet" };
                            ui.label(RichText::new(format!("Submodule {name}: {state}")).size(crate::theme::text::BODY));
                        }
                        if crate::theme::btn(ui, "Fetch submodules").clicked() {
                            let p = path.to_path_buf();
                            self.bg(ctx, move || history::update_submodules(&p));
                        }
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        crate::theme::kit::ComboBox::from_id_salt("gt_ign").selected_text(vcs::GITIGNORES[self.ignore_pick].0).show_ui(
                            ui,
                            |ui| {
                                for (i, g) in vcs::GITIGNORES.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut self.ignore_pick, i, g.0);
                                }
                            },
                        );
                        if crate::theme::btn(ui, "Add .gitignore lines").clicked() {
                            let r = vcs::add_ignore_and_license(path, Some(vcs::GITIGNORES[self.ignore_pick].0), None, "")
                                .map(|_| "Updated .gitignore".into());
                            self.run(path, r);
                        }
                    });
                    ui.horizontal(|ui| {
                        crate::theme::kit::ComboBox::from_id_salt("gt_lic").selected_text(vcs::LICENSES[self.license_pick].0).show_ui(
                            ui,
                            |ui| {
                                for (i, g) in vcs::LICENSES.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut self.license_pick, i, g.0);
                                }
                            },
                        );
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.owner).hint_text("Your name").desired_width(140.0));
                        if crate::theme::btn(ui, "Write LICENSE").clicked() {
                            let r = vcs::add_ignore_and_license(path, None, Some(vcs::LICENSES[self.license_pick].0), self.owner.trim())
                                .map(|_| "Wrote LICENSE".into());
                            self.run(path, r);
                        }
                    });
                    let key = path.to_string_lossy().into_owned();
                    let mut pc = cfg.projects.get(&key).cloned().unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label("Open this project with");
                        if ui
                            .add(
                                crate::theme::kit::TextEdit::singleline(&mut pc.editor)
                                    .hint_text("code  /  godot --editor --path  /  …")
                                    .desired_width(260.0),
                            )
                            .changed()
                        {
                            cfg.projects.insert(key.clone(), pc.clone());
                            net::save(cfg);
                            cfg_changed = true;
                        }
                        if crate::theme::btn(ui, "Open now").clicked() {
                            self.out =
                                remote::open_with(&pc.editor, path).map(|_| "Started".to_string()).unwrap_or_else(|e| format!("▲ {e}"));
                        }
                    });
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Download steamcmd").on_hover_text("From Valve's own download").clicked() {
                            self.bg(ctx, || remote::steamcmd(&|_| {}).map(|p| format!("steamcmd ready at {}", p.display())));
                        }
                        ui.label(
                            RichText::new("SSH remotes use your ssh-agent or ~/.ssh keys")
                                .color(theme::TEXT_MUTED)
                                .size(crate::theme::text::BODY),
                        );
                    });
                }
            }
            if matches!(self.tab, TTab::Files) || !self.out.is_empty() {
                window::footer_block(ui, |ui| {
                    if matches!(self.tab, TTab::Files) {
                        // A long message scrolls: the block must not cover the files.
                        egui::ScrollArea::vertical().id_salt("gt_message").max_height(4.0 * theme::ROW_H).show(ui, |ui| {
                            ui.add(
                                crate::theme::kit::TextEdit::multiline(&mut self.msg)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Commit message"),
                            );
                        });
                        ui.horizontal(|ui| {
                            crate::forge_ui::toggle(ui, &mut self.amend, "Amend the last commit", "");
                            if self.amend && self.msg.is_empty() {
                                self.msg = vcs::amend_message(path);
                            }
                            if theme::primary_button(ui, "", "Commit staged", "Commit only the staged files").clicked() {
                                let r = vcs::commit_staged(path, &self.msg, self.amend).map(|h| format!("Committed {h}"));
                                if r.is_ok() {
                                    self.msg.clear();
                                    self.amend = false;
                                }
                                self.run(path, r);
                            }
                        });
                    }
                    if !self.out.is_empty() {
                        ui.label(RichText::new(&self.out).size(crate::theme::text::BODY).color(if self.out.starts_with('▲') {
                            crate::theme::DANGER
                        } else {
                            theme::TEXT
                        }));
                    }
                });
            }
        });
        self.confirm(ctx, path);
        if !open {
            self.open = false;
        }
        cfg_changed
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/tools/tests.rs"]
mod tests;
