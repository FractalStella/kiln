//! Shows layers on the graphics card. Their pictures stay on it, and only the squares that changed go there again.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use kiln_base::correct::Map;
use kiln_gpu::{Bend, Card, Cut, Look, Mixer, Picture, Step, What};
use kiln_nodes::id::Id;

use crate::area::Area;
use crate::changes::Change;
use crate::layer::{Kind, Layer, shows};
use crate::layers::{Entry, Layers};
use crate::mix::Made;
use crate::pixels::{Part, Pixels, SIDE};

/// A picture on the card is made this much larger than the paint, on every side, so that it is not made again at once when a
/// stroke goes on. In pixels.
const SPARE: i32 = 4 * SIDE as i32;

/// The most memory on the card that mixing one canvas may take, in bytes: seven levels of folders and cuts at 4096 by 4096.
const MOST_BYTES: u64 = 5 << 29;

/// The layers of one canvas as they are on the card.
pub struct Shown {
    card: Card,
    mixer: Mixer,
    made: Made,
    /// What was mixed last, with the copy of the layers that shake.
    last: Option<(Layers, Option<u8>)>,
    pictures: HashMap<(Id, Use), OnCard>,
}

/// What a picture of a layer is for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Use {
    Pixels,
    Mask,
    Effects,
}

/// A picture that is on the card.
struct OnCard {
    picture: Picture,
    /// The place of its first pixel on the canvas.
    at: [i32; 2],
    /// What was sent, to find what changed since then.
    holds: Pixels,
}

impl OnCard {
    fn area(&self) -> Area {
        let [w, h] = self.picture.size();
        Area::new(self.at[0], self.at[1], w as i32, h as i32)
    }

    /// Sends the pixels of an area that is in the picture.
    fn send(&self, card: &Card, is_grey: bool, area: Area) {
        let pixels = self.holds.read(area);
        let at = [(area.x - self.at[0]) as u32, (area.y - self.at[1]) as u32];
        let size = [area.w as u32, area.h as u32];
        if is_grey {
            let grey: Vec<u8> = pixels.into_iter().map(shows).collect();
            self.picture.write(card, at, size, &grey);
        } else {
            self.picture.write(card, at, size, bytemuck::cast_slice(&pixels));
        }
    }
}

/// Parts of squares, with those beside each other joined: fewer and larger pieces reach the card faster.
fn joined(parts: Vec<Part>) -> Vec<Area> {
    let mut areas: Vec<Area> = vec![];
    for Part { area, .. } in parts {
        match areas.last_mut() {
            Some(last) if last.y == area.y && last.end()[0] == area.x => last.w += area.w,
            _ => areas.push(area),
        }
    }
    areas
}

/// What the steps are made from. It stays as it is while they are in use.
struct Source<'a> {
    layers: &'a Layers,
    pictures: &'a HashMap<(Id, Use), OnCard>,
    /// For each layer in the list.
    bends: Vec<Option<Bend>>,
    maps: Vec<Option<Map>>,
}

/// For each layer in the list, the steps that others are cut to. Made when one is.
type Cuts<'a> = [OnceCell<Vec<Step<'a>>>];

impl Shown {
    pub fn new(card: &Card) -> Shown {
        Shown { card: card.clone(), mixer: Mixer::new(card), made: Made::default(), last: None, pictures: HashMap::new() }
    }

    /// Mixes the layers and gives the picture, with its colours multiplied by their opacity. `wave` is the copy of the layers
    /// that shake. When nothing changed it is the same as before, and costs nothing. None when the canvas is larger than the
    /// card can show, or takes too much of its memory: [`Layers::picture`] can still mix it.
    pub fn show(&mut self, layers: &Layers, wave: Option<u8>) -> Option<&Picture> {
        let size = layers.size();
        if size.iter().any(|v| *v == 0 || *v > self.card.largest()) {
            return None;
        }
        let change = match &self.last {
            Some((_, was)) if *was != wave && layers.moves() => Change::All,
            Some((last, _)) => layers.change_since(last),
            None => Change::All,
        };
        if let Some(area) = change.area(size) {
            self.made.update(layers);
            self.send(layers);
            let smooth = layers.colours().is_none();
            let bend = |id| wave.and_then(|wave| Some(layers.wiggle_of(id)?.bend(size, wave, smooth)));
            let map = |kind: &Kind| if let Kind::Correction(correction) = kind { Some(correction.map()) } else { None };
            let source = Source {
                layers,
                pictures: &self.pictures,
                bends: layers.list().iter().map(|layer| bend(layer.id)).collect(),
                maps: layers.list().iter().map(|layer| map(&layer.kind)).collect(),
            };
            let cuts: Vec<_> = layers.list().iter().map(|_| OnceCell::new()).collect();
            let steps = source.level(&layers.tree(None), &cuts);
            if Mixer::bytes_for(size, &steps) > MOST_BYTES {
                // What is on the card was changed, and nothing was mixed from it.
                self.rest();
                return None;
            }
            let [right, bottom] = area.end();
            self.mixer.mix(size, layers.space, &steps, Some([area.x, area.y, right, bottom].map(|v| v as u32)));
        }
        self.last = Some((layers.clone(), wave));
        self.mixer.shown()
    }

    /// Lets go of everything on the card, for a canvas that is not looked at. The next time all of it is sent again.
    pub fn rest(&mut self) {
        self.pictures.clear();
        self.mixer.rest();
        self.last = None;
    }

    /// The memory that the pictures of the layers take on the card, in bytes.
    pub fn bytes(&self) -> u64 {
        self.pictures.values().map(|on| on.picture.bytes()).sum()
    }

    /// Sends what changed to the card.
    fn send(&mut self, layers: &Layers) {
        let mut used = HashSet::new();
        for layer in layers.list() {
            // One that shakes is bent as a whole.
            let is_whole = layers.wiggle_of(layer.id).is_some();
            let all = [(Use::Pixels, layer.pixels()), (Use::Mask, layer.hides()), (Use::Effects, self.made.effects(layer.id))];
            for (what, pixels) in all {
                let Some(pixels) = pixels else { continue };
                let drawn = pixels.used();
                // In one colour it needs no picture. A mask is that colour outside its picture, and others are clear there.
                if drawn.is_empty() {
                    continue;
                }
                let is_grey = what == Use::Mask;
                let needed = if is_whole || (!is_grey && pixels.empty()[3] > 0) { pixels.area() } else { drawn };
                used.insert((layer.id, what));
                let old = self.pictures.get_mut(&(layer.id, what));
                let fits = |on: &&mut OnCard| {
                    let holds = (on.holds.size(), on.holds.empty()) == (pixels.size(), pixels.empty());
                    holds && on.area().join(&needed) == on.area()
                };
                if let Some(on) = old.filter(fits) {
                    let changed = pixels.changed_since(&on.holds);
                    on.holds = pixels.clone();
                    // What changed outside the picture is empty now: it has all that is needed.
                    let inside = |part: Part| Part { area: part.area.meet(&on.area()), ..part };
                    let changed = changed.into_iter().map(inside).filter(|part| !part.area.is_empty()).collect();
                    joined(changed).into_iter().for_each(|area| on.send(&self.card, is_grey, area));
                    continue;
                }
                let area = needed.grown(SPARE).meet(&pixels.area());
                let size = [area.w as u32, area.h as u32];
                let picture = if is_grey { Picture::grey(&self.card, size) } else { Picture::colour(&self.card, size) };
                let on = OnCard { picture, at: [area.x, area.y], holds: pixels.clone() };
                // In strips, so that a large one is not in memory twice.
                let strip = |y: i32| Area::new(area.x, y, area.w, (area.end()[1] - y).min(SPARE));
                (area.y..area.end()[1]).step_by(SPARE as usize).for_each(|y| on.send(&self.card, is_grey, strip(y)));
                self.pictures.insert((layer.id, what), on);
            }
        }
        self.pictures.retain(|key, _| used.contains(key));
    }
}

impl<'a> Source<'a> {
    /// The steps that mix a level, from the lowest layer up. They do the same as `Mix::level` on the processor.
    fn level(&'a self, tree: &[Entry], cuts: &'a Cuts<'a>) -> Vec<Step<'a>> {
        let mut steps = vec![];
        let mut base: Option<&Entry> = None;
        for entry in tree {
            let layer = &self.layers.list()[entry.at];
            if !layer.clipped {
                base = layer.shown.then_some(entry);
            }
            if layer.shown && (!layer.clipped || base.is_some()) {
                let cut = base.filter(|_| layer.clipped).map(|base| self.cut(base, cuts));
                self.entry(entry, Look { opacity: layer.opacity, blend: layer.blend, cut, ..Look::default() }, cuts, &mut steps);
            }
        }
        steps
    }

    /// What the layers above `base` are cut to: the steps that draw it by itself.
    fn cut(&'a self, base: &Entry, cuts: &'a Cuts<'a>) -> Cut<'a> {
        Cut::Steps(cuts[base.at].get_or_init(|| {
            let layer = &self.layers.list()[base.at];
            let look = Look { opacity: layer.opacity, ..Look::default() };
            let mut steps = vec![];
            if self.maps[base.at].is_some() {
                // A correction shows wherever its mask does.
                steps.push(Step::Draw(What::Colour([0; 3]), Look { bend: self.bends[base.at].as_ref(), ..self.masked(layer, look) }));
            } else if layer.passes_through() {
                let inside = self.level(base.inside.as_deref().unwrap_or_default(), cuts);
                steps.push(Step::Group(inside, self.masked(layer, look)));
            } else {
                self.entry(base, look, cuts, &mut steps);
            }
            steps
        }))
    }

    /// Adds the steps that draw a layer or a folder. `look` has all but its mask and its tint.
    fn entry(&'a self, entry: &Entry, look: Look<'a>, cuts: &'a Cuts<'a>, steps: &mut Vec<Step<'a>>) {
        let layer = &self.layers.list()[entry.at];
        let bend = self.bends[entry.at].as_ref();
        if let Some(map) = &self.maps[entry.at] {
            steps.push(Step::Draw(What::Correction(map), Look { bend, ..self.masked(layer, look) }));
            return;
        }
        let inside = entry.inside.as_ref().map(|inside| self.level(inside, cuts));
        if layer.passes_through() {
            let (inside, look) = (inside.unwrap_or_default(), self.masked(layer, look));
            if look.opacity >= 1.0 && look.mask.is_none() {
                steps.extend(inside);
            } else {
                steps.push(Step::Through(inside, look));
            }
            return;
        }
        // The layer or folder itself, which effects do not reach.
        let own = |look: Look<'a>| {
            let look = Look { tint: layer.tint, ..self.masked(layer, look) };
            match inside {
                Some(inside) => Some(Step::Group(inside, look)),
                None => {
                    let (what, much) = self.what(layer.id, Use::Pixels, entry.at)?;
                    Some(Step::Draw(what, Look { opacity: look.opacity * much, bend, ..look }))
                }
            }
        };
        match self.what(layer.id, Use::Effects, entry.at) {
            Some((effects, _)) => {
                let both = [Step::Draw(effects, Look { bend, ..Look::default() })].into_iter().chain(own(Look::default())).collect();
                steps.push(Step::Group(both, look));
            }
            None => steps.extend(own(look)),
        }
    }

    /// The same look with the mask of a layer.
    fn masked(&'a self, layer: &Layer, look: Look<'a>) -> Look<'a> {
        let opacity = look.opacity.clamp(0.0, 1.0);
        let Some(mask) = layer.hides() else { return Look { opacity, ..look } };
        let outside = f32::from(shows(mask.empty())) / 255.0;
        match self.pictures.get(&(layer.id, Use::Mask)) {
            Some(on) => Look { opacity, mask: Some(kiln_gpu::Mask { picture: &on.picture, at: on.at, outside }), ..look },
            // It is the same everywhere.
            None => Look { opacity: opacity * outside, ..look },
        }
    }

    /// A picture of a layer, with the opacity it has when it is one colour everywhere. None when it is clear.
    fn what(&'a self, id: Id, what: Use, at: usize) -> Option<(What<'a>, f32)> {
        if let Some(on) = self.pictures.get(&(id, what)) {
            return Some((What::Picture(&on.picture, on.at), 1.0));
        }
        let pixels = self.layers.list()[at].pixels().filter(|_| what == Use::Pixels)?;
        let [r, g, b, a] = pixels.empty();
        (a > 0).then(|| (What::Colour([r, g, b]), f32::from(a) / 255.0))
    }
}
