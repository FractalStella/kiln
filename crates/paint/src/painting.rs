//! A canvas that is worked on: strokes on its layers, the steps they make, and deleted layers to bring back. A frame takes in every point that
//! the pen gave, then shows the stroke once.

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use kiln_brushes::hard::Tip;
use kiln_brushes::shapes::{Outline, Shape};
use kiln_brushes::stroke::works_on_paint;
use kiln_brushes::{Brush, Carry, Damp, Group, Pen, Setup, Stroke, copies};
use kiln_layers::few::Own;
use kiln_layers::received::{Came, Lost};
use kiln_layers::symmetry::Turn;
use kiln_layers::{Area, Bin, Brought, Edit, Kind, Layer, Layers, Made, Pixels, Removed, Reshape, Wired};
use kiln_nodes::id::Id;
use kiln_nodes::wires::From;
use kiln_selections::{Keeper, Selection};
use kiln_undo::Document;

use crate::drawn::{Does, Drawn, End, Plain};

/// The last number that `Painting::version` gave. One for the whole program, as a closed drawing can be opened again.
static LAST_VERSION: AtomicU64 = AtomicU64::new(0);

fn next_version() -> u64 {
    LAST_VERSION.fetch_add(1, Ordering::Relaxed) + 1
}

/// A canvas while it is worked on. It keeps no steps itself: whoever has it takes them with [`Painting::take_step`].
pub struct Painting {
    pub(crate) layers: Layers,
    /// The layers after the last step.
    kept: Layers,
    /// What is selected, and what was after the last step. It is in no file.
    pub(crate) selection: Option<Selection>,
    kept_selection: Option<Selection>,
    /// The number of these, see [`Painting::version`].
    version: u64,
    /// The steps that nobody took yet.
    steps: VecDeque<Step>,
    bin: Bin,
    pub(crate) stroke: Option<Drawn>,
    /// The canvas before it took the colours of a palette by a wire, and after that.
    uncoloured: Option<Uncoloured>,
    /// What colours became since someone took it, for the colours that the user paints with.
    recoloured: Vec<[[u8; 3]; 2]>,
    /// Paper that earlier strokes left wet, and on which layer.
    damp: (Option<On>, Damp),
    /// The paint that the last stroke left on a brush, by the id of the brush.
    carried: Option<(String, Carry)>,
    /// What a stroke paints past one edge comes in on the other side, for a picture that is repeated.
    pub goes_round: bool,
}

/// Something that was done. To undo it, give `before` to [`Painting::turn`].
pub struct Step {
    /// What the user reads, such as "Brush stroke".
    pub name: String,
    pub before: Held,
    /// About how much memory `before` needs, as it shares most of its pixels with what came after.
    pub bytes: usize,
}

/// What a step holds: the layers on its other side.
pub struct Held {
    layers: Layers,
    selection: Option<Selection>,
    /// The layers whose wires this step itself made or took away. All other wires stay as the board has them.
    wires: BTreeSet<Id>,
}

/// See [`Painting::lose_palette`].
#[derive(Clone)]
struct Uncoloured {
    before: Layers,
    /// None while nothing came by the wire.
    after: Option<Layers>,
}

impl Uncoloured {
    /// Whether nothing was done to the canvas since, which is `now`.
    fn is_untouched(&self, now: &Layers) -> bool {
        match &self.after {
            Some(after) => after == now,
            None => {
                let mut wired = self.before.clone();
                wired.palette.clone_from(&now.palette);
                wired == *now
            }
        }
    }
}

/// What the wire of a palette brought, to put it back.
pub struct LostPalette {
    wired: Wired,
    uncoloured: Option<Uncoloured>,
    /// The canvas with the palette, and after it lost it.
    with: Layers,
    without: Layers,
}

impl LostPalette {
    /// Roughly how much memory it needs.
    pub fn bytes(&self) -> usize {
        let before = self.uncoloured.as_ref().map_or(0, |uncoloured| Document::bytes_beside(&uncoloured.before, &self.without));
        size_of::<LostPalette>() + Document::bytes_beside(&self.with, &self.without) + before
    }
}

/// What is painted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct On {
    pub layer: Id,
    /// Its mask, and not the layer itself.
    pub mask: bool,
}

impl Painting {
    pub fn new(layers: Layers) -> Painting {
        Painting {
            kept: layers.clone(),
            layers,
            selection: None,
            kept_selection: None,
            version: next_version(),
            steps: VecDeque::new(),
            bin: Bin::default(),
            stroke: None,
            uncoloured: None,
            recoloured: vec![],
            damp: (None, Damp::default()),
            carried: None,
            goes_round: false,
        }
    }

    /// As it is now, with what is drawn of a stroke so far.
    pub fn layers(&self) -> &Layers {
        &self.layers
    }

    /// As they were after the last step, without a stroke or a change that is not over: what is saved.
    pub fn settled(&self) -> &Layers {
        &self.kept
    }

    /// Another number each time [`Painting::settled`] changes, and never one that any canvas had before.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The oldest step that nobody took yet.
    pub fn take_step(&mut self) -> Option<Step> {
        self.steps.pop_front()
    }

    /// Makes a step of what changed since the last one. None when nothing did.
    pub(crate) fn keep(&mut self, name: Option<&str>) {
        let is_same = self.layers == self.kept;
        if is_same && self.selection == self.kept_selection {
            return;
        }
        let before = std::mem::replace(&mut self.kept, self.layers.clone());
        let selection = std::mem::replace(&mut self.kept_selection, self.selection.clone());
        // What is selected is no part of the drawing: nothing has to be worked out again.
        if !is_same {
            self.version = next_version();
        }
        let own_name = || if is_same { "Selection".into() } else { Layers::step_name(&before, &self.layers) };
        let name = name.map_or_else(own_name, Into::into);
        let bytes = Document::bytes_beside(&before, &self.layers) + selection.as_ref().map_or(0, Selection::bytes);
        let is_wired = |layers: &Layers, id: Id| layers.get(id).is_some_and(|layer| layer.from.is_some());
        let all = before.list().iter().chain(self.layers.list()).map(|layer: &Layer| layer.id);
        let wires = all.filter(|id| is_wired(&before, *id) != is_wired(&self.layers, *id)).collect();
        self.steps.push_back(Step { name, bytes, before: Held { layers: before, selection, wires } });
    }

    /// Puts other layers in the place of these, which `held` has then: undoes a step, and the next time does it again. A
    /// stroke that is being drawn goes.
    pub fn turn(&mut self, held: &mut Held) {
        self.cancel();
        // A change that is not over goes too.
        let now = self.kept.clone();
        held.layers.keep_wires(&now, &held.wires);
        if held.layers != now {
            self.version = next_version();
        }
        self.layers = std::mem::replace(&mut held.layers, now);
        self.kept = self.layers.clone();
        std::mem::swap(&mut self.kept_selection, &mut held.selection);
        self.selection = self.kept_selection.clone();
    }

    /// Changes what wires bring, or the wires themselves. That is no step: the board has its own, and what comes in belongs to
    /// where it comes from. So it is done to the layers as they are, and to those after the last step.
    pub fn wire<T>(&mut self, change: impl Fn(&mut Layers) -> T) -> T {
        // Most often both are the same, and only one has to be worked out.
        let is_one = self.stroke.is_none() && self.layers == self.kept;
        // What came by other wires belongs to both sides of this too.
        if let Some(Uncoloured { before, after }) = &mut self.uncoloured {
            change(before);
            if let Some(after) = after {
                change(after);
            }
        }
        let made = change(&mut self.layers);
        self.version = next_version();
        if is_one {
            self.kept = self.layers.clone();
        } else {
            change(&mut self.kept);
        }
        made
    }

    /// Takes what a wire brings into a layer now, and its version.
    pub fn receive(&mut self, id: Id, came: impl Into<Came>, version: u64) {
        let came = came.into();
        let is_there = |layers: &Layers| match (layers.get(id).map(|layer| &layer.kind), &came) {
            (Some(Kind::Received(received)), Came::Picture(picture)) => received.source() == Some(picture),
            (Some(Kind::Received(received)), _) => received.source().is_none(),
            (Some(Kind::Correction(correction)), Came::Correction(newest)) => correction == newest,
            (Some(Kind::Correction(_)), _) => true,
            _ => false,
        };
        // A result that was kept is most often still right. Then nothing that uses this canvas is to be made again.
        if [&self.layers, &self.kept].into_iter().all(is_there) {
            for layers in [&mut self.layers, &mut self.kept] {
                if let Some(layer) = layers.get_mut(id) {
                    layer.brought = Brought(Some(version));
                }
            }
            return;
        }
        self.wire(|layers| layers.receive(id, came.clone(), Some(version)));
    }

    /// Takes the layer away that a wire brought.
    pub fn lose(&mut self, id: Id) -> Option<Lost> {
        let instead = Id::random();
        self.wire(|layers| layers.lose(id, instead))
    }

    /// Follows a palette from now on, which comes by `from`.
    pub fn wire_palette(&mut self, from: &From) {
        self.uncoloured = Some(Uncoloured { before: self.kept.clone(), after: None });
        self.set_palette(Some(Wired { from: from.clone(), brought: Brought::default() }));
    }

    /// Changes only where the palette comes from.
    pub fn set_palette(&mut self, palette: Option<Wired>) {
        self.layers.palette.clone_from(&palette);
        self.kept.palette = palette;
        self.version = next_version();
    }

    /// Takes the palette from somewhere else. Its first colour takes the place of the first one of before, and so on.
    pub fn follow_palette(&mut self, from: &From) {
        if self.kept.palette.is_some() {
            self.wire_palette(from);
        }
    }

    /// Takes the colours that the wire of the palette brings now, or None when it brings nothing any more: then those that are
    /// there stay. As with [`Painting::wire`], this is no step. During a stroke it does nothing: the version stays the old one, and
    /// so they are brought again after it.
    pub fn receive_palette(&mut self, colours: Option<&[Own]>, version: u64) {
        if self.is_drawing() {
            return;
        }
        let Some(colours) = colours else { return self.mark_palette(version) };
        let is_first = self.uncoloured.as_ref().is_some_and(|uncoloured| uncoloured.after.is_none());
        let is_untouched = self.uncoloured.as_ref().is_some_and(|uncoloured| uncoloured.is_untouched(&self.kept));
        let was = self.kept.colours().cloned();
        let is_one = self.layers == self.kept;
        self.layers.take_palette(colours, is_first);
        if is_one {
            self.kept = self.layers.clone();
        } else {
            self.kept.take_palette(colours, is_first);
        }
        self.mark_palette(version);
        if let (Some(was), Some(now)) = (&was, self.kept.colours()) {
            let changes = was.changes(now);
            // One that changed before goes on to what it is now. All at once, as two colours can change places.
            for [_, last] in &mut self.recoloured {
                *last = changes.iter().find(|[was, _]| was == last).map_or(*last, |[_, now]| *now);
            }
            let is_new = |[was, _]: &[[u8; 3]; 2]| self.recoloured.iter().all(|[first, _]| first != was);
            let new: Vec<_> = changes.into_iter().filter(is_new).collect();
            self.recoloured.extend(new);
        }
        if self.kept.colours() != was.as_ref() {
            self.version = next_version();
        }
        if is_untouched {
            self.uncoloured.iter_mut().for_each(|uncoloured| uncoloured.after = Some(self.kept.clone()));
        } else if is_first {
            // What was done while nothing came is in the colours of the palette now.
            self.uncoloured = None;
        }
    }

    fn mark_palette(&mut self, version: u64) {
        for layers in [&mut self.layers, &mut self.kept] {
            if let Some(palette) = &mut layers.palette {
                palette.brought = Brought(Some(version));
            }
        }
    }

    /// Stops following a palette. The canvas has all colours again, and when nothing was done to it since it took the palette,
    /// it looks as it did before.
    pub fn lose_palette(&mut self) -> Option<LostPalette> {
        let wired = self.kept.palette.clone()?;
        self.cancel();
        let (uncoloured, with) = (self.uncoloured.take(), self.kept.clone());
        self.kept.palette = None;
        // One that followed another palette before this one has no look without any.
        match uncoloured.as_ref().filter(|uncoloured| uncoloured.before.palette.is_none()) {
            Some(uncoloured) if uncoloured.is_untouched(&with) => self.kept = uncoloured.before.clone(),
            // Nothing came, so its colours are its own.
            Some(Uncoloured { after: None, .. }) => {}
            _ => self.kept.set_colours(None),
        }
        self.layers = self.kept.clone();
        self.version = next_version();
        Some(LostPalette { wired, uncoloured, with, without: self.kept.clone() })
    }

    /// Follows it again.
    pub fn give_back_palette(&mut self, lost: LostPalette) {
        self.cancel();
        if self.kept == lost.without {
            self.kept = lost.with;
            self.uncoloured = lost.uncoloured;
            self.layers = self.kept.clone();
            self.version = next_version();
            return;
        }
        // Something was done to it meanwhile, so it takes the same colours once more.
        self.wire_palette(&lost.wired.from);
        let has_come = lost.uncoloured.is_none_or(|uncoloured| uncoloured.after.is_some());
        if let Some(colours) = lost.with.colours().filter(|_| has_come) {
            for layers in [&mut self.layers, &mut self.kept] {
                layers.take_palette(colours.list(), true);
            }
            self.set_palette(Some(lost.wired));
            self.uncoloured.iter_mut().for_each(|uncoloured| uncoloured.after = Some(self.kept.clone()));
        }
    }

    /// What colours became since the last call, as a palette changed them: what each was, and is now.
    pub fn take_recoloured(&mut self) -> Vec<[[u8; 3]; 2]> {
        std::mem::take(&mut self.recoloured)
    }

    /// The pixels of a layer, or those of its mask. None when it has none.
    pub fn pixels_on(&self, on: On) -> Option<&Pixels> {
        let layer = self.layers.get(on.layer)?;
        if on.mask { layer.mask.as_ref().map(|mask| &mask.pixels) } else { layer.pixels() }
    }

    pub fn is_drawing(&self) -> bool {
        self.stroke.is_some()
    }

    /// Changes the layers, and makes one step of it, which is named after what changed. A change that is not over, such as
    /// that of a slider, is made with `is_over` false until the last one. Nothing happens during a stroke.
    pub fn change<T>(&mut self, is_over: bool, change: impl FnOnce(&mut Layers) -> T) -> Option<T> {
        if self.is_drawing() {
            return None;
        }
        let made = change(&mut self.layers);
        if is_over {
            self.keep(None);
        }
        Some(made)
    }

    /// Makes the canvas larger or smaller, turns it or mirrors it, with everything on it, as one step with this name. Nothing is
    /// selected then.
    pub fn reshape(&mut self, how: &Reshape, name: &str) {
        self.cancel();
        self.layers.reshape(how);
        // Its wet paper and what was selected are where they were.
        (self.selection, self.damp) = (None, (None, Damp::default()));
        self.keep(Some(name));
    }

    /// Deletes layers. They can be brought back also when undo has forgotten them. False when something has to stay.
    pub fn remove(&mut self, ids: &[Id]) -> bool {
        let Some(removed) = self.change(true, |layers| layers.remove(ids)).flatten() else { return false };
        self.bin.put(removed);
        true
    }

    /// Lays layers together, as [`Layers::merge`] does. Those that went can be brought back.
    pub fn merge(&mut self, ids: &[Id]) -> Result<Id, &'static str> {
        if let Some(why) = self.layers.merge_why_not(ids) {
            return Err(why);
        }
        let merged = self.change(true, |layers| layers.merge(&mut Made::default(), ids)).flatten();
        let (id, removed) = merged.ok_or("These layers cannot be merged now")?;
        self.bin.put(removed);
        Ok(id)
    }

    /// Makes one layer of a folder, as [`Layers::folder_to_layer`] does. The folder can be brought back with all that was in it.
    pub fn flatten(&mut self, folder: Id) -> Option<Id> {
        let (id, removed) = self.change(true, |layers| layers.folder_to_layer(&mut Made::default(), folder)).flatten()?;
        self.bin.put(removed);
        Some(id)
    }

    /// Makes ordinary layers of a flats layer, as [`Layers::split_flats`] does. Gives the topmost.
    pub fn split_flats(&mut self, id: Id) -> Option<Id> {
        if self.is_drawing() {
            return None;
        }
        let (top, removed) = self.layers.split_flats(id)?;
        self.keep(Some("One layer for each colour"));
        self.bin.put(removed);
        Some(top)
    }

    /// What [`Painting::bring_back`] would bring back.
    pub fn removed(&self) -> Option<&Removed> {
        self.bin.next(&self.layers)
    }

    /// Brings back the layers that were deleted last and are not there. Gives the last one.
    pub fn bring_back(&mut self) -> Option<Id> {
        if self.is_drawing() {
            return None;
        }
        let removed = self.bin.take(&self.layers)?;
        self.change(true, |layers| layers.bring_back(&removed)).flatten()
    }

    /// Why nothing can be drawn there, or the layer.
    pub(crate) fn to_draw(&self, edit: Edit, on: On) -> Result<&Layer, &'static str> {
        match self.layers.why_not(edit, on.layer, on.mask) {
            Some(why) => Err(why),
            None => self.layers.get(on.layer).ok_or("This layer is gone: pick another one"),
        }
    }

    /// The pen lands. What the layers say counts more than `setup`: whether the opacity is locked, and how colours mix.
    /// The symmetry that shows draws the copies. Without a stroke, it says why not.
    pub fn press(&mut self, brush: &Brush, mut setup: Setup, on: On, pen: &Pen, group: &Group) -> Result<(), &'static str> {
        // An eraser takes paint away there too.
        setup.lock_opacity |= self.to_draw(Edit::Paint, on)?.keep_alpha && !on.mask && !setup.erase;
        setup.space = self.layers.space;
        setup.within = self.selection.as_ref().map(Selection::area);
        self.cancel();
        let inks = if works_on_paint(brush) || setup.erase { vec![] } else { vec![setup.colour, setup.second] };
        let name = if setup.erase { "Erase" } else { "Brush stroke" };
        let keeps_paint = Stroke::keeps_paint(brush);
        let carried = self.carried.take().filter(|(id, _)| keeps_paint && *id == brush.id);
        // All copies of a brush that copies would take the same piece of the picture.
        let turns = if setup.source.is_some() { vec![Turn::NONE] } else { self.layers.copies(None) };
        let make = |copy| {
            let mut stroke = Stroke::new(brush, setup.clone(), group);
            if let Some((_, paint)) = &carried {
                stroke.resume(*paint);
            }
            (copy, stroke)
        };
        let copies = copies(&turns, self.goes_round, self.layers.size()).into_iter().map(make).collect();
        // Another layer is other paper.
        if self.damp.0 != Some(on) {
            self.damp = (Some(on), Damp::default());
        }
        self.begin(on, pen, (name, inks), Does::Brush { copies, brush: brush.id.clone(), keeps_paint })?;
        self.follow(pen);
        Ok(())
    }

    fn begin(&mut self, on: On, pen: &Pen, (name, inks): (&'static str, Vec<[u8; 3]>), does: Does) -> Result<(), &'static str> {
        let before = pixels_of(&mut self.layers, on).ok_or("This layer has no pixels to paint on")?.clone();
        // A stroke sees itself to a layer that keeps its opacity.
        let keeper = Keeper::new(&before, self.selection.as_ref(), false);
        self.stroke = Some(Drawn { on, name, inks, before, keeper, last: *pen, does });
        Ok(())
    }

    /// What a tool without a brush paints with on this layer. None as a colour takes paint away, which `is_eraser` does also where
    /// the layer keeps its opacity.
    fn plain(&self, colour: Option<[u8; 3]>, is_eraser: bool, on: On) -> Result<Plain, &'static str> {
        Ok(Plain {
            colour: colour.filter(|_| !is_eraser),
            lock_opacity: self.to_draw(Edit::Paint, on)?.keep_alpha && !on.mask && !is_eraser,
            turns: self.layers.copies(None),
            goes_round: self.goes_round,
            space: self.layers.space,
        })
    }

    /// The pen lands with a tip that paints hard pixels. Without a colour it takes paint away.
    pub fn press_hard(&mut self, tip: Tip, colour: Option<[u8; 3]>, is_eraser: bool, on: On, pen: &Pen) -> Result<(), &'static str> {
        let plain = self.plain(colour, is_eraser, on)?;
        self.cancel();
        let name = if is_eraser { "Erase" } else { "Pencil stroke" };
        let last = [pen.at.0.floor() as i32, pen.at.1.floor() as i32];
        let inks = plain.colour.into_iter().collect();
        self.begin(on, pen, (name, inks), Does::Hard { tip, plain, last })?;
        self.follow(pen);
        Ok(())
    }

    /// The pen lands where a shape begins. Nothing of it shows before [`Painting::shape_to`].
    pub fn press_shape(
        &mut self,
        shape: Shape,
        smooth: bool,
        colour: Option<[u8; 3]>,
        on: On,
        (from, pen): (End, &Pen),
    ) -> Result<(), &'static str> {
        let plain = self.plain(colour, false, on)?;
        self.cancel();
        let name = match shape.outline {
            Outline::Line if shape.arrow => "Arrow",
            Outline::Line => "Line",
            Outline::Box => "Rectangle",
            Outline::Ellipse => "Ellipse",
        };
        let inks = plain.colour.into_iter().collect();
        let (full, shape) = (shape.tip, Shape { tip: shape.tip.pressed(pen.pressure), ..shape });
        self.begin(on, pen, (name, inks), Does::Shape { shape, full, smooth, plain, from })
    }

    /// Draws the shape again, up to another place: see [`Drawn::end_at`].
    pub fn shape_to(&mut self, to: End, pressure: f32, is_even: bool) {
        self.with_stroke(|drawn, pixels| drawn.end_at(pixels, to, pressure, is_even));
    }

    /// Does something with the stroke and the pixels it is on.
    pub(crate) fn with_stroke<T>(&mut self, job: impl FnOnce(&mut Drawn, &mut Pixels) -> T) -> Option<T> {
        let drawn = self.stroke.as_mut()?;
        let pixels = pixels_of(&mut self.layers, drawn.on)?;
        Some(job(drawn, pixels))
    }

    /// Takes in a point of the pen. It is drawn by the next [`Painting::show`].
    pub fn follow(&mut self, pen: &Pen) {
        self.with_stroke(|drawn, pixels| drawn.follow(pixels, pen, true));
    }

    /// Goes on in a straight line to this point, without the steadying of the brush.
    pub fn line_to(&mut self, pen: &Pen) {
        self.with_stroke(|drawn, pixels| drawn.follow(pixels, pen, false));
    }

    /// The pen is down and did not move. Whether the brush goes on painting, and so has to be asked again.
    pub fn rest(&mut self, pen: &Pen) -> bool {
        self.with_stroke(|drawn, pixels| drawn.rest(pixels, pen)).unwrap_or_default()
    }

    /// Draws what came in, once in each frame.
    pub fn show(&mut self) {
        self.with_stroke(|drawn, pixels| drawn.show(pixels));
    }

    /// The pen lifts: ends the stroke, which becomes one step. `now` is in seconds, on the clock of the pen.
    pub fn lift(&mut self, now: f64) {
        let Some(mut drawn) = self.stroke.take() else { return };
        let Some(pixels) = pixels_of(&mut self.layers, drawn.on) else { return };
        drawn.finish(pixels, &mut self.damp.1, now);
        let parts = pixels.changed_since(&drawn.before);
        let area = parts.iter().fold(Area::default(), |all, part| all.join(&part.area));
        // A mask has no colours.
        if let Some(colours) = self.layers.colours().cloned().filter(|_| !drawn.on.mask)
            && let Some(pixels) = pixels_of(&mut self.layers, drawn.on)
        {
            colours.snap_stroke(pixels, area, &drawn.inks);
        }
        let name = drawn.name;
        if drawn.keeps_paint() {
            self.carried = drawn.carried();
        }
        self.keep(Some(name));
    }

    /// Takes the stroke back that is being drawn.
    pub fn cancel(&mut self) {
        if let Some(drawn) = self.stroke.take()
            && let Some(pixels) = pixels_of(&mut self.layers, drawn.on)
        {
            *pixels = drawn.before;
            self.selection = self.kept_selection.clone();
        }
    }
}

/// The pixels of a layer painted by hand, or those of its mask.
pub(crate) fn pixels_of(layers: &mut Layers, on: On) -> Option<&mut Pixels> {
    let layer = layers.get_mut(on.layer)?;
    match (on.mask, &mut layer.kind) {
        (true, _) => layer.mask.as_mut().map(|mask| &mut mask.pixels),
        (false, Kind::Paint(pixels)) => Some(pixels),
        _ => None,
    }
}
