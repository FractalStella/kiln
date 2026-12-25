//! What runs in the background: reading how the project stands, and every change to it. Both run git and read files,
//! which can take seconds.
use super::Commit;
use crate::modules::git::tabs::projects::{
    shelf,
    vcs::{self, FileState},
};
use crate::modules::{Level, notify};
use crate::platform::git;
use crate::ui::background::{self, Pending};
use anyhow::{Result, bail};
use eframe::egui;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const WATCH_EVERY: Duration = Duration::from_millis(1500);

/// When a file was last written, and how long it is.
type Stamp = Option<(std::time::SystemTime, u64)>;

/// How the project stands.
#[derive(Default)]
pub(super) struct Look {
    pub now: vcs::Standing,
    /// Of each file of `now`, so that a second edit of a changed file is seen too.
    pub stamps: Vec<Stamp>,
    /// Why git could not say how the project stands.
    pub trouble: Option<String>,
    pub merging: bool,
    /// A rebase or bisect that only a terminal can end.
    pub elsewhere: Option<&'static str>,
    /// The clashing files that are text, and whether each still has conflict markers.
    pub marked: BTreeMap<String, bool>,
    /// Why git would refuse a commit for lack of a name or e-mail.
    pub unnamed: Option<String>,
    /// The top folder of the larger repository the project is one folder of.
    pub larger: Option<PathBuf>,
    /// Why the last commit cannot be changed.
    pub no_amend: Option<String>,
    /// Something else had the project, so [`Look::settled`] is still to be done.
    pub unsettled: bool,
}

pub(super) fn unnamed(project: &Path) -> Option<String> {
    vcs::author(project).err().map(|e| e.to_string())
}

impl Look {
    /// Why what changes the whole repository is off.
    pub fn too_wide(&self) -> Option<String> {
        self.larger.as_deref().map(vcs::too_wide)
    }

    fn at(project: &Path) -> Look {
        let (now, trouble) = match vcs::standing(project) {
            Ok(now) => (now, None),
            Err(e) => (Default::default(), Some(format!("{e:#}"))),
        };
        let stamp = |f: &FileState| std::fs::metadata(project.join(&f.path)).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        let marks = |f: &FileState| {
            let bytes = std::fs::read(project.join(&f.path)).ok().filter(|b| vcs::is_text(b))?;
            Some((f.path.clone(), vcs::has_markers(&String::from_utf8_lossy(&bytes))))
        };
        let larger = git::larger(project);
        let shared = larger.is_some() && now.head.is_some();
        Look {
            no_amend: shared.then(|| vcs::last_is_ours(project).err()).flatten().map(|e| format!("{e:#}")),
            stamps: now.files.iter().map(stamp).collect(),
            marked: now.files.iter().filter(|f| f.conflicted).filter_map(marks).collect(),
            now,
            trouble,
            merging: vcs::in_merge(project),
            elsewhere: vcs::elsewhere(project),
            unnamed: unnamed(project),
            larger,
            unsettled: false,
        }
    }

    /// `at`, after what needs no choice: work left on the shelf comes back, and clashes in different places are combined.
    fn settled(project: &Path) -> Look {
        // Waiting for it would keep the project from view for as long as a pull takes.
        let Some(_held) = shelf::hold_if_free() else { return Look { unsettled: true, ..Look::at(project) } };
        shelf::give_back_left_over(project);
        let look = Look::at(project);
        if look.now.files.iter().any(|f| f.conflicted) && vcs::combine_untouched(project) > 0 {
            notify(Level::Success, "Combined: everyone's work is kept");
            return Look::at(project);
        }
        look
    }
}

/// The summary and the description of a commit.
type Message = (String, String);

/// A change to the project that runs.
pub(super) struct Task {
    name: &'static str,
    /// Whether it went well, and how the project stands after it.
    pub end: Option<Pending<(bool, Look)>>,
    /// What it commits, to empty the form when that is done.
    pub message: Option<Message>,
}

/// A commit, as the form asked for it.
pub(super) struct Order {
    /// Every path that goes in it.
    pub files: BTreeSet<String>,
    pub message: String,
    /// It replaces the last commit, which was `last`.
    pub amend: bool,
    pub last: Option<String>,
}

impl Order {
    /// Gives the hash of the new commit.
    pub fn make(&self, p: &Path) -> Result<String> {
        if self.amend && git::commit_id(p, "HEAD") != self.last {
            bail!("The last commit is another one now, so nothing was changed. Look at the message, then commit again");
        }
        let files = self.files.iter().map(String::as_str).collect();
        if vcs::in_merge(p) {
            vcs::own_only(p)?;
            vcs::all_settled(p)?;
            vcs::stage_only(p, &files, true)?;
            return vcs::finish_merge(p, &self.message);
        }
        let done = vcs::stage_only(p, &files, false).and_then(|_| vcs::commit_staged(p, &self.message, self.amend));
        if done.is_err() {
            for f in vcs::changes(p).unwrap_or_default().iter().filter(|f| f.staged.is_some()) {
                let _ = vcs::unstage(p, &f.path);
            }
        }
        done
    }
}

impl Commit {
    /// Shows `project`, which may have changed since it was read.
    pub(crate) fn open(&mut self, project: &Path) {
        if self.project != project {
            self.change_to(project);
        }
        // A task reads the project again when it ends.
        if self.task.is_none() {
            self.read(Look::settled);
        }
    }

    /// Puts the form of another project here. What was typed for this one waits until it is opened again, also because its
    /// commit can still fail.
    fn change_to(&mut self, project: &Path) {
        let mut others = std::mem::take(&mut self.others);
        let next = others.remove(project).unwrap_or_else(|| Commit { project: project.to_path_buf(), ..Default::default() });
        let mut last = std::mem::replace(self, next);
        if last.task.is_some() || !last.summary.is_empty() || !last.body.is_empty() || !last.drafts.is_empty() {
            // Nobody is asked about a project that is not on screen, and a preview holds textures.
            (last.ask, last.store, last.shown) = Default::default();
            others.insert(last.project.clone(), last);
        }
        self.others = others;
    }

    /// Shows the project that is open in Forge.
    #[cfg(feature = "m-engine")]
    pub(crate) fn follow(&mut self, project: &Path) {
        if self.project != project {
            self.open(project);
        }
        self.elsewhere = true;
    }

    /// Reads how the project stands. An answer that is still on its way is older, so it is dropped.
    fn read(&mut self, how: fn(&Path) -> Look) {
        let project = self.project.clone();
        self.reading = Some(background::start(move || how(&project)));
        self.looked = Some(Instant::now());
    }

    /// Changes the project in the background, and says how that went. Does nothing while something else changes it.
    pub(crate) fn run(&mut self, name: &'static str, work: impl FnOnce(&Path) -> Result<String> + Send + 'static) {
        self.start(name, None, work);
    }

    pub(super) fn start(
        &mut self,
        name: &'static str,
        message: Option<Message>,
        work: impl FnOnce(&Path) -> Result<String> + Send + 'static,
    ) {
        if !self.free() {
            return;
        }
        // It tells how the project was before the task.
        self.reading = None;
        let project = self.project.clone();
        let saving = background::saving();
        let end = background::start(move || {
            let _saving = saving;
            let _working = crate::modules::working(name);
            let _held = shelf::hold();
            let done = work(&project);
            let well = done.is_ok();
            // Said from here: another project may be on screen by now.
            match done {
                Ok(said) => notify(Level::Success, said),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            (well, Look::settled(&project))
        });
        self.task = Some(Task { name, end: Some(end), message });
    }

    /// Whether something changes the project now, also a task that Home or Git Tracker started while Forge shows this.
    pub(crate) fn busy(&self) -> bool {
        self.busy || self.task.is_some() || shelf::moving()
    }

    /// The name of the task that runs.
    pub(crate) fn doing(&self) -> Option<&'static str> {
        self.task.as_ref().map(|t| t.name)
    }

    /// Whether the project may be changed now; says why when not.
    pub(crate) fn free(&self) -> bool {
        let busy = self.busy();
        if busy {
            notify(Level::Warn, "Another git task is still running. Wait for it to finish");
        }
        !busy
    }

    /// Follows the files on disk; call it once a frame. True when they changed.
    pub(crate) fn keep_up(&mut self, ctx: &egui::Context) -> bool {
        let ended = self.finish();
        let changed = self.watch(ctx);
        self.skip.retain(|p| self.files.iter().any(|f| &f.path == p));
        ended || changed
    }

    /// Takes what the task left. True when it ended.
    fn finish(&mut self) -> bool {
        let Some(end) = self.task.as_mut().and_then(|t| background::done(&mut t.end)) else { return false };
        let message = self.task.take().and_then(|t| t.message);
        self.ended(end, message);
        true
    }

    /// `end` is None after a task that broke off, so nobody knows how the project stands.
    pub(super) fn ended(&mut self, end: Option<(bool, Look)>, message: Option<Message>) {
        let Some((well, look)) = end else {
            self.read(Look::settled);
            return;
        };
        if well && let Some(message) = message {
            self.amend = false;
            // What was typed meanwhile is for the next one.
            if (&self.summary, &self.body) == (&message.0, &message.1) {
                self.summary.clear();
                self.body.clear();
                self.with.clear();
                self.skip.clear();
            }
        }
        self.take(look);
        self.shown.again();
    }

    fn watch(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        if let Some(Some(look)) = background::done(&mut self.reading) {
            let (now, was) = (&look.now, &self.look.now);
            changed = self.known && (now.files != self.files || (&now.branch, &now.head) != (&was.branch, &was.head));
            self.take(look);
        }
        let back = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))));
        let due = back || self.looked.is_none_or(|at| at.elapsed() >= WATCH_EVERY);
        if due && self.reading.is_none() && self.task.is_none() {
            self.read(if self.look.unsettled { Look::settled } else { Look::at });
            if back {
                self.shown.again();
            }
        }
        ctx.request_repaint_after(WATCH_EVERY);
        changed
    }

    pub(super) fn take(&mut self, mut look: Look) {
        self.known = true;
        let files = std::mem::take(&mut look.now.files);
        if files != self.files || look.stamps != self.look.stamps {
            self.shown.again();
        }
        self.files = files;
        self.look = look;
        let head = self.look.now.head.clone();
        self.drop_old_amend(head);
        self.drafts.retain(|p, _| self.files.iter().any(|f| f.conflicted && &f.path == p));
        // One file is always picked while there are any, so the work area never says that nothing changed.
        if !self.picked.as_ref().is_some_and(|p| self.files.iter().any(|f| &f.path == p)) {
            self.picked = self.files.first().map(|f| f.path.clone());
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/git/tabs/projects/commit/work/tests.rs"]
pub(super) mod tests;
