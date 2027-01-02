//! Making one layer of several.

use kiln_base::blend::{Blend, BlendSpace, tinted};
use kiln_nodes::id::Id;

use crate::area::Area;
use crate::effects::Effects;
use crate::fill::{Fill, Filled};
use crate::layer::{Kind, Layer, Mask, shows};
use crate::layers::Layers;
use crate::mix::{Made, times};
use crate::pixels::{Pixel, Pixels};
use crate::removed::Removed;

impl Layer {
    /// Whether a merge can take it: it has pixels, or changes those of others. What is only to look at goes nowhere, and rulers
    /// stay.
    fn can_merge(&self) -> bool {
        !self.is_folder() && !self.only_here && self.rulers().is_none()
    }
}

impl Layers {
    /// The ones of `ids` that a merge takes, from the lowest up. It begins with the first that has pixels: a correction below
    /// that has nothing of the others to change.
    fn to_merge(&self, ids: &[Id]) -> Vec<&Layer> {
        let picked = self.list().iter().filter(|layer| ids.contains(&layer.id) && layer.can_merge());
        picked.skip_while(|layer| layer.pixels().is_none()).collect()
    }

    /// Why these cannot become one layer. None when they can.
    pub fn merge_why_not(&self, ids: &[Id]) -> Option<&'static str> {
        match &self.to_merge(ids)[..] {
            [low, _, ..] if low.lock_pixels => Some("The lowest of these layers has its pixels locked"),
            [_, _, ..] => None,
            _ => Some("Pick two or more layers with paint. A folder becomes one with Convert to layer"),
        }
    }

    /// The layer right below this one, to merge with, or why there is none.
    pub fn below(&self, id: Id) -> Result<Id, &'static str> {
        let Some(at) = self.place(id) else { return Err("This layer is gone: pick another one") };
        let layer = &self.list()[at];
        // Rulers are in no picture.
        let below = self.list()[..at].iter().rev().find(|below| below.rulers().is_none()).filter(|below| below.folder == layer.folder);
        match below {
            _ if layer.is_folder() => Err("A folder becomes one layer with Convert to layer"),
            _ if layer.rulers().is_some() => Err("Rulers stay on a layer of their own"),
            _ if layer.only_here => Err("This layer is only to look at"),
            None => Err("Nothing is below it in this folder"),
            Some(below) if below.is_folder() => Err("A folder is below it, not a layer"),
            Some(below) if below.only_here => Err("The layer below is only to look at"),
            Some(below) if below.pixels().is_none() => Err("The layer below has no paint"),
            Some(below) if below.lock_pixels => Err("The layer below has its pixels locked"),
            Some(below) => Ok(below.id),
        }
    }

    /// The layers that show now, to make one of all.
    pub fn shown(&self) -> Vec<Id> {
        let shows = |layer: &&Layer| layer.shown && layer.can_merge() && !self.is_in_hidden(layer.id);
        self.list().iter().filter(shows).map(|layer| layer.id).collect()
    }

    /// Makes one layer of these: the lowest of them gets what they show together, with their masks, colours, effects and
    /// corrections, and with what is set on the folders around them, up to the innermost one that holds them all. Folders that
    /// are empty after it go too. It stays clipped when all of them were clipped to the same layer. Gives the layer, and the
    /// ones that are gone. None when they cannot be merged.
    pub fn merge(&mut self, made: &mut Made, ids: &[Id]) -> Option<(Id, Removed)> {
        if self.merge_why_not(ids).is_some() {
            return None;
        }
        let taken: Vec<Id> = self.to_merge(ids).iter().map(|layer| layer.id).collect();
        let low = taken[0];
        let (folder, mut only) = self.only(&taken);
        let base = self.base_of(low).map(|base| base.id);
        let stays_clipped = taken.iter().all(|id| {
            let is_beside = self.get(*id).is_some_and(|layer| layer.clipped && layer.folder == folder);
            is_beside && self.base_of(*id).map(|base| base.id) == base
        });
        only.open = base.filter(|_| stays_clipped);
        made.update(self);
        let pixels = self.mix_level(made, folder, None, Some(&only), Area::whole(self.size()));
        // The outermost folder around the lowest one that goes into the picture: the new layer is right below it.
        let outer = self.folders_of(low).map(|outer| outer.id).take_while(|outer| Some(*outer) != folder).last();
        let to = self.run(self.place(outer.unwrap_or(low))?).start;

        // All but the lowest, and every folder with nothing else in it.
        let goes = |layer: &Layer| match layer.is_folder() {
            true => only.keep.contains(&layer.id) && self.with_inside(layer.id).iter().all(|inside| only.keep.contains(&inside.id)),
            false => layer.id != low && taken.contains(&layer.id),
        };
        let gone: Vec<Id> = self.list().iter().filter(|layer| goes(layer)).map(|layer| layer.id).collect();
        let pixels = self.own_colours(pixels);
        let at = self.place(low)?;
        let mut layer = self.list_mut().remove(at);
        // A folder goes with all that is in it, to come back with it. All of them are above the new layer.
        let colours = self.colours().cloned();
        let groups = self.take_out(&gone).into_iter().map(|(at, layers)| (at + 1, layers)).collect();
        bake(&mut layer, pixels);
        (layer.folder, layer.clipped) = (folder, stays_clipped);
        self.list_mut().insert(to, layer);
        self.tidy();
        Some((low, Removed { groups, colours }))
    }

    /// Makes one layer of a folder, which looks the same: it has what the folder showed, with the same opacity, colour, mask
    /// and effects. Gives the layer, and the folder with all that was in it.
    pub fn folder_to_layer(&mut self, made: &mut Made, id: Id) -> Option<(Id, Removed)> {
        let folder = self.get(id).filter(|folder| folder.is_folder())?.clone();
        made.update(self);
        let only = self.with_inside(id).iter().filter(|layer| !layer.only_here).map(|layer| layer.id).collect();
        let only = crate::mix::Only { keep: only, open: None };
        let pixels = self.mix_level(made, Some(id), None, Some(&only), Area::whole(self.size()));
        let layer = Layer { kind: Kind::Paint(self.own_colours(pixels)), id: Id::random(), reference: false, ..folder };
        let run = self.run(self.place(id)?);
        // The rulers in it are in no picture: they stay, above the new layer.
        let moved_out =
            |rulers: &Layer| Layer { folder: layer.folder, shown: rulers.shown && !self.is_in_hidden(rulers.id), ..rulers.clone() };
        let rulers: Vec<Layer> = self.list()[run.clone()].iter().filter(|layer| layer.rulers().is_some()).map(moved_out).collect();
        let (new, at) = (layer.id, run.start);
        let all: Vec<Layer> = self.list_mut().splice(run, std::iter::once(layer).chain(rulers)).collect();
        let gone = all.into_iter().filter(|layer| layer.rulers().is_none()).collect();
        Some((new, Removed { groups: vec![(at, gone)], colours: self.colours().cloned() }))
    }

    /// The mask of a layer as a picture: white where it shows, black where it hides.
    pub fn mask_alone(&self, id: Id) -> Option<Layers> {
        let fill = |n: u8, ink: Pixel| {
            // The same ids each time, so that only what changed goes to the graphics card.
            Layer { id: id.made_of(n), ..Layer::new("", Kind::Fill(Filled::new(Fill::solid(ink), self.size()))) }
        };
        let mask = Mask { on: true, ..self.get(id)?.mask.clone()? };
        let light = Layer { mask: Some(mask), ..fill(1, [u8::MAX; 4]) };
        Layers::new(self.size(), BlendSpace::Gamma, vec![fill(0, [0, 0, 0, u8::MAX]), light])
    }

    /// Takes the mask of a layer away, and with it the paint that it hides. A folder and a correction have no paint: theirs
    /// stays, and the answer is false.
    pub fn apply_mask(&mut self, id: Id) -> bool {
        let Some(layer) = self.get(id) else { return false };
        let (Some(pixels), Some(mask)) = (layer.pixels(), &layer.mask) else { return false };
        let pixels = if mask.on { self.own_colours(masked(pixels, &mask.pixels)) } else { pixels.clone() };
        let Some(layer) = self.get_mut(id) else { return false };
        (layer.kind, layer.from, layer.mask) = (Kind::Paint(pixels), None, None);
        true
    }

    /// Makes paint of the effects of a layer, and of its colour and its mask, which would change them too. The lines go on
    /// shaking. False for a layer without paint or effects, such as a folder.
    pub fn apply_effects(&mut self, id: Id) -> bool {
        let Some(layer) = self.get(id).filter(|layer| layer.pixels().is_some() && layer.effects.is_drawn()) else { return false };
        let Some(mut pixels) = layer.pixels().cloned() else { return false };
        if let Some(mask) = layer.hides() {
            pixels = masked(&pixels, mask);
        }
        if let Some(to) = layer.tint {
            pixels = pixels.map(|[r, g, b, a]| {
                let [r, g, b] = if a > 0 { tinted([r, g, b], to) } else { [r, g, b] };
                [r, g, b, a]
            });
        }
        let alone = Layer { kind: Kind::Paint(pixels), effects: layer.effects.clone(), ..Layer::new("", Kind::Folder { isolated: false }) };
        let Some(alone) = Layers::new(self.size(), self.space, vec![alone]) else { return false };
        let pixels = self.own_colours(alone.picture(&mut Made::default(), None));
        let Some(layer) = self.get_mut(id) else { return false };
        let (shown, opacity, blend) = (layer.shown, layer.opacity, layer.blend);
        bake(layer, pixels);
        (layer.shown, layer.opacity, layer.blend) = (shown, opacity, blend);
        true
    }

    /// A picture in the colours of a canvas with few colours.
    fn own_colours(&self, pixels: Pixels) -> Pixels {
        self.colours().map_or_else(|| pixels.clone(), |colours| colours.snap(&pixels))
    }
}

/// Gives a layer the picture that its settings made, and takes those away.
fn bake(layer: &mut Layer, pixels: Pixels) {
    (layer.kind, layer.from) = (Kind::Paint(pixels), None);
    (layer.shown, layer.opacity, layer.blend, layer.tint, layer.mask) = (true, 1.0, Blend::Normal, None, None);
    // Lines can go on shaking: that is in no picture.
    layer.effects = Effects { wiggle: layer.effects.wiggle, ..Effects::default() };
}

/// The paint that a mask shows.
fn masked(pixels: &Pixels, mask: &Pixels) -> Pixels {
    let mut out = pixels.clone();
    // A mask that shows all of a square leaves it as it is.
    let parts: Vec<_> = pixels.parts(pixels.area()).collect();
    for part in parts {
        let square = mask.square(part.square).copied();
        if (square.is_none() && mask.empty() == [255; 4]) || (pixels.square(part.square).is_none() && pixels.empty()[3] == 0) {
            continue;
        }
        let to = out.square_mut(part.square);
        for place in part.rows().flat_map(|(_, row)| row) {
            to[place][3] = times(to[place][3], shows(square.map_or(mask.empty(), |square| square[place])));
        }
    }
    out.tidy(out.area());
    out
}
