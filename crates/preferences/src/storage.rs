//! The page "Storage": how much room each of Kiln's folders takes, and what can go.
use crate::Preferences;
use crate::jobs::Doing;
use egui::{Align, Color32, Context, Label, Layout, Rect, RichText, Sense, Ui, vec2};
use kiln_base::files::{delete_whole, size_of};
use kiln_base::text::{count, size_text};
use kiln_controls::{Answer, Button, Property, dialog, tip};
use kiln_downloads::tools;
use kiln_look::Icon;
use kiln_look::colours::{BAR, GROUPS, TEXT, TEXT_MUTED};
use kiln_look::sizes::gap;
use kiln_project::list::Projects;
use kiln_saving::brought::FOLDER;
use kiln_settings::folders::Folders;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Requests};
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// The bar of all that Kiln keeps, and the seam between two parts of it.
const BAR_HIGH: f32 = 8.0;
const SEAM: f32 = 1.0;
const BUSY: &str = "Kiln is still counting, or busy with your files";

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
    /// Whether the folder was made already.
    pub is_there: bool,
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
    let shelf = |name, about, folder: &Path, goes| Shelf {
        name,
        about,
        folder: folder.into(),
        is_there: folder.is_dir(),
        goes,
        bytes: 0,
        things: vec![],
    };
    let mut all = vec![
        shelf("Library", "What you made or brought in for all projects", &folders.library, Goes::Each),
        shelf("Downloaded programs", "Kiln downloads one again when it is needed", &folders.tools, Goes::Versions),
        shelf("Quick copies", "Previews and other things that Kiln makes again by itself", &folders.cache, Goes::All),
        shelf("Choices and favourites", "What you chose in the settings, and your keys", &folders.settings, Goes::Nothing),
        shelf("Notes for this computer", "Windows, the list of projects, and copies of unsaved work", &folders.state, Goes::Nothing),
    ];
    if let Some(home) = &projects {
        all.insert(0, shelf("Your projects", "The folder for new projects, with all that is in it", home, Goes::Nothing));
    }
    for shelf in &mut all {
        shelf.bytes = size_of(&shelf.folder);
        if shelf.goes == Goes::All {
            // What was dropped on Kiln is not a copy: `empty` leaves it.
            shelf.bytes = shelf.bytes.saturating_sub(size_of(&shelf.folder.join(FOLDER)));
        }
        shelf.things = match shelf.goes {
            Goes::Each => things_in(&shelf.folder),
            Goes::Versions => versions_in(&shelf.folder),
            Goes::Nothing | Goes::All => vec![],
        };
        shelf.things.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    }
    all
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

/// Empties the folder of what Kiln makes again. On an error the rest still goes. What was dropped on Kiln stays: a module can still
/// use it, and Kiln deletes that itself after a while.
pub fn empty(cache: &Path) -> Result<()> {
    let mut stayed = None;
    for entry in fs::read_dir(cache)?.flatten().filter(|entry| entry.file_name() != FOLDER) {
        let path = entry.path();
        // A link goes itself, never what it points at. On Windows one to a folder is deleted like a folder.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let gone =
            if is_folder { fs::remove_dir_all(&path) } else { fs::remove_file(&path).or_else(|e| fs::remove_dir(&path).map_err(|_| e)) };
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

/// The page while it is open.
#[derive(Default)]
pub(crate) struct Storage {
    /// What was counted last, and after how many jobs.
    shelves: Option<Vec<Shelf>>,
    counted: u64,
    counting: Option<Job<Vec<Shelf>>>,
    /// The thing that goes after a yes, and what it is.
    asked: Option<(Goes, Thing)>,
    /// The shelf whose things show.
    open: Option<&'static str>,
}

/// What was clicked in a row.
enum Clicked {
    Turn(&'static str),
    Remove(Goes, Thing),
    Empty(PathBuf),
}

impl Storage {
    /// Another page is shown: the next time it counts again.
    pub fn leave(&mut self) {
        (self.shelves, self.counting, self.asked) = (None, None, None);
    }

    pub fn show(&mut self, ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
        let ctx = ui.ctx().clone();
        if let Some(counted) = background::take(&mut self.counting) {
            if counted.is_none() {
                kiln.say(Level::Error, "The folders could not be counted");
            }
            self.shelves = Some(counted.unwrap_or_default());
        }
        let is_idle = preferences.doing().is_none();
        let mut again = false;
        let counting = self.counting.is_some() || self.shelves.is_none();
        ui.horizontal(|ui| {
            let total = self.shelves.iter().flatten().map(|shelf| shelf.bytes).sum();
            let words = if counting { "Counting…".into() } else { format!("Kiln uses {} on this computer", size_text(total)) };
            let count = Button::icon(Icon::Refresh, "Count again").on_if(!counting && is_idle).why_off(BUSY);
            again = count.show(ui).clicked();
            ui.label(RichText::new(words).color(TEXT));
        });
        // What was there stays on the screen until the new sizes come.
        let is_old = self.shelves.is_none() || self.counted != preferences.ended() || again;
        if is_idle && is_old && self.counting.is_none() {
            let (wake, folders) = (ctx.clone(), preferences.folders.clone());
            self.counted = preferences.ended();
            self.counting = Some(background::start(move || wake.request_repaint(), move || count_all(&folders)));
        }
        let shelves = self.shelves.as_deref().unwrap_or_default();
        total_bar(ui, shelves);
        ui.add_space(gap::S);
        let mut clicked = None;
        for (i, shelf) in shelves.iter().enumerate() {
            let is_open = self.open == Some(shelf.name);
            clicked = shelf_row(ui, shelf, GROUPS[i % GROUPS.len()], is_open, is_idle && !counting, kiln).or(clicked);
        }
        match clicked {
            Some(Clicked::Turn(name)) => self.open = (self.open != Some(name)).then_some(name),
            Some(Clicked::Remove(goes, thing)) => self.asked = Some((goes, thing)),
            Some(Clicked::Empty(folder)) => {
                let what = Doing::Delete("What was in the quick copies".into());
                preferences.start(&ctx, what, move || empty(&folder).map(|()| vec![]));
            }
            None => {}
        }
        self.ask(&ctx, preferences);
    }

    /// Asks before a thing goes, and removes it after a yes.
    fn ask(&mut self, ctx: &Context, preferences: &Preferences) {
        let Some((goes, thing)) = self.asked.clone() else { return };
        let question = if goes == Goes::Versions {
            "Kiln downloads it again when something needs it, which takes the internet."
        } else {
            "It is deleted from this computer, for all projects. This cannot be undone."
        };
        match dialog::confirm(ctx, &format!("Remove {}?", thing.name), question, Icon::Delete, "Remove") {
            Answer::Waiting => return,
            Answer::Main => {
                let tools = preferences.folders.tools.clone();
                preferences.start(ctx, Doing::Delete(thing.name.clone()), move || {
                    if goes != Goes::Versions {
                        return delete_whole(&thing.path).map(|()| vec![]);
                    }
                    let part = |path: Option<&Path>| Some(path?.file_name()?.to_string_lossy().into_owned());
                    let (tool, version) = (part(thing.path.parent()), part(Some(&thing.path)));
                    let gone = tools::delete(&tools, &tool.unwrap_or_default(), &version.unwrap_or_default());
                    gone.map(|()| vec![]).map_err(|e| Error::other(e.to_string()))
                });
            }
            _ => {}
        }
        self.asked = None;
    }
}

/// One bar for everything, a part for each shelf, in the colour of its icon.
fn total_bar(ui: &mut Ui, shelves: &[Shelf]) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_HIGH), Sense::hover());
    ui.painter().rect_filled(bar, 0.0, BAR);
    let sizes: Vec<u64> = shelves.iter().map(|shelf| shelf.bytes).collect();
    for (i, left, right) in bar_parts(&sizes, bar.width()) {
        let part = Rect::from_x_y_ranges(bar.left() + left..=bar.left() + right, bar.y_range());
        ui.painter().rect_filled(part, 0.0, GROUPS[i % GROUPS.len()]);
        let resp = ui.interact(part, ui.scope_id().with(("used", i)), Sense::hover());
        tip::titled(resp, shelves[i].name, &size_text(sizes[i]));
    }
}

/// A shelf with its size and its buttons, and its things when it is open.
fn shelf_row(ui: &mut Ui, shelf: &Shelf, colour: Color32, is_open: bool, is_free: bool, kiln: &mut Requests) -> Option<Clicked> {
    let mut clicked = None;
    Property::new(shelf.name).about(shelf.about).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(BAR_HIGH, BAR_HIGH), Sense::hover());
            ui.painter().rect_filled(dot, 0.0, colour);
            let size = if shelf.bytes == 0 { "Nothing yet".into() } else { size_text(shelf.bytes) };
            ui.label(RichText::new(size).color(TEXT));
            let open = Button::icon(Icon::Folder, format!("Open the folder of {}", shelf.name)).tip(shelf.folder.display().to_string());
            if open.on_if(shelf.is_there).why_off("It is made when something is saved in it").show(ui).clicked()
                && let Err(e) = opener::open(&shelf.folder)
            {
                kiln.say_more(Level::Error, "The folder could not be opened", format!("{}\n{e}", shelf.folder.display()));
            }
            if !shelf.things.is_empty() {
                let name = if is_open { "Hide list".into() } else { format!("Show {}", count(shelf.things.len(), "item")) };
                if Button::new(name).show(ui).clicked() {
                    clicked = Some(Clicked::Turn(shelf.name));
                }
            }
            if shelf.goes == Goes::All && shelf.bytes > 0 && Button::new("Empty").on_if(is_free).why_off(BUSY).show(ui).clicked() {
                clicked = Some(Clicked::Empty(shelf.folder.clone()));
            }
        });
    });
    for thing in shelf.things.iter().filter(|_| is_open) {
        ui.horizontal(|ui| {
            ui.add_space(gap::L);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let remove = Button::icon(Icon::Delete, format!("Remove {}…", thing.name)).on_if(is_free).why_off(BUSY);
                if remove.show(ui).clicked() {
                    clicked = Some(Clicked::Remove(shelf.goes, thing.clone()));
                }
                ui.label(RichText::new(size_text(thing.bytes)).color(TEXT_MUTED));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(&thing.name).color(TEXT)).truncate());
                });
            });
        });
    }
    clicked
}
