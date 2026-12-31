//! The page "This computer": who the user is here, which their commits and cards carry, and where new projects go.
use egui::{Id, Label, RichText, Ui};
use kiln_controls::message::note;
use kiln_controls::{Button, Field, Property, field, section};
use kiln_git::folder::identity;
use kiln_look::Icon;
use kiln_look::colours::{INFO, TEXT};
use kiln_look::sizes::gap;
use kiln_project::list::Projects;
use kiln_project::people::{Person, me, set_me};
use kiln_project::project::Project;
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Requests};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct Computer {
    /// Read when the page opens: the page of the team can change it too.
    me: Option<Person>,
    from_git: Option<Job<Option<(String, String)>>>,
    git_has_none: bool,
    /// The list of projects, for the folder that new ones go in. Read when the page opens.
    projects: Option<Projects>,
    choosing: Option<Asked>,
}

impl Computer {
    /// Another page is shown: the next time it reads again.
    pub fn leave(&mut self) {
        (self.me, self.git_has_none, self.projects) = (None, false, None);
    }

    /// Draws the page. `state` is the folder for what Kiln remembers.
    pub fn show(&mut self, ui: &mut Ui, state: &Path, kiln: &mut Requests) {
        if self.me.is_none() {
            let read = me(state).unwrap_or_else(|e| {
                kiln.say_more(Level::Error, "Who you are could not be read", e.to_string());
                kiln_settings::kept::Loaded { value: None, damaged: None }
            });
            if let Some(old) = read.damaged {
                kiln.say_more(Level::Warning, "Who you are could not be read. The old file is kept", old.display().to_string());
            }
            self.me = Some(read.value.unwrap_or_default());
        }
        if let Some(answer) = background::take(&mut self.from_git) {
            match answer.flatten() {
                Some((name, email)) => self.be(state, kiln, |me| (me.name, me.email) = (name, email)),
                None => self.git_has_none = true,
            }
        }
        section::heading(ui, "You");
        let name = self.me.as_ref().map(|me| me.name.clone()).unwrap_or_default();
        Property::new("Your name").about("Commits and cards with this name count as yours").show(ui, |ui| {
            let id = Id::unique("kiln_settings_your_name");
            let (_, new) = field::typed(ui, id, name.clone(), |words| Field::line(words, "Your name").hint("Not set"));
            // Saved with each letter, so that no way to leave the page loses it.
            if let Some(typed) = new {
                self.be(state, kiln, |me| me.name = typed.trim().to_owned());
            }
        });
        Property::new("From git").about("The name and e-mail that your commits already have").show(ui, |ui| {
            let (is_free, why) =
                if self.from_git.is_some() { (false, "Asking git…") } else { (name.is_empty(), "You have a name already") };
            if Button::new("Use my git name").on_if(is_free).why_off(why).show(ui).clicked() {
                let wake = ui.ctx().clone();
                self.git_has_none = false;
                self.from_git = Some(background::start(move || wake.request_repaint(), || identity(None)));
            }
        });
        if self.git_has_none {
            note(ui, INFO, "Git has no name on this computer. Type yours above.");
        }
        ui.add_space(gap::L);
        self.place(ui, state, kiln);
    }

    /// Where new projects go.
    fn place(&mut self, ui: &mut Ui, state: &Path, kiln: &mut Requests) {
        let projects = self.projects.get_or_insert_with(|| {
            let read = Projects::load(state).unwrap_or_else(|e| {
                kiln.say_more(Level::Error, "The list of projects could not be read", e.to_string());
                kiln_settings::kept::Loaded { value: Projects::default(), damaged: None }
            });
            if let Some(old) = read.damaged {
                kiln.say_more(Level::Warning, "The list of projects could not be read. The old file is kept", old.display().to_string());
            }
            read.value
        });
        let (now, is_own) = (projects.home(), projects.home.is_some());
        section::heading(ui, "Projects");
        let about = "Each new or cloned project gets a folder of its own in it. Projects that you have stay where they are";
        let mut is_usual = false;
        Property::new("Folder for new projects").about(about).show(ui, |ui| {
            ui.vertical(|ui| {
                let words = now.as_ref().map_or_else(|| "Not set".into(), |folder| folder.display().to_string());
                ui.add(Label::new(RichText::new(words).color(TEXT)).wrap());
                ui.horizontal(|ui| {
                    let change = Button::new("Change…").on_if(self.choosing.is_none()).why_off("Choose the folder first");
                    if change.show(ui).clicked() {
                        let choose = Choose::folder("Where new projects go");
                        let choose = if let Some(now) = &now { choose.starts_in(now) } else { choose };
                        self.choosing = Some(choose.ask(ui.ctx()));
                    }
                    let usual = Button::icon(Icon::Refresh, "Use the usual folder").tip("Kiln, in your documents");
                    is_usual = usual.on_if(is_own).why_off("It is the usual folder").show(ui).clicked();
                });
            });
        });
        if is_usual {
            self.put(state, kiln, None);
        }
    }

    /// Takes the folder that the user chose, also when another page or module shows by then.
    pub fn chosen(&mut self, state: &Path, kiln: &mut Requests) {
        let Some(folder) = Asked::answer(&mut self.choosing).and_then(|folders| folders.into_iter().next()) else { return };
        if Project::folder_of(&folder).is_some() {
            return kiln.say(Level::Warning, "This folder is in a project. Choose one outside your projects");
        }
        self.put(state, kiln, Some(folder));
    }

    /// Saves where new projects go. None is the usual folder.
    fn put(&mut self, state: &Path, kiln: &mut Requests, folder: Option<PathBuf>) {
        match Projects::change(state, |list| list.home = folder) {
            Ok(list) => self.projects = Some(list.value),
            Err(e) => kiln.say_more(Level::Error, "The folder for new projects was not saved", e.to_string()),
        }
    }

    /// Changes who the user is, and saves it.
    fn be(&mut self, state: &Path, kiln: &mut Requests, change: impl FnOnce(&mut Person)) {
        let mut me = self.me.clone().unwrap_or_default();
        change(&mut me);
        self.git_has_none = false;
        match set_me(state, Some(&me).filter(|me| **me != Person::default())) {
            Ok(()) => self.me = Some(me),
            Err(e) => kiln.say_more(Level::Error, "Your name was not saved", e.to_string()),
        }
    }
}
