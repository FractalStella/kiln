//! Starting Kiln, changing to another project, and finding again what was open.
use crate::copies::{Copies, left_in};
use crate::messages::{Level, Messages};
use crate::open::OpenList;
use crate::window::{KilnWindow, Program, Remembered};
use crate::zoom;
use egui::{Color32, Context};
use kiln_commands::{Fixed, Keys};
use kiln_project::list::Projects;
use kiln_project::project::Project;
use kiln_project::session::Session;
use kiln_settings::favourites::Favourites;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use std::io::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The folder of the window in `state/`, and its files.
const FOLDER: &str = "window";
const REMEMBERED: &str = "window.json";
const SESSION: &str = "session.json";
const COPIES: &str = "unsaved";

/// Gives what was read. A file that was damaged, or that could not be read at all, becomes a message.
fn read<T>(loaded: Result<Loaded<T>>, what: &str, messages: &mut Messages) -> Option<T> {
    match loaded {
        Ok(loaded) => {
            if let Some(old) = loaded.damaged {
                let words = format!("{what} could not be read, so Kiln starts without it. The old file is kept");
                messages.say(Level::Warning, words, Some(old.display().to_string()));
            }
            Some(loaded.value)
        }
        Err(e) => {
            messages.say(Level::Error, format!("{what} cannot be used"), Some(e.to_string()));
            None
        }
    }
}

impl KilnWindow {
    /// Starts Kiln: with the project and the files that were open last. `folders` are those of the user.
    pub fn start(ctx: &Context, folders: Folders, program: Box<dyn Program>) -> KilnWindow {
        let mut messages = Messages::default();
        if let Some(keys) = read(Keys::open(&folders), "Your keys", &mut messages) {
            keys.share(ctx);
        }
        let place = folders.state.join(FOLDER);
        let kept = read(Kept::<Remembered>::open(place.join(REMEMBERED)), "The tabs and windows", &mut messages);
        let favourites = read(Favourites::open(&folders, "kiln"), "Your favourite modules", &mut messages);
        let left = left_in(&place.join(COPIES));
        let copies = Copies::begin(&place.join(COPIES))
            .map_err(|e| messages.say(Level::Error, "Kiln cannot make safety copies. Save often", Some(e.to_string())))
            .ok();
        let remembered = kept.as_ref().map(|kept| (*kept.get()).clone()).unwrap_or_default();
        if remembered.zoom > 0.0 {
            zoom::set(ctx, (remembered.zoom * 100.0).round() as u32);
        }
        // egui has keys of its own for it, which modules use for something else.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        // In every window, also those of panels, which this folder does not draw.
        ctx.on_begin_pass(
            "kiln_everywhere",
            Arc::new(|ctx| {
                if Fixed::Fullscreen.pressed(ctx) {
                    let is_full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_full));
                }
                zoom::hear(ctx);
            }),
        );
        let now = Instant::now();
        let mut window = KilnWindow {
            program,
            open: OpenList::default(),
            messages,
            project: None,
            project_colour: Color32::TRANSPARENT,
            remembered: Remembered { order: crate::order::Order { open: vec![], ..remembered.order }, ..remembered },
            kept,
            favourites,
            session: Session::default(),
            search: None,
            help: None,
            page_of_messages: false,
            over: None,
            choosing: None,
            placing: None,
            saving: vec![],
            placing_single: None,
            naming: None,
            leaving: None,
            which: None,
            renaming: None,
            copies,
            copied_at: Some(now),
            left,
            brought_back: vec![],
            looked_at: now,
            stamps: None,
            may_close: false,
            restarts: false,
            title: String::new(),
            middle: 0.0,
            folders,
        };
        let last = read(Projects::load(&window.folders.state), "The list of projects", &mut window.messages).and_then(|list| list.last);
        // One whose disk is not there now is not a mistake of the user, and there is Home to choose another.
        window.enter(last.filter(|folder| folder.is_dir()), ctx);
        window
    }

    /// Closes everything and opens the project in this folder, or none. The old one stays open when the new one cannot be.
    pub(crate) fn change_project(&mut self, folder: Option<PathBuf>, ctx: &Context) {
        if let Some(Err(e)) = folder.as_deref().map(Project::open) {
            let folder = folder.unwrap_or_default();
            return self.fail(format!("{} could not be opened", crate::files::name_of(&folder)), format!("{}\n{e}", folder.display()));
        }
        self.remember_session();
        let all: Vec<_> = self.open.all().iter().map(|opened| opened.id).collect();
        all.into_iter().for_each(|id| self.close_now(id));
        self.enter(folder, ctx);
    }

    /// Opens a project when nothing is open, with what was open in it.
    fn enter(&mut self, folder: Option<PathBuf>, ctx: &Context) {
        self.project = None;
        if let Some(folder) = folder {
            match Project::open(&folder) {
                Ok(project) => self.project = Some(project),
                Err(e) => self.fail(format!("{} could not be opened", crate::files::name_of(&folder)), e),
            }
        }
        let changed = Projects::change(&self.folders.state, |list| {
            if let Some(project) = &self.project {
                list.add(project);
            }
            list.last = self.project.as_ref().map(|project| project.folder.clone());
        });
        let list = read(changed, "The list of projects", &mut self.messages);
        self.project_colour = self.colour_in(list);
        self.program.project_changed(self.project.as_ref());
        self.session = match &self.project {
            Some(project) => project.session().unwrap_or_default(),
            None => Session::read(&self.own_session(), Path::new("")),
        };
        self.open_session(ctx);
    }

    /// The colour that the user gave the open project.
    fn colour_in(&self, list: Option<Projects>) -> Color32 {
        let known = self.project.as_ref().and_then(|project| list?.find(&project.folder).map(|known| known.colour));
        known.map_or(Color32::TRANSPARENT, |[r, g, b]| Color32::from_rgb(r, g, b))
    }

    /// Reads the settings of the open project again. It stays as it was when that fails.
    pub(crate) fn look_at_project(&mut self) {
        let Some(project) = &mut self.project else { return };
        match Project::open(&project.folder) {
            Ok(now) => *project = now,
            Err(e) => return self.fail("The settings of the project could not be read", e),
        }
        if let Some(list) = read(Projects::load(&self.folders.state), "The list of projects", &mut self.messages) {
            self.project_colour = self.colour_in(Some(list));
        }
    }

    /// Where what was open is kept while there is no project.
    fn own_session(&self) -> PathBuf {
        self.folders.state.join(FOLDER).join(SESSION)
    }

    /// Opens what was open.
    fn open_session(&mut self, ctx: &Context) {
        let session = self.session.clone();
        let mut ids = Vec::new();
        for (kind, file) in &session.open {
            // A module that this Kiln does not have, or a file that is gone, is not worth a message at every start.
            let is_there = self.kind(kind).is_some() && file.as_ref().is_none_or(|file| file.is_file());
            let id = is_there.then(|| self.open_empty(kind, ctx)).flatten();
            let id = id.filter(|id| {
                let is_read = file.as_ref().is_none_or(|file| self.read(*id, file, ctx));
                if !is_read {
                    self.close_now(*id);
                }
                is_read
            });
            ids.push(id);
        }
        for id in session.away.iter().filter_map(|at| *ids.get(*at)?) {
            self.move_out(id);
        }
        self.open.show(session.active.and_then(|at| *ids.get(at)?));
    }

    /// Writes down what is open, when that changed.
    pub(crate) fn remember_session(&mut self) {
        let mut session = Session::default();
        // In the order of the tabs, which is the one they open in.
        for kind in &self.remembered.order.open {
            for opened in self.open.of(kind) {
                let at = session.open.len();
                session.open.push((kind.clone(), opened.file.clone()));
                if opened.away {
                    session.away.push(at);
                }
                if self.open.shown().is_some_and(|shown| shown.id == opened.id) {
                    session.active = Some(at);
                }
            }
        }
        if session == self.session {
            return;
        }
        let saved = match &self.project {
            Some(project) => project.save_session(&session),
            None => session.save(&self.own_session(), Path::new("")),
        };
        self.session = session;
        if let Err(e) = saved {
            self.fail("Kiln cannot remember which files are open", e);
        }
    }
}
