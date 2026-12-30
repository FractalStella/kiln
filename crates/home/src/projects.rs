//! The user's projects on Home: open one, pin it, or take it off the list.
use crate::home::{Home, heading};
use crate::work::Listed;
use egui::{Color32, Id, Label, RichText, ScrollArea, Ui, vec2};
use kiln_controls::list::row::{Part, Row};
use kiln_controls::menu::{self, Item};
use kiln_controls::scroll::beside_bar;
use kiln_controls::{Button, message, tip};
use kiln_game::game::name_in;
use kiln_look::colours::{DANGER, TEXT, TEXT_MUTED, WARNING};
use kiln_look::sizes::{ICON, ICON_BUTTON, ROW_TALL, gap};
use kiln_look::{Icon, states};
use kiln_project::list::Projects;
use kiln_project::project::Project;
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_window::{Level, Request, Requests};
use std::path::{Path, PathBuf};

impl Home {
    /// The list and the way to add to it. `fills`: it has the height of the window, so the list scrolls.
    pub(crate) fn column(&mut self, ui: &mut Ui, fills: bool, kiln: &mut Requests) {
        heading(ui, "Projects");
        let below = 3.0 * ICON_BUTTON + 2.0 * gap::S + gap::M;
        if fills {
            let most = (ui.available_height() - below).max(2.0 * ROW_TALL);
            ScrollArea::vertical().id_salt("kiln_home_projects").max_height(most).show(ui, |ui| self.rows(ui, kiln));
        } else {
            self.rows(ui, kiln);
        }
        ui.add_space(gap::M);
        // As wide as the rows, which keep their distance from the scroll bar.
        let width = if fills { beside_bar(ui, ui.available_width(), 0.0) } else { ui.available_width() };
        let new = Button::new("New project…").with_icon(Icon::Plus).width(width).tip("Makes one folder for a game and all its files");
        if new.on_if(self.choosing.is_none()).why_off("Choose the folder first").show(ui).clicked() {
            self.ask_new_project();
        }
        ui.add_space(gap::S);
        let (name, about) = if self.is_cloning() {
            ("Show the download…", "A project is being cloned from git")
        } else {
            ("Clone from Git…", "Downloads a repository and opens it as a project")
        };
        let clone = Button::new(name).with_icon(Icon::Import).width(width).tip(about);
        if clone.on_if(self.choosing.is_none()).why_off("Choose the folder first").show(ui).clicked() {
            self.ask_clone();
        }
        ui.add_space(gap::S);
        let add = Button::new("Open a folder…").with_icon(Icon::Folder).width(width);
        let add = add.tip("Opens a project, or makes one of a folder with your work. Kiln adds one small file to it");
        if add.on_if(self.choosing.is_none()).why_off("Choose the folder first").show(ui).clicked() {
            self.choosing = Some(Choose::folder("A folder to use as a project").ask(ui.ctx()));
        }
    }

    fn rows(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        ui.spacing_mut().item_spacing.y = gap::XS;
        let none = Row::new(Id::unique("kiln_home_no_project"), "No project").height(ROW_TALL).selected(kiln.project.is_none());
        let none = none.show(ui, |ui, part| dot(ui, &part, TEXT_MUTED)).row;
        states::focus_ring(ui, &none);
        if none.clicked() && kiln.project.is_some() {
            kiln.ask(Request::Project(None));
        }
        tip::titled(none, "No project", "For quick work. New files do not belong to a project");
        if self.has_no_list {
            message::note(ui, DANGER, "The list of projects could not be read");
            if Button::new("Try again").with_icon(Icon::Refresh).show(ui).clicked() {
                self.again = true;
            }
        }
        for one in self.projects.clone().iter() {
            self.row(ui, one, kiln);
        }
    }

    fn row(&mut self, ui: &mut Ui, one: &Listed, kiln: &mut Requests) {
        let (known, seen) = (&one.known, &one.seen);
        let [r, g, b] = known.colour;
        let version = seen.version.as_ref().filter(|version| **version != self.version);
        let is_newer = version.is_some_and(|version| *version > self.version);
        let row = Row::new(Id::unique(("kiln_home_project", &known.folder)), &known.name).height(ROW_TALL).selected(seen.is_open);
        let row = row.ink(if seen.is_there { TEXT } else { TEXT_MUTED }).show(ui, |ui, part| {
            dot(ui, &part, Color32::from_rgb(r, g, b));
            if matches!(part, Part::Marks) {
                if known.pinned {
                    kiln_controls::button::mark(ui, Icon::Pin, TEXT_MUTED);
                }
                if let Some(version) = version {
                    let ink = if is_newer { WARNING } else { TEXT_MUTED };
                    ui.add(Label::new(RichText::new(version.to_string()).small().color(ink)).selectable(false));
                }
            }
        });
        let row = row.row;
        states::focus_ring(ui, &row);
        if row.clicked() && !seen.is_open {
            if seen.is_there {
                kiln.ask(Request::Project(Some(known.folder.clone())));
            } else {
                kiln.say(Level::Warning, format!("The folder of {} is not there now", known.name));
            }
        }
        menu::right_click(&row, |ui| {
            let (icon, name) = if known.pinned { (Icon::Unpin, "Unpin") } else { (Icon::Pin, "Pin to the top") };
            if Item::new(name).icon(icon).show(ui).clicked() {
                self.change_projects(kiln, |list| {
                    if let Some(known) = list.find(&known.folder) {
                        known.pinned = !known.pinned;
                    }
                });
            }
            let forget = Item::new("Take off the list").icon(Icon::Minus).tip("Its folder and files stay as they are");
            if forget.on_if(!seen.is_open).why_off("It is open now. Open another one first").show(ui).clicked()
                && self.change_projects(kiln, |list| list.forget(&known.folder))
            {
                kiln.say(Level::Done, format!("{} is off the list. Its folder stays where it is", known.name));
            }
        });
        let mut about = known.folder.display().to_string();
        if !seen.is_there {
            about += "\nThis folder is not there now";
        }
        if let Some(version) = version {
            let what = if is_newer { "newer than this one. Update Kiln before you work on it" } else { "older than this one" };
            about += &format!("\nSaved last with Kiln {version}, {what}");
        }
        tip::titled(row, &known.name, &about);
    }

    /// Changes the list of projects. False when that could not be saved.
    pub(crate) fn change_projects(&mut self, kiln: &mut Requests, change: impl FnOnce(&mut Projects)) -> bool {
        self.again = true;
        let changed = Projects::change(&self.folders.state, change);
        if let Err(e) = &changed {
            kiln.say_more(Level::Error, "The list of projects could not be saved, so nothing changed", e.to_string());
        }
        changed.is_ok()
    }

    /// Opens the project that was made, or the folder that the user chose as one. The program calls it in every frame: the user can be in a module by
    /// the time they chose one.
    pub fn go_on(&mut self, kiln: &mut Requests) {
        self.made(kiln);
        self.cloned(kiln);
        let Some(folder) = Asked::answer(&mut self.choosing).and_then(|folders| folders.into_iter().next()) else { return };
        match adopt(&folder) {
            Ok(folder) => kiln.ask(Request::Project(Some(folder))),
            Err(e) => kiln.say_more(Level::Error, "This folder could not be made a project", e.to_string()),
        }
    }
}

/// The project that a folder is or belongs to, or a new one there, named like the folder.
fn adopt(folder: &Path) -> kiln_project::project::Result<PathBuf> {
    if let Some(project) = Project::folder_of(folder) {
        return Ok(project.into());
    }
    project_of(folder).map(|project| project.folder)
}

/// The project in exactly this folder, or a new one there, with the name of its game or else of the folder.
pub(crate) fn project_of(folder: &Path) -> kiln_project::project::Result<Project> {
    if Project::folder_of(folder) == Some(folder) {
        return Project::open(folder);
    }
    let own = || folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned());
    Project::create(folder, &name_in(folder).unwrap_or_else(own))
}

/// Draws the colour of a project before its name.
fn dot(ui: &mut Ui, part: &Part, ink: Color32) {
    if matches!(part, Part::Picture) {
        let (rect, _) = ui.allocate_exact_size(vec2(ICON, ICON), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), ICON / 4.0, ink);
    }
}
