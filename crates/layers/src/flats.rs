//! Flats layers: rough strokes of colour over line art, and the flat colours that are made of them. The strokes are what the
//! user draws, so undo, copies and files go by them. The pixels follow a moment later, from whoever works them out: see
//! [`Flats::due`].

use std::ops::RangeInclusive;
use std::sync::Arc;

use kiln_base::blend::Blend;
use kiln_base::geom::{segment_distance, simplify_line};
use kiln_nodes::id::Id;

use crate::corners::Point;
use crate::layer::{Kind, Layer};
use crate::layers::{Layers, Place};
use crate::mix::Made;
use crate::pixels::Pixels;
use crate::removed::Removed;

/// A colour, or None where nothing is to be filled.
pub type Ink = Option<[u8; 3]>;

/// The most colours that one layer tells apart.
pub const MOST_COLOURS: usize = 254;
/// How wide a stroke can be, in pixels.
pub const WIDTHS: RangeInclusive<f32> = 0.1..=4096.0;
/// How far the points that are kept of a stroke may stray from those of the pen, as a part of its width.
const STRAY: f32 = 0.05;
/// How close together its points are to rub it out, as a part of its width, so that it is cut near the rubber.
const STEP: f32 = 0.25;
/// From this opacity on a pixel hides what is below it. A layer with this share of such pixels is a drawing on paper, such as a
/// scan, and not lines on their own.
const SOLID: u8 = 250;
const PAPER: f32 = 0.99;

/// One stroke. It has at least one point.
#[derive(Clone, Debug, PartialEq)]
pub struct Scribble {
    pub ink: Ink,
    pub width: f32,
    pub points: Vec<Point>,
}

/// The strokes of a layer, the oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scribbles {
    /// Copies share them.
    pub list: Vec<Arc<Scribble>>,
    /// The lines are below this layer, as of a drawing on its own paper, and not above it.
    pub below: bool,
}

/// What a flats layer has.
#[derive(Clone, Debug)]
pub struct Flats {
    scribbles: Arc<Scribbles>,
    /// The strokes that the pixels show.
    made: Option<Arc<Scribbles>>,
    pixels: Pixels,
}

/// The pixels follow from the strokes and the lines, so another picture is no step to undo.
impl PartialEq for Flats {
    fn eq(&self, other: &Flats) -> bool {
        is_same(&self.scribbles, &other.scribbles)
    }
}

fn is_same(a: &Arc<Scribbles>, b: &Arc<Scribbles>) -> bool {
    Arc::ptr_eq(a, b) || a == b
}

impl Scribble {
    /// The stroke of a pen that went along `path`, with no more points than its form needs.
    pub fn drawn(ink: Ink, width: f32, path: &[Point]) -> Scribble {
        Scribble { ink, width, points: simplify_line(path, width * STRAY) }
    }

    /// The pieces that it is made of. A single point is one without length.
    pub fn pieces(&self) -> impl Iterator<Item = (Point, Point)> {
        pieces(&self.points)
    }

    /// What is left of it after a rubber so `wide` went along `path`. None when that missed it.
    fn rubbed(&self, path: &[Point], wide: f32) -> Option<Vec<Scribble>> {
        let reach = (self.width + wide) * 0.5;
        let mut left: Vec<Vec<Point>> = vec![vec![]];
        let mut is_hit = false;
        for p in spaced(&self.points, (self.width * STEP).max(1.0)) {
            if pieces(path).any(|(a, b)| segment_distance(p, a, b) < reach) {
                is_hit = true;
                left.push(vec![]);
            } else if let Some(run) = left.last_mut() {
                run.push(p);
            }
        }
        let left = left.iter().filter(|run| !run.is_empty());
        is_hit.then(|| left.map(|run| Scribble::drawn(self.ink, self.width, run)).collect())
    }
}

fn pieces(line: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    let dot = (line.len() == 1).then(|| (line[0], line[0]));
    line.windows(2).map(|two| (two[0], two[1])).chain(dot)
}

/// `line` with points no farther than `step` apart.
fn spaced(line: &[Point], step: f32) -> Vec<Point> {
    let mut out: Vec<Point> = line.first().copied().into_iter().collect();
    for (a, b) in line.windows(2).map(|two| (two[0], two[1])) {
        let count = ((b[0] - a[0]).hypot(b[1] - a[1]) / step).ceil().max(1.0) as usize;
        let parts = (1..=count).map(|n| n as f32 / count as f32);
        out.extend(parts.map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]));
    }
    out
}

impl Scribbles {
    /// With one more on top.
    pub fn with(&self, scribble: Scribble) -> Scribbles {
        let mut all = self.clone();
        all.list.push(Arc::new(scribble));
        all
    }

    /// Without what a rubber so `wide` touched on its way along `path`. None when it touched nothing.
    pub fn rubbed(&self, path: &[Point], wide: f32) -> Option<Scribbles> {
        let mut is_hit = false;
        let mut list = vec![];
        for scribble in &self.list {
            match scribble.rubbed(path, wide) {
                Some(left) => {
                    is_hit = true;
                    list.extend(left.into_iter().map(Arc::new));
                }
                None => list.push(scribble.clone()),
            }
        }
        is_hit.then_some(Scribbles { list, below: self.below })
    }

    /// The colours, in the order in which they were first used. One more than there can be is left out.
    pub fn colours(&self) -> Vec<[u8; 3]> {
        let mut all = vec![];
        for ink in self.list.iter().filter_map(|scribble| scribble.ink) {
            if all.len() < MOST_COLOURS && !all.contains(&ink) {
                all.push(ink);
            }
        }
        all
    }

    fn each(&self, f: impl Fn(&Scribble) -> Scribble) -> Scribbles {
        Scribbles { list: self.list.iter().map(|scribble| Arc::new(f(scribble))).collect(), below: self.below }
    }

    /// Each point where `to` puts it, and as much wider as `by` says.
    pub(crate) fn moved(&self, by: f32, to: impl Fn(Point) -> Point) -> Scribbles {
        self.each(|scribble| Scribble {
            ink: scribble.ink,
            width: (scribble.width * by).clamp(*WIDTHS.start(), *WIDTHS.end()),
            points: scribble.points.iter().map(|point| to(*point)).collect(),
        })
    }

    /// In the colours that `to` makes of theirs.
    pub(crate) fn recoloured(&self, to: impl Fn([u8; 3]) -> [u8; 3]) -> Scribbles {
        self.each(|scribble| Scribble { ink: scribble.ink.map(&to), ..scribble.clone() })
    }
}

impl Flats {
    /// With the pixels that were made of these strokes before, if they were.
    pub fn new(scribbles: Scribbles, pixels: Pixels, is_made: bool) -> Flats {
        let scribbles = Arc::new(scribbles);
        Flats { made: is_made.then(|| scribbles.clone()), scribbles, pixels }
    }

    pub fn scribbles(&self) -> &Arc<Scribbles> {
        &self.scribbles
    }

    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }

    /// The strokes that the pixels do not show yet.
    pub fn due(&self) -> Option<&Arc<Scribbles>> {
        Some(&self.scribbles).filter(|now| self.made.as_ref().is_none_or(|made| !is_same(made, now)))
    }

    /// Changes the strokes along with the pixels, so that what showed them still does.
    pub(crate) fn follow(&mut self, scribbles: Scribbles, pixels: Pixels) {
        let is_due = self.due().is_some();
        (self.scribbles, self.pixels) = (Arc::new(scribbles), pixels);
        self.made = (!is_due).then(|| self.scribbles.clone());
    }
}

impl Layer {
    /// The flats on it, when it is a layer of those.
    pub fn flats(&self) -> Option<&Flats> {
        if let Kind::Flats(flats) = &self.kind { Some(flats) } else { None }
    }
}

impl Layers {
    /// The flats layer that strokes go to while `near` is the current layer: that one, or else the topmost one that shows beside
    /// it.
    pub fn flats_near(&self, near: Id) -> Option<Id> {
        let here = self.get(near)?;
        let is_one = |layer: &&Layer| layer.flats().is_some() && layer.shown && layer.folder == here.folder;
        let beside = || self.list().iter().rev().find(is_one).map(|layer| layer.id);
        here.flats().map(|_| near).or_else(beside)
    }

    /// Gives a flats layer other strokes.
    pub fn set_scribbles(&mut self, id: Id, scribbles: Scribbles) {
        if let Some(Kind::Flats(flats)) = self.get_mut(id).map(|layer| &mut layer.kind) {
            flats.scribbles = Arc::new(scribbles);
        }
    }

    /// Puts in the pixels that were made of these strokes, or None when they could not be made: then nobody tries again before the
    /// strokes change.
    pub fn show_flats(&mut self, id: Id, scribbles: &Arc<Scribbles>, pixels: Option<&Pixels>) {
        let size = self.size();
        let Some(Kind::Flats(flats)) = self.get_mut(id).map(|layer| &mut layer.kind) else { return };
        // The canvas can have another size since.
        if pixels.is_none_or(|pixels| pixels.size() == size) {
            flats.made = Some(scribbles.clone());
            pixels.into_iter().for_each(|pixels| flats.pixels.clone_from(pixels));
        }
    }

    /// The pixels of a flats layer are to be made again, such as after its lines changed.
    pub fn flats_again(&mut self, id: Id) {
        if let Some(Kind::Flats(flats)) = self.get_mut(id).map(|layer| &mut layer.kind) {
            flats.made = None;
        }
    }

    /// Whether lines can come from a layer: it has pixels, and not such as were made of lines.
    fn has_lines(layer: &Layer) -> bool {
        layer.pixels().is_some() && layer.flats().is_none()
    }

    /// The reference layer, which has the lines when there is one.
    fn line_reference(&self) -> Option<&Layer> {
        self.list().iter().find(|layer| layer.reference && Layers::has_lines(layer))
    }

    /// Whether lines could come from a layer that shows. One that is only to look at counts only as the reference.
    fn shows_lines(&self, layer: &Layer) -> bool {
        layer.shown && Layers::has_lines(layer) && !self.is_private(layer.id) && !self.is_in_hidden(layer.id)
    }

    /// The lines that a flats layer follows: the reference layer, or else every layer that shows above it, or below it when its
    /// lines are there. None when there are none.
    pub fn lines_of(&self, made: &mut Made, id: Id) -> Option<Pixels> {
        let below = self.get(id)?.flats()?.scribbles.below;
        // As the fill tool reads it: its pixels alone, shown or not.
        if let Some(reference) = self.line_reference() {
            return reference.pixels().cloned();
        }
        let at = self.place(id)?;
        let range = if below { 0..at } else { at + 1..self.list().len() };
        let all: Vec<Id> = self.list()[range].iter().filter(|layer| self.shows_lines(layer)).map(|layer| layer.id).collect();
        (!all.is_empty()).then(|| self.picture_of(made, &all))
    }

    /// Adds a flats layer with its first stroke, when nothing but `near` is known of where: below the nearest layer with something
    /// drawn. Where that is a drawing on its own paper it goes above and multiplies, or it would not be seen. None when there is
    /// nothing to take lines from.
    pub fn add_flats(&mut self, near: Id, first: Scribble) -> Option<Id> {
        let here = self.place(near)?;
        let is_drawn = |layer: &&Layer| self.shows_lines(layer) && layer.pixels().is_some_and(|pixels| !pixels.drawn().is_empty());
        let (down, up) = self.list().split_at(here + 1);
        let nearest = || down.iter().rev().find(is_drawn).or_else(|| up.iter().find(is_drawn));
        let lines = self.line_reference().or_else(nearest)?;
        let is_paper = lines.pixels().is_some_and(is_paper);
        // Paper with drawings above it is a background, and the lines are those drawings.
        let above = self.place(lines.id)? + 1;
        let is_background = is_paper && self.line_reference().is_none() && self.list()[above..].iter().any(|layer| is_drawn(&layer));
        let (lines, below) = (lines.id, is_paper && !is_background);
        let flats = Flats::new(Scribbles { list: vec![Arc::new(first)], below }, Pixels::new(self.size()), false);
        let mut layer = Layer::new(self.free_name_like("Flats"), Kind::Flats(flats));
        if below {
            layer.blend = Blend::Multiply;
        }
        self.add(layer, if is_paper { Place::Above } else { Place::Below }, lines)
    }

    /// Makes ordinary layers of a flats layer, one for each colour that it shows, in its place and with its settings. Gives the
    /// topmost of them, and the flats layer. None when it shows nothing.
    pub fn split_flats(&mut self, id: Id) -> Option<(Id, Removed)> {
        let from = self.get(id)?.clone();
        let flats = from.flats()?;
        let mut top = id;
        for (n, colour) in flats.scribbles.colours().into_iter().enumerate() {
            let only = flats.pixels.map(|pixel| if pixel[3] != 0 && pixel[..3] == colour { pixel } else { [0; 4] });
            if only.drawn().is_empty() {
                continue;
            }
            let (name, kind) = (self.free_name_like(&format!("{} {}", from.name, n + 1)), Kind::Paint(only));
            top = self.add(Layer { id: Id::random(), name, kind, reference: false, ..from.clone() }, Place::Above, top)?;
        }
        (top != id).then_some(())?;
        Some((top, self.remove(&[id])?))
    }
}

/// Whether a picture covers what is below it all over.
fn is_paper(pixels: &Pixels) -> bool {
    let all = pixels.read(pixels.area());
    all.iter().filter(|pixel| pixel[3] >= SOLID).count() as f32 >= all.len() as f32 * PAPER
}
