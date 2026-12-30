//! The page "This computer": who the user is here. Their commits and cards carry it.
use egui::{Id, Ui};
use kiln_controls::message::note;
use kiln_controls::{Button, Field, Property, field, section};
use kiln_git::folder::identity;
use kiln_look::colours::INFO;
use kiln_project::people::{Person, me, set_me};
use kiln_system::background::{self, Job};
use kiln_window::{Level, Requests};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Computer {
    /// Read when the page opens: the page of the team can change it too.
    me: Option<Person>,
    from_git: Option<Job<Option<(String, String)>>>,
    git_has_none: bool,
}

impl Computer {
    /// Another page is shown: the next time it reads again.
    pub fn leave(&mut self) {
        (self.me, self.git_has_none) = (None, false);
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
