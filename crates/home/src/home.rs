//! The page itself: what is where, and what it knows from the disk.
use crate::arranged::Arranged;
use crate::tile::{Tile, grid};
use crate::work::{self, Files, Listed, MOST};
use egui::{Context, FontId, Label, Rect, RichText, ScrollArea, Stroke, Ui, UiBuilder, pos2, vec2};
use kiln_base::time::ago_since;
use kiln_controls::message::Card;
use kiln_controls::scroll::beside_bar;
use kiln_look::colours::{ACCENT, SEPARATOR, TEXT, TEXT_MUTED};
use kiln_look::sizes::{BORDER, gap, text};
use kiln_look::{Icon, fonts};
use kiln_saving::Asked;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use kiln_system::background::{self, Job};
use kiln_window::{Kind, Level, Request, Requests};
use semver::Version;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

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

/// What was read from the disk.
type Read = (std::io::Result<Vec<Listed>>, Files);

pub struct Home {
    pub(crate) folders: Folders,
    /// The version of this Kiln.
    pub(crate) version: Version,
    /// None when the file could not even be opened: nothing can be saved then.
    kept: Option<Kept<Arranged>>,
    /// None until they were read.
    pub(crate) projects: Option<Arc<Vec<Listed>>>,
    pub(crate) files: Option<Files>,
    reading: Option<Job<Read>>,
    /// What was read is old.
    pub(crate) again: bool,
    /// The folder of the project that was read.
    project: Option<PathBuf>,
    /// The last pass that drew Home.
    drawn: Option<u64>,
    /// The id of the module that the user drags.
    pub(crate) dragged: Option<&'static str>,
    pub(crate) choosing: Option<Asked>,
}

impl Home {
    /// Home of the Kiln with this version. The second value is what went wrong, in words and as the system said it.
    pub fn open(folders: Folders, version: Version) -> (Home, Option<(String, String)>) {
        let (kept, trouble) = match Kept::open(folders.settings.join(FILE)) {
            Ok(Loaded { value, damaged }) => {
                let words = "Which modules are pinned on Home could not be read, so Kiln starts without that. The old file is kept";
                (Some(value), damaged.map(|old| (words.into(), old.display().to_string())))
            }
            Err(e) => (None, Some(("Which modules are pinned on Home cannot be read".into(), e.to_string()))),
        };
        let home = Home {
            folders,
            version,
            kept,
            projects: None,
            files: None,
            reading: None,
            again: true,
            project: None,
            drawn: None,
            dragged: None,
            choosing: None,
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
            kiln.say_more(Level::Error, "This could not be saved, so nothing changed", why);
        }
    }

    /// Draws the page with these modules. `behind` draws what is behind the modules and files, but not behind the projects.
    pub fn show(&mut self, ui: &mut Ui, kinds: &[&'static Kind], behind: impl FnOnce(&Ui), kiln: &mut Requests) {
        self.read(ui.ctx(), kinds, kiln);
        self.chosen(kiln);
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
                self.title(ui, kiln);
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
    fn title(&self, ui: &mut Ui, kiln: &Requests) {
        ui.add(Label::new(RichText::new("What are you making?").font(FontId::new(text::DISPLAY, fonts::display())).color(TEXT)).wrap());
        let open = kiln.project.map(|project| &project.folder);
        let known = self.projects.iter().flat_map(|list| list.iter()).find(|one| Some(&one.known.folder) == open);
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
            let Some(kind) = work::maker(file, kinds) else { continue };
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            let about = format!("{}, {}", kind.name, ago_since(*when));
            let tile = Tile { kind, name: &name, about: Some(&about), keys: "" };
            let resp = tile.show(ui, rect, ui.scope_id().with(("recent", file)));
            if resp.clicked() {
                kiln.ask(Request::Open(file.clone()));
            }
            resp.on_hover_text(file.display().to_string());
        }
        if files.is_cut {
            ui.label(RichText::new(format!("Only the first {MOST} files are counted")).color(TEXT_MUTED));
        }
        ui.add_space(gap::L);
    }

    /// Reads the projects and the files on a thread: when Home comes into sight, and when something changed. What was known
    /// shows until then.
    fn read(&mut self, ctx: &Context, kinds: &[&'static Kind], kiln: &mut Requests) {
        let pass = ctx.cumulative_pass_nr();
        if self.drawn.replace(pass).is_none_or(|drawn| drawn + 1 < pass) {
            self.again = true;
            self.dragged = None;
            // An import can have changed it.
            if let Some(Err(e)) = self.kept.as_ref().map(Kept::look_again) {
                kiln.say_more(Level::Warning, "Which modules are pinned on Home could not be read", e.to_string());
            }
        }
        let project = kiln.project.map(|project| project.folder.clone());
        if project != self.project {
            self.project = project.clone();
            // What is known about files, or is being read now, belongs to the project before.
            (self.files, self.reading, self.again) = (None, None, true);
        }
        if let Some(done) = background::take(&mut self.reading) {
            match done {
                Some((Ok(projects), files)) => (self.projects, self.files) = (Some(projects.into()), Some(files)),
                Some((Err(e), files)) => {
                    self.files = Some(files);
                    kiln.say_more(Level::Error, "The list of projects could not be read", e.to_string());
                }
                None => {}
            }
        }
        if self.again && self.reading.is_none() {
            self.again = false;
            let (wake, state, kinds) = (ctx.clone(), self.folders.state.clone(), kinds.to_vec());
            let recent = kiln.recent.to_vec();
            let read = move || {
                let files = match project {
                    Some(folder) => work::files(&folder, &kinds, RECENT_MOST),
                    None => opened_last(recent, &kinds),
                };
                (work::projects(&state), files)
            };
            self.reading = Some(background::start(move || wake.request_repaint(), read));
        }
    }
}

/// Without a project: the files that were open last and are still there.
fn opened_last(recent: Vec<PathBuf>, kinds: &[&'static Kind]) -> Files {
    let there = |file: PathBuf| {
        let when = std::fs::metadata(&file).ok()?.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        work::maker(&file, kinds).map(|_| (file, when))
    };
    Files { newest: recent.into_iter().filter_map(there).take(RECENT_MOST).collect(), ..Files::default() }
}

/// A heading of the page.
pub(crate) fn heading(ui: &mut Ui, title: &str) {
    ui.add(Label::new(RichText::new(title).font(FontId::new(text::BODY, fonts::medium())).color(TEXT)).selectable(false));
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
