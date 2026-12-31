//! The page itself: what is where, and what it knows from the disk.
use crate::arranged::Arranged;
use crate::clone::Cloning;
use crate::new_project::NewProject;
use crate::open_folder::Opening;
use crate::project_settings::{ProjectSettings, Telling};
use crate::tile::{Tile, grid};
use crate::work::{self, Files, Listed, Seen};
use egui::{Context, FontId, Label, Rect, RichText, ScrollArea, Stroke, Ui, UiBuilder, pos2, vec2};
use kiln_base::time::ago_since;
use kiln_controls::message::Card;
use kiln_controls::scroll::beside_bar;
use kiln_controls::{section, tip};
use kiln_look::colours::{ACCENT, SEPARATOR, TEXT, TEXT_MUTED};
use kiln_look::sizes::{BORDER, gap, text};
use kiln_look::{Icon, fonts};
use kiln_project::list::Known;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use kiln_system::background::{self, Job};
use kiln_window::{Kind, Level, Request, Requests};
use semver::Version;
use std::path::PathBuf;
use std::sync::Arc;

/// The file in `settings/`.
const FILE: &str = "home.json";
/// Narrower than this, the projects are below the modules instead of beside them.
const BESIDE_FROM: f32 = 760.0;
/// The width of the projects, at least and at most, and which part of the page they take between.
const COLUMN: (f32, f32) = (200.0, 310.0);
const COLUMN_SHARE: f32 = 0.16;
/// The page never gets wider than this.
const WIDEST: f32 = 1460.0;
/// The least width of a recent file, how many are in a row and how many there are.
const RECENT: f32 = 182.0;
const RECENT_ACROSS: usize = 4;
const RECENT_MOST: usize = 8;

/// What is said when the file was damaged.
const DAMAGED: &str = "Which modules are pinned or hidden on Home could not be read, so Kiln starts without that. The old file is kept";

/// What the folders of the projects say, and which project was open then.
type Looked = (Option<PathBuf>, Vec<(PathBuf, Seen)>);

pub struct Home {
    pub(crate) folders: Folders,
    /// The version of this Kiln.
    pub(crate) version: Version,
    /// None when the file could not even be opened: nothing can be saved then.
    kept: Option<Kept<Arranged>>,
    pub(crate) projects: Arc<Vec<Listed>>,
    /// The list of projects could not be read.
    pub(crate) has_no_list: bool,
    /// None until they were counted.
    pub(crate) files: Option<Files>,
    looking: Option<Job<Looked>>,
    counting: Option<Job<Files>>,
    /// The list, the folders of the projects, and the files are to be read again.
    pub(crate) again: bool,
    look_again: bool,
    count_again: bool,
    /// The project and the files opened last that were read.
    project: Option<PathBuf>,
    recent: Vec<PathBuf>,
    /// Kiln's window was the one in front.
    was_in_front: bool,
    /// The last pass that drew Home.
    drawn: Option<u64>,
    /// The id of the module that the user drags.
    pub(crate) dragged: Option<&'static str>,
    pub(crate) opening: Option<Opening>,
    /// The project that was open when the user chose that folder.
    pub(crate) opening_from: Option<PathBuf>,
    pub(crate) new_project: Option<NewProject>,
    pub(crate) clone: Option<Cloning>,
    pub(crate) settings: Option<ProjectSettings>,
    /// The project that the user is asked about before it leaves the list.
    pub(crate) taking_off: Option<Known>,
    /// One that leaves the list as soon as it is closed.
    pub(crate) leaving_list: Option<Known>,
    pub(crate) telling: Telling,
    /// The projects whose git is told next.
    pub(crate) to_tell: Vec<PathBuf>,
}

impl Home {
    /// Home of the Kiln with this version. The second value is what went wrong, in words and as the system said it.
    pub fn open(folders: Folders, version: Version) -> (Home, Option<(String, String)>) {
        let (kept, trouble) = match Kept::open(folders.settings.join(FILE)) {
            Ok(Loaded { value, damaged }) => (Some(value), damaged.map(|old| (DAMAGED.into(), old.display().to_string()))),
            Err(e) => (None, Some(("Which modules are pinned or hidden on Home cannot be read".into(), e.to_string()))),
        };
        let home = Home {
            folders,
            version,
            kept,
            projects: Arc::default(),
            has_no_list: false,
            files: None,
            looking: None,
            counting: None,
            again: true,
            look_again: false,
            count_again: false,
            project: None,
            recent: vec![],
            was_in_front: true,
            drawn: None,
            dragged: None,
            opening: None,
            opening_from: None,
            new_project: None,
            clone: None,
            settings: None,
            taking_off: None,
            leaving_list: None,
            telling: None,
            to_tell: vec![],
        };
        (home, trouble)
    }

    /// Which modules are pinned and hidden.
    pub fn arranged(&self) -> Arc<Arranged> {
        self.kept.as_ref().map(Kept::get).unwrap_or_default()
    }

    /// Pins or hides, and says so when that could not be saved.
    pub(crate) fn arrange(&self, kiln: &mut Requests, change: impl FnOnce(&mut Arranged)) {
        let changed = match &self.kept {
            Some(kept) => kept.change(change).map_err(|e| e.to_string()),
            None => Err(format!("{FILE} could not be read when Kiln started")),
        };
        if let Err(why) = changed {
            kiln.say_more(Level::Error, "Which modules are pinned or hidden could not be saved, so nothing changed", why);
        }
    }

    /// Draws the page with these modules. `behind` draws what is behind the modules and files, but not behind the projects.
    pub fn show(&mut self, ui: &mut Ui, kinds: &[&'static Kind], behind: impl FnOnce(&Ui), kiln: &mut Requests) {
        self.read(ui.ctx(), kinds, kiln);
        self.new_project_window(ui.ctx());
        self.clone_window(ui.ctx());
        let whole = ui.max_rect();
        let is_beside = whole.width() >= BESIDE_FROM;
        let mut page = whole;
        if is_beside {
            let width = (whole.width() * COLUMN_SHARE).clamp(COLUMN.0, COLUMN.1);
            let (column, rest) = whole.split_left_right_at_x(whole.left() + width);
            page = rest;
            ui.painter().vline(column.right(), column.y_range(), Stroke::new(BORDER, SEPARATOR));
            ui.scope_builder(UiBuilder::new().max_rect(column.shrink(gap::L)), |ui| self.column(ui, true, kiln));
        }
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(page).id_salt("kiln_home_page"));
        ui.set_clip_rect(page.intersect(ui.clip_rect()));
        behind(ui);
        ScrollArea::vertical().id_salt("kiln_home").auto_shrink(false).show(ui, |ui| {
            let room = beside_bar(ui, ui.available_width(), gap::XXL);
            let width = (room - gap::XXL).min(WIDEST);
            let left = page.left() + gap::XXL + (room - gap::XXL - width) / 2.0;
            let top = ui.cursor().top() + gap::L;
            let inside = Rect::from_min_max(pos2(left, top), pos2(left + width, f32::INFINITY));
            ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
                self.title(ui);
                if kinds.is_empty() {
                    nothing(ui, page, kiln);
                } else {
                    self.modules(ui, kinds, kiln);
                    self.recent(ui, kinds, kiln);
                }
                if !is_beside {
                    self.column(ui, false, kiln);
                }
                ui.add_space(gap::L);
            });
        });
    }

    /// The question at the top, and the first line of the user's notes about the project.
    fn title(&self, ui: &mut Ui) {
        ui.add(Label::new(RichText::new("What are you making?").font(FontId::new(text::DISPLAY, fonts::display())).color(TEXT)).wrap());
        let known = self.projects.iter().find(|one| one.seen.is_open);
        if let Some(note) = known.and_then(|one| one.known.notes.lines().next()).filter(|note| !note.trim().is_empty()) {
            ui.add(Label::new(RichText::new(note).color(TEXT_MUTED)).truncate());
        }
        ui.add_space(gap::L);
    }

    /// The files that were worked on last.
    fn recent(&self, ui: &mut Ui, kinds: &[&'static Kind], kiln: &mut Requests) {
        let Some(files) = self.files.as_ref().filter(|files| !files.newest.is_empty()) else { return };
        heading(ui, "Recent files");
        let places = grid(ui, files.newest.len(), RECENT, RECENT_ACROSS);
        for ((file, when), rect) in files.newest.iter().zip(places) {
            let Some(kind) = work::opener(file, kinds) else { continue };
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            let about = format!("{}, {}", kind.name, ago_since(*when));
            let tile = Tile { kind, name: &name, about: Some(&about), keys: "" };
            let resp = tile.show(ui, rect, ui.scope_id().with(("recent", file)));
            if resp.clicked() {
                kiln.ask(Request::Open(file.clone()));
            }
            tip::titled(resp, &file.file_name().unwrap_or_default().to_string_lossy(), &file.display().to_string());
        }
        if files.is_cut {
            ui.label(RichText::new("This folder is very large, so not all of its files are counted").color(TEXT_MUTED));
        }
        ui.add_space(gap::L);
    }

    /// Reads what the disk says: when Home comes into sight, when Kiln comes to the front again (other programs change files
    /// too), and when the project, the files opened last or the list of projects changed. What was known shows until then.
    fn read(&mut self, ctx: &Context, kinds: &[&'static Kind], kiln: &mut Requests) {
        let pass = ctx.cumulative_pass_nr();
        if self.drawn.replace(pass).is_none_or(|drawn| drawn + 1 < pass) {
            self.again = true;
            self.dragged = None;
            // An import can have changed it.
            match self.kept.as_ref().map(Kept::look_again) {
                Some(Ok(Some(old))) => kiln.say_more(Level::Warning, DAMAGED, old.display().to_string()),
                Some(Err(e)) => {
                    kiln.say_more(Level::Warning, "Which modules are pinned or hidden on Home could not be read", e.to_string())
                }
                Some(Ok(None)) | None => {}
            }
        }
        let is_in_front = ctx.input(|i| i.focused);
        let was_in_front = std::mem::replace(&mut self.was_in_front, is_in_front);
        self.again |= is_in_front && !was_in_front;
        if self.recent != kiln.recent {
            self.recent = kiln.recent.to_vec();
            self.count_again = true;
        }
        let project = kiln.project.map(|project| project.folder.clone());
        if project != self.project {
            self.project = project;
            // What is known about files, or is being counted now, belongs to the project before.
            (self.files, self.counting, self.again) = (None, None, true);
            Arc::make_mut(&mut self.projects).iter_mut().for_each(|one| one.seen.is_open = false);
        }
        if std::mem::take(&mut self.again) {
            match work::projects(&self.folders.state, &self.projects, self.project.as_deref()) {
                Ok(projects) => (self.projects, self.has_no_list) = (projects.into(), false),
                Err(e) => {
                    self.has_no_list = true;
                    kiln.say_more(Level::Error, "The list of projects could not be read", e.to_string());
                }
            }
            (self.look_again, self.count_again) = (true, true);
        }
        self.look(ctx);
        self.count(ctx, kinds);
    }

    /// Looks at the folders of the projects on a thread.
    fn look(&mut self, ctx: &Context) {
        if let Some(Some((open, seen))) = background::take(&mut self.looking) {
            for (folder, mut seen) in seen {
                let Some(one) = Arc::make_mut(&mut self.projects).iter_mut().find(|one| one.known.folder == folder) else { continue };
                if open != self.project {
                    seen.is_open = one.seen.is_open;
                }
                one.seen = seen;
            }
        }
        if self.look_again && self.looking.is_none() {
            self.look_again = false;
            let (wake, open) = (ctx.clone(), self.project.clone());
            let folders: Vec<_> = self.projects.iter().map(|one| one.known.folder.clone()).collect();
            let look = move || {
                let seen = folders.into_iter().map(|folder| (folder.clone(), work::look(&folder, open.as_deref()))).collect();
                (open, seen)
            };
            self.looking = Some(background::start(move || wake.request_repaint(), look));
        }
    }

    /// Counts the files on a thread of its own: neither that nor a project that cannot be reached holds up the other.
    fn count(&mut self, ctx: &Context, kinds: &[&'static Kind]) {
        if let Some(Some(files)) = background::take(&mut self.counting) {
            self.files = Some(files);
        }
        if self.count_again && self.counting.is_none() {
            self.count_again = false;
            let (wake, project, recent, kinds) = (ctx.clone(), self.project.clone(), self.recent.clone(), kinds.to_vec());
            let count = move || match project {
                Some(folder) => work::files(&folder, &kinds, &recent, RECENT_MOST),
                None => work::opened_last(&recent, &kinds, RECENT_MOST),
            };
            self.counting = Some(background::start(move || wake.request_repaint(), count));
        }
    }
}

/// A heading of the page.
pub(crate) fn heading(ui: &mut Ui, title: &str) {
    section::title(ui, title);
    ui.add_space(gap::S);
}

/// What shows while this Kiln has no modules to show.
fn nothing(ui: &mut Ui, page: Rect, kiln: &mut Requests) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), (page.height() / 2.0).max(200.0)), egui::Sense::hover());
    let card = Card::new(Icon::Flame, ACCENT, "Nothing here yet", "The modules of Kiln come back one after the other.");
    if card.action_with_icon(Icon::Search, "Search").show(ui, rect).is_some() {
        kiln.ask(Request::Search);
    }
}
