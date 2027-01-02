//! Starting Kiln, changing to another project, and coming back to where the user was.
use crate::copies::{Copies, left_in};
use crate::disk::{self, Scan};
use crate::messages::{Level, Messages};
use crate::open::{OpenProject, grid_id};
use crate::views::{KeptViews, View};
use crate::window::{KilnWindow, Page, Program, Remembered, project_of};
use crate::zoom;
use egui::{Color32, Context};
use kiln_commands::{Fixed, Keys};
use kiln_nodes::id::Id;
use kiln_project::list::Projects;
use kiln_project::project::Project;
use kiln_settings::favourites::Favourites;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use kiln_system::background::{self, Job};
use semver::Version;
use std::collections::BTreeSet;
use std::io::Result;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// The folder of the window in `state/`, and its files.
const FOLDER: &str = "window";
const REMEMBERED: &str = "window.json";
const COPIES: &str = "unsaved";
/// The folder for the notes about files that are in no project, the same for all of them.
const ALONE: &str = "alone";

/// A project that is being read, or a file without one.
pub(crate) struct Opening {
    pub project: Project,
    /// The file that is opened instead, as in [`OpenProject`].
    pub alone: Option<PathBuf>,
    grid: Id,
    job: Option<Job<Result<Scan>>>,
}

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

/// The folders of the user, for a module that keeps something for all projects. Kiln's window has them as soon as it starts.
pub fn folders_of(ctx: &Context) -> Option<Folders> {
    ctx.data(|data| data.get_temp(egui::Id::NULL))
}

/// The version of this Kiln, for a module that writes files of its own.
pub fn version_of(ctx: &Context) -> Option<Version> {
    ctx.data(|data| data.get_temp(egui::Id::NULL))
}

impl KilnWindow {
    /// Starts Kiln: on Home, with the project that was open last behind it. `folders` are those of the user.
    pub fn start(ctx: &Context, folders: Folders, program: Box<dyn Program>) -> KilnWindow {
        let mut messages = Messages::default();
        ctx.data_mut(|data| data.insert_temp(egui::Id::NULL, folders.clone()));
        ctx.data_mut(|data| data.insert_temp(egui::Id::NULL, program.version()));
        if let Some(keys) = read(Keys::open(&folders), "Your keys", &mut messages) {
            keys.share(ctx);
        }
        let place = folders.state.join(FOLDER);
        let kept = read(Kept::<Remembered>::open(place.join(REMEMBERED)), "The files that were open last", &mut messages);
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
            page: Page::Home,
            before: Page::Home,
            screens: vec![],
            open: None,
            opening: None,
            then: vec![],
            views: vec![View::new(0)],
            last_view: 0,
            closed: BTreeSet::new(),
            kept_views: (KeptViews::default(), now),
            keeps_views: true,
            messages,
            project_colour: Color32::TRANSPARENT,
            remembered,
            kept,
            favourites,
            search: None,
            help: None,
            page_of_messages: false,
            over: None,
            choosing: None,
            single: None,
            leaving: None,
            wanted: None,
            templates: Default::default(),
            copies,
            copied_at: Some(now),
            left,
            bringing: None,
            brought_back: vec![],
            looked_at: now,
            stamps: None,
            finding: None,
            was_in_front: true,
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

    /// Closes the project and opens the one in this folder, or none. The old one stays when the new one cannot be opened.
    pub(crate) fn change_project(&mut self, folder: Option<PathBuf>, ctx: &Context) {
        if let Some(Err(e)) = folder.as_deref().map(Project::open) {
            let folder = folder.unwrap_or_default();
            self.then.clear();
            return self.fail(format!("{} could not be opened", crate::files::name_of(&folder)), format!("{}\n{e}", folder.display()));
        }
        self.close_open(ctx);
        self.page = if folder.is_some() { Page::Canvas } else { Page::Home };
        self.enter(folder, ctx);
    }

    /// Closes the project and opens a file that is in none. The old one stays when the file cannot be read, which does not matter
    /// when work `comes_back` after a crash: that has all of it.
    pub(crate) fn change_to_file(&mut self, file: PathBuf, comes_back: bool, ctx: &Context) {
        let name = crate::files::name_of(&file);
        let Some(kind) = self.program.kinds().iter().copied().find(|kind| kind.opens(&file)) else {
            return self.say(Level::Info, format!("No module opens {name}"));
        };
        if let Some(files) = kind.files.filter(|_| !comes_back)
            && let Err(e) = disk::look(&files, &file, None)
        {
            self.then.clear();
            return self.fail(format!("{name} could not be opened"), format!("{}\n{e}", file.display()));
        }
        self.close_open(ctx);
        // What was asked meanwhile is done once this is open.
        let then = std::mem::take(&mut self.then);
        self.enter(None, ctx);
        (self.then, self.page) = (then, Page::Canvas);
        // Beside the file of the user goes only what it was before the last save.
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        let project = Project::stand_in(self.folders.state.join(FOLDER).join(ALONE), &stem);
        let (grid, old, wake, of_thread) = (grid_id(&project), project.clone(), ctx.clone(), file.clone());
        let job = background::start(move || wake.request_repaint(), move || Ok(disk::scan_file(grid, kind, of_thread)));
        // The pictures are only for a big canvas. Nobody waits for it.
        drop(background::start(|| {}, move || old.tidy_backups().and(old.clear_cache())));
        self.opening = Some(Opening { project, alone: Some(file), grid, job: Some(job) });
    }

    /// Closes what is open. Nothing is asked.
    fn close_open(&mut self, ctx: &Context) {
        self.keep_views(ctx, true);
        // What was not saved is thrown away on purpose: its safety copy too.
        self.copied_at = None;
        if let Some(open) = self.open.take() {
            for kind in open.modules.kinds() {
                self.program.closed(kind);
            }
        }
        (self.views, self.closed) = (vec![View::new(0)], BTreeSet::new());
        (self.stamps, self.finding, self.wanted) = (None, None, None);
    }

    /// Begins to open a project when none is open.
    fn enter(&mut self, folder: Option<PathBuf>, ctx: &Context) {
        self.opening = None;
        let project = folder.and_then(|folder| match Project::open(&folder) {
            Ok(project) => Some(project),
            Err(e) => {
                self.fail(format!("{} could not be opened", crate::files::name_of(&folder)), e);
                None
            }
        });
        let changed = Projects::change(&self.folders.state, |list| {
            if let Some(project) = &project {
                list.add(project);
                list.latest = Some(project.folder.clone());
            }
            list.last = project.as_ref().map(|project| project.folder.clone());
        });
        if let Some(project) = project {
            let (grid, kinds) = (grid_id(&project), self.program.kinds().to_vec());
            let (of_thread, wake) = (project.clone(), ctx.clone());
            let job = background::start(move || wake.request_repaint(), move || disk::scan(&of_thread, grid, &kinds));
            let old = project.clone();
            // Nobody waits for it, and what it cannot delete stays for the next time.
            drop(background::start(|| {}, move || old.tidy_backups()));
            self.opening = Some(Opening { project, alone: None, grid, job: Some(job) });
        } else {
            self.then.clear();
        }
        let list = read(changed, "The list of projects", &mut self.messages);
        self.project_colour = self.colour_in(list);
        self.program.project_changed(project_of(&self.open, &self.opening));
    }

    /// Opens the project once it was read, and does what waited for it.
    pub(crate) fn finish_opening(&mut self, ctx: &Context) {
        let Some(scan) = self.opening.as_mut().and_then(|opening| background::take(&mut opening.job)) else { return };
        let Some(Opening { project, alone, grid, .. }) = self.opening.take() else { return };
        let mut scan = scan.unwrap_or_else(|| Err(std::io::Error::other("a module stopped while its files were read")));
        if alone.is_some()
            && let Ok(found) = scan.as_mut().map(|scan| &mut scan.found)
            && let Some(failed) = found.pop_if(|found| found.look.is_err())
            // Work that comes back does not need the file that it is of.
            && self.bringing.is_none()
            && let Err(e) = failed.look
        {
            scan = Err(e);
        }
        match scan {
            Ok(scan) => self.open = Some(OpenProject::new((project, alone), grid, scan, ctx, self.program.kinds())),
            Err(e) => {
                self.then.clear();
                self.page = Page::Home;
                self.program.project_changed(None);
                return self.fail(format!("{} could not be opened", project.about.name), e);
            }
        }
        if let Some(file) = self.alone().cloned() {
            self.is_recent(&file);
            let canvases = self.open.iter().flat_map(|open| open.documents.keys().filter_map(|id| open.boards.get(id)));
            let count = canvases.map(|board| board.canvases.len()).sum::<usize>();
            if count > 1 {
                let words =
                    format!("{} has {count} canvases. One shows here, and the search finds the others", crate::files::name_of(&file));
                self.say(Level::Info, words);
            }
        } else {
            self.open_views();
        }
        self.take_asks(ctx, None);
        if let Some(left) = self.bringing.take() {
            self.bring_back(left, ctx);
        }
        for (request, place) in std::mem::take(&mut self.then) {
            self.run(request, ctx, place);
        }
    }

    /// The project that was open last and is still there.
    pub(crate) fn latest_project(&self) -> Option<PathBuf> {
        Projects::load(&self.folders.state).ok()?.value.latest.filter(|folder| folder.is_dir())
    }

    /// The colour that the user gave the open project.
    fn colour_in(&self, list: Option<Projects>) -> Color32 {
        let known = self.project().and_then(|project| list?.find(&project.folder).map(|known| known.colour));
        known.map_or(Color32::TRANSPARENT, |[r, g, b]| Color32::from_rgb(r, g, b))
    }

    /// Reads the settings of the open project again. It stays as it was when that fails.
    pub(crate) fn look_at_project(&mut self) {
        let Some(project) = self.open.as_mut().filter(|open| open.alone.is_none()).map(|open| &mut open.project) else { return };
        match Project::open(&project.folder) {
            Ok(now) => *project = now,
            Err(e) => return self.fail("The settings of the project could not be read", e),
        }
        if let Some(list) = read(Projects::load(&self.folders.state), "The list of projects", &mut self.messages) {
            self.project_colour = self.colour_in(Some(list));
        }
    }
}
