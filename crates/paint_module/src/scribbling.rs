//! The Scribble flats tool: rough strokes go to a flats layer, and after each one a thread turns them into flat colours below the
//! lines. One works at a time for each layer, and what is drawn meanwhile goes into the next.
use crate::hand::Does;
use crate::kit::{Kit, Tool};
use crate::module::{Paint, Sheets};
use egui::epaint::PathStroke;
use egui::{Color32, Context, Painter, Pos2, Shape, Stroke, Ui};
use kiln_controls::Button;
use kiln_controls::choice::{self, Choice};
use kiln_controls::tip::group_on_if;
use kiln_layers::flats::{Flats, Ink, Scribble, Scribbles};
use kiln_layers::{Layers, Made, Pixels};
use kiln_look::Icon;
use kiln_look::colours::{BACKGROUND, TEXT};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint_nodes::scribbled::ReadLines;
use kiln_window::{Level, Requests};
use kiln_work::board::Sheet;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

/// How wide the middle of a stroke is drawn, in points, and how long the dashes are of one that keeps a place empty.
const MIDDLE: f32 = 1.5;
const DASH: f32 = 4.0;
/// How strong a stroke shows that has no colour.
const FAINT: f32 = 0.55;
/// Why there is nothing to follow.
const NO_LINES: &str = "There are no lines to follow yet: draw some, then scribble colours over them";

/// What a stroke of the tool does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(crate) enum Says {
    /// Which colour goes here.
    #[default]
    Colour,
    /// That nothing goes here.
    Empty,
    /// It takes strokes away.
    Rub,
}

/// A stroke that is being drawn.
pub(crate) struct Draws {
    says: Says,
    ink: Ink,
    width: f32,
    path: Vec<[f32; 2]>,
}

impl Draws {
    pub fn goes_to(&mut self, at: [f32; 2]) {
        self.path.push(at);
    }
}

/// What a thread found out.
enum Found {
    NoLines,
    Nothing,
    Colours(ReadLines, Pixels),
}

/// The work on one flats layer.
#[derive(Default)]
struct Work {
    /// The lines as they were read last.
    read: Option<ReadLines>,
    going: Option<(Arc<Scribbles>, Receiver<Found>)>,
    /// The version of the canvas in which there were no lines: it is no use to look again before that changes.
    lineless: Option<u64>,
}

/// The work on all of them, by canvas and layer.
#[derive(Default)]
pub(crate) struct Works(HashMap<(Place, Id), Work>);

impl Works {
    pub fn is_going(&self, canvas: Place) -> bool {
        self.0.iter().any(|((on, _), work)| *on == canvas && work.going.is_some())
    }
}

/// Finds out the colours of a flats layer of these layers.
fn find(layers: &Layers, id: Id, scribbles: &Scribbles, read: Option<ReadLines>) -> Found {
    let Some(picture) = layers.lines_of(&mut Made::default(), id) else { return Found::NoLines };
    let read = read.filter(|read| read.is_of(&picture)).or_else(|| ReadLines::of(picture));
    let Some(read) = read else { return Found::Nothing };
    read.coloured(scribbles).map_or(Found::Nothing, |pixels| Found::Colours(read, pixels))
}

/// The flats layers whose pixels do not show their strokes yet.
fn due(layers: &Layers) -> Vec<(Id, Arc<Scribbles>)> {
    layers.list().iter().filter_map(|layer| Some((layer.id, layer.flats()?.due()?.clone()))).collect()
}

impl Sheets {
    /// The flats layer that a stroke goes to now.
    pub fn flats(&self) -> Option<(Id, &Flats)> {
        let layers = self.painting.layers();
        let id = layers.flats_near(self.layer()?)?;
        Some((id, layers.get(id)?.flats()?))
    }

    /// Waits for the colours of every stroke, before something is done with the pixels.
    pub fn settle_flats(&mut self) {
        for (id, scribbles) in due(self.painting.layers()) {
            if let Found::Colours(_, pixels) = find(self.painting.layers(), id, &scribbles, None) {
                self.painting.wire(|layers| layers.show_flats(id, &scribbles, Some(&pixels)));
            }
        }
    }

    /// The flats layer follows its lines again, after they changed. No step: the colours follow from the lines and the strokes
    /// that there are, and undoing those brings back what they made.
    fn follow_lines(&mut self) -> Result<(), &'static str> {
        let Some((id, _)) = self.flats() else { return Ok(()) };
        if self.painting.layers().get(id).is_some_and(|layer| layer.lock_pixels) {
            return Err(LOCKED);
        }
        self.painting.wire(|layers| layers.flats_again(id));
        Ok(())
    }
}

const LOCKED: &str = "The flats layer's pixels are locked: unlock them in the Layers panel";

impl Paint {
    /// A stroke of the tool begins with the first or the second colour.
    pub(crate) fn press_scribble(&mut self, canvas: Place, which: usize, at: [f32; 2]) -> Result<Option<Does>, &'static str> {
        let Some(sheets) = self.canvases.get(&canvas) else { return Ok(None) };
        let layers = sheets.painting.layers();
        let target = sheets.flats().and_then(|(id, _)| layers.get(id));
        if target.is_some_and(|layer| layer.lock_pixels) {
            return Err(LOCKED);
        }
        if target.is_some_and(|layer| !layer.shown || layers.is_in_hidden(layer.id)) {
            return Err("The flats layer is hidden: show it to scribble on it");
        }
        // A see-through colour paints nothing, here as with every tool.
        let (says, ink) = match (self.kit.picks.says, self.kit.colours[which]) {
            (Says::Colour, Some(ink)) => (Says::Colour, Some(layers.colours().map_or(ink, |few| few.nearest(ink)))),
            (Says::Rub, _) => (Says::Rub, None),
            _ => (Says::Empty, None),
        };
        let width = self.kit.tip().map_or(1.0, |tip| tip.size as f32);
        if target.is_none() {
            if says != Says::Colour {
                return Err("Scribble a colour over some lines first");
            }
            let near = sheets.layer().ok_or(NO_LINES)?;
            // Copies cost almost nothing, and the user knows before the stroke is drawn.
            layers.clone().add_flats(near, Scribble::drawn(ink, width, &[at])).ok_or(NO_LINES)?;
        }
        ink.into_iter().for_each(|ink| self.kit.painted_with(ink));
        Ok(Some(Does::Scribble(Draws { says, ink, width, path: vec![at] })))
    }

    /// The stroke is over: it becomes one step.
    pub(crate) fn end_scribble(&mut self, canvas: Place, Draws { says, ink, width, path }: Draws) {
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let Some((id, flats)) = sheets.flats() else {
            let Some(near) = sheets.layer() else { return };
            let added = sheets.painting.change(true, |layers| layers.add_flats(near, Scribble::drawn(ink, width, &path)));
            return added.flatten().into_iter().for_each(|id| sheets.take_layer(id));
        };
        let scribbles = match says {
            Says::Rub => flats.scribbles().rubbed(&path, width),
            _ => Some(flats.scribbles().with(Scribble::drawn(ink, width, &path))),
        };
        if let Some(scribbles) = scribbles {
            sheets.take_layer(id);
            sheets.painting.change(true, |layers| layers.set_scribbles(id, scribbles));
        }
    }

    /// Shows the colours that are ready, and starts to work out those of strokes that changed, by hand or by undo.
    pub(crate) fn go_on_with_flats(&mut self, ctx: &Context, canvas: Place, kiln: &mut Requests) {
        let has_tool = self.kit.tool() == Tool::Flats;
        let Some(sheets) = self.canvases.get_mut(&canvas).filter(|sheets| sheets.is_open) else { return };
        for (key, work) in self.flats.0.iter_mut().filter(|(key, _)| key.0 == canvas) {
            let Some((scribbles, answer)) = &work.going else { continue };
            let found = match answer.try_recv() {
                Ok(found) => found,
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => Found::Nothing,
            };
            let (id, scribbles) = (key.1, scribbles.clone());
            work.going = None;
            match found {
                Found::NoLines => {
                    // They may be hidden: it waits for them.
                    if has_tool && work.lineless.is_none() {
                        let says = "This flats layer has no lines to follow: show the layer that they are on, or make that the reference";
                        kiln.say(Level::Info, says);
                    }
                    work.lineless = Some(sheets.painting.version());
                }
                Found::Nothing => {
                    sheets.painting.wire(|layers| layers.show_flats(id, &scribbles, None));
                    let says = "The flat colours could not be worked out: scribble again, or press Update flats";
                    kiln.say(Level::Warning, says);
                }
                Found::Colours(read, pixels) => {
                    (work.read, work.lineless) = (Some(read), None);
                    sheets.painting.wire(|layers| layers.show_flats(id, &scribbles, Some(&pixels)));
                }
            }
        }
        for (id, scribbles) in due(sheets.painting.layers()) {
            let work = self.flats.0.entry((canvas, id)).or_default();
            if work.going.is_some() || work.lineless == Some(sheets.painting.version()) {
                continue;
            }
            let (sends, answer) = channel();
            let (layers, read, own, ctx) = (sheets.painting.layers().clone(), work.read.clone(), scribbles.clone(), ctx.clone());
            thread::spawn(move || {
                // Nobody listens any more when the canvas is gone.
                let _ = sends.send(find(&layers, id, &own, read));
                ctx.request_repaint();
            });
            work.going = Some((scribbles, answer));
        }
        // Lines that were read are as large as the picture, so they are kept only while the tool is in hand.
        let layers = sheets.painting.layers();
        self.flats.0.retain(|(on, id), work| {
            work.going.is_some() || (has_tool && (*on != canvas || layers.get(*id).is_some_and(|layer| layer.flats().is_some())))
        });
    }

    /// Draws the stroke in hand, and the middle of those that there are.
    pub(crate) fn draw_scribbles(&self, ui: &Ui, canvas: Place, sheet: &Sheet) {
        if self.kit.tool() != Tool::Flats {
            return;
        }
        let p = ui.painter();
        let on_screen = |line: &[[f32; 2]]| -> Vec<Pos2> { line.iter().map(|point| sheet.view.to_screen((*point).into())).collect() };
        let colour = |ink: Ink| ink.map(|[r, g, b]| Color32::from_rgb(r, g, b));
        // Nobody can rub out what does not show.
        let shows = self.kit.picks.shows_scribbles || self.kit.picks.says == Says::Rub;
        if let Some((_, flats)) = self.canvases.get(&canvas).filter(|_| shows).and_then(Sheets::flats) {
            for scribble in &flats.scribbles().list {
                middle(p, on_screen(&scribble.points), colour(scribble.ink));
            }
        }
        let Some(Does::Scribble(draws)) = self.drag.as_ref().filter(|drag| drag.canvas == canvas).map(|drag| &drag.does) else { return };
        let ink = colour(draws.ink).unwrap_or_else(|| (if draws.says == Says::Rub { BACKGROUND } else { TEXT }).gamma_multiply(FAINT));
        let (wide, line) = (draws.width * sheet.view.zoom, on_screen(&draws.path));
        // See-through ends would show on the line.
        if draws.ink.is_some() || line.len() == 1 {
            line.first().into_iter().chain(line.last()).for_each(|end| _ = p.circle_filled(*end, wide / 2.0, ink));
        }
        p.add(Shape::line(line, PathStroke::new(wide, ink)));
    }

    /// The choices of the tool in the bar.
    pub(crate) fn flats_bar(&mut self, ui: &mut Ui, canvas: Option<Place>, kiln: &mut Requests) {
        says(ui, &mut self.kit);
        let sheets = canvas.and_then(|canvas| self.canvases.get_mut(&canvas));
        let off = match (&sheets, canvas) {
            (Some(sheets), _) if sheets.flats().is_none() => "Scribble a colour over some lines first",
            (Some(_), Some(canvas)) if self.flats.is_going(canvas) => "The colours are being worked out",
            (Some(_), _) => "",
            _ => crate::select_acts::NO_CANVAS,
        };
        let tip = "Follows the lines again, after you changed them. A new stroke does it too";
        let button = Button::quiet("Update flats").with_icon(Icon::Refresh).tip(tip).on_if(off.is_empty()).why_off(off);
        if button.show(ui).clicked()
            && let Some(Err(why)) = sheets.map(Sheets::follow_lines)
        {
            kiln.say(Level::Info, why);
        }
    }
}

fn says(ui: &mut Ui, kit: &mut Kit) {
    let choices = [
        Choice::icon(Says::Colour, Icon::Brush, "Colour").tip("Scribble a colour roughly where it belongs"),
        Choice::icon(Says::Empty, Icon::Dashed, "Empty").tip("Scribble where nothing should be filled"),
        Choice::icon(Says::Rub, Icon::Eraser, "Rub out").tip("Takes strokes away"),
    ];
    choice::row(ui, &mut kit.picks.says, &choices);
    let can_hide = kit.picks.says != Says::Rub;
    group_on_if(ui, can_hide, "The strokes always show while you rub them out", |ui| {
        let button = Button::icon(Icon::Eye, "Show the strokes").tip("While this tool is in hand");
        button.switches(&mut kit.picks.shows_scribbles).show(ui);
    });
}

/// Draws the middle of a stroke. One without a colour keeps a place empty.
fn middle(p: &Painter, line: Vec<Pos2>, colour: Option<Color32>) {
    if let [dot] = line[..] {
        p.circle_filled(dot, MIDDLE + 1.0, BACKGROUND);
        p.circle_filled(dot, MIDDLE, colour.unwrap_or(TEXT));
        return;
    }
    p.add(Shape::line(line.clone(), Stroke::new(MIDDLE * 2.0, BACKGROUND)));
    match colour {
        Some(colour) => _ = p.add(Shape::line(line, Stroke::new(MIDDLE, colour))),
        None => p.extend(Shape::dashed_line(&line, Stroke::new(MIDDLE, TEXT), DASH, DASH)),
    }
}
