//! The layers of a canvas in their order, and every change to that order.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use kiln_base::blend::{Blend, BlendSpace};
use kiln_base::text::free_name;
use kiln_nodes::id::Id;
use kiln_nodes::wires::From;

use crate::few::FewColours;
use crate::guides::Guides;
use crate::layer::{Brought, Edit, Kind, Layer, Mask};
use crate::pixels::Pixels;
use crate::removed::Removed;

/// The layers of a canvas. A copy takes almost no time or memory: it shares the pixels until one of the two changes them.
#[derive(Clone, Debug, PartialEq)]
pub struct Layers {
    size: [u32; 2],
    /// From the lowest up. A folder is right above all that is in it, and at least one layer is always there.
    pub(crate) list: Vec<Layer>,
    /// The numbers its colours are mixed in.
    pub space: BlendSpace,
    /// The only colours it has, on a canvas with few colours. [`Layers::set_colours`] changes them.
    pub(crate) colours: Option<Arc<FewColours>>,
    /// Where a wire brings these from.
    pub palette: Option<Wired>,
    pub guides: Guides,
}

/// A wire that brings something to the canvas itself, and not to one of its layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Wired {
    pub from: From,
    /// The version of what it brought.
    pub brought: Brought,
}

/// Where a layer goes, next to another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Above,
    /// Below it, and for a folder below all that is in it.
    Below,
    /// On top of what is in this folder. Next to a layer, it is above it.
    Into,
}

/// A layer of a level of the tree, and for a folder what is in it. The number is its place in the list.
#[derive(Debug)]
pub(crate) struct Entry {
    pub at: usize,
    pub inside: Option<Vec<Entry>>,
}

/// The layer that is shown alone, and which ones showed before.
#[derive(Clone, Debug, PartialEq)]
pub struct Alone {
    pub layer: Id,
    shown: Vec<(Id, bool)>,
}

impl Layers {
    /// A canvas with these layers, from the lowest up. What does not fit together is put right, so a file that two people
    /// changed still opens: see [`Layers::tidy`]. None without a layer, or when a picture has another size.
    pub fn new(size: [u32; 2], space: BlendSpace, list: Vec<Layer>) -> Option<Layers> {
        let fits = |layer: &Layer| {
            let mask = layer.mask.as_ref().map(|mask| &mask.pixels);
            layer.pixels().into_iter().chain(mask).all(|pixels| pixels.size() == size)
        };
        let mut ids = HashSet::new();
        let is_right = !list.is_empty() && list.iter().all(|layer| fits(layer) && ids.insert(layer.id));
        is_right.then(|| {
            let mut layers = Layers { size, list, space, colours: None, palette: None, guides: Guides::default() };
            layers.tidy();
            layers
        })
    }

    /// A new canvas: a Background in this colour, and an empty layer above it to paint on.
    pub fn blank(size: [u32; 2], background: [u8; 4]) -> Layers {
        let layer = |name: &str, colour| Layer::new(name, Kind::Paint(Pixels::filled(size, colour)));
        let list = vec![layer("Background", background), layer("Layer 1", [0; 4])];
        Layers { size, list, space: BlendSpace::default(), colours: None, palette: None, guides: Guides::default() }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// All of them, from the lowest up. A folder is right above what is in it.
    pub fn list(&self) -> &[Layer] {
        &self.list
    }

    /// The colours of a canvas with few colours.
    pub fn colours(&self) -> Option<&Arc<FewColours>> {
        self.colours.as_ref()
    }

    pub(crate) fn list_mut(&mut self) -> &mut Vec<Layer> {
        &mut self.list
    }

    /// The place of a layer in the list.
    pub fn place(&self, id: Id) -> Option<usize> {
        self.list.iter().position(|layer| layer.id == id)
    }

    pub fn get(&self, id: Id) -> Option<&Layer> {
        self.list.iter().find(|layer| layer.id == id)
    }

    /// A layer to change. Its folder and its id stay as they are: [`Layers::move_to`] moves it.
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Layer> {
        self.list.iter_mut().find(|layer| layer.id == id)
    }

    /// The folders a layer is in, the innermost first.
    pub fn folders_of(&self, id: Id) -> impl Iterator<Item = &Layer> {
        let first = self.get(id).and_then(|layer| layer.folder);
        // A bound, in case they go round.
        std::iter::successors(first.and_then(|id| self.get(id)), |folder| self.get(folder.folder?)).take(self.list.len())
    }

    /// Whether a layer is somewhere in a folder.
    pub fn is_inside(&self, id: Id, folder: Id) -> bool {
        self.folders_of(id).any(|outer| outer.id == folder)
    }

    /// The places in the list of a layer and, for a folder, of all that is in it. Itself it is the last.
    pub(crate) fn run(&self, at: usize) -> Range<usize> {
        let id = self.list[at].id;
        let inside = self.list[..at].iter().rev().take_while(|layer| self.is_inside(layer.id, id)).count();
        at - inside..at + 1
    }

    /// A layer and, for a folder, all that is in it, from the lowest up. Itself it is the last.
    pub fn with_inside(&self, id: Id) -> &[Layer] {
        self.place(id).map_or(&[], |at| &self.list[self.run(at)])
    }

    /// What is in a folder, or outside of every one, as a tree. Without rulers, which are in no picture.
    pub(crate) fn tree(&self, folder: Option<Id>) -> Vec<Entry> {
        let range = match folder.and_then(|id| self.place(id)) {
            Some(at) => self.run(at).start..at,
            None => 0..self.list.len(),
        };
        let mut level = vec![];
        let mut end = range.end;
        // From the top down, as a folder comes before what is in it that way.
        while end > range.start {
            let at = end - 1;
            let run = self.run(at);
            let layer = &self.list[at];
            if layer.rulers().is_none() {
                level.push(Entry { at, inside: layer.is_folder().then(|| self.tree(Some(layer.id))) });
            }
            end = run.start;
        }
        level.reverse();
        level
    }

    /// The layer that a clipped one is cut to: the first below it in its folder that is not clipped.
    pub fn base_of(&self, id: Id) -> Option<&Layer> {
        let at = self.place(id)?;
        let folder = self.list[at].folder;
        self.list[..at].iter().rev().find(|layer| layer.folder == folder && !layer.clipped && layer.rulers().is_none())
    }

    /// Puts the list in order: a layer in a folder that is not there goes out of it, and so does one that is not right below
    /// its folder. No folder is inside itself.
    pub(crate) fn tidy(&mut self) {
        let is_round = |layers: &Layers, at: usize| layers.is_inside(layers.list[at].id, layers.list[at].id);
        for at in 0..self.list.len() {
            if is_round(self, at) {
                self.list[at].folder = None;
            }
        }
        // Each round takes a layer out of a folder, so this ends.
        loop {
            let folders: HashMap<Id, usize> =
                self.list.iter().enumerate().filter(|(_, layer)| layer.is_folder()).map(|(at, layer)| (layer.id, at)).collect();
            let is_lost = |(at, layer): (usize, &Layer)| {
                let folder = layer.folder?;
                match folders.get(&folder) {
                    Some(above) if *above > at && self.run(*above).contains(&at) => None,
                    // Out of it, into the one that it is in.
                    Some(above) => Some((at, self.list[*above].folder)),
                    None => Some((at, None)),
                }
            };
            let Some((at, folder)) = self.list.iter().enumerate().find_map(is_lost) else { return };
            self.list[at].folder = folder;
        }
    }

    /// The first name made of `word` and a number that no layer has.
    pub fn free_name(&self, word: &str) -> String {
        free_name(1, |number| format!("{word} {number}"), |name| self.has_name(name))
    }

    /// `name`, with a number after it when a layer has it already.
    pub fn free_name_like(&self, name: &str) -> String {
        if self.has_name(name) { free_name(2, |number| format!("{name} {number}"), |name| self.has_name(name)) } else { name.into() }
    }

    fn has_name(&self, name: &str) -> bool {
        self.list.iter().any(|layer| layer.name == name)
    }

    /// Says how large it is, once every picture in it is.
    pub(crate) fn set_size(&mut self, size: [u32; 2]) {
        self.size = size;
    }

    /// Adds a layer next to another one. Pictures of another size than the canvas are not taken: it is then not there.
    pub fn add(&mut self, mut layer: Layer, place: Place, to: Id) -> Option<Id> {
        let sizes = [layer.pixels(), layer.mask.as_ref().map(|mask| &mask.pixels)];
        if sizes.into_iter().flatten().any(|pixels| pixels.size() != self.size) || self.get(layer.id).is_some() {
            return None;
        }
        if let Some(colours) = &self.colours {
            colours.snap_layer(&mut layer);
        }
        layer.reference &= !self.has_reference();
        let (at, folder) = self.slot(place, self.place(to)?);
        let id = layer.id;
        layer.folder = folder;
        self.list.insert(at, layer);
        Some(id)
    }

    /// Whether a layer is the reference already. One at a time has it.
    fn has_reference(&self) -> bool {
        self.list.iter().any(|layer| layer.reference)
    }

    /// The place in the list, and the folder, of what goes next to the layer at `to`.
    fn slot(&self, place: Place, to: usize) -> (usize, Option<Id>) {
        let target = &self.list[to];
        match place {
            Place::Into if target.is_folder() => (to, Some(target.id)),
            Place::Below => (self.run(to).start, target.folder),
            Place::Above | Place::Into => (to + 1, target.folder),
        }
    }

    /// The ones of `ids` that are not in another one of them: those take them along. The topmost is first.
    pub fn outermost(&self, ids: &[Id]) -> Vec<Id> {
        let picked = self.list.iter().rev().map(|layer| layer.id).filter(|id| ids.contains(id));
        picked.filter(|id| !self.folders_of(*id).any(|folder| ids.contains(&folder.id))).collect()
    }

    /// Moves layers, and with a folder all that is in it, next to another one. They keep their order. False when nothing
    /// moved: a folder cannot go into itself.
    pub fn move_to(&mut self, ids: &[Id], place: Place, to: Id) -> bool {
        let ids = self.outermost(ids);
        if ids.is_empty() || self.place(to).is_none() || ids.iter().any(|id| *id == to || self.is_inside(to, *id)) {
            return false;
        }
        let before: Vec<_> = self.list.iter().map(|layer| (layer.id, layer.folder)).collect();
        // The lowest goes to the place itself, and each next one right above the one before it.
        let mut next = (place, to);
        for id in ids.into_iter().rev() {
            let Some(at) = self.place(id) else { continue };
            let run = self.run(at);
            let mut moved: Vec<Layer> = self.list.drain(run).collect();
            let (at, folder) = self.slot(next.0, self.place(next.1).unwrap_or(0));
            if let Some(own) = moved.last_mut() {
                own.folder = folder;
            }
            self.list.splice(at..at, moved);
            next = (Place::Above, id);
        }
        self.list.iter().map(|layer| (layer.id, layer.folder)).ne(before)
    }

    /// Moves a layer past the next one beside it in its folder. False when there is none.
    pub fn shift(&mut self, id: Id, up: bool) -> bool {
        let Some(next) = self.next(id, up) else { return false };
        self.move_to(&[id], if up { Place::Above } else { Place::Below }, next)
    }

    /// Whether [`Layers::shift`] would move it.
    pub fn can_shift(&self, id: Id, up: bool) -> bool {
        self.next(id, up).is_some()
    }

    /// The next one beside a layer in its folder.
    fn next(&self, id: Id, up: bool) -> Option<Id> {
        let at = self.place(id)?;
        let beside = |layer: &&Layer| layer.folder == self.list[at].folder;
        let next = if up { self.list[at + 1..].iter().find(beside) } else { self.list[..self.run(at).start].iter().rev().find(beside) };
        next.map(|layer| layer.id)
    }

    /// Copies a layer, or a folder with all that is in it, right above it. Gives the copy.
    pub fn duplicate(&mut self, id: Id) -> Option<Id> {
        let at = self.place(id)?;
        let mut copies = self.list[self.run(at)].to_vec();
        let ids: HashMap<Id, Id> = copies.iter().map(|layer| (layer.id, Id::random())).collect();
        for copy in &mut copies {
            copy.id = ids[&copy.id];
            copy.folder = copy.folder.map(|folder| ids.get(&folder).copied().unwrap_or(folder));
            // One layer at a time has it.
            copy.reference = false;
        }
        let own = copies.last_mut()?;
        own.name = format!("{} copy", own.name);
        let id = own.id;
        self.list.splice(at + 1..at + 1, copies);
        Some(id)
    }

    /// Puts layers in a new folder, where the topmost of them was. Gives the folder.
    pub fn group(&mut self, ids: &[Id]) -> Option<Id> {
        let top = *self.outermost(ids).first()?;
        let folder = Layer::new(self.free_name("Folder"), Kind::Folder { isolated: false });
        let folder = self.add(folder, Place::Above, top)?;
        self.move_to(ids, Place::Into, folder);
        Some(folder)
    }

    /// Takes folders away and leaves what was in them where it is. False when none of these is a folder, or nothing would be
    /// left.
    pub fn ungroup(&mut self, ids: &[Id]) -> bool {
        let count = self.list.len();
        for id in ids {
            let Some(at) = self.place(*id).filter(|at| self.list[*at].is_folder() && self.list.len() > 1) else { continue };
            let folder = self.list.remove(at).folder;
            self.list.iter_mut().filter(|layer| layer.folder == Some(*id)).for_each(|layer| layer.folder = folder);
        }
        self.list.len() < count
    }

    /// Whether these can be deleted: something has to stay.
    pub fn can_remove(&self, ids: &[Id]) -> bool {
        let goes = |layer: &Layer| ids.contains(&layer.id) || self.folders_of(layer.id).any(|folder| ids.contains(&folder.id));
        let gone = self.list.iter().filter(|layer| goes(layer)).count();
        gone > 0 && gone < self.list.len()
    }

    /// Deletes layers, and folders with all that is in them. Gives what was deleted, to bring it back. None when nothing
    /// would be left.
    pub fn remove(&mut self, ids: &[Id]) -> Option<Removed> {
        self.can_remove(ids).then(|| Removed { groups: self.take_out(ids), colours: self.colours.clone() })
    }

    /// Takes layers out, the topmost first, each with all that is in it and the place of its lowest.
    pub(crate) fn take_out(&mut self, ids: &[Id]) -> Vec<(usize, Vec<Layer>)> {
        let outermost = self.outermost(ids);
        let take = |id: Id| {
            let run = self.run(self.place(id)?);
            Some((run.start, self.list.drain(run).collect()))
        };
        outermost.into_iter().filter_map(take).collect()
    }

    /// Puts back what was deleted, where it was or as near to it as there is a place now. On
    /// a canvas with few colours it gets the colours that its own became since then. Gives the last one that is back.
    pub fn bring_back(&mut self, removed: &Removed) -> Option<Id> {
        let mut last = None;
        // The last one that went was the lowest, so going back in turn every place still fits.
        for (at, layers) in removed.groups.iter().rev() {
            let Some(own) = layers.last().filter(|_| layers.iter().all(|layer| self.get(layer.id).is_none())) else { continue };
            let (at, folder) = self.nearest_slot(*at, own.folder);
            last = Some(own.id);
            let (count, has_reference) = (layers.len(), self.has_reference());
            let size = self.size;
            let back = layers.iter().cloned().map(|mut layer| {
                layer.fit(size);
                if let Some(now) = &self.colours {
                    now.take_over(&mut layer, removed.colours.as_deref());
                }
                layer.reference &= !has_reference;
                layer
            });
            let back: Vec<Layer> = back.collect();
            self.list.splice(at..at, back);
            self.list[at + count - 1].folder = folder;
        }
        self.tidy();
        last
    }

    /// The place nearest to `at` between the layers of a folder. When the folder is gone, outside of every one.
    fn nearest_slot(&self, at: usize, folder: Option<Id>) -> (usize, Option<Id>) {
        let above = folder.and_then(|id| self.place(id)).filter(|above| self.list[*above].is_folder());
        let (folder, slots) = match above {
            Some(above) => (folder, self.run(above).start..above),
            None => (None, 0..self.list.len()),
        };
        if !(slots.start..=slots.end).contains(&at) {
            return (slots.end, folder);
        }
        // Not in the middle of a folder that is beside it, but above that one.
        let beside = (at.max(1) - 1..slots.end).find(|k| self.list[*k].folder == folder);
        (if at == slots.start { at } else { beside.map_or(slots.end, |k| k + 1) }, folder)
    }

    /// Turns what a fill, a picture that came by a wire, or a kind this Kiln does not know, shows into paint. Its wire goes. A
    /// correction that came by a wire stays one, without the wire. False when there is nothing to turn.
    pub fn to_paint(&mut self, id: Id) -> bool {
        let Some(layer) = self.get_mut(id).filter(|layer| !matches!(layer.kind, Kind::Paint(_))) else { return false };
        if matches!(layer.kind, Kind::Correction(_)) {
            return layer.from.take().is_some();
        }
        let Some(pixels) = layer.pixels().cloned() else { return false };
        (layer.kind, layer.from) = (Kind::Paint(pixels), None);
        true
    }

    /// Makes this the one that the fill tool and the wand look at, or none.
    pub fn set_reference(&mut self, id: Option<Id>) {
        for layer in &mut self.list {
            layer.reference = Some(layer.id) == id && !layer.is_folder();
        }
    }

    /// Whether a folder it is in is hidden.
    pub fn is_in_hidden(&self, id: Id) -> bool {
        self.folders_of(id).any(|folder| !folder.shown)
    }

    /// Whether `other` shows while `id` is shown alone: itself, the folders it is in, and what is in it.
    fn shows_with(&self, id: Id, other: Id) -> bool {
        other == id || self.is_inside(id, other) || self.is_inside(other, id)
    }

    fn is_alone(&self, id: Id) -> bool {
        self.list.iter().all(|layer| layer.shown == self.shows_with(id, layer.id))
    }

    /// Shows only this layer, with the folders it is in and what is in it. When it is shown alone already, the others show
    /// again as they did before, or all when that is not known. `was` is what the last call gave; keep what this one gives.
    pub fn show_alone(&mut self, id: Id, was: Option<Alone>) -> Option<Alone> {
        if self.is_alone(id) {
            let was = was.filter(|was| was.layer == id);
            for layer in &mut self.list {
                // One that was added since then shows.
                let before = was.iter().flat_map(|was| &was.shown).find(|(other, _)| *other == layer.id);
                layer.shown = before.is_none_or(|(_, shown)| *shown);
            }
            return None;
        }
        // From one that is shown alone straight to another, what was before the first counts.
        let was = was.filter(|was| self.place(was.layer).is_some() && self.is_alone(was.layer));
        let shown = was.map_or_else(|| self.list.iter().map(|layer| (layer.id, layer.shown)).collect(), |was| was.shown);
        let show: Vec<bool> = self.list.iter().map(|layer| self.shows_with(id, layer.id)).collect();
        self.list.iter_mut().zip(show).for_each(|(layer, show)| layer.shown = show);
        Some(Alone { layer: id, shown })
    }

    /// Why this cannot be done to a layer, or to its mask, and what to do about it. None when it can.
    pub fn why_not(&self, edit: Edit, id: Id, on_mask: bool) -> Option<&'static str> {
        let Some(layer) = self.get(id) else { return Some("This layer is gone: pick another one") };
        if layer.is_folder() && !on_mask {
            return Some("This is a folder: pick a layer in it");
        }
        if on_mask && layer.mask.is_none() {
            return Some("This layer has no mask: add one first");
        }
        if self.is_in_hidden(id) {
            return Some("This layer's folder is hidden: show the folder first");
        }
        if edit == Edit::Filter && !layer.shown {
            return Some("This layer is hidden: show it to change it");
        }
        if layer.lock_pixels {
            return Some("This layer's pixels are locked: unlock them in the Layers panel");
        }
        match &layer.kind {
            _ if on_mask => {}
            Kind::Fill(_) => return Some("This is a fill layer: paint on its mask, or turn it into paint from its layer menu"),
            Kind::Correction(_) => return Some("This is a correction layer: paint on its mask, or pick a picture layer"),
            Kind::Received(_) if edit != Edit::Transform => {
                return Some("This layer is edited where its wire comes from. To paint on it here, pick Make it mine in its menu");
            }
            Kind::Rulers(_) => return Some("This is a ruler layer: pick another one to paint on"),
            Kind::Flats(_) => {
                return Some("This is a flats layer: use the Scribble flats tool, or turn it into paint from its layer menu");
            }
            Kind::Unknown(..) => return Some("This layer was made with a newer Kiln: turn it into paint from its layer menu"),
            Kind::Paint(_) | Kind::Folder { .. } | Kind::Received(_) => {}
        }
        (edit == Edit::Transform && layer.lock_position).then_some("This layer's position is locked: unlock it in the Layers panel")
    }

    /// Gives a layer a mask when it has none. Without `values`, how much it shows at each place, it shows all.
    pub fn add_mask(&mut self, id: Id, values: Option<&[u8]>) -> bool {
        let size = self.size;
        let Some(layer) = self.get_mut(id).filter(|layer| layer.mask.is_none()) else { return false };
        layer.mask = Some(values.and_then(|values| Mask::from_values(size, values)).unwrap_or_else(|| Mask::open(size)));
        true
    }

    /// Whether the picture is only the pixels of one layer.
    pub fn is_plain(&self) -> bool {
        let [layer] = &self.list[..] else { return false };
        let looks = layer.shown
            && !layer.only_here
            && layer.opacity >= 1.0
            && layer.blend == Blend::Normal
            && layer.tint.is_none()
            && !layer.clipped;
        looks && layer.pixels().is_some() && layer.mask.is_none() && !layer.effects.is_drawn() && layer.effects.wiggle.is_none()
    }

    /// The memory these take, in bytes, without what `other` has too.
    pub(crate) fn bytes_beside(&self, other: Option<&Layers>) -> usize {
        let all = self.list.iter().map(|layer| {
            let other = other.and_then(|other| other.get(layer.id));
            let pixels = layer.pixels().map_or(0, |pixels| pixels.bytes_beside(other.and_then(Layer::pixels)));
            let mask = |layer: &Layer| layer.mask.clone().map(|mask| mask.pixels);
            pixels + mask(layer).map_or(0, |own| own.bytes_beside(other.and_then(mask).as_ref())) + size_of::<Layer>()
        });
        all.sum()
    }
}

/// So that undo can keep copies.
impl kiln_undo::Document for Layers {
    fn bytes_beside(&self, other: &Layers) -> usize {
        self.bytes_beside(Some(other))
    }
}
