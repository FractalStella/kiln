//! What is done to a canvas and to what is selected from a menu, the search or a key.
use crate::actions::{
    BORDER, COPY, COPY_CANVAS, CROP_TO_SELECTION, CUT, DELETE, DESELECT, ERASE_SELECTION, FILL_SELECTION, GROW, INVERT, MIRROR_CANVAS,
    MIRROR_CANVAS_DOWN, OF_CANVAS, OF_SELECTION, PASTE, RESIZE_CANVAS, RESTORE_CANVAS, SELECT_ALL, SELECT_PIXELS, SHRINK, SOFTEN,
    STROKE_SELECTION, TRANSFORM, TRIM, TURN_CANVAS, TURN_CANVAS_BACK,
};
use crate::module::{DELETED, Paint};
use crate::resizing::Resizing;
use crate::selecting::NO_LAYER;
use egui::{Context, Event};
use kiln_controls::keyboard;
use kiln_layers::{Area, Pixels, Reshape, shows};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint::{Job, On};
use kiln_selections::{Piece, Selection, clear, fill, recolour};
use kiln_system::background::{self, Job as Work};
use kiln_system::clipboard;
use kiln_window::{Level, Now, Request, Requests};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Why something is off that needs a selection.
const NOTHING_SELECTED: &str = "Select something first";
pub(crate) const NO_CANVAS: &str = "Click in a canvas first";

/// What was copied in Kiln.
#[derive(Default)]
pub(crate) struct Copied {
    picture: Option<Pixels>,
    /// What the system still has, when it did not take our copy: that is older.
    stale: Option<Pixels>,
    /// How many copies there were. Each is given on a thread of its own, one after the other.
    count: Arc<AtomicUsize>,
    turn: Arc<Mutex<()>>,
    /// It is being given to the system, which takes a moment for a large one.
    gives: Option<Work<Result<(), String>>>,
}

impl Copied {
    fn take(&mut self, ctx: &Context, picture: Pixels) -> Result<(), &'static str> {
        if picture.size().contains(&0) {
            return Err("What is selected is outside the canvas");
        }
        let (size, rows, ctx) = (picture.size(), picture.read(picture.area()), ctx.clone());
        (self.picture, self.stale) = (Some(picture), None);
        let own = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        let (count, turn) = (self.count.clone(), self.turn.clone());
        let give = move || {
            // It holds nothing that a crash could leave half done.
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            if count.load(Ordering::SeqCst) != own {
                return Ok(());
            }
            clipboard::copy_image(size, rows.into_flattened()).map_err(|why| why.to_string())
        };
        self.gives = Some(background::start(move || ctx.request_repaint(), give));
        Ok(())
    }

    /// Why the system did not take the last copy.
    fn refused(&mut self) -> Option<String> {
        let why = background::take(&mut self.gives)??.err()?;
        self.stale = theirs();
        Some(why)
    }

    /// The newest copy: of Kiln, or of another program.
    fn newest(&self) -> Option<Pixels> {
        let ours = self.picture.as_ref();
        if self.gives.is_some() {
            return ours.cloned();
        }
        // What comes back of our own copy can have lost some of what is see-through.
        let is_new = |theirs: &Pixels| self.stale.as_ref() != Some(theirs) && !ours.is_some_and(|ours| is_same(ours, theirs));
        theirs().filter(is_new).or_else(|| ours.cloned())
    }
}

/// The picture that the system has.
fn theirs() -> Option<Pixels> {
    clipboard::paste_image().and_then(|(size, rows)| Pixels::from_rows(size, rows.as_chunks().0))
}

/// Whether one picture is the other, apart from the colours of what is not opaque.
fn is_same(ours: &Pixels, theirs: &Pixels) -> bool {
    let (ours_rows, theirs_rows) = (ours.read(ours.area()), theirs.read(theirs.area()));
    ours.size() == theirs.size() && ours_rows.iter().zip(&theirs_rows).all(|(a, b)| a == b || a[3] < u8::MAX)
}

impl Paint {
    /// Does one of them. False when it is none of these.
    pub(crate) fn select_action(&mut self, id: &str, canvas: Place, kiln: &mut Requests) -> bool {
        let has_selection = self.canvases.get(&canvas).is_some_and(|sheets| sheets.painting.selection().is_some());
        let is_mine = OF_SELECTION.contains(&id) || OF_CANVAS.contains(&id) || OTHERS.contains(&id);
        if !is_mine {
            return false;
        }
        if (OF_SELECTION.contains(&id) || id == CUT) && !has_selection {
            kiln.say(Level::Info, NOTHING_SELECTED);
            return true;
        }
        let done = match id {
            TRANSFORM => {
                if !self.boxed_on(canvas) {
                    self.open_box(canvas, kiln);
                }
                return true;
            }
            _ => {
                self.end_all(kiln);
                self.act(id, canvas, kiln)
            }
        };
        if let Err(why) = done {
            kiln.say(Level::Info, why);
        }
        self.give_steps(canvas, kiln);
        true
    }

    fn act(&mut self, id: &str, canvas: Place, kiln: &mut Requests) -> Result<(), &'static str> {
        match id {
            SELECT_ALL | DESELECT | INVERT | SELECT_PIXELS | GROW | SHRINK | SOFTEN | BORDER => return self.select_anew(id, canvas),
            FILL_SELECTION | STROKE_SELECTION => return self.paint_selection(canvas, id == STROKE_SELECTION),
            DELETE | ERASE_SELECTION => return self.erase(canvas, "Erase"),
            COPY => self.copy_layer(canvas)?,
            CUT => {
                // Nothing that cannot be taken out is copied either.
                self.fills_on(canvas)?;
                self.copy_layer(canvas)?;
                return self.erase(canvas, "Cut");
            }
            PASTE => match self.copied.newest() {
                Some(picture) => self.paste_picture(canvas, picture, kiln),
                None => return Err("No picture was copied yet"),
            },
            COPY_CANVAS => {
                let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
                let all = sheets.painting.layers().picture(&mut sheets.made, None);
                let (picture, words) = match sheets.painting.selection() {
                    Some(selection) => (Piece::of(&all, selection).pixels, "Copied what is selected, with all layers"),
                    None => (all, "Copied the canvas"),
                };
                self.copied.take(&self.ctx, picture)?;
                kiln.say(Level::Done, words);
            }
            RESIZE_CANVAS => {
                let size = self.canvases.get(&canvas).ok_or(NO_LAYER)?.painting.layers().size();
                self.resizing = Some(Resizing::new(canvas, size, self.ctx.viewport_id()));
            }
            CROP_TO_SELECTION => {
                let area = self.canvases.get(&canvas).and_then(|sheets| sheets.painting.selection()).ok_or(NOTHING_SELECTED)?.area();
                self.crop_to(canvas, area, "Crop to the selection", kiln);
            }
            TRIM => {
                let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
                let drawn = sheets.painting.layers().picture(&mut sheets.made, None).drawn();
                if drawn.is_empty() {
                    return Err("Nothing to trim: the canvas is empty");
                }
                if drawn == Area::whole(sheets.painting.layers().size()) {
                    return Err("Nothing to trim: the picture reaches every edge");
                }
                self.crop_to(canvas, drawn, "Trim the canvas", kiln);
            }
            MIRROR_CANVAS | MIRROR_CANVAS_DOWN => {
                self.reshape(canvas, &Reshape::Mirror { left_right: id == MIRROR_CANVAS }, "Mirror the canvas", kiln);
            }
            TURN_CANVAS | TURN_CANVAS_BACK => {
                self.reshape(canvas, &Reshape::Quarter { clockwise: id == TURN_CANVAS }, "Turn the canvas", kiln);
            }
            RESTORE_CANVAS => kiln.ask(Request::Part(DELETED)),
            _ => {}
        }
        Ok(())
    }

    /// Selects what the mask of a layer shows.
    pub(crate) fn select_mask(&mut self, canvas: Place, id: Id, kiln: &mut Requests) {
        self.end_all(kiln);
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let Some(mask) = sheets.painting.pixels_on(On { layer: id, mask: true }) else { return };
        let Some(selection) = Selection::of_pixels(&mask.map(|pixel| [0, 0, 0, shows(pixel)])) else {
            return kiln.say(Level::Info, "This mask hides all of its layer");
        };
        sheets.painting.select(Some(selection));
        sheets.painting.end_select("Select from the mask");
    }

    /// Selects something else.
    fn select_anew(&mut self, id: &str, canvas: Place) -> Result<(), &'static str> {
        let (soft, by) = (self.kit.picks.soft, self.kit.picks.by);
        let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
        let (layers, was) = (sheets.painting.layers(), sheets.painting.selection().cloned());
        let size = layers.size();
        let was = || was.as_ref().ok_or(NOTHING_SELECTED);
        let (new, name) = match id {
            SELECT_ALL => (Selection::rectangle(Area::whole(size)), "Select all"),
            SELECT_PIXELS => {
                let layer = sheets.layer().and_then(|id| layers.get(id)).ok_or(NO_LAYER)?;
                let pixels = layer.pixels().ok_or("This layer has no pixels to select")?;
                (Some(Selection::of_pixels(pixels).ok_or("Nothing is on this layer yet")?), "Select what is on the layer")
            }
            INVERT => (was()?.inverted(size), "Invert the selection"),
            GROW => (was()?.grown(by as i32, size), "Grow the selection"),
            SHRINK => (was()?.grown(-(by as i32), size), "Shrink the selection"),
            SOFTEN => (was()?.softened(soft, size), "Soften the selection"),
            BORDER => (was()?.border(by, size), "Select the border"),
            _ => (None, "Deselect"),
        };
        let is_empty = new.is_none() && id != DESELECT;
        sheets.painting.select(new);
        sheets.painting.end_select(name);
        if is_empty { Err("Nothing is left selected") } else { Ok(()) }
    }

    /// Paints what is selected, or its border, with the first colour. Where that is see-through, paint goes.
    fn paint_selection(&mut self, canvas: Place, border: bool) -> Result<(), &'static str> {
        let (on, lock_opacity) = self.fills_on(canvas)?;
        let (ink, by) = (self.kit.colours[0], self.kit.picks.by);
        let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
        let size = sheets.painting.layers().size();
        let selection = sheets.painting.selection().cloned().ok_or(NOTHING_SELECTED)?;
        let selection = if border { selection.border(by, size).ok_or("It is too small to have a border")? } else { selection };
        let name = if border { "Paint the border" } else { "Fill the selection" };
        sheets.painting.begin_job(Job::new(on, name).with(ink))?;
        sheets.painting.go_on(|pixels, _| match ink {
            Some([r, g, b]) => fill(pixels, &selection, [r, g, b, u8::MAX], lock_opacity),
            None if lock_opacity => {}
            None => clear(pixels, &selection),
        });
        sheets.painting.lift(0.0);
        ink.into_iter().for_each(|ink| self.kit.painted_with(ink));
        Ok(())
    }

    /// Makes what is selected see-through. A layer that keeps its opacity takes the second colour there.
    fn erase(&mut self, canvas: Place, name: &'static str) -> Result<(), &'static str> {
        let (on, lock_opacity) = self.fills_on(canvas)?;
        let ink = self.kit.colours[1];
        let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
        let selection = sheets.painting.selection().cloned().ok_or(NOTHING_SELECTED)?;
        let colour = match ink {
            Some([r, g, b]) => [r, g, b, u8::MAX],
            None if lock_opacity => return Err("This layer keeps its opacity: it would take the second colour, and there is none"),
            None => [0; 4],
        };
        let inks = ink.filter(|_| lock_opacity);
        sheets.painting.begin_job(Job::new(on, name).with(inks))?;
        sheets.painting.go_on(|pixels, _| if lock_opacity { recolour(pixels, &selection, colour) } else { clear(pixels, &selection) });
        sheets.painting.lift(0.0);
        Ok(())
    }

    /// Copies what is selected of the current layer, or all of it.
    fn copy_layer(&mut self, canvas: Place) -> Result<(), &'static str> {
        let sheets = self.canvases.get(&canvas).ok_or(NO_LAYER)?;
        let pixels = sheets.on().and_then(|on| sheets.painting.pixels_on(on)).ok_or("This layer has no pixels to copy")?;
        let selection = sheets.painting.selection();
        let picture = selection.map_or_else(|| pixels.clone(), |selection| Piece::of(pixels, selection).pixels);
        self.copied.take(&self.ctx, picture)
    }

    /// Changes the size of a canvas, or turns it, with all that is on it.
    pub(crate) fn reshape(&mut self, canvas: Place, how: &Reshape, name: &str, kiln: &mut Requests) {
        self.end_all(kiln);
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        sheets.painting.reshape(how, name);
        // They were places on the canvas as it was.
        (sheets.last, sheets.source, sheets.far, sheets.floating) = (None, None, None, None);
        self.give_steps(canvas, kiln);
    }

    /// Hears the keys for copying, cutting and pasting, which egui has events of its own for.
    pub(crate) fn hear_clipboard(&mut self, ctx: &Context, canvas: Option<Place>, kiln: &mut Requests) {
        if let Some(why) = self.copied.refused() {
            kiln.say_more(Level::Warning, "Copied, but only in Kiln: the system did not take it", why);
        }
        let Some(canvas) = canvas.filter(|_| !keyboard::is_taken(ctx)) else { return };
        let mut heard = None;
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                let id = match event {
                    Event::Copy => COPY,
                    Event::Cut => CUT,
                    Event::Paste(_) | Event::PasteImage(_) => PASTE,
                    _ => return true,
                };
                heard = Some(id);
                false
            });
        });
        if let Some(id) = heard {
            self.select_action(id, canvas, kiln);
        }
    }

    /// Whether one of them can be done now. None when it is none of these.
    pub(crate) fn select_now(&self, id: &str, canvas: Option<Place>) -> Option<Now> {
        let needs_selection = OF_SELECTION.contains(&id) || id == CUT;
        if !needs_selection && !OF_CANVAS.contains(&id) && !OTHERS.contains(&id) {
            return None;
        }
        let has_selection = canvas.and_then(|canvas| self.canvases.get(&canvas)?.painting.selection()).is_some();
        let off = match canvas {
            None => Some(NO_CANVAS),
            Some(_) if needs_selection && !has_selection => Some(NOTHING_SELECTED),
            Some(canvas) if [FILL_SELECTION, STROKE_SELECTION, ERASE_SELECTION, CUT].contains(&id) => self.fills_on(canvas).err(),
            Some(canvas) if id == TRANSFORM => self.canvases.get(&canvas).and_then(|sheets| sheets.no_box()),
            _ => None,
        };
        Some(Now { on: None, off: off.map(Into::into) })
    }
}

/// Those that need a canvas and nothing else. Erasing is told apart from deleting a ruler where that is known.
const OTHERS: [&str; 9] = [SELECT_ALL, SELECT_PIXELS, TRANSFORM, COPY, CUT, PASTE, COPY_CANVAS, RESTORE_CANVAS, DELETE];
