//! The window that makes a new project: its name, and the folder that its own folder goes in.
use crate::home::Home;
use egui::{Context, Label, RichText, Ui};
use kiln_base::text::file_name;
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::{Button, Field, Property};
use kiln_git::folder::track;
use kiln_look::colours::{TEXT, TEXT_SECONDARY};
use kiln_look::sizes::{ROW_TALL, gap};
use kiln_project::list::Projects;
use kiln_project::project::{NEW, Project};
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Request, Requests};
use std::path::{Path, PathBuf};

/// The open window.
pub(crate) struct NewProject {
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
    folder: PathBuf,
    /// Why git does not keep its history.
    no_git: Option<String>,
}

impl Home {
    /// Opens the window.
    pub(crate) fn ask_new_project(&mut self) {
        let parent = Projects::load(&self.folders.state).map(|list| list.value).unwrap_or_default().home();
        self.new_project = Some(NewProject { name: String::new(), parent, choosing: None, making: None, trouble: String::new() });
    }

    /// Draws the window while it is open.
    pub(crate) fn new_project_window(&mut self, ctx: &Context) {
        let Some(new) = &mut self.new_project else { return };
        if let Some(folder) = Asked::answer(&mut new.choosing).and_then(|folders| folders.into_iter().next()) {
            new.parent = Some(folder);
            new.trouble.clear();
        }
        let dialog = Dialog::new("New project").main("Create").tip("Makes the folder and opens the project").room(ROW_TALL);
        let answer = dialog.show(ctx, |ui, buttons| {
            new.rows(ui);
            buttons.off_when(new.name.trim().is_empty(), "Type a name first");
            buttons.off_when(new.parent.is_none(), "Choose a folder first");
            buttons.off_when(new.choosing.is_some(), "Choose the folder first");
            let is_busy = new.making.is_some();
            buttons.off_when(is_busy, "The project is being made");
            buttons.stay_while(is_busy, "The project is being made");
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
            Some(Some(Ok(Made { folder, no_git }))) => {
                self.new_project = None;
                if let Some(why) = no_git {
                    kiln.say_more(Level::Warning, "The project is made, but git could not start keeping its history", why);
                }
                kiln.ask(Request::Project(Some(folder)));
            }
            Some(Some(Err(why))) => new.trouble = why,
            Some(None) => new.trouble = "The project could not be made".into(),
            None => {}
        }
    }
}

impl NewProject {
    fn rows(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("One folder for a game and all its files.").color(TEXT_SECONDARY));
        ui.add_space(gap::S);
        let name = Property::new("Name").wide().show(ui, |ui| Field::line(&mut self.name, "Name").width(f32::INFINITY).show(ui));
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
        let (name, wake) = (self.name.clone(), ctx.clone());
        self.making = Some(background::start(move || wake.request_repaint(), move || make(&parent, &name)));
    }
}

/// Makes a project in a folder of its own, and has git keep its history.
fn make(parent: &Path, name: &str) -> Result<Made, String> {
    let project = Project::create_in(parent, name).map_err(|e| e.to_string())?;
    let tracked = track(&project.folder).map_err(|e| e.to_string());
    let tracked = tracked.and_then(|()| project.keep_out_of_git(None).map_err(|e| e.to_string()));
    Ok(Made { folder: project.folder, no_git: tracked.err() })
}
