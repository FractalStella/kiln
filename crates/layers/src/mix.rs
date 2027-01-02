//! Mixes layers on the processor, for files, for other canvases and for computers without a usable graphics card. The card
//! gives the same picture: see `card.rs`.

use std::collections::{HashMap, HashSet};

use kiln_base::blend::{Blend, BlendSpace, CLEAR, Paint, fade, mix, tinted};
use kiln_base::correct::Map;
use kiln_nodes::id::Id;

use crate::area::Area;
use crate::changes::Change;
use crate::layer::{Kind, Layer, shows};
use crate::layers::{Entry, Layers};
use crate::pixels::{Part, Pixels, SIDE, Square};
use crate::wiggle::{Wiggle, bent};

/// What is made from the layers and kept, so that only what changed is made again: the pictures of their effects.
#[derive(Default)]
pub struct Made {
    /// The layers they were made from.
    from: Option<Layers>,
    effects: HashMap<Id, Pixels>,
}

/// What goes out of a canvas, or of one layer of it, and is made again only where it changed. Keep one for each.
#[derive(Default)]
pub struct Given {
    made: Made,
    /// The layers that it was made from, and the picture.
    last: Option<(Layers, Pixels)>,
}

/// Only some of the layers.
pub(crate) struct Only {
    pub keep: HashSet<Id>,
    /// What is clipped to this one shows everywhere.
    pub open: Option<Id>,
}

/// What is ready to be mixed of one layer.
struct Ready<'a> {
    layer: &'a Layer,
    pixels: Option<Pixels>,
    mask: Option<Pixels>,
    effects: Option<Pixels>,
    map: Option<Map>,
}

/// Mixes one square at a time.
pub(crate) struct Mix<'a> {
    space: BlendSpace,
    list: Vec<Ready<'a>>,
    only: Option<&'a Only>,
}

/// The pixels of a square while they are mixed.
type Colours = Vec<Paint>;
/// How many pixels a square has.
const COUNT: usize = SIDE * SIDE;

impl Made {
    /// The picture of a layer's effects, which goes below it.
    pub(crate) fn effects(&self, id: Id) -> Option<&Pixels> {
        self.effects.get(&id)
    }

    /// Makes again what does not fit `now`.
    pub(crate) fn update(&mut self, now: &Layers) {
        let before = self.from.take();
        let mut old = std::mem::take(&mut self.effects);
        // From the lowest up, so that a folder finds those of the layers in it.
        for layer in now.list().iter().filter(|layer| layer.effects.is_drawn()) {
            let was = before.as_ref().filter(|was| was.get(layer.id).is_some_and(|was| was.effects == layer.effects));
            let change = was.map_or(Change::All, |was| now.change_inside(was, layer.id));
            let kept = old.remove(&layer.id).filter(|_| change != Change::All);
            let all = Change::Area(now.shape_area(layer));
            let change = if kept.is_some() { change } else { all };
            let mut picture = kept.unwrap_or_else(|| Pixels::new(now.size()));
            let reach = layer.effects.reach();
            if let Change::Area(area) = change {
                let area = area.grown(reach).meet(&picture.area());
                // What is farther away changes nothing in it.
                let around = area.grown(reach).meet(&picture.area());
                let shape = now.shape(layer, self, around);
                let drawn = layer.effects.draw(&shape, [around.w as usize, around.h as usize]);
                picture.change(area, |part, square| {
                    for ([x, y], row) in part.rows() {
                        let first = ((y - around.y) * around.w + x - around.x) as usize;
                        square[row.clone()].copy_from_slice(&drawn[first..first + row.len()]);
                    }
                });
                picture.tidy(area);
            }
            self.effects.insert(layer.id, picture);
        }
        self.from = Some(now.clone());
    }
}

impl Given {
    /// The picture that goes out of the whole canvas, or of one layer by itself, a folder with all that is in it. What is only
    /// to look at is in neither. Squares that look as they did are the same ones.
    pub fn picture(&mut self, layers: &Layers, layer: Option<Id>) -> Pixels {
        let private = |layers: &Layers| layers.list().iter().map(|layer| layer.only_here).collect::<Vec<_>>();
        let change = match &self.last {
            Some((was, _)) if private(was) == private(layers) => layers.change_since(was),
            _ => Change::All,
        };
        self.made.update(layers);
        let mut picture = match self.last.take() {
            Some((_, picture)) if picture.size() == layers.size() => picture,
            _ => Pixels::new(layers.size()),
        };
        if let Some(area) = change.area(layers.size()) {
            let area = picture.in_squares(area);
            let mixed = match layer {
                None => layers.mix_level(&self.made, None, None, layers.but_private().as_ref(), area),
                Some(id) => {
                    let all: Vec<Id> = layers.with_inside(id).iter().map(|layer| layer.id).filter(|id| !layers.is_private(*id)).collect();
                    let (folder, only) = layers.only(&all);
                    layers.mix_level(&self.made, folder, None, Some(&only), area)
                }
            };
            picture.take_squares(&mixed, area);
        }
        self.last = Some((layers.clone(), picture.clone()));
        picture
    }
}

impl Layers {
    /// How a layer shakes. One that is clipped moves with the layer it is cut to, so that it never leaves it.
    pub fn wiggle_of(&self, id: Id) -> Option<Wiggle> {
        let layer = self.get(id)?;
        let moves = if layer.clipped { self.base_of(id)? } else { layer };
        moves.effects.wiggle.filter(|_| !layer.is_folder() && moves.pixels().is_some())
    }

    /// Whether a layer that shows shakes.
    pub fn moves(&self) -> bool {
        self.list().iter().any(|layer| layer.shown && !self.is_in_hidden(layer.id) && self.wiggle_of(layer.id).is_some())
    }

    /// An area with all the paint of a layer, or of what is in a folder, with the effects that are in the folder.
    fn shape_area(&self, layer: &Layer) -> Area {
        let used = self.with_inside(layer.id).iter().filter_map(|inside| {
            let pixels = inside.pixels()?;
            let area = if pixels.empty()[3] > 0 { pixels.area() } else { pixels.used() };
            let outer = self.folders_of(inside.id).take_while(|outer| outer.id != layer.id);
            let own = (inside.id != layer.id).then_some(inside);
            Some(area.grown(own.into_iter().chain(outer).map(|layer| layer.effects.reach()).sum()))
        });
        used.fold(Area::default(), |all, area| all.join(&area))
    }

    /// How much paint a layer shows at each place of an area, its mask counted, 0 to 255. For a folder, what is in it shows.
    fn shape(&self, layer: &Layer, made: &Made, area: Area) -> Vec<u8> {
        let pixels = match layer.pixels() {
            Some(pixels) => pixels.read(area),
            None => self.mix_level(made, Some(layer.id), None, None, area).read(area),
        };
        let mask = layer.hides().map(|mask| mask.read(area));
        let much = |(i, pixel): (usize, &[u8; 4])| mask.as_ref().map_or(pixel[3], |mask| times(pixel[3], shows(mask[i])));
        pixels.iter().enumerate().map(much).collect()
    }

    /// The picture, on a canvas of the same size. `wave` is the copy of the layers that shake, below
    /// [`crate::wiggle::PICTURES`]; without one they are as they were painted.
    pub fn picture(&self, made: &mut Made, wave: Option<u8>) -> Pixels {
        made.update(self);
        self.mix_level(made, None, wave, None, Area::whole(self.size()))
    }

    /// The same without the layers that are only to look at, for an export and for other canvases.
    pub fn picture_to_give(&self, made: &mut Made, wave: Option<u8>) -> Pixels {
        made.update(self);
        self.mix_level(made, None, wave, self.but_private().as_ref(), Area::whole(self.size()))
    }

    /// Whether a layer is only to look at, or is in a folder that is.
    pub fn is_private(&self, id: Id) -> bool {
        self.get(id).is_some_and(|layer| layer.only_here) || self.folders_of(id).any(|folder| folder.only_here)
    }

    /// The layers that are not only to look at. None when that is all of them.
    fn but_private(&self) -> Option<Only> {
        let keep: HashSet<Id> = self.list().iter().map(|layer| layer.id).filter(|id| !self.is_private(*id)).collect();
        (keep.len() < self.list().len()).then_some(Only { keep, open: None })
    }

    /// What some layers show together when no others do, folders with all that is in them: with their masks, effects and
    /// opacity, and cut to the layers they are clipped to. Folders around all of them do not count.
    pub fn picture_of(&self, made: &mut Made, ids: &[Id]) -> Pixels {
        made.update(self);
        let all: Vec<Id> = ids.iter().flat_map(|id| self.with_inside(*id)).map(|layer| layer.id).collect();
        let (folder, only) = self.only(&all);
        self.mix_level(made, folder, None, Some(&only), Area::whole(self.size()))
    }

    /// What is below a layer, which is what a correction there changes: also what is below its folders, as long as they pass
    /// through.
    pub fn picture_under(&self, made: &mut Made, id: Id) -> Pixels {
        made.update(self);
        let Some(place) = self.place(id) else { return Pixels::new(self.size()) };
        let mut keep: HashSet<Id> = self.list()[..place].iter().map(|layer| layer.id).collect();
        let mut level = None;
        for folder in self.folders_of(id) {
            if !folder.passes_through() {
                level = Some(folder.id);
                break;
            }
            keep.insert(folder.id);
        }
        self.mix_level(made, level, None, Some(&Only { keep, open: None }), Area::whole(self.size()))
    }

    /// The pixel that shows at a place, such as for the colour picker. For many, [`Layers::picture`] is faster.
    pub fn seen_at(&self, made: &mut Made, at: [i32; 2]) -> [u8; 4] {
        self.seen_in(made, Area::new(at[0], at[1], 1, 1))[0]
    }

    /// The pixels that show in a small area, row by row. Those outside the canvas are clear.
    pub fn seen_in(&self, made: &mut Made, area: Area) -> Vec<[u8; 4]> {
        made.update(self);
        self.mix_level(made, None, None, None, area).read(area)
    }

    /// The topmost layer with paint at a place that shows, its mask and those of its folders counted.
    pub fn painted_at(&self, at: [i32; 2]) -> Option<Id> {
        let is_hidden = |layer: &Layer| !layer.shown || layer.hides().is_some_and(|mask| shows(mask.get(at)) == 0);
        let is_here = |layer: &&Layer| {
            let has_paint = layer.pixels().is_some_and(|pixels| pixels.get(at)[3] > 0);
            has_paint && !is_hidden(layer) && !self.folders_of(layer.id).any(is_hidden)
        };
        self.list().iter().rev().find(is_here).map(|layer| layer.id)
    }

    /// The layers and the folders around them, without those that are around all of them; and the innermost of those.
    pub(crate) fn only(&self, ids: &[Id]) -> (Option<Id>, Only) {
        let around = |id: Id| self.folders_of(id).map(|folder| folder.id);
        let is_around_all = |folder: &Id| ids.iter().all(|id| self.is_inside(*id, *folder));
        let common = ids.first().and_then(|first| around(*first).find(is_around_all));
        let between = ids.iter().flat_map(|id| around(*id).take_while(|folder| Some(*folder) != common));
        (common, Only { keep: ids.iter().copied().chain(between).collect(), open: None })
    }

    /// Mixes what is in a folder, or the whole picture, over nothing. `made` must be up to date for the layers in it.
    pub(crate) fn mix_level(&self, made: &Made, folder: Option<Id>, wave: Option<u8>, only: Option<&Only>, area: Area) -> Pixels {
        let smooth = self.colours().is_none();
        let ready = |layer: &'_ Layer| {
            let bend = wave.and_then(|wave| Some(self.wiggle_of(layer.id)?.bend(self.size(), wave, smooth)));
            let bent = |pixels: &Pixels| bend.as_ref().map_or_else(|| pixels.clone(), |bend| bent(pixels, bend));
            (layer.pixels().map(bent), layer.hides().map(bent), made.effects(layer.id).map(bent))
        };
        let list = self.list().iter().map(|layer| {
            let (pixels, mask, effects) = ready(layer);
            let map = if let Kind::Correction(correction) = &layer.kind { Some(correction.map()) } else { None };
            Ready { layer, pixels, mask, effects, map }
        });
        let mixer = Mix { space: self.space, list: list.collect(), only };
        let tree = self.tree(folder);
        let mut out = Pixels::new(self.size());
        out.change(area, |part, square| mixer.square(&tree, part, square));
        out.tidy(area);
        out
    }
}

/// Two parts of 255 times each other.
pub(crate) fn times(a: u8, b: u8) -> u8 {
    (u16::from(a) * u16::from(b) / 255) as u8
}

/// A colour that the canvas mixes, shown in a tint. That is done with stored colours, whatever it mixes in.
fn tint(space: BlendSpace, colour: Paint, to: [u8; 3]) -> Paint {
    let [r, g, b, _] = space.encode_pixel(colour);
    let [r, g, b] = tinted([r, g, b], to).map(|v| space.decode(v));
    [r, g, b, colour[3]]
}

impl Mix<'_> {
    /// Mixes a part of a square.
    fn square(&self, tree: &[Entry], part: &Part, out: &mut Square) {
        let places: Vec<(usize, [i32; 2])> =
            part.rows().flat_map(|([x, y], row)| row.zip(x..).map(move |(place, x)| (place, [x, y]))).collect();
        let mut seen = vec![CLEAR; COUNT];
        self.level(tree, part, &places, &mut seen);
        for (place, _) in places {
            out[place] = self.space.encode_pixel(seen[place]);
        }
    }

    /// The colours of a picture in this square. None when there is nothing.
    fn colours(&self, pixels: Option<&Pixels>, part: &Part) -> Option<Colours> {
        let pixels = pixels?;
        match pixels.square(part.square) {
            Some(square) => Some(square.iter().map(|pixel| self.space.decode_pixel(*pixel)).collect()),
            None if pixels.empty()[3] > 0 => Some(vec![self.space.decode_pixel(pixels.empty()); COUNT]),
            None => None,
        }
    }

    /// Mixes the layers of a level over `seen`, from the lowest up.
    fn level(&self, tree: &[Entry], part: &Part, places: &[(usize, [i32; 2])], seen: &mut Colours) {
        // How much of the layer that the next ones are clipped to shows. None for nothing.
        let mut base: Option<Vec<f32>> = None;
        for (n, entry) in tree.iter().enumerate() {
            let ready = &self.list[entry.at];
            let layer = ready.layer;
            let is_kept = self.only.is_none_or(|only| only.keep.contains(&layer.id));
            let is_open = self.only.is_some_and(|only| only.open == Some(layer.id));
            let is_base = !layer.clipped && tree.get(n + 1).is_some_and(|next| self.list[next.at].layer.clipped);
            if !layer.clipped {
                base = is_open.then(|| vec![1.0; COUNT]);
            }
            if !layer.shown || !(is_kept || is_base) || (layer.clipped && base.is_none()) {
                continue;
            }
            let opacity = layer.opacity.clamp(0.0, 1.0);
            let mask = ready.mask.as_ref().map(|mask| (mask.square(part.square), f32::from(shows(mask.empty())) / 255.0));
            let hides = |place: usize| match &mask {
                Some((Some(square), _)) => f32::from(shows(square[place])) / 255.0,
                Some((None, all)) => *all,
                None => 1.0,
            };

            if let Some(map) = &ready.map {
                for (place, at) in places {
                    let cut = if layer.clipped { base.as_ref().map_or(0.0, |base| base[*place]) } else { 1.0 };
                    let [r, g, b, a] = seen[*place];
                    let much = hides(*place) * cut;
                    if is_kept && a > 0.0 && much > 0.0 {
                        let [sr, sg, sb, _] = self.space.encode_pixel(seen[*place]);
                        let [tr, tg, tb] = map.at([sr, sg, sb]);
                        let [tr, tg, tb, _] = self.space.decode_pixel([tr, tg, tb, 255]);
                        let [r, g, b, _] = mix([r, g, b, 1.0], [tr, tg, tb, much], opacity, layer.blend, *at);
                        seen[*place] = [r, g, b, a];
                    }
                }
                if is_base && !is_open {
                    base = Some((0..COUNT).map(|place| hides(place) * opacity).collect());
                }
                continue;
            }

            if layer.passes_through() {
                let inside = entry.inside.as_deref().unwrap_or_default();
                if is_kept {
                    let mut over = seen.clone();
                    self.level(inside, part, places, &mut over);
                    for (place, _) in places {
                        seen[*place] = fade(seen[*place], over[*place], opacity * hides(*place));
                    }
                }
                if is_base && !is_open {
                    base = Some(self.by_itself(inside, part, places).iter().enumerate().map(|(k, c)| c[3] * opacity * hides(k)).collect());
                }
                continue;
            }

            let own = match &entry.inside {
                Some(inside) => Some(self.by_itself(inside, part, places)),
                None => self.colours(ready.pixels.as_ref(), part),
            };
            let below = self.colours(ready.effects.as_ref(), part);
            if own.is_none() && below.is_none() {
                continue;
            }
            let mut top = own.unwrap_or_else(|| vec![CLEAR; COUNT]);
            for (place, at) in places {
                let colour = &mut top[*place];
                colour[3] *= hides(*place);
                if let Some(to) = layer.tint {
                    *colour = tint(self.space, *colour, to);
                }
                if let Some(below) = &below {
                    *colour = mix(below[*place], *colour, 1.0, Blend::Normal, *at);
                }
                if layer.clipped {
                    colour[3] *= base.as_ref().map_or(0.0, |base| base[*place]);
                }
            }
            if is_kept {
                for (place, at) in places {
                    seen[*place] = mix(seen[*place], top[*place], opacity, layer.blend, *at);
                }
            }
            if is_base && !is_open {
                base = Some(top.iter().map(|colour| colour[3] * opacity).collect());
            }
        }
    }

    /// Layers mixed with each other over nothing.
    fn by_itself(&self, tree: &[Entry], part: &Part, places: &[(usize, [i32; 2])]) -> Colours {
        let mut seen = vec![CLEAR; COUNT];
        self.level(tree, part, places, &mut seen);
        seen
    }
}
