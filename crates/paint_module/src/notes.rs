//! What Paint remembers of a project on this computer, in `.kiln/state/paint/`: the tool, the brushes with what was changed on
//! them, the colours, and what was looked at in each canvas. It is never in the drawings, so two people do not change it for
//! each other.
use crate::aids::Aids;
use crate::kit::{Kit, Plain, Tool};
use crate::module::{Paint, Sheets};
use crate::picks::Picks;
use crate::stock::Stock;
use egui::Ui;
use kiln_brushes::file::{read_settings, settings_text};
use kiln_brushes::{Brush, packs};
use kiln_controls::colour::wheel::{Hsv, Shape};
use kiln_controls::list::view::ListMode;
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_project::project::Project;
use kiln_settings::kept::{change, load};
use kiln_window::{Level, Requests};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Result;
use std::path::PathBuf;
use std::time::Duration;

const FILE: &str = "tools.json";
/// How often it is written at most.
const EVERY: Duration = Duration::from_secs(1);

/// A brush, and how the user changed it while painting. Nothing when it is as it is stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Held {
    id: String,
    settings: Value,
}

/// What was looked at in a canvas.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Seen {
    /// The layer that is painted on.
    pub layer: Option<Id>,
    /// The folders that are closed in the list of layers.
    pub folded: BTreeSet<Id>,
}

/// The file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Notes {
    /// The id of its action.
    tool: String,
    brush: Held,
    eraser: Held,
    /// The brushes that were changed and wait to be picked again.
    changed: Vec<Held>,
    colours: [Option<[u8; 3]>; 2],
    wheel: Hsv,
    has_triangle: bool,
    harmony: usize,
    recent: Vec<[u8; 3]>,
    pick_size: i32,
    picks_all: bool,
    copies_all: bool,
    copies_along: bool,
    plain: Plain,
    picks: Picks,
    aids: Aids,
    /// How the list of brushes looks: the name of the view.
    brushes_as: String,
    /// The canvases by drawing.
    canvases: BTreeMap<Id, BTreeMap<Id, Seen>>,
}

impl Default for Notes {
    /// As Paint is when it was never used in a project.
    fn default() -> Notes {
        Notes::of(&Kit::default(), Aids::default(), &Stock::default(), ListMode::default(), BTreeMap::new())
    }
}

impl Held {
    fn of(brush: &Brush, stock: &Stock) -> Held {
        let is_changed = stock.stored(&brush.id).is_some_and(|stored| stored != brush);
        Held { id: brush.id.clone(), settings: if is_changed { settings_text(brush) } else { Value::Null } }
    }
    /// The brush again. None when it was deleted since.
    fn brush(self, stock: &Stock) -> Option<Brush> {
        let mut brush = stock.stored(&self.id)?.clone();
        read_settings(self.settings, &mut brush);
        Some(brush)
    }
}

impl Notes {
    fn of(kit: &Kit, aids: Aids, stock: &Stock, mode: ListMode, canvases: BTreeMap<Id, BTreeMap<Id, Seen>>) -> Notes {
        Notes {
            tool: kit.tool().action().id.into(),
            brush: Held::of(kit.own_brush(), stock),
            eraser: Held::of(kit.eraser(), stock),
            changed: kit.changed().map(|brush| Held::of(brush, stock)).collect(),
            colours: kit.colours,
            wheel: kit.wheel,
            has_triangle: kit.shape == Shape::Triangle,
            harmony: kit.harmony,
            recent: kit.recent.clone(),
            pick_size: kit.pick_size,
            picks_all: kit.picks_all,
            copies_all: kit.copies_all,
            copies_along: kit.copies_along,
            plain: kit.plain,
            picks: kit.picks.clone(),
            aids,
            brushes_as: mode.label().into(),
            canvases,
        }
    }

    /// Gives it all back. What is not possible any more is as usual.
    fn give(self, kit: &mut Kit, stock: &Stock, mode: &mut ListMode) {
        let tool = Tool::ALL.into_iter().find(|tool| tool.action().id == self.tool);
        kit.start(
            tool.unwrap_or(Tool::Brush),
            self.brush.brush(stock).unwrap_or_else(|| packs::usual().clone()),
            self.eraser.brush(stock).unwrap_or_else(|| packs::usual().clone()),
        );
        self.changed.into_iter().filter_map(|held| held.brush(stock)).for_each(|brush| kit.keep_changed(brush));
        (kit.colours, kit.wheel, kit.recent) = (self.colours, self.wheel, self.recent);
        kit.shape = if self.has_triangle { Shape::Triangle } else { Shape::Square };
        (kit.harmony, kit.pick_size) = (self.harmony, self.pick_size.max(1));
        (kit.picks_all, kit.copies_all, kit.copies_along) = (self.picks_all, self.copies_all, self.copies_along);
        (kit.plain, kit.picks) = (self.plain.in_reach(), self.picks.in_reach());
        *mode = ListMode::ALL.into_iter().find(|mode| mode.label() == self.brushes_as).unwrap_or_default();
    }
}

/// When it was written, and what.
#[derive(Default)]
pub(crate) struct Written {
    notes: Option<Notes>,
    looked: f64,
    /// It could not be written, which is told once.
    failed: bool,
}

impl Written {
    /// What was looked at in a canvas when it was worked in last.
    pub fn seen(&self, canvas: Place) -> Option<Seen> {
        self.notes.as_ref()?.canvases.get(&canvas.document)?.get(&canvas.item.id()).cloned()
    }
}

fn file(project: &Project) -> Result<PathBuf> {
    Ok(project.state("paint")?.join(FILE))
}

impl Paint {
    /// Reads what was remembered of this project, the first time, and then writes it when something changed.
    pub(crate) fn remember(&mut self, ui: &Ui, kiln: &mut Requests) {
        self.stock.open(ui.ctx(), kiln);
        let Some(project) = kiln.project else { return };
        let now = ui.input(|i| i.time);
        if self.written.notes.is_none() {
            let notes = match file(project).and_then(|file| load::<Notes>(&file)) {
                Ok(loaded) => loaded.value,
                // Nobody misses it for long, and the next write tells when the disk is the trouble.
                Err(_) => Notes::default(),
            };
            self.written = Written { notes: Some(notes.clone()), looked: now, failed: false };
            for (place, sheets) in &mut self.canvases {
                if let Some(seen) = self.written.seen(*place) {
                    (sheets.layer, sheets.folded) = (seen.layer, seen.folded);
                }
            }
            self.aids = notes.aids;
            notes.give(&mut self.kit, &self.stock, &mut self.brushes.mode);
            return;
        }
        if ui.input(|i| !i.events.is_empty()) {
            // Kiln draws nothing while nothing happens, and then the last change would wait.
            ui.ctx().request_repaint_after(EVERY);
        }
        if now - self.written.looked >= EVERY.as_secs_f64() && !ui.input(|i| i.pointer.any_down()) {
            self.written.looked = now;
            self.write_notes(kiln);
        }
    }

    /// Writes it now when something changed.
    pub(crate) fn write_notes(&mut self, kiln: &mut Requests) {
        let (Some(project), Some(written)) = (kiln.project, &self.written.notes) else { return };
        // What was looked at in a drawing that is not loaded stays.
        let mut canvases = written.canvases.clone();
        canvases.retain(|document, _| !self.canvases.keys().any(|place| place.document == *document));
        let is_looked_at = |sheets: &&Sheets| sheets.layer.is_some() || !sheets.folded.is_empty();
        for (place, sheets) in self.canvases.iter().filter(|(_, sheets)| is_looked_at(sheets)) {
            canvases.entry(place.document).or_default().insert(place.item.id(), sheets.seen());
        }
        let notes = Notes::of(&self.kit, self.aids, &self.stock, self.brushes.mode, canvases);
        if *written == notes {
            return;
        }
        let done = file(project).and_then(|file| change::<Notes>(&file, |saved| saved.clone_from(&notes)));
        self.written.notes = Some(notes);
        if let Err(why) = done
            && !std::mem::replace(&mut self.written.failed, true)
        {
            kiln.say_more(Level::Warning, "Your tools and colours could not be remembered for this project", why.to_string());
        }
    }
}
