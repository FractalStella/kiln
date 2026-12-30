//! The window that downloads a project from a git address. Hidden, the download goes on, and Kiln says when it is there.
use crate::home::Home;
use crate::open_folder::project_of;
use egui::{Context, Label, RichText, Ui};
use kiln_base::files::work_folder;
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::{Field, Property, message, tip};
use kiln_git::address::Address;
use kiln_git::run::Error;
use kiln_look::colours::{TEXT_MUTED, TEXT_SECONDARY, WARNING};
use kiln_look::sizes::{ROW_TALL, gap};
use kiln_project::project::Project;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Request, Requests};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// How high the part with git's words is.
const LOG: f32 = 170.0;

/// A project that is or will be downloaded.
pub(crate) struct Cloning {
    address: String,
    /// Where new projects go. None when this computer has no usual place.
    parent: Option<PathBuf>,
    /// Where this one goes, or why it cannot. None without an address.
    target: Option<Result<PathBuf, String>>,
    job: Option<Job<Result<Project, String>>>,
    /// What git said.
    log: Arc<Mutex<Vec<String>>>,
    /// Why the last try failed.
    trouble: String,
    is_hidden: bool,
}

impl Home {
    /// Opens the window, or shows the one of the download that goes on.
    pub(crate) fn ask_clone(&mut self) {
        if let Some(clone) = &mut self.clone {
            clone.is_hidden = false;
            return;
        }
        self.clone = Some(Cloning {
            address: String::new(),
            parent: self.place_for_new(),
            target: None,
            job: None,
            log: Arc::default(),
            trouble: String::new(),
            is_hidden: false,
        });
    }

    /// Whether a project is being downloaded.
    pub(crate) fn is_cloning(&self) -> bool {
        self.clone.as_ref().is_some_and(|clone| clone.job.is_some())
    }

    /// Draws the window while it is open.
    pub(crate) fn clone_window(&mut self, ctx: &Context) {
        let Some(clone) = self.clone.as_mut().filter(|clone| !clone.is_hidden) else { return };
        let is_busy = clone.job.is_some();
        let main = if clone.trouble.is_empty() { "Clone" } else { "Try again" };
        let dialog = Dialog::new("Clone from Git").main(main).tip("Downloads it into your projects folder and opens it");
        let answer = dialog.wide().room(2.0 * ROW_TALL).show(ctx, |ui, buttons| {
            clone.rows(ui);
            match &clone.target {
                Some(Ok(_)) => {}
                Some(Err(why)) => buttons.off_when(true, why),
                None => buttons.off_when(true, "Paste a Git address first"),
            }
            buttons.off_when(is_busy, "Wait for the download");
            if is_busy {
                buttons.cancel("Hide");
            } else if !clone.trouble.is_empty() {
                buttons.error(&clone.trouble);
            }
        });
        match answer {
            Answer::Main => clone.start(ctx),
            Answer::Cancel if is_busy => clone.is_hidden = true,
            Answer::Cancel => self.clone = None,
            Answer::Waiting | Answer::Other(_) => {}
        }
    }

    /// Opens the project once it is there. When the window was hidden the user works on something else: then Kiln only says it.
    pub(crate) fn cloned(&mut self, kiln: &mut Requests) {
        let Some(clone) = &mut self.clone else { return };
        let Some(ended) = background::take(&mut clone.job) else { return };
        let is_hidden = clone.is_hidden;
        match ended.unwrap_or_else(|| Err("The download broke off".into())) {
            Ok(project) => {
                self.clone = None;
                let is_listed = self.change_projects(kiln, |list| list.add(&project));
                if is_hidden {
                    let from = if is_listed { "from your projects on Home".into() } else { format!("in {}", project.folder.display()) };
                    kiln.say(Level::Done, format!("{} is downloaded. Open it {from}", project.about.name));
                } else {
                    kiln.ask(Request::Project(Some(project.folder)));
                }
            }
            Err(why) => {
                if is_hidden {
                    kiln.say_more(Level::Error, "The project could not be cloned. Try again from Home", &*why);
                }
                clone.trouble = why;
            }
        }
    }
}

impl Cloning {
    fn rows(&mut self, ui: &mut Ui) {
        let is_busy = self.job.is_some();
        tip::group_on_if(ui, !is_busy, "Wait for the download", |ui| {
            let address = Property::new("Address").wide().show(ui, |ui| {
                let field = Field::line(&mut self.address, "Address").hint("https://github.com/someone/game.git");
                field.width(f32::INFINITY).show(ui)
            });
            if address.changed() {
                self.trouble.clear();
                self.target = self.target();
            }
        });
        // One line for all of it, so that nothing moves. When it is cut off its tip has the whole.
        let (words, ink) = match &self.target {
            _ if is_busy => ("Downloading… a large project can take a few minutes".into(), TEXT_SECONDARY),
            Some(Ok(folder)) => (format!("Goes in {}", folder.display()), TEXT_MUTED),
            Some(Err(why)) => (why.clone(), WARNING),
            None => (" ".into(), TEXT_MUTED),
        };
        ui.add(Label::new(RichText::new(words).color(ink)).truncate());
        ui.add_space(gap::S);
        let log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        message::terminal(ui, "kiln_clone", &log, "What git says shows here", LOG);
    }

    /// Where the project would go, or why it cannot.
    fn target(&self) -> Option<Result<PathBuf, String>> {
        if self.address.trim().is_empty() {
            return None;
        }
        let Some(address) = Address::read(&self.address).filter(Address::is_safe) else {
            return Some(Err("Use an address that starts with https://, ssh:// or git@".into()));
        };
        let Some(parent) = &self.parent else { return Some(Err("This computer has no folder for your projects".into())) };
        let folder = parent.join(address.name());
        // An empty folder is not in the way.
        let is_empty = fs::read_dir(&folder).is_ok_and(|mut files| files.next().is_none());
        Some(if folder.exists() && !is_empty { Err(format!("{} is already there", folder.display())) } else { Ok(folder) })
    }

    fn start(&mut self, ctx: &Context) {
        self.trouble.clear();
        // Something can have come there since the address was typed.
        self.target = self.target();
        let (Some(address), Some(Ok(target))) = (Address::read(&self.address), self.target.clone()) else { return };
        // A new list: the thread of an earlier try has the old one.
        self.log = Arc::default();
        let (log, wake, ended) = (self.log.clone(), ctx.clone(), ctx.clone());
        let say = move |line| {
            log.lock().unwrap_or_else(PoisonError::into_inner).push(line);
            wake.request_repaint();
        };
        self.job = Some(background::start(move || ended.request_repaint(), move || download(&address, &target, say)));
    }
}

/// Downloads a repository and makes it a project, unless it is one.
fn download(address: &Address, target: &Path, mut say: impl FnMut(String)) -> Result<Project, String> {
    let failed = |e: std::io::Error| format!("{} could not be made: {e}", target.display());
    let parent = target.parent().unwrap_or(target);
    fs::create_dir_all(parent).map_err(failed)?;
    // It gets its place when all of it is there: what is left when Kiln closes meanwhile is not in the way of the next try.
    let work = work_folder(parent).map_err(failed)?;
    let coming = work.path().join(target.file_name().unwrap_or_default());
    // git names the folder it works in. The user knows the one it will be.
    let (now, later) = (coming.display().to_string(), target.display().to_string());
    address.clone_into(&coming, |line| say(line.replace(&now, &later))).map_err(|e| {
        // The others say themselves what to do.
        let advice = if matches!(e, Error::Failed(_)) { "Check the address. " } else { "" };
        format!("The project could not be cloned. {advice}{e}")
    })?;
    // Before it gets its place, where one that cannot be opened would be in the way.
    let mut project = project_of(&coming).map_err(|e| format!("The download could not be opened as a project: {e}"))?;
    // An empty folder there is in the way on Windows. One with files stays, and then the next line fails.
    let _ = fs::remove_dir(target);
    fs::rename(&coming, target).map_err(failed)?;
    project.folder = target.into();
    Ok(project)
}
