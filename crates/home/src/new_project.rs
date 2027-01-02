//! The window that makes a new project: its name, and the folder that its own folder goes in.
use crate::home::Home;
use egui::{Context, Label, RichText, Ui};
use kiln_base::text::file_name;
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::{Button, Field, Property, tip};
use kiln_git::folder::track;
use kiln_look::colours::{TEXT, TEXT_SECONDARY};
use kiln_look::sizes::{ROW_TALL, gap};
use kiln_project::list::Projects;
use kiln_project::project::{Error, NEW, Project};
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_system::background::{self, Job};
use kiln_window::{Kind, Level, Request, Requests};
use std::path::{Path, PathBuf};

/// Why nothing in the window can be used while the project is made.
const BUSY: &str = "The project is being made";

/// The open window.
pub(crate) struct NewProject {
    /// The module that the user wanted to work in. It opens in the new project.
    first: Option<&'static Kind>,
    name: String,
    /// Where the project's own folder goes. None when this computer has no usual place.
    parent: Option<PathBuf>,
    choosing: Option<Asked>,
    making: Option<Job<Result<Made, String>>>,
    /// Why it could not be made.
    trouble: String,
}

/// A project that was made.
struct Made {
    project: Project,
    /// What went wrong with git, in words and as it was said.
    no_git: Option<(&'static str, String)>,
}

impl Home {
    /// The user wants to work in a module and has no project: offers to make one, and opens the module in it.
    pub fn new_project_for(&mut self, kind: &'static Kind) {
        if self.why_busy().is_empty() {
            self.ask_new_project(Some(kind));
        }
    }

    /// Opens the window. `first`: the module to open in the new project.
    pub(crate) fn ask_new_project(&mut self, first: Option<&'static Kind>) {
        let parent = self.place_for_new();
        self.new_project = Some(NewProject { first, name: String::new(), parent, choosing: None, making: None, trouble: String::new() });
    }

    /// The folder for new projects. None when this computer has no usual place.
    pub(crate) fn place_for_new(&self) -> Option<PathBuf> {
        Projects::load(&self.folders.state).map(|list| list.value).unwrap_or_default().home()
    }

    /// Draws the window while it is open.
    pub(crate) fn new_project_window(&mut self, ctx: &Context) {
        let Some(new) = &mut self.new_project else { return };
        if let Some(folder) = Asked::answer(&mut new.choosing).and_then(|folders| folders.into_iter().next()) {
            new.parent = Some(folder);
            new.trouble.clear();
        }
        let dialog = Dialog::new("New project").main("Create").tip("Makes the folder and opens the project").room(2.0 * ROW_TALL);
        let answer = dialog.show(ctx, |ui, buttons| {
            let is_busy = new.making.is_some();
            // In the place of that line, so that nothing moves.
            let line = match new.first {
                _ if is_busy => "Making the project…".into(),
                Some(kind) => format!("What is new in {} goes in a project: one folder for a game and all its files.", kind.name),
                None => "One folder for a game and all its files.".into(),
            };
            ui.label(RichText::new(line).color(TEXT_SECONDARY));
            ui.add_space(gap::S);
            tip::group_on_if(ui, !is_busy, BUSY, |ui| new.rows(ui));
            buttons.off_when(new.name.trim().is_empty(), "Type a name first");
            buttons.off_when(new.parent.is_none(), "Choose a folder first");
            buttons.off_when(new.choosing.is_some(), "Choose the folder first");
            buttons.off_when(is_busy, BUSY);
            buttons.stay_while(is_busy, BUSY);
            if !new.trouble.is_empty() {
                buttons.error(&new.trouble);
            }
        });
        match answer {
            Answer::Main => new.make(ctx),
            Answer::Cancel => self.new_project = None,
            Answer::Waiting | Answer::Other(_) => {}
        }
    }

    /// Opens the project once it is made.
    pub(crate) fn made(&mut self, kiln: &mut Requests) {
        let Some(new) = &mut self.new_project else { return };
        match background::take(&mut new.making) {
            Some(Some(Ok(Made { project, no_git }))) => {
                let first = new.first;
                self.new_project = None;
                if let Some((words, why)) = no_git {
                    kiln.say_more(Level::Warning, words, why);
                }
                // Now, and not only when it opens: the user can still stay where they are, to save something first.
                self.change_projects(kiln, |list| list.add(&project));
                kiln.ask(Request::Project(Some(project.folder)));
                if let Some(kind) = first {
                    kiln.ask(Request::Show(kind.id));
                }
            }
            Some(Some(Err(why))) => new.trouble = why,
            Some(None) => new.trouble = "The project could not be made".into(),
            None => {}
        }
    }
}

impl NewProject {
    fn rows(&mut self, ui: &mut Ui) {
        let name = Property::new("Name")
            .wide()
            .show(ui, |ui| Field::line(&mut self.name, "Name").hint("Such as Moss garden").width(f32::INFINITY).show(ui));
        if name.changed() {
            self.trouble.clear();
        }
        Property::new("Folder").tip("Where the project's own folder is made").wide().show(ui, |ui| {
            let change = Button::new("Change…").tip("Another place for this project").on_if(self.choosing.is_none());
            let change = change.why_off("Choose the folder first").show(ui);
            if change.clicked() {
                let choose = Choose::folder("Where the project's own folder is made");
                let choose = if let Some(parent) = &self.parent { choose.starts_in(parent) } else { choose };
                self.choosing = Some(choose.ask(ui.ctx()));
            }
            change
        });
        if let Some(parent) = &self.parent {
            let folder = parent.join(file_name(&self.name, NEW)).display().to_string();
            ui.add(Label::new(RichText::new(folder).monospace().color(TEXT)).wrap());
        }
    }

    /// Makes it on a thread, since git can take a moment to start.
    fn make(&mut self, ctx: &Context) {
        let Some(parent) = self.parent.clone() else { return };
        self.trouble.clear();
        // Kiln closes only when it is done: half a project would be in the way of the next try.
        let (name, wake, stay) = (self.name.clone(), ctx.clone(), background::stay_open());
        self.making = Some(background::start(
            move || wake.request_repaint(),
            move || {
                let _stay = stay;
                make(&parent, &name)
            },
        ));
    }
}

/// Makes a project in a folder of its own, and has git keep its history.
fn make(parent: &Path, name: &str) -> Result<Made, String> {
    let project = Project::create_in(parent, name).map_err(|e| match e {
        Error::AlreadyAProject => "There is a project in this folder. Open it with “Open a folder…”, or choose another name".to_string(),
        e => format!("The project could not be made: {e}"),
    })?;
    let no_git = if let Err(e) = track(&project.folder) {
        Some(("The project is made, but git could not start keeping its history", e.to_string()))
    } else {
        let left_out = project.keep_out_of_git(None);
        left_out.err().map(|e| ("The project is made, but its .gitignore could not be written", e.to_string()))
    };
    Ok(Made { project, no_git })
}
