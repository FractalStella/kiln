//! The window that sets up a project. Every change is kept at once, so it has no Cancel. What teammates share is saved in the
//! project; its colour, pin and notes stay on this computer.
use crate::home::Home;
use crate::open_folder::on_thread;
use egui::{Context, Id, Label, RichText, Ui};
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::property::NAMES_WIDEST;
use kiln_controls::section::Fold;
use kiln_controls::{Button, Field, Property, Round, Tick, colour, tip};
use kiln_game::folders::{KINDS, Places, plain};
use kiln_game::game::Game;
use kiln_look::Icon;
use kiln_look::colours::TEXT_MUTED;
use kiln_look::sizes::{ICON_BUTTON, ROW_TALL, gap};
use kiln_project::list::{COLOURS, Known, Projects};
use kiln_project::project::{About, Project};
use kiln_system::background::{self, Job};
use kiln_window::{Level, Request, Requests};
use std::collections::BTreeMap;
use std::path::Path;

/// The width of the window: a folder has to fit beside the name of its kind.
const WIDTH: f32 = 520.0;
/// Extra height for the first folders, or for what went wrong. The window scrolls to the other folders.
const ROOM: f32 = 4.0 * ROW_TALL;

const OUTSIDE: &str = "This has to be a folder inside the project. It is ignored until then";
const NAMELESS: &str = "A project needs a name. It keeps the old one until then";

/// Work that tells git which files of the game to leave out.
pub(crate) type Telling = Option<Job<Result<(), String>>>;

/// The open window.
pub(crate) struct ProjectSettings {
    /// None when its folder cannot be read now.
    project: Option<Project>,
    why_not: String,
    /// What the user sees and types.
    about: About,
    known: Known,
    /// The name to keep while the field is empty.
    first_name: String,
    /// What was saved last, to see what changed.
    kept_about: About,
    kept_known: Known,
    /// Says whether a folder is in the project.
    places: Option<Places>,
    /// The usual folder of each of `KINDS`.
    usual: Vec<String>,
    /// Why the last change could not be saved.
    trouble: String,
}

impl Home {
    /// Shows the settings of the open project, whatever the user looks at.
    pub fn set_up(&mut self, project: &Project) {
        let mut list = Projects::load(&self.folders.state).map(|list| list.value).unwrap_or_default();
        // It can be off the list and still open.
        list.add(project);
        if let Some(known) = list.find(&project.folder) {
            self.settings = Some(ProjectSettings::new(known.clone(), true));
        }
    }

    /// Draws the window, or the question it asks, and goes on with what it began.
    pub(crate) fn project_settings(&mut self, ctx: &Context, kiln: &mut Requests) {
        self.tell_next(ctx, kiln);
        self.leave_list(kiln);
        if self.taking_off.is_some() {
            return self.take_off(ctx, kiln);
        }
        let Some(mut settings) = self.settings.take() else { return };
        let before = (settings.cleaned(), settings.known.clone());
        let answer = settings.show(ctx);
        let after = (settings.cleaned(), settings.known.clone());
        let is_kept = after == (settings.kept_about.clone(), settings.kept_known.clone());
        // One that failed is tried again with the next change, and when the window closes.
        if !is_kept && (after != before || !answer.waiting()) {
            let wants_git = after.0.game_files_in_git != settings.kept_about.game_files_in_git;
            match settings.keep(&self.folders.state) {
                Ok(()) => {
                    settings.trouble.clear();
                    if let Some(project) = settings.project.clone().filter(|_| wants_git) {
                        self.to_tell.push(project.folder);
                    }
                }
                Err(why) if answer.waiting() => settings.trouble = format!("This change could not be saved: {why}"),
                Err(why) => kiln.say_more(Level::Error, "The last change to the project could not be saved", why),
            }
            self.again = true;
            kiln.ask(Request::LookAgain);
        }
        match answer {
            Answer::Main | Answer::Cancel => return,
            Answer::Other(_) => self.taking_off = Some(settings.known.clone()),
            Answer::Waiting => {}
        }
        self.settings = Some(settings);
    }

    /// Tells git about the files of a game, one project after the other: the last choice counts.
    fn tell_next(&mut self, ctx: &Context, kiln: &mut Requests) {
        if let Some(done) = background::take(&mut self.telling)
            && let Err(why) = done.unwrap_or_else(|| Err("The work broke off".into()))
        {
            kiln.say_more(Level::Warning, "Git could not be told which files of the game to leave out", why);
        }
        if self.telling.is_none() && !self.to_tell.is_empty() {
            let folder = self.to_tell.remove(0);
            self.telling = on_thread(ctx, move || tell_git(&folder));
        }
    }

    /// Takes the project off the list once it is closed. The user can still stay in it, to save something first.
    fn leave_list(&mut self, kiln: &mut Requests) {
        let Some(known) = self.leaving_list.take() else { return };
        if !is_open(&known, kiln) {
            self.forget(&known, kiln);
        } else if kiln.closing {
            self.leaving_list = Some(known);
        }
    }

    /// Asks before a project leaves the list. In a window of its own, in the place of the settings.
    fn take_off(&mut self, ctx: &Context, kiln: &mut Requests) {
        let Some(known) = self.taking_off.clone() else { return };
        let mut dialog = Dialog::new(format!("Take {} off the list?", known.name)).id("kiln_take_off_list").main("Take off the list");
        // Notes are only in the list, so with them something is lost.
        if !known.notes.trim().is_empty() {
            dialog = dialog.destroys().icon(Icon::Minus);
        }
        let is_open = is_open(&known, kiln);
        let answer = dialog.show(ctx, |ui, _| {
            let closes = if is_open { "The project closes. " } else { "" };
            let words = "Its folder and files stay on your computer. Its colour, pin and notes are forgotten.";
            ui.add(Label::new(format!("{closes}{words}")).wrap());
        });
        if answer.waiting() {
            return;
        }
        self.taking_off = None;
        if answer == Answer::Main {
            self.settings = None;
            if is_open {
                kiln.ask(Request::Project(None));
                self.leaving_list = Some(known);
            } else {
                self.forget(&known, kiln);
            }
        }
    }

    /// Takes a project off the list. False when that could not be saved.
    pub(crate) fn forget(&mut self, known: &Known, kiln: &mut Requests) -> bool {
        let is_off = self.change_projects(kiln, |list| list.forget(&known.folder));
        if is_off {
            kiln.say(Level::Done, format!("{} is off the list. Its folder stays where it is", known.name));
        }
        is_off
    }
}

impl ProjectSettings {
    /// For a project of the list. `is_there`: its folder can be reached now.
    pub(crate) fn new(known: Known, is_there: bool) -> ProjectSettings {
        let project =
            if is_there { Project::open(&known.folder).map_err(|e| e.to_string()) } else { Err("Its folder is not there now".into()) };
        let (project, why_not) = project.map_or_else(|why| (None, why), |project| (Some(project), String::new()));
        let mut about = project.as_ref().map(|project| project.about.clone()).unwrap_or_default();
        if project.is_none() {
            about.name.clone_from(&known.name);
        }
        // Without the choices of the user, for what is used when a field is empty.
        let places = project.clone().map(|mut project| {
            project.about.folders.clear();
            Places::of(&project)
        });
        let usual = KINDS.iter().map(|kind| places.as_ref().map_or_else(|| kind.folder.into(), |places| places.folder(kind))).collect();
        let mut settings = ProjectSettings {
            project,
            why_not,
            first_name: about.name.clone(),
            kept_about: about.clone(),
            about,
            kept_known: known.clone(),
            known,
            places,
            usual,
            trouble: String::new(),
        };
        settings.kept_about = settings.cleaned();
        settings
    }

    /// What is saved of what the user typed.
    fn cleaned(&self) -> About {
        let mut about = self.about.clone();
        about.name = about.name.trim().into();
        if about.name.is_empty() {
            about.name.clone_from(&self.first_name);
        }
        about.jam = about.jam.trim().into();
        about.folders.values_mut().for_each(|folder| *folder = plain(folder).into());
        about.folders.retain(|_, folder| !folder.is_empty());
        about.own_kinds.iter_mut().for_each(|(name, folder)| (*name, *folder) = (name.trim().into(), plain(folder).into()));
        about.own_kinds.retain(|(name, folder)| !name.is_empty() || !folder.is_empty());
        about
    }

    /// Saves what changed, and only that: a teammate can have changed the rest.
    fn keep(&mut self, state: &Path) -> Result<(), String> {
        let new = self.cleaned();
        if let Some(project) = self.project.as_mut().filter(|_| new != self.kept_about) {
            let old = &self.kept_about;
            let change = |about: &mut About| {
                put(&old.name, &new.name, &mut about.name);
                put(&old.jam, &new.jam, &mut about.jam);
                put(&old.update_game_on_save, &new.update_game_on_save, &mut about.update_game_on_save);
                put(&old.game_files_in_git, &new.game_files_in_git, &mut about.game_files_in_git);
                put_folders(&old.folders, &new.folders, &mut about.folders);
                put_kinds(&old.own_kinds, &new.own_kinds, &mut about.own_kinds);
            };
            project.change(change).map_err(|e| e.to_string())?;
        }
        let is_renamed = new.name != self.kept_about.name;
        self.kept_about = new;
        if !is_renamed && self.known == self.kept_known {
            return Ok(());
        }
        let list = Projects::change(state, |list| {
            if let Some(project) = &self.project {
                list.add(project);
            }
            if let Some(known) = list.find(&self.known.folder) {
                known.pinned = self.known.pinned;
                known.colour = self.known.colour;
                known.notes.clone_from(&self.known.notes);
            }
        });
        list.map_err(|e| e.to_string())?;
        self.known.name.clone_from(&self.kept_about.name);
        self.kept_known = self.known.clone();
        Ok(())
    }

    fn show(&mut self, ctx: &Context) -> Answer {
        let dialog = Dialog::new("Project settings").main("Done").cancel("").width(WIDTH).room(ROOM);
        let dialog = dialog.other("Take off the list…", "You are asked first. The folder and its files are not touched");
        dialog.show(ctx, |ui, buttons| {
            self.rows(ui);
            if !self.trouble.is_empty() {
                buttons.error(&self.trouble);
            }
        })
    }

    fn rows(&mut self, ui: &mut Ui) {
        let (is_there, why) = (self.project.is_some(), self.why_not.clone());
        ui.add(Label::new(RichText::new(self.known.folder.display().to_string()).small().color(TEXT_MUTED)).truncate());
        tip::group_on_if(ui, is_there, &why, |ui| {
            let is_nameless = self.about.name.trim().is_empty();
            Property::new("Name").wide().show(ui, |ui| {
                let field = Field::line(&mut self.about.name, "Name").hint("Such as Moss garden").width(f32::INFINITY).wrong(is_nameless);
                field.tip(if is_nameless { NAMELESS } else { "" }).show(ui)
            });
        });
        Property::new("Colour").wide().show(ui, |ui| colour::choice(ui, &COLOURS, &mut self.known.colour));
        tip::group_on_if(ui, is_there, &why, |ui| {
            Property::new("Jam link").tip("The page of the game jam, if this is a jam game").wide().show(ui, |ui| {
                Field::line(&mut self.about.jam, "Jam link").hint("Such as itch.io/jam/forest-jam").width(f32::INFINITY).show(ui)
            });
        });
        Property::new("Notes").wide().show(ui, |ui| Field::lines(&mut self.known.notes, 3, "Notes").width(f32::INFINITY).show(ui));
        Property::new("Pinned")
            .tip("At the top of the list of projects")
            .wide()
            .show(ui, |ui| Tick::new(&mut self.known.pinned, "Pinned").bare().show(ui));
        small(ui, "Colour, notes and pin stay on this computer");
        ui.add_space(gap::L);
        tip::group_on_if(ui, is_there, &why, |ui| {
            self.game(ui);
            Fold::new("Folders: where each kind of file is saved").id("project_folders").show(ui, |ui| self.folders(ui));
        });
    }

    /// What Kiln does with the files that it makes for the game.
    fn game(&mut self, ui: &mut Ui) {
        let has_game = self.places.as_ref().is_some_and(|places| places.game.is_some());
        let about = &mut self.about;
        tip::group_on_if(ui, has_game, "The project has no game yet", |ui| {
            Property::new("Update on save")
                .tip("Updates the game's assets when you save in Kiln")
                .wide()
                .show(ui, |ui| Tick::new(&mut about.update_game_on_save, "Update on save").bare().show(ui));
            let is_on = about.update_game_on_save;
            Property::new("Game files in Git").tip("The files that Kiln makes for the game").wide().show(ui, |ui| {
            tip::group_on_if(ui, is_on, "Turn on updating the game first", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap::L;
                    let no = Round::new(&mut about.game_files_in_git, false, "No, made on each computer");
                    no.tip("Git leaves out the files that Kiln makes, and Kiln makes them again after a pull. Their Godot IDs and import settings are kept in kiln/game-files.jsonl, which stays in Git").show(ui);
                    let yes = Round::new(&mut about.game_files_in_git, true, "Yes");
                    yes.tip("Safest when someone builds or edits the game without Kiln").show(ui);
                });
            });
        });
        });
    }

    /// Where each kind of file is saved, and the kinds that the user added.
    fn folders(&mut self, ui: &mut Ui) {
        small(ui, "Empty uses the folder shown. Saved files are not moved.");
        let ProjectSettings { about, places, usual, .. } = self;
        let is_inside = |folder: &str| places.as_ref().is_none_or(|places| places.inside(plain(folder)).is_some());
        for (kind, usual) in KINDS.iter().zip(usual) {
            let mut folder = about.folders.get(kind.key).cloned().unwrap_or_default();
            let field = Property::new(kind.label)
                .wide()
                .show(ui, |ui| place(&mut folder, kind.label, &is_inside).hint(&**usual).width(f32::INFINITY).show(ui));
            if field.changed() {
                about.folders.insert(kind.key.into(), folder);
            }
        }
        let reset = Button::new("Use the usual folders again").on_if(about.folders.values().any(|folder| !folder.is_empty()));
        if reset.why_off("Each kind uses its usual folder").show(ui).clicked() {
            about.folders.clear();
        }
        ui.add_space(gap::S);
        small(ui, "Your own kinds");
        let mut gone = None;
        for (i, (name, folder)) in about.own_kinds.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap::M;
                Field::line(name, "Name of the kind").id(Id::unique(("own_kind", i))).hint("Name").width(NAMES_WIDEST).show(ui);
                place(folder, "Folder of the kind", &is_inside)
                    .hint("Folder in the project")
                    .width(ui.available_width() - ICON_BUTTON - gap::M)
                    .show(ui);
                if Button::icon(Icon::Delete, "Remove this kind").tip("Its files are not touched").show(ui).clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            about.own_kinds.remove(i);
        }
        if Button::new("Add a kind").with_icon(Icon::Plus).tip("It shows as a choice when you save into the project").show(ui).clicked() {
            about.own_kinds.push(Default::default());
        }
    }
}

/// The field of a folder, red when that is not in the project.
fn place<'a>(folder: &'a mut String, name: &'a str, is_inside: &impl Fn(&str) -> bool) -> Field<'a> {
    let is_wrong = !is_inside(folder);
    Field::line(folder, name).wrong(is_wrong).tip(if is_wrong { OUTSIDE } else { "" })
}

/// A small line that explains what is around it.
fn small(ui: &mut Ui, words: &str) {
    ui.add(Label::new(RichText::new(words).small().color(TEXT_MUTED)).wrap());
}

/// Puts a value in its place when it changed.
fn put<T: PartialEq + Clone>(old: &T, new: &T, place: &mut T) {
    if old != new {
        place.clone_from(new);
    }
}

/// Puts the folders that changed in their place, and leaves the others.
fn put_folders(old: &BTreeMap<String, String>, new: &BTreeMap<String, String>, place: &mut BTreeMap<String, String>) {
    for key in old.keys().chain(new.keys()).filter(|key| old.get(*key) != new.get(*key)) {
        match new.get(key) {
            Some(folder) => _ = place.insert(key.clone(), folder.clone()),
            None => _ = place.remove(key),
        }
    }
}

/// The same for the kinds that the user added.
fn put_kinds(old: &[(String, String)], new: &[(String, String)], place: &mut Vec<(String, String)>) {
    if *place == old {
        *place = new.to_vec();
        return;
    }
    place.retain(|kind| !old.contains(kind) || new.contains(kind));
    place.extend(new.iter().filter(|kind| !old.contains(kind)).cloned());
}

/// Whether Kiln has this project open.
fn is_open(known: &Known, kiln: &Requests) -> bool {
    kiln.project.is_some_and(|project| project.folder == known.folder)
}

/// Has git leave out the files that Kiln makes for the game, or not, as the project says now.
fn tell_git(folder: &Path) -> Result<(), String> {
    let project = Project::open(folder).map_err(|e| e.to_string())?;
    let Some(game) = Game::of(&project) else { return Ok(()) };
    game.keep_ids().map(|_| ()).map_err(|e| e.to_string())
}
