//! The Git commands dialog: what is needed rarely and has no place in a panel. Every other command stands once, in the
//! Changes, Branches or History panel.
use super::commit::{BUSY, Commit};
use super::{folder::Project, history, vcs};
use crate::platform::{accounts, github, open_target, steamcmd};
use crate::theme;
use crate::ui::background::{self, Pending};
use crate::ui::dialog::{self, Answer, Buttons, Dialog};
use eframe::egui::{self, RichText};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

/// Wide enough for the page names and the branch in one row.
const DIALOG_W: f32 = 760.0;
/// The tallest page, the issues, without scrolling.
const DIALOG_H: f32 = 420.0;
/// The commits of the Rewrite history page scroll in this much, so its buttons stay in view.
const LIST_H: f32 = 240.0;
/// How many commits that page lists.
const EDITABLE: usize = 15;

/// Each page with its icon, its name and what it holds: the rows of the module's menu too.
pub const PAGES: [(Page, &str, &str, &str); 4] = [
    (Page::History, "edit", "Rewrite history", "Reorder, rename, join or drop recent commits"),
    (Page::ByHash, "commit", "Commit by its hash", "Copy one commit here, or undo it, by its hash (git cherry-pick, git revert)"),
    (Page::GitHub, "note", "Issues and pull requests", "Write, answer, review and close them on GitHub"),
    (Page::Setup, "gear", "Project setup", "Editor, .gitignore, licence, steamcmd"),
];

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Page {
    #[default]
    History,
    ByHash,
    GitHub,
    Setup,
}

/// What the pages say about the project, read in the background.
#[derive(Default)]
struct Facts {
    submodules: Vec<(String, bool)>,
    /// The branch a pull request goes to when none is typed.
    main_branch: String,
    steps: Vec<history::Step>,
}

impl Facts {
    fn read(p: &Path) -> Facts {
        Facts { submodules: history::submodules(p), main_branch: main_branch(p), steps: history::editable(p, EDITABLE) }
    }
}

#[derive(Default)]
pub struct GitTools {
    pub open: bool,
    page: Page,
    /// Something was written to GitHub, so what it lists is read again.
    pub posted: bool,
    /// The project all of this is about: another one starts with empty fields.
    project: PathBuf,
    /// `facts` are still right.
    read: bool,
    facts: Facts,
    facts_rx: Option<Pending<Facts>>,
    /// How the last command ended: what it did, or what went wrong.
    out: Option<Result<String, String>>,
    /// Something changed that the panels show.
    changed: bool,
    /// The last commit when `facts.steps` was read. The list is about the commits up to it.
    steps_of: Option<String>,
    /// The question before the history is rewritten is open.
    sure: bool,
    /// The question before a LICENSE file is replaced is open.
    replace_license: bool,
    hash: String,
    issue_title: String,
    issue_body: String,
    pr_head: String,
    pr_base: String,
    num: String,
    comment: String,
    verdict: usize,
    net_rx: Option<mpsc::Receiver<anyhow::Result<String>>>,
    /// Empties the fields that were sent, once they have arrived.
    sent: Option<fn(&mut GitTools)>,
    ignore_pick: usize,
    license_pick: usize,
    owner: String,
}

fn action_name(a: history::Action) -> &'static str {
    match a {
        history::Action::Keep => "Keep",
        history::Action::Rename => "Rename",
        history::Action::Join => "Join up",
        history::Action::Drop => "Drop",
    }
}

fn empty_title(tools: &mut GitTools) {
    tools.issue_title.clear();
    tools.issue_body.clear();
}

fn empty_comment(tools: &mut GitTools) {
    tools.comment.clear();
}

/// The branch the server calls its main one, or else the likeliest here.
fn main_branch(path: &Path) -> String {
    let named = crate::platform::git::line(path, &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"]);
    if let Some(name) = named.as_deref().and_then(|n| n.strip_prefix("origin/")) {
        return name.to_string();
    }
    let here = vcs::branches(path);
    ["main", "master"].into_iter().find(|n| here.iter().any(|b| b.0 == *n)).unwrap_or("main").to_string()
}

impl GitTools {
    pub fn open_at(&mut self, page: Page) {
        self.open = true;
        self.page = page;
        self.out = None;
        // Read again: the project may have changed while it was closed.
        self.read = false;
        self.facts.steps.clear();
    }
    fn run<E: std::fmt::Display>(&mut self, r: Result<String, E>) {
        self.out = Some(r.map_err(|e| format!("{e:#}")));
        self.changed = true;
    }
    fn bg<E: std::fmt::Display>(&mut self, ctx: &egui::Context, f: impl FnOnce() -> Result<String, E> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.net_rx = Some(rx);
        self.sent = None;
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f().map_err(|e| anyhow::anyhow!("{e:#}")));
            c.request_repaint();
        });
    }

    /// Writes to GitHub in the background; `sent` empties the fields it took.
    fn post(&mut self, ctx: &egui::Context, sent: fn(&mut GitTools), f: impl FnOnce() -> anyhow::Result<String> + Send + 'static) {
        self.bg(ctx, f);
        self.sent = Some(sent);
    }

    fn write_license(&mut self, path: &Path) {
        let done = vcs::add_ignore_and_license(path, None, Some(vcs::LICENSES[self.license_pick].0), self.owner.trim());
        self.run(done.map(|_| "Wrote LICENSE".to_string()));
    }

    fn confirm_license(&mut self, ctx: &egui::Context, path: &Path) {
        if !self.replace_license {
            return;
        }
        let answer =
            dialog::confirm(ctx, "Replace LICENSE?", "The project already has a LICENSE file. Its text is lost.", "Replace LICENSE");
        if answer == Answer::Main {
            self.write_license(path);
        }
        self.replace_license = answer.waiting();
    }

    fn confirm(&mut self, ctx: &egui::Context, form: &mut Commit) {
        if !self.sure {
            return;
        }
        let warning =
            "Dropped and joined commits are changed for good. Only do this to commits you have not pushed.\nThis cannot be undone.";
        let answer = dialog::confirm(ctx, "Rewrite history?", warning, "Rewrite");
        if answer == Answer::Main {
            let steps = self.facts.steps.clone();
            form.run("Rewriting history", move |p| history::rewrite(p, &steps));
        }
        self.sure = answer.waiting();
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.net_rx {
            if let Ok(r) = rx.try_recv() {
                if let Some(empty) = self.sent.take().filter(|_| r.is_ok()) {
                    empty(self);
                    self.posted = true;
                }
                self.out = Some(r.map_err(|e| format!("{e:#}")));
                self.net_rx = None;
                // It may have fetched submodules.
                self.read = false;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
    }

    /// Keeps `facts` right. `head` is the last commit: with another one the steps start over.
    fn follow(&mut self, path: &Path, head: Option<&str>) {
        if let Some(Some(facts)) = background::done(&mut self.facts_rx) {
            // What was chosen for the steps stays.
            let steps = std::mem::take(&mut self.facts.steps);
            self.facts = facts;
            if !steps.is_empty() {
                self.facts.steps = steps;
            }
        }
        if self.steps_of.as_deref() != head {
            self.steps_of = head.map(String::from);
            self.facts.steps.clear();
            self.read = false;
        }
        if !self.read {
            self.read = true;
            let path = path.to_path_buf();
            // An answer that is on its way is older.
            self.facts_rx = Some(background::start(move || Facts::read(&path)));
        }
    }

    /// Draws the dialog. True when it changed something that the panels show.
    pub fn show(&mut self, ctx: &egui::Context, p: &Project, slug: Option<&str>, cfg: &mut accounts::Cfg, form: &mut Commit) -> bool {
        let (path, branch) = (p.path.as_path(), p.branch.as_str());
        if self.project != path {
            *self = GitTools { open: self.open, page: self.page, project: path.to_path_buf(), ..Default::default() };
        }
        self.poll(ctx);
        self.follow(path, form.head());
        let too_wide = p.too_wide();
        let off = too_wide.as_deref().or(form.busy().then_some(BUSY));
        let dialog = Dialog::new("Git commands").cancel("Close").width(DIALOG_W).height(DIALOG_H);
        let answer = dialog.show(ctx, |ui, buttons| {
            ui.horizontal(|ui| {
                let names = PAGES.map(|(page, _, name, tip)| (page, name, tip));
                if theme::segmented(ui, &mut self.page, &names) {
                    self.out = None;
                }
                ui.add(egui::Label::new(RichText::new(format!("on {branch}")).color(theme::TEXT_MUTED)).truncate());
            });
            match self.page {
                Page::History => self.history_page(ui, off),
                Page::ByHash => self.hash_page(ui, off, form),
                Page::GitHub => self.github_page(ui, branch, slug, cfg),
                Page::Setup => self.setup_page(ui, form.busy().then_some(BUSY), path, cfg),
            }
            self.say(ui, buttons, form.doing());
        });
        self.confirm(ctx, form);
        self.confirm_license(ctx, path);
        if !answer.waiting() {
            self.open = false;
        }
        std::mem::take(&mut self.changed)
    }

    /// The task that runs, or how the last one ended.
    fn say(&mut self, ui: &mut egui::Ui, buttons: &mut Buttons, doing: Option<&str>) {
        if let Some(task) = doing {
            self.out = None;
            ui.label(RichText::new(format!("{task}…")).color(theme::TEXT_MUTED));
        }
        match &self.out {
            Some(Ok(done)) => drop(ui.label(done)),
            Some(Err(why)) => buttons.error(why.clone()),
            None => {}
        }
    }

    fn history_page(&mut self, ui: &mut egui::Ui, off: Option<&str>) {
        ui.label(
            RichText::new("Oldest first. Only rewrite commits you have not pushed.")
                .color(theme::TEXT_SECONDARY)
                .size(crate::theme::text::BODY),
        );
        if self.facts.steps.is_empty() {
            let say = if self.facts_rx.is_some() { "Loading…" } else { "No commits that can be changed here" };
            ui.label(RichText::new(say).color(theme::TEXT_MUTED));
        }
        let count = self.facts.steps.len();
        let mut moved: Option<(usize, usize)> = None;
        egui::ScrollArea::vertical().id_salt("gt_history").max_height(LIST_H).show(ui, |ui| {
            for (i, step) in self.facts.steps.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::theme::kit::ComboBox::from_id_salt(("gt_step", i)).width(80.0).selected_text(action_name(step.action)).show_ui(
                        ui,
                        |ui| {
                            use history::Action;
                            for a in [Action::Keep, Action::Rename, Action::Join, Action::Drop] {
                                crate::theme::kit::selectable_value(ui, &mut step.action, a, action_name(a));
                            }
                        },
                    );
                    if crate::theme::icon_btn_if(ui, i > 0, "up", "Move earlier").on_disabled_hover_text("This is the oldest one").clicked()
                    {
                        moved = Some((i, i - 1));
                    }
                    if crate::theme::icon_btn_if(ui, i + 1 < count, "down", "Move later")
                        .on_disabled_hover_text("This is the newest one")
                        .clicked()
                    {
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
            self.facts.steps.swap(a, b);
        }
        ui.horizontal(|ui| {
            let why = off.or((count == 0).then_some("There is nothing to rewrite"));
            let rewrite = |ui: &mut egui::Ui| theme::btn(ui, "Rewrite history");
            if theme::enabled_group(ui, why.is_none(), why.unwrap_or_default(), rewrite).inner.clicked() {
                self.sure = true;
            }
            if crate::theme::btn(ui, "Reload list").clicked() {
                self.facts.steps.clear();
                self.read = false;
            }
        });
    }

    fn hash_page(&mut self, ui: &mut egui::Ui, off: Option<&str>, form: &mut Commit) {
        let say = "For a commit whose hash you know, also one that no branch has any more. The commits of your branches are in History.";
        ui.label(RichText::new(say).color(theme::TEXT_SECONDARY));
        ui.horizontal(|ui| {
            ui.add(theme::kit::TextEdit::singleline(&mut self.hash).hint_text("Commit hash").desired_width(160.0));
            let hash = self.hash.trim().to_string();
            let why = off.or(hash.is_empty().then_some("Type a commit hash first"));
            theme::enabled_group(ui, why.is_none(), why.unwrap_or_default(), |ui| {
                let tip = "Adds that commit from another branch to this one (git cherry-pick)";
                if theme::btn_icon(ui, "copy", "Copy it here").on_hover_text(tip).clicked() {
                    let hash = hash.clone();
                    form.run("Copying the commit", move |p| vcs::cherry_pick(p, &hash).map(|new| format!("Copied as {new}")));
                }
                let tip = "Makes a new commit that undoes it. History is kept (git revert)";
                if theme::btn_icon(ui, "undo", "Undo it").on_hover_text(tip).clicked() {
                    form.run("Reverting", move |p| vcs::revert_commit(p, &hash).map(|new| format!("Undone in {new}")));
                }
            });
        });
    }

    fn github_page(&mut self, ui: &mut egui::Ui, branch: &str, slug: Option<&str>, cfg: &accounts::Cfg) {
        if cfg.token.is_empty() {
            crate::github_login::sign_in_note(ui, "Sign in to write to GitHub.");
            return;
        }
        let tok = cfg.token.clone();
        ui.label(RichText::new(format!("Signed in as {}", cfg.login)).color(theme::TEXT_SECONDARY));
        ui.separator();
        let Some(slug) = slug.map(String::from) else {
            ui.label("This project is not on GitHub yet. Use Publish to GitHub first.");
            return;
        };
        ui.label(RichText::new(&slug).monospace().color(theme::TEXT_MUTED));
        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.issue_title).hint_text("Title").desired_width(f32::INFINITY));
        ui.add(
            crate::theme::kit::TextEdit::multiline(&mut self.issue_body).hint_text("Details").desired_rows(3).desired_width(f32::INFINITY),
        );
        let waiting = self.net_rx.is_some();
        const WAIT: &str = "Waiting for GitHub";
        ui.horizontal(|ui| {
            if theme::enabled_group(ui, !waiting, WAIT, |ui| theme::btn(ui, "New issue")).inner.clicked() {
                let (s, t, b, k) = (slug.clone(), self.issue_title.clone(), self.issue_body.clone(), tok.clone());
                self.post(ui.ctx(), empty_title, move || github::create_issue(&k, &s, &t, &b, &[]).map(|u| format!("Created {u}")));
            }
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.pr_head).hint_text(branch).desired_width(100.0));
            ui.label("→");
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.pr_base).hint_text(self.facts.main_branch.as_str()).desired_width(100.0),
            );
            if theme::enabled_group(ui, !waiting, WAIT, |ui| theme::btn(ui, "Open pull request")).inner.clicked() {
                let head = if self.pr_head.is_empty() { branch.to_string() } else { self.pr_head.clone() };
                let base = if self.pr_base.is_empty() { self.facts.main_branch.clone() } else { self.pr_base.clone() };
                let (s, t, b, k) = (slug.clone(), self.issue_title.clone(), self.issue_body.clone(), tok.clone());
                self.post(ui.ctx(), empty_title, move || github::create_pr(&k, &s, &t, &b, &head, &base).map(|u| format!("Opened {u}")));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.num).hint_text("#").desired_width(50.0));
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.comment).hint_text("Comment or review text").desired_width(280.0));
            crate::theme::kit::ComboBox::from_id_salt("gt_verdict")
                .selected_text(["Comment", "Approve", "Request changes"][self.verdict])
                .show_ui(ui, |ui| {
                    for (i, n) in ["Comment", "Approve", "Request changes"].iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, &mut self.verdict, i, *n);
                    }
                });
        });
        let number = self.num.trim().trim_start_matches('#').parse::<u64>().ok().filter(|n| *n > 0);
        let why = if waiting { WAIT } else { "Type the number of the issue or pull request first" };
        theme::enabled_group(ui, !waiting && number.is_some(), why, |ui| {
            ui.horizontal(|ui| {
                let n = number.unwrap_or_default();
                if crate::theme::btn(ui, "Comment").clicked() {
                    let (s, c, k) = (slug.clone(), self.comment.clone(), tok.clone());
                    self.post(ui.ctx(), empty_comment, move || github::comment(&k, &s, n, &c).map(|u| format!("Commented {u}")));
                }
                if crate::theme::btn(ui, "Submit review").clicked() {
                    let (s, c, k, v) = (slug.clone(), self.comment.clone(), tok.clone(), ["comment", "approve", "changes"][self.verdict]);
                    self.post(ui.ctx(), empty_comment, move || github::review(&k, &s, n, v, &c).map(|u| format!("Reviewed {u}")));
                }
                if crate::theme::btn(ui, "Close issue or pull request").clicked() {
                    let (s, k) = (slug.clone(), tok.clone());
                    self.post(ui.ctx(), |_| {}, move || github::close_issue(&k, &s, n).map(|_| "Closed".into()));
                }
            });
        });
    }

    fn setup_page(&mut self, ui: &mut egui::Ui, off: Option<&str>, path: &Path, cfg: &mut accounts::Cfg) {
        let when_free = |ui: &mut egui::Ui, name: &str| {
            theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), |ui| theme::btn(ui, name)).inner.clicked()
        };
        let modules = self.facts.submodules.clone();
        if !modules.is_empty() {
            for (name, present) in &modules {
                let state = if *present { "fetched" } else { "not fetched yet" };
                ui.label(RichText::new(format!("Submodule {name}: {state}")).size(crate::theme::text::BODY));
            }
            if when_free(ui, "Fetch submodules") {
                let p = path.to_path_buf();
                self.bg(ui.ctx(), move || history::update_submodules(&p));
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            crate::theme::kit::ComboBox::from_id_salt("gt_ign").selected_text(vcs::GITIGNORES[self.ignore_pick].0).show_ui(ui, |ui| {
                for (i, g) in vcs::GITIGNORES.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, &mut self.ignore_pick, i, g.0);
                }
            });
            if when_free(ui, "Add .gitignore lines") {
                let r = vcs::add_ignore_and_license(path, Some(vcs::GITIGNORES[self.ignore_pick].0), None, "")
                    .map(|_| "Updated .gitignore".into());
                self.run(r);
            }
        });
        ui.horizontal(|ui| {
            crate::theme::kit::ComboBox::from_id_salt("gt_lic").selected_text(vcs::LICENSES[self.license_pick].0).show_ui(ui, |ui| {
                for (i, g) in vcs::LICENSES.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, &mut self.license_pick, i, g.0);
                }
            });
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.owner).hint_text("Your name").desired_width(140.0));
            let off = off.or(self.owner.trim().is_empty().then_some("Type your name first"));
            if theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), |ui| theme::btn(ui, "Write LICENSE")).inner.clicked() {
                if path.join("LICENSE").exists() {
                    self.replace_license = true;
                } else {
                    self.write_license(path);
                }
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
                accounts::save(cfg);
                self.changed = true;
            }
            if crate::theme::btn(ui, "Open now").clicked() {
                self.out = Some(open_target::open_with(&pc.editor, path).map(|_| "Started".to_string()).map_err(|e| format!("{e:#}")));
            }
        });
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, "Download steamcmd").on_hover_text("From Valve's own download").clicked() {
                self.bg(ui.ctx(), || steamcmd::steamcmd(&|_| {}).map(|p| format!("steamcmd ready at {}", p.display())));
            }
            ui.label(
                RichText::new("SSH remotes use your ssh-agent or ~/.ssh keys").color(theme::TEXT_MUTED).size(crate::theme::text::BODY),
            );
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/tools/tests.rs"]
mod tests;
