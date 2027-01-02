//! A canvas with few colours. Each of its colours has an id, and no two are the same, so a pixel holds its colour itself and
//! still belongs to one of them. Painting, undo and saving go on as on any canvas, and a colour that changes takes exactly
//! its own pixels along.

use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use kiln_base::colour::apart;
use kiln_nodes::id::Id;

use crate::area::Area;
use crate::fill::{Fill, Filled};
use crate::layer::{Kind, Layer};
use crate::layers::Layers;
use crate::machines::Machine;
use crate::pixels::{Pixel, Pixels};

/// One of the colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own {
    /// It never changes, so that two people who each add a colour never mean the same one.
    pub id: Id,
    /// How it looks now.
    pub colour: [u8; 3],
    /// How it looked at first. A picture that comes from outside is compared with this, so that it follows the changes.
    pub began: [u8; 3],
}

/// The only colours a canvas has, in the order of its palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FewColours {
    /// At least one, and no two with the same id or colour.
    list: Vec<Own>,
    /// The old console whose limits the canvas keeps. Then there are no pixels that can be half seen through.
    machine: Option<&'static Machine>,
}

/// From this opacity on, a console shows a pixel. Below it, the pixel is clear.
const SOLID: u8 = 128;
/// A colour that a stroke mixed may be this much further (squared) from the brush's own colour than from the nearest one and
/// still be the brush's: rounding must not choose between two that look the same.
const ROUNDING: u32 = 12;

/// `colour`, or the one nearest to it that is not in `taken`. The eye cannot tell them apart.
fn free(colour: [u8; 3], taken: &[Own]) -> [u8; 3] {
    let taken: HashSet<[u8; 3]> = taken.iter().map(|own| own.colour).collect();
    if !taken.contains(&colour) {
        return colour;
    }
    let moved = |v: u8, by: i32| u8::try_from(i32::from(v) + by).ok();
    (1..=255)
        .find_map(|reach| {
            let steps = || -reach..=reach;
            let all = steps().flat_map(|g| steps().flat_map(move |r| steps().map(move |b| [r, g, b])));
            all.filter_map(|[r, g, b]| Some([moved(colour[0], r)?, moved(colour[1], g)?, moved(colour[2], b)?]))
                .filter(|near| !taken.contains(near))
                // Blue shows least and green most.
                .min_by_key(|near| (apart(*near, colour), near[1].abs_diff(colour[1]), near[0].abs_diff(colour[0])))
        })
        .unwrap_or(colour)
}

impl FewColours {
    /// One for each of these, without those that are there twice. None without any.
    pub fn new(colours: &[[u8; 3]], machine: Option<&'static Machine>) -> Option<FewColours> {
        FewColours { list: vec![], machine }.with_all(colours)
    }

    /// From a file. Two that have the same colour get colours beside each other, and of two with the same id the first stays.
    /// None without any.
    pub fn from_list(list: &[Own], machine: Option<&'static Machine>) -> Option<FewColours> {
        let mut kept: Vec<Own> = vec![];
        for own in list {
            if kept.iter().all(|other| other.id != own.id) {
                kept.push(Own { colour: free(own.colour, &kept), ..*own });
            }
        }
        (!kept.is_empty()).then_some(FewColours { list: kept, machine })
    }

    /// With those of a palette instead, by their ids. After them come those of its own that the palette no longer has and that
    /// `is_used` says are still on the canvas: a palette never takes paint away where nobody may be looking. None without any.
    fn following(&self, palette: &[Own], is_used: impl Fn([u8; 3]) -> bool) -> Option<FewColours> {
        let is_gone = |own: &&Own| palette.iter().all(|other| other.id != own.id) && is_used(own.colour);
        let list: Vec<Own> = palette.iter().chain(self.list.iter().filter(is_gone)).copied().collect();
        FewColours::from_list(&list, None)
    }

    /// The same colours as those of a palette by their place: the first one is from now on the first of the palette.
    pub(crate) fn standing_for(&self, palette: &[Own]) -> FewColours {
        let own = |(n, own): (usize, &Own)| Own { id: palette.get(n).map_or_else(Id::random, |other| other.id), ..*own };
        FewColours { list: self.list.iter().enumerate().map(own).collect(), ..*self }
    }

    /// What a colour that changes in `to` was before, and is then.
    pub fn changes(&self, to: &FewColours) -> Vec<[[u8; 3]; 2]> {
        self.becomes(to).into_iter().filter(|(was, now)| was != now).map(|(was, now)| [was, now]).collect()
    }

    /// All of them, in the order of the palette.
    pub fn list(&self) -> &[Own] {
        &self.list
    }

    pub fn machine(&self) -> Option<&'static Machine> {
        self.machine
    }

    /// A colour as the console shows it, or as it is without one.
    fn shown(&self, colour: [u8; 3]) -> [u8; 3] {
        self.machine.map_or(colour, |machine| machine.shows(colour))
    }

    /// With the colours of `colours` instead, by their place: the first one gets the first colour. More of them add some, and
    /// fewer take the last ones out. None when nothing is left.
    pub fn with_all(&self, colours: &[[u8; 3]]) -> Option<FewColours> {
        let mut list: Vec<Own> = vec![];
        for (k, colour) in colours.iter().enumerate() {
            let colour = self.shown(*colour);
            let own = self.list.get(k);
            // A console has no colour beside it, and a new one that is there already has no use.
            if (self.machine.is_some() || own.is_none()) && list.iter().any(|other| other.colour == colour) {
                continue;
            }
            let colour = free(colour, &list);
            list.push(own.map_or_else(|| Own { id: Id::random(), colour, began: colour }, |own| Own { colour, ..*own }));
        }
        (!list.is_empty()).then_some(FewColours { list, ..*self })
    }

    /// With another look for one of them. None when it is not there, or when the console shows it like another one.
    pub fn with_colour(&self, id: Id, colour: [u8; 3]) -> Option<FewColours> {
        let colour = self.shown(colour);
        let mut new = self.clone();
        let others: Vec<Own> = self.list.iter().filter(|own| own.id != id).copied().collect();
        if self.machine.is_some() && others.iter().any(|other| other.colour == colour) {
            return None;
        }
        new.list.iter_mut().find(|own| own.id == id)?.colour = free(colour, &others);
        Some(new)
    }

    /// With one more at the end. None when it is there already.
    pub fn with_new(&self, colour: [u8; 3]) -> Option<FewColours> {
        let colour = self.shown(colour);
        let mut new = self.clone();
        new.list.push(Own { id: Id::random(), colour, began: colour });
        self.list.iter().all(|own| own.colour != colour).then_some(new)
    }

    /// Without one of them. None when it is the last.
    pub fn without(&self, id: Id) -> Option<FewColours> {
        let list: Vec<Own> = self.list.iter().filter(|own| own.id != id).copied().collect();
        (!list.is_empty() && list.len() < self.list.len()).then_some(FewColours { list, ..*self })
    }

    /// With one of them at another place of the palette. None when that changes nothing.
    pub fn with_moved(&self, id: Id, to: usize) -> Option<FewColours> {
        let from = self.list.iter().position(|own| own.id == id).filter(|from| *from != to && to < self.list.len())?;
        let mut new = self.clone();
        let own = new.list.remove(from);
        new.list.insert(to, own);
        Some(new)
    }

    /// What each colour becomes when the canvas has `to` instead. A pixel stays with its colour; when that is gone, it takes
    /// the nearest that is left.
    fn becomes(&self, to: &FewColours) -> HashMap<[u8; 3], [u8; 3]> {
        let new = |own: &Own| to.list.iter().find(|other| other.id == own.id).map_or_else(|| to.nearest(own.colour), |own| own.colour);
        self.list.iter().map(|own| (own.colour, new(own))).collect()
    }

    /// The nearest of its colours.
    pub fn nearest(&self, colour: [u8; 3]) -> [u8; 3] {
        self.list.iter().map(|own| own.colour).min_by_key(|own| apart(*own, colour)).unwrap_or(colour)
    }

    /// A pixel as the canvas can have it. `inks` are the colours of the stroke that made it: see [`FewColours::snap_stroke`].
    fn pixel(&self, [r, g, b, a]: Pixel, inks: &[[u8; 3]]) -> Pixel {
        let a = match self.machine {
            Some(_) if a >= SOLID => 255,
            None if a > 0 => a,
            _ => return [0; 4],
        };
        let near = self.nearest([r, g, b]);
        let far = |ink: &[u8; 3]| apart(*ink, [r, g, b]);
        let ink = inks.iter().filter(|ink| self.list.iter().any(|own| own.colour == **ink)).min_by_key(|ink| far(ink));
        let [r, g, b] = ink.copied().filter(|ink| far(ink) <= far(&near) + ROUNDING).unwrap_or(near);
        [r, g, b, a]
    }

    /// A picture in the nearest of these colours.
    pub fn snap(&self, pixels: &Pixels) -> Pixels {
        pixels.map(|pixel| self.pixel(pixel, &[]))
    }

    /// The same for the area that a stroke in the colours `inks` changed.
    pub fn snap_stroke(&self, pixels: &mut Pixels, area: Area, inks: &[[u8; 3]]) {
        pixels.map_in(area, |pixel| self.pixel(pixel, inks));
        pixels.tidy(area);
    }

    /// A picture from outside in these colours. What is in one of them stays. Other colours go to the one that was nearest at
    /// first, and so look as that one does now.
    pub fn take_in(&self, pixels: &Pixels) -> Pixels {
        pixels.map(|pixel| self.taken(pixel))
    }

    /// The same for one pixel.
    fn taken(&self, [r, g, b, a]: Pixel) -> Pixel {
        let has = self.list.iter().any(|own| own.colour == [r, g, b]);
        let near = self.list.iter().min_by_key(|own| apart(own.began, [r, g, b])).filter(|_| !has && a > 0);
        let [r, g, b] = near.map_or([r, g, b], |own| own.colour);
        self.pixel([r, g, b, a], &[])
    }

    /// Puts a layer in these colours that was in those of `was`: each pixel follows its own colour, and one without takes the
    /// nearest. One that had all colours is taken in like a picture from outside. A mask has no colours.
    pub(crate) fn take_over(&self, layer: &mut Layer, was: Option<&FewColours>) {
        if let Kind::Received(received) = &mut layer.kind {
            return received.lay(Some(self));
        }
        let Some(was) = was else { return recolour(layer, &|pixel| self.taken(pixel)) };
        let becomes = was.becomes(self);
        recolour(layer, &|[r, g, b, a]| match becomes.get(&[r, g, b]) {
            Some([r, g, b]) if a > 0 => self.pixel([*r, *g, *b, a], &[]),
            _ => self.pixel([r, g, b, a], &[]),
        });
    }

    /// Puts what a layer shows in these colours. A mask has no colours.
    pub(crate) fn snap_layer(&self, layer: &mut Layer) {
        if let Kind::Received(received) = &mut layer.kind {
            return received.lay(Some(self));
        }
        recolour(layer, &|pixel| self.pixel(pixel, &[]));
    }
}

impl Layers {
    /// Fills a fill layer in another way, in colours that the canvas can have. False for any other layer.
    pub fn set_fill(&mut self, id: Id, fill: Fill) -> bool {
        let (size, colours) = (self.size(), self.colours.clone());
        let Some(Layer { kind: Kind::Fill(filled), .. }) = self.get_mut(id) else { return false };
        let own = |pixel| colours.as_ref().map_or(pixel, |colours| colours.pixel(pixel, &[]));
        let fill = Fill { ink: own(fill.ink), paper: own(fill.paper), ..fill };
        if fill != filled.fill() {
            *filled = Filled::new(fill, size);
        }
        true
    }
}

/// Changes every colour a layer has. All at once, as two colours can change places.
fn recolour(layer: &mut Layer, f: &(impl Fn(Pixel) -> Pixel + Sync)) {
    match &mut layer.kind {
        Kind::Paint(pixels) | Kind::Unknown(_, pixels) => *pixels = pixels.map(f),
        Kind::Fill(filled) => {
            let fill = filled.fill();
            let new = Fill { ink: f(fill.ink), paper: f(fill.paper), ..fill };
            if new != fill {
                *filled = Filled::new(new, filled.pixels().size());
            }
        }
        Kind::Flats(flats) => {
            let scribbles = flats.scribbles().recoloured(|[r, g, b]| {
                let [r, g, b, _] = f([r, g, b, u8::MAX]);
                [r, g, b]
            });
            flats.follow(scribbles, flats.pixels().map(f));
        }
        // What came is made again from itself, with all the colours that it has.
        Kind::Folder { .. } | Kind::Correction(_) | Kind::Received(_) | Kind::Rulers(_) => {}
    }
}

impl Layers {
    /// Gives the canvas only these colours, or all there are again. Each pixel follows its own colour. One without takes the
    /// nearest, as [`FewColours::take_in`] does when the canvas had all colours.
    pub fn set_colours(&mut self, to: Option<FewColours>) {
        if let Some(to) = &to {
            let was = self.colours.clone();
            self.list_mut().iter_mut().for_each(|layer| to.take_over(layer, was.as_deref()));
        }
        if to.is_none() {
            // What came by a wire has all its colours still.
            for layer in self.list_mut() {
                if let Kind::Received(received) = &mut layer.kind {
                    received.lay(None);
                }
            }
        }
        self.colours = to.map(Arc::new);
    }

    /// Takes the colours of a palette that a wire brings. At the `first` time, each colour that the canvas has becomes the one at
    /// its place in the palette, or the nearest when it had all colours. Later each follows its own.
    pub fn take_palette(&mut self, palette: &[Own], first: bool) {
        if !first && self.colours.as_ref().is_some_and(|own| own.list.starts_with(palette)) {
            return;
        }
        let own = self.colours.take().map(|own| if first { Arc::new(own.standing_for(palette)) } else { own });
        let to = match &own {
            Some(own) => {
                // Looking at every pixel is slow, and most often the palette has all of them.
                let used: LazyCell<HashSet<[u8; 3]>, _> =
                    LazyCell::new(|| self.used_colours().into_iter().map(|(colour, _)| colour).collect());
                own.following(palette, |colour| used.contains(&colour))
            }
            None => FewColours::from_list(palette, None),
        };
        self.colours = own;
        if to.is_some() && to.as_ref() != self.colours.as_deref() {
            self.set_colours(to);
        }
    }

    /// Every colour the layers have, with how many pixels have it, the most used first.
    pub fn used_colours(&self) -> Vec<([u8; 3], usize)> {
        let mut used: HashMap<[u8; 3], usize> = HashMap::new();
        for pixels in self.list().iter().filter_map(Layer::pixels) {
            pixels.used_pixels().into_iter().for_each(|([r, g, b, _], count)| *used.entry([r, g, b]).or_default() += count);
        }
        let mut used: Vec<_> = used.into_iter().collect();
        used.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        used
    }

    /// The colours for this canvas on an old console: all of them when it has only a few, else those that the picture uses
    /// most, or `palette` when it is empty.
    pub fn colours_on(&self, machine: &'static Machine, palette: &[[u8; 3]]) -> Option<FewColours> {
        if !machine.fixed.is_empty() && machine.fixed.len() <= machine.colours {
            return FewColours::new(machine.fixed, Some(machine));
        }
        let mut used = self.used_colours();
        if used.is_empty() {
            used = palette.iter().map(|colour| (*colour, 1)).collect();
        }
        FewColours::new(&machine.fitted(&used), Some(machine))
    }
}
