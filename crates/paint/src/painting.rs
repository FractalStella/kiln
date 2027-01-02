//! A canvas that is worked on: strokes on its layers, the steps they make, and deleted layers to bring back. A frame takes in every point that
//! the pen gave, then shows the stroke once.

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use kiln_brushes::stroke::works_on_paint;
use kiln_brushes::{Brush, Carry, Damp, Group, Pen, Setup, Stroke};
use kiln_layers::received::Lost;
use kiln_layers::{Area, Bin, Edit, Kind, Layer, Layers, Made, Pixels, Removed};
use kiln_nodes::id::Id;

/// The last number that `Painting::version` gave. One for the whole program, as a closed drawing can be opened again.
static LAST_VERSION: AtomicU64 = AtomicU64::new(0);

fn next_version() -> u64 {
    LAST_VERSION.fetch_add(1, Ordering::Relaxed) + 1
}

/// A canvas while it is worked on. It keeps no steps itself: whoever has it takes them with [`Painting::take_step`].
pub struct Painting {
    layers: Layers,
    /// The layers after the last step.
    kept: Layers,
    /// The number of these, see [`Painting::version`].
    version: u64,
    /// The steps that nobody took yet.
    steps: VecDeque<Step>,
    bin: Bin,
    stroke: Option<Drawn>,
    /// Paper that earlier strokes left wet, and on which layer.
    damp: (Option<On>, Damp),
    /// The paint that the last stroke left on a brush, by the id of the brush.
    carried: Option<(String, Carry)>,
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
    /// The layers whose wires this step itself made or took away. All other wires stay as the board has them.
    wires: BTreeSet<Id>,
}

/// What is painted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct On {
    pub layer: Id,
    /// Its mask, and not the layer itself.
    pub mask: bool,
}

/// The stroke that is being drawn.
struct Drawn {
    on: On,
    stroke: Stroke,
    brush: String,
    keeps_paint: bool,
    name: &'static str,
    /// The colours it paints with, for a canvas with few colours. None for a brush that works on what is there.
    inks: Vec<[u8; 3]>,
    before: Pixels,
    /// The last point of the pen.
    last: Pen,
}

impl Painting {
    pub fn new(layers: Layers) -> Painting {
        Painting {
            kept: layers.clone(),
            layers,
            version: next_version(),
            steps: VecDeque::new(),
            bin: Bin::default(),
            stroke: None,
            damp: (None, Damp::default()),
            carried: None,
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
    fn keep(&mut self, name: Option<&str>) {
        if self.layers == self.kept {
            return;
        }
        let before = std::mem::replace(&mut self.kept, self.layers.clone());
        self.version = next_version();
        let name = name.map_or_else(|| Layers::step_name(&before, &self.layers), Into::into);
        let bytes = kiln_undo::Document::bytes_beside(&before, &self.layers);
        let is_wired = |layers: &Layers, id: Id| layers.get(id).is_some_and(|layer| layer.from.is_some());
        let all = before.list().iter().chain(self.layers.list()).map(|layer: &Layer| layer.id);
        let wires = all.filter(|id| is_wired(&before, *id) != is_wired(&self.layers, *id)).collect();
        self.steps.push_back(Step { name, bytes, before: Held { layers: before, wires } });
    }

    /// Puts other layers in the place of these, which `held` has then: undoes a step, and the next time does it again. A
    /// stroke that is being drawn goes.
    pub fn turn(&mut self, held: &mut Held) {
        self.cancel();
        // A change that is not over goes too.
        let now = self.kept.clone();
        held.layers.keep_wires(&now, &held.wires);
        self.layers = std::mem::replace(&mut held.layers, now);
        self.kept = self.layers.clone();
        self.version = next_version();
    }

    /// Changes what wires bring, or the wires themselves. That is no step: the board has its own, and what comes in belongs to
    /// where it comes from. So it is done to the layers as they are, and to those after the last step.
    pub fn wire<T>(&mut self, change: impl Fn(&mut Layers) -> T) -> T {
        // Most often both are the same, and only one has to be worked out.
        let is_one = self.stroke.is_none() && self.layers == self.kept;
        let made = change(&mut self.layers);
        self.version = next_version();
        if is_one {
            self.kept = self.layers.clone();
        } else {
            change(&mut self.kept);
        }
        made
    }

    /// Takes what a wire brings into a layer now, or None when that is nothing any more, and its version.
    pub fn receive(&mut self, id: Id, picture: Option<Pixels>, version: u64) {
        let source = |layers: &Layers| match &layers.get(id)?.kind {
            Kind::Received(received) => Some(received.source().cloned()),
            _ => None,
        };
        let is_alike = |was: Option<Pixels>| match (was, &picture) {
            (Some(was), Some(now)) => was.size() == now.size() && now.changed_since(&was).is_empty(),
            (None, None) => true,
            _ => false,
        };
        // A result that was kept is most often still right. Then nothing that uses this canvas is to be made again.
        if [&self.layers, &self.kept].into_iter().all(|layers| source(layers).is_some_and(is_alike)) {
            for layers in [&mut self.layers, &mut self.kept] {
                if let Some(Kind::Received(received)) = layers.get_mut(id).map(|layer| &mut layer.kind) {
                    received.version = Some(version);
                }
            }
            return;
        }
        self.wire(|layers| layers.receive(id, picture.clone(), Some(version)));
    }

    /// Takes the layer away that a wire brought.
    pub fn lose(&mut self, id: Id) -> Option<Lost> {
        let instead = Id::random();
        self.wire(|layers| layers.lose(id, instead))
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

    /// The pen lands. What the layers say counts more than `setup`: whether the opacity is locked, and how colours mix.
    /// Without a stroke, it says why not.
    pub fn press(&mut self, brush: &Brush, mut setup: Setup, on: On, pen: &Pen, group: &Group) -> Result<(), &'static str> {
        if let Some(why) = self.layers.why_not(Edit::Paint, on.layer, on.mask) {
            return Err(why);
        }
        self.cancel();
        let layer = self.layers.get(on.layer).ok_or("This layer is gone: pick another one")?;
        // An eraser takes paint away there too.
        setup.lock_opacity |= layer.keep_alpha && !on.mask && !setup.erase;
        setup.space = self.layers.space;
        let inks = if works_on_paint(brush) || setup.erase { vec![] } else { vec![setup.colour, setup.second] };
        let name = if setup.erase { "Erase" } else { "Brush stroke" };
        let mut stroke = Stroke::new(brush, setup, group);
        let keeps_paint = Stroke::keeps_paint(brush);
        if let Some((id, paint)) = self.carried.take().filter(|_| keeps_paint)
            && id == brush.id
        {
            stroke.resume(paint);
        }
        // Another layer is other paper.
        if self.damp.0 != Some(on) {
            self.damp = (Some(on), Damp::default());
        }
        let pixels = pixels_of(&mut self.layers, on).ok_or("This layer has no pixels to paint on")?;
        let before = pixels.clone();
        stroke.follow(pixels, pen, true);
        self.stroke = Some(Drawn { on, stroke, brush: brush.id.clone(), keeps_paint, name, inks, before, last: *pen });
        Ok(())
    }

    /// Does something with the stroke and the pixels it is on.
    fn with_stroke<T>(&mut self, job: impl FnOnce(&mut Stroke, &mut Pixels) -> T) -> Option<T> {
        let drawn = self.stroke.as_mut()?;
        Some(job(&mut drawn.stroke, pixels_of(&mut self.layers, drawn.on)?))
    }

    /// Takes in a point of the pen. It is drawn by the next [`Painting::show`].
    pub fn follow(&mut self, pen: &Pen) {
        self.add(pen, true);
    }

    /// Goes on in a straight line to this point, without the steadying of the brush.
    pub fn line_to(&mut self, pen: &Pen) {
        self.add(pen, false);
    }

    fn add(&mut self, pen: &Pen, steady: bool) {
        self.with_stroke(|stroke, pixels| stroke.follow(pixels, pen, steady));
        if let Some(drawn) = &mut self.stroke {
            drawn.last = *pen;
        }
    }

    /// The pen is down and did not move. Whether the brush goes on painting, and so has to be asked again.
    pub fn rest(&mut self, pen: &Pen) -> bool {
        self.with_stroke(|stroke, pixels| stroke.rest(pixels, pen)).unwrap_or_default()
    }

    /// Draws what came in, once in each frame.
    pub fn show(&mut self) {
        self.with_stroke(|stroke, pixels| stroke.show(pixels));
    }

    /// The pen lifts: ends the stroke, which becomes one step. `now` is in seconds, on the clock of the pen.
    pub fn lift(&mut self, now: f64) {
        let Some(mut drawn) = self.stroke.take() else { return };
        let Some(pixels) = pixels_of(&mut self.layers, drawn.on) else { return };
        // A steadied brush is behind the pen: it still goes to where that was.
        drawn.stroke.follow(pixels, &Pen { time: now, ..drawn.last }, false);
        drawn.stroke.finish(pixels, &mut self.damp.1, now);
        let parts = pixels.changed_since(&drawn.before);
        let area = parts.iter().fold(Area::default(), |all, part| all.join(&part.area));
        // A mask has no colours.
        if let Some(colours) = self.layers.colours().cloned().filter(|_| !drawn.on.mask)
            && let Some(pixels) = pixels_of(&mut self.layers, drawn.on)
        {
            colours.snap_stroke(pixels, area, &drawn.inks);
        }
        if drawn.keeps_paint {
            self.carried = drawn.stroke.carried().map(|paint| (drawn.brush, paint));
        }
        self.keep(Some(drawn.name));
    }

    /// Takes the stroke back that is being drawn.
    pub fn cancel(&mut self) {
        if let Some(drawn) = self.stroke.take()
            && let Some(pixels) = pixels_of(&mut self.layers, drawn.on)
        {
            *pixels = drawn.before;
        }
    }
}

/// The pixels of a layer painted by hand, or those of its mask.
fn pixels_of(layers: &mut Layers, on: On) -> Option<&mut Pixels> {
    let layer = layers.get_mut(on.layer)?;
    match (on.mask, &mut layer.kind) {
        (true, _) => layer.mask.as_mut().map(|mask| &mut mask.pixels),
        (false, Kind::Paint(pixels)) => Some(pixels),
        _ => None,
    }
}
