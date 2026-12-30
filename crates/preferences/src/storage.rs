//! The page "Storage": how much room each of Kiln's folders takes, and what can go.
use egui::{Label, Rect, RichText, Sense, Ui, vec2};
use kiln_base::text::{count, size_text};
use kiln_controls::{Answer, Button, dialog, section, tip};
use kiln_downloads::tools;
use kiln_look::Icon;
use kiln_look::colours::{BAR, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::gap;
use kiln_project::list::Projects;
use kiln_settings::folders::Folders;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Requests};
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// The bar of all that Kiln keeps, and the seam between two parts of it.
const BAR_HIGH: f32 = 8.0;
const SEAM: f32 = 1.0;
/// The start of the name of a folder where something is deleted.
const WORK: &str = ".work-";

/// What can go from a folder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    Nothing,
    /// Things of the user, one at a time.
    Each,
    /// Versions of programs that Kiln downloaded, one at a time.
    Versions,
    /// All of it at once: Kiln makes it again.
    All,
}

/// One of the folders where Kiln keeps things.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub name: &'static str,
    pub about: &'static str,
    pub folder: PathBuf,
    pub goes: Goes,
    pub bytes: u64,
    /// What can go one at a time, the largest first.
    pub things: Vec<Thing>,
}

/// Something on a shelf.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
}

/// Counts what is in every folder. It reads all of them, so it takes a moment.
pub fn count_all(folders: &Folders) -> Vec<Shelf> {
    let projects = Projects::load(&folders.state).ok().and_then(|list| list.value.home());
    let shelf = |name, about, folder: &Path, goes| Shelf { name, about, folder: folder.into(), goes, bytes: 0, things: vec![] };
    let mut all = vec![
        shelf("Library", "What you made or brought in for all projects", &folders.library, Goes::Each),
        shelf("Downloaded programs", "Kiln downloads one again when it is needed", &folders.tools, Goes::Versions),
        shelf("Quick copies", "Previews and other things that Kiln makes again by itself", &folders.cache, Goes::All),
        shelf("Your settings", "Your choices and favourites", &folders.settings, Goes::Nothing),
        shelf("Notes for this computer", "Windows, the list of projects, and copies of unsaved work", &folders.state, Goes::Nothing),
    ];
    if let Some(home) = &projects {
        all.insert(0, shelf("Your projects", "The folder for new projects, with all that is in it", home, Goes::Nothing));
    }
    for shelf in &mut all {
        shelf.bytes = size_of(&shelf.folder);
        shelf.things = match shelf.goes {
            Goes::Each => things_in(&shelf.folder),
            Goes::Versions => versions_in(&shelf.folder),
            Goes::Nothing | Goes::All => vec![],
        };
        shelf.things.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    }
    all
}

/// The room that a file or a folder takes. What a link points at is not in it.
fn size_of(path: &Path) -> u64 {
    let files = WalkDir::new(path).into_iter().flatten().filter(|entry| entry.file_type().is_file());
    files.filter_map(|file| file.metadata().ok()).map(|file| file.len()).sum()
}

/// The files and folders in a folder, except hidden ones: those are Kiln's own.
fn inside(folder: &Path) -> impl Iterator<Item = (String, PathBuf)> + use<> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path())).filter(|(name, _)| !name.starts_with('.'))
}

/// The things in the library. Each kind has a folder there: brushes, parts.
fn things_in(library: &Path) -> Vec<Thing> {
    let of_kind = |(kind, folder): (String, PathBuf)| {
        inside(&folder).map(move |(name, path)| Thing { name: format!("{kind}: {name}"), bytes: size_of(&path), path })
    };
    inside(library).flat_map(of_kind).collect()
}

/// The programs that Kiln downloaded.
fn versions_in(folder: &Path) -> Vec<Thing> {
    let of_tool = |(name, path): (String, PathBuf)| {
        let found = tools::installed(folder, &name).into_iter();
        found.map(move |one| Thing { name: format!("{name} {}", one.version), path: path.join(&one.version), bytes: one.size })
    };
    inside(folder).flat_map(of_tool).collect()
}

/// Deletes a file or a folder of the library. All of it goes, or on an error none.
pub fn delete(path: &Path) -> Result<()> {
    let folder = path.parent().ok_or(ErrorKind::InvalidInput)?;
    let work = tempfile::Builder::new().prefix(WORK).tempdir_in(folder)?;
    fs::rename(path, work.path().join("old"))?;
    work.close()
}

/// Empties the folder of what Kiln makes again. What is in use stays.
pub fn empty(cache: &Path) -> Result<()> {
    let mut stayed = None;
    for entry in fs::read_dir(cache)?.flatten() {
        // A link goes itself, never what it points at.
        let gone = if entry.file_type()?.is_dir() { fs::remove_dir_all(entry.path()) } else { fs::remove_file(entry.path()) };
        stayed = gone.err().or(stayed);
    }
    stayed.map_or(Ok(()), Err)
}

/// Where each size stands in a bar of this width that they fill together: its place in the list, its left and its right.
/// Parts too thin to see are left out.
pub fn bar_parts(sizes: &[u64], width: f32) -> Vec<(usize, f32, f32)> {
    let total = sizes.iter().sum::<u64>().max(1) as f64;
    let mut before = 0;
    let mut parts = vec![];
    for (i, size) in sizes.iter().enumerate() {
        let at = |bytes: u64| (bytes as f64 / total) as f32 * width;
        let (left, right) = (at(before), at(before + size));
        before += size;
        if right - left >= 1.0 + SEAM {
            parts.push((i, left, right - SEAM));
        }
    }
    parts
}

/// What the user is asked about.
#[derive(Clone)]
enum Asked {
    Thing(Goes, Thing),
    Cache(PathBuf),
}

/// The page while it is open.
#[derive(Default)]
pub(crate) struct Storage {
    shelves: Option<Vec<Shelf>>,
    counting: Option<Job<Vec<Shelf>>>,
    asked: Option<Asked>,
    /// What is being deleted, and how that ended.
    deleting: Option<(String, Option<Job<Result<()>>>)>,
    /// The shelf whose things show.
    open: Option<&'static str>,
}

impl Storage {
    /// Another page is shown: the next time it counts again.
    pub fn leave(&mut self) {
        (self.shelves, self.asked) = (None, None);
    }

    pub fn show(&mut self, ui: &mut Ui, folders: &Folders, kiln: &mut Requests) {
        self.take(kiln);
        if self.shelves.is_none() && self.counting.is_none() {
            let (wake, folders) = (ui.ctx().clone(), folders.clone());
            self.counting = Some(background::start(move || wake.request_repaint(), move || count_all(&folders)));
        }
        let busy = self.counting.is_some() || self.deleting.is_some();
        let shelves = self.shelves.as_deref().unwrap_or_default();
        let mut again = false;
        ui.horizontal(|ui| {
            let total = size_text(shelves.iter().map(|shelf| shelf.bytes).sum());
            let words = if self.shelves.is_none() { "Counting…".into() } else { format!("Kiln uses {total} on this computer") };
            ui.label(RichText::new(words).color(TEXT));
            let count = Button::icon(Icon::Refresh, "Count again").on_if(!busy).why_off("Kiln is still counting or deleting");
            again = count.show(ui).clicked();
        });
        total_bar(ui, shelves);
        ui.add_space(gap::S);
        let mut asked = None;
        for shelf in shelves {
            let is_open = self.open == Some(shelf.name);
            if shelf_row(ui, shelf, is_open, busy, &mut asked, kiln) {
                self.open = (!is_open).then_some(shelf.name);
            }
        }
        if again {
            self.shelves = None;
        }
        self.asked = asked.or(self.asked.take());
        self.ask(ui, folders);
    }

    /// Takes what was counted, and says how deleting ended.
    fn take(&mut self, kiln: &mut Requests) {
        if let Some(counted) = background::take(&mut self.counting) {
            self.shelves = Some(counted.unwrap_or_default());
        }
        let Some((name, job)) = &mut self.deleting else { return };
        let Some(ended) = background::take(job) else { return };
        match ended.unwrap_or_else(|| Err(Error::other("it broke off"))) {
            Ok(()) => kiln.say(Level::Done, format!("{name} was removed")),
            Err(e) => kiln.say_more(Level::Error, format!("{name} could not be removed. Something may still use it"), e.to_string()),
        }
        (self.deleting, self.shelves) = (None, None);
    }

    /// Asks before something goes, and removes it after a yes.
    fn ask(&mut self, ui: &mut Ui, folders: &Folders) {
        let Some(asked) = self.asked.clone() else { return };
        let (title, question, verb) = match &asked {
            Asked::Thing(Goes::Versions, thing) => {
                (format!("Remove {}?", thing.name), "Kiln downloads it again when something needs it.".to_owned(), "Remove")
            }
            Asked::Thing(_, thing) => {
                let words = "It is deleted from this computer, for all projects. This cannot be undone.";
                (format!("Remove {}?", thing.name), words.to_owned(), "Remove")
            }
            Asked::Cache(_) => {
                ("Empty the quick copies?".into(), "Kiln makes them again, so some things are slower for a while.".into(), "Empty")
            }
        };
        match dialog::confirm(ui.ctx(), &title, &question, Icon::Delete, verb) {
            Answer::Waiting => return,
            Answer::Main => {
                let wake = ui.ctx().clone();
                let name = match &asked {
                    Asked::Thing(_, thing) => thing.name.clone(),
                    Asked::Cache(_) => "What was in the quick copies".into(),
                };
                let (tools, stay) = (folders.tools.clone(), background::stay_open());
                let work = move || {
                    let _stay = stay;
                    match asked {
                        Asked::Cache(folder) => empty(&folder),
                        Asked::Thing(Goes::Versions, thing) => {
                            let part = |path: Option<&Path>| Some(path?.file_name()?.to_string_lossy().into_owned());
                            let (tool, version) = (part(thing.path.parent()), part(Some(&thing.path)));
                            tools::delete(&tools, &tool.unwrap_or_default(), &version.unwrap_or_default())
                                .map_err(|e| Error::other(e.to_string()))
                        }
                        Asked::Thing(_, thing) => delete(&thing.path),
                    }
                };
                self.deleting = Some((name, Some(background::start(move || wake.request_repaint(), work))));
            }
            _ => {}
        }
        self.asked = None;
    }
}

/// One bar for everything, a part for each shelf, which says its name when pointed at.
fn total_bar(ui: &mut Ui, shelves: &[Shelf]) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_HIGH), Sense::hover());
    ui.painter().rect_filled(bar, BAR_HIGH / 2.0, BAR);
    let sizes: Vec<u64> = shelves.iter().map(|shelf| shelf.bytes).collect();
    for (n, (i, left, right)) in bar_parts(&sizes, bar.width()).into_iter().enumerate() {
        let part = Rect::from_x_y_ranges(bar.left() + left..=bar.left() + right, bar.y_range());
        ui.painter().rect_filled(part, 0.0, if n % 2 == 0 { TEXT_SECONDARY } else { TEXT_MUTED });
        let resp = ui.interact(part, ui.scope_id().with(("used", i)), Sense::hover());
        tip::titled(resp, shelves[i].name, &size_text(sizes[i]));
    }
}

/// A shelf with its size and its buttons, and its things when it is open. True when it is to open or close.
fn shelf_row(ui: &mut Ui, shelf: &Shelf, is_open: bool, busy: bool, asked: &mut Option<Asked>, kiln: &mut Requests) -> bool {
    let mut turned = false;
    section::heading(ui, shelf.name);
    ui.horizontal(|ui| {
        let size = if shelf.bytes == 0 { "Nothing yet".into() } else { size_text(shelf.bytes) };
        ui.label(RichText::new(size).color(TEXT));
        ui.add(Label::new(RichText::new(shelf.about).color(TEXT_MUTED)).truncate());
    });
    const BUSY: &str = "Kiln is still counting or deleting";
    ui.horizontal(|ui| {
        let there = shelf.folder.is_dir();
        let open = Button::new("Open folder").with_icon(Icon::Folder).tip(shelf.folder.display().to_string());
        if open.on_if(there).why_off("It is made when something is saved in it").show(ui).clicked()
            && let Err(e) = opener::open(&shelf.folder)
        {
            kiln.say_more(Level::Error, "The folder could not be opened", format!("{}\n{e}", shelf.folder.display()));
        }
        if !shelf.things.is_empty() {
            let name = if is_open { "Hide list".into() } else { format!("Show {}", count(shelf.things.len(), "thing")) };
            turned = Button::new(name).show(ui).clicked();
        }
        if shelf.goes == Goes::All && shelf.bytes > 0 && Button::new("Empty…").on_if(!busy).why_off(BUSY).show(ui).clicked() {
            *asked = Some(Asked::Cache(shelf.folder.clone()));
        }
    });
    if is_open {
        for thing in &shelf.things {
            ui.horizontal(|ui| {
                ui.add_space(gap::L);
                let remove = Button::icon(Icon::Delete, format!("Remove {}…", thing.name)).on_if(!busy).why_off(BUSY);
                if remove.show(ui).clicked() {
                    *asked = Some(Asked::Thing(shelf.goes, thing.clone()));
                }
                ui.label(RichText::new(size_text(thing.bytes)).color(TEXT_MUTED));
                ui.add(Label::new(RichText::new(&thing.name).color(TEXT)).truncate());
            });
        }
    }
    turned
}
