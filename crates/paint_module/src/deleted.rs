//! Canvases that were deleted. Undo brings one back at once; this is for later, when undo has forgotten it. Each is a drawing of
//! its own among the safety copies of the project, which Kiln clears after two weeks.
use crate::module::Paint;
use egui::{Context, Id as WidgetId, ScrollArea};
use kiln_base::text::file_name;
use kiln_base::time::ago_since;
use kiln_controls::dialog::{Answer as Said, Dialog};
use kiln_controls::list::row::Row;
use kiln_documents::document::{Document, save_single};
use kiln_layers::{Kind, Layers};
use kiln_look::Icon;
use kiln_nodes::board::{Canvas, Place};
use kiln_nodes::id::Id;
use kiln_paint::Drawing;
use kiln_paint::file::{EXTENSION, KIND, Saved, open, to_entries};
use kiln_project::project::Project;
use kiln_system::background::{self, Job};
use kiln_window::{Answer, Level, Requests, version_of};
use semver::Version;
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The owner of the safety copies.
const OWNER: &str = "paint_canvases";
/// What a canvas without a name is called.
const NAMELESS: &str = "Canvas";
/// How high the list is, and how wide its column with the times.
const HIGH: f32 = 240.0;
const TIME: f32 = 110.0;

/// What is known of the canvases that were deleted.
#[derive(Default)]
pub(crate) struct Deleted {
    /// Those that are not written yet.
    gone: Vec<(Place, Canvas, Layers)>,
    writes: Vec<Option<Job<Result<()>>>>,
    asking: Option<Asking>,
}

/// The window that asks which one to bring back.
#[derive(Default)]
struct Asking {
    list: Option<Vec<Copy>>,
    chosen: usize,
    opens: Option<Job<Result<Restored>>>,
}

/// A deleted canvas in its file.
struct Copy {
    name: String,
    made: SystemTime,
    file: PathBuf,
}

/// A canvas that comes back.
pub(crate) struct Restored {
    pub canvas: Canvas,
    pub layers: Layers,
    /// The safety copy, which is no longer needed.
    folder: PathBuf,
}

/// Writes a canvas as a drawing of its own. Its id and its name are in the path, so that the list needs to open none.
fn write(project: &Project, place: Place, canvas: Canvas, layers: Layers, version: Version) -> Result<()> {
    let mut drawing = Drawing::empty(Id::random());
    let id = place.item.id();
    let name = if canvas.name.is_empty() { NAMELESS } else { &canvas.name };
    let file = project.folder.join(id.to_string()).join(format!("{}.{EXTENSION}", file_name(name, NAMELESS)));
    drawing.board.canvases.insert(id, Canvas { name: name.into(), group: None, ..canvas });
    drawing.canvases.insert(id, layers);
    drawing.main = Some(id);
    let entries = to_entries(&drawing, &Saved::default())?;
    save_single(&project.place_for_copy(OWNER, &file)?, &Document { kind: KIND.into(), kiln_version: version, entries })
}

/// The canvases that can come back, the newest first. Not those that undo brought back.
fn list(project: &Project, is_there: impl Fn(Id) -> bool) -> Result<Vec<Copy>> {
    let mut all = vec![];
    for (made, folder) in project.copies(OWNER)? {
        for entry in fs::read_dir(&folder)?.flatten() {
            let id = entry.file_name().to_str().and_then(|name| name.parse::<Id>().ok());
            if !id.is_some_and(|id| !is_there(id)) {
                continue;
            }
            let files = fs::read_dir(entry.path())?.flatten().map(|entry| entry.path());
            all.extend(files.filter(|file| file.extension().is_some_and(|end| end == EXTENSION)).map(|file| Copy {
                name: file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                made,
                file,
            }));
        }
    }
    Ok(all)
}

/// Reads one.
fn read(file: &Path) -> Result<Restored> {
    let mut drawing = open(file, &Saved::default())?.drawing;
    let (id, layers) = drawing.canvases.pop_first().ok_or_else(|| Error::other("there is no canvas in it"))?;
    let canvas = drawing.board.canvases.remove(&id).unwrap_or_default();
    let folder = file.ancestors().nth(2).unwrap_or(file).to_path_buf();
    Ok(Restored { canvas, layers, folder })
}

impl Deleted {
    /// Keeps a canvas that is being deleted, unless nothing is on it.
    pub fn keep(&mut self, place: Place, canvas: Canvas, mut layers: Layers) {
        let is_blank = |kind: &Kind| if let Kind::Paint(pixels) = kind { pixels.is_empty() } else { false };
        if layers.list().iter().all(|layer| is_blank(&layer.kind)) {
            return;
        }
        // Its wires go too, so what came through them stays as its own.
        let ids: Vec<Id> = layers.list().iter().filter(|layer| layer.from.is_some()).map(|layer| layer.id).collect();
        ids.into_iter().for_each(|id| _ = layers.to_paint(id));
        self.gone.push((place, canvas, layers));
    }

    /// It is there again.
    pub fn is_back(&mut self, place: Place) {
        self.gone.retain(|(gone, ..)| *gone != place);
    }

    /// Writes those that wait, and says when that failed.
    pub fn go_on(&mut self, ctx: &Context, kiln: &mut Requests) {
        for job in &mut self.writes {
            if let Some(Some(Err(why))) = background::take(job) {
                kiln.say_more(Level::Warning, "A deleted canvas could not be kept: only undo brings it back", why.to_string());
            }
        }
        self.writes.retain(Option::is_some);
        let (Some(project), Some(version)) = (kiln.project, version_of(ctx)) else { return };
        for (place, canvas, layers) in self.gone.drain(..) {
            let (project, version, ctx, stays) = (project.clone(), version.clone(), ctx.clone(), background::stay_open());
            let work = move || {
                let _stays = stays;
                write(&project, place, canvas, layers, version)
            };
            self.writes.push(Some(background::start(move || ctx.request_repaint(), work)));
        }
    }
}

impl Paint {
    /// Begins to ask which one to bring back.
    pub(crate) fn ask_deleted(&mut self) {
        self.deleted.asking = Some(Asking::default());
    }

    /// The window that asks it.
    pub(crate) fn asks_deleted(&mut self, ctx: &Context, kiln: &mut Requests) -> Answer {
        self.deleted.go_on(ctx, kiln);
        let is_written = self.deleted.writes.is_empty();
        let Some(asking) = &mut self.deleted.asking else { return Answer::No };
        if let Some(opened) = background::take(&mut asking.opens) {
            self.deleted.asking = None;
            return match opened {
                Some(Ok(restored)) => Answer::Yes { name: restored.canvas.name.clone(), form: Box::new(restored) },
                other => {
                    let why = other.and_then(|opened| opened.err()).map(|why| why.to_string()).unwrap_or_default();
                    kiln.say_more(Level::Warning, "This canvas could not be read", why);
                    Answer::No
                }
            };
        }
        if asking.list.is_none() && is_written {
            let is_there = |id| self.canvases.keys().any(|canvas| canvas.item.id() == id);
            let read = kiln.project.map_or(Ok(vec![]), |project| list(project, is_there));
            asking.list = Some(read.unwrap_or_else(|why| {
                kiln.say_more(Level::Warning, "The deleted canvases could not be read", why.to_string());
                vec![]
            }));
        }
        let Some(list) = asking.list.as_ref() else {
            ctx.request_repaint();
            return Answer::Waits;
        };
        if list.is_empty() {
            self.deleted.asking = None;
            kiln.say(Level::Info, "No canvas was deleted in the last two weeks");
            return Answer::No;
        }
        let (chosen, is_opening) = (&mut asking.chosen, asking.opens.is_some());
        let dialog =
            Dialog::new("Restore a deleted canvas").main("Restore").icon(Icon::History).tip("Puts it in the drawing that you are in");
        let said = dialog.show(ctx, |ui, buttons| {
            buttons.off_when(is_opening, "It is being read");
            ScrollArea::vertical().max_height(HIGH).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (n, copy) in list.iter().enumerate() {
                    let ago = ago_since(copy.made);
                    let row = Row::new(WidgetId::unique(("paint_deleted", n)), &copy.name).selected(*chosen == n);
                    if row.column(&ago, TIME, "When it was deleted").show(ui, |_, _| ()).row.clicked() {
                        *chosen = n;
                    }
                }
            });
        });
        match said {
            Said::Main => {
                let (file, ctx) = (list[*chosen].file.clone(), ctx.clone());
                asking.opens = Some(background::start(move || ctx.request_repaint(), move || read(&file)));
                Answer::Waits
            }
            Said::Waiting => Answer::Waits,
            _ => {
                self.deleted.asking = None;
                Answer::No
            }
        }
    }

    /// Takes a canvas that comes back, with a new id, and what stands on the board of it.
    pub(crate) fn put_back(&mut self, document: Id, restored: Restored) -> (Id, Canvas) {
        let Restored { canvas, layers, folder } = restored;
        let id = self.keep_layers(document, layers, &canvas);
        // It was read whole. What cannot be deleted goes with the other old copies.
        _ = fs::remove_dir_all(folder);
        (id, canvas)
    }
}
