//! Palettes: colours that canvases and nodes share, each with an id, so that one that changes is changed everywhere.

use std::collections::HashMap;
use std::sync::Arc;

use kiln_base::chance::ordered;
use kiln_base::colour::{apart, main_colours, main_shares};
use kiln_layers::few::{FewColours, Own};
use kiln_layers::{Area, Pixel, Pixels};
use kiln_nodes::form::{Form, Plain, Sets, Thing, is};
use kiln_nodes::id::Id;
use rayon::prelude::*;

/// Colours, for the wires of every module. A setting takes the first one.
pub const PALETTE: Form = Form { key: "palette", name: "palette", colour: 7, sets: Some(Sets::Colour) };

/// What a `PALETTE` wire brings. No two are the same colour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Palette(pub Arc<Vec<Own>>);

/// Colours with the part of a picture that each takes, from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Shares(pub Vec<([u8; 3], f32)>);

/// Changed colours look for what they stand for among the colours of a picture this near (squared) to how they began: the main
/// colours of a picture move a little while it is painted.
const SAME: u32 = 48 * 48;
/// Pictures are looked at no larger than this: enough for their colours.
const LOOKED_AT: u32 = 512;

impl Thing for Palette {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Palette>(other) == Some(self)
    }
    fn plain(&self) -> Option<Plain> {
        self.0.first().map(|own| Plain::Colour(own.colour))
    }
}

impl Thing for Shares {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Shares>(other) == Some(self)
    }
}

/// The place of the colour nearest to `colour`, the first one of several.
pub(crate) fn nearest_of(list: impl Iterator<Item = [u8; 3]>, colour: [u8; 3]) -> Option<usize> {
    list.enumerate().min_by_key(|(_, other)| apart(*other, colour)).map(|(place, _)| place)
}

impl Palette {
    /// These, with the same id each time for the same colour: what follows a palette goes by them. Colours that are there twice get
    /// ones beside each other.
    pub fn new(colours: &[[u8; 3]]) -> Palette {
        let mut times: HashMap<[u8; 3], u8> = HashMap::new();
        let own = |colour: &[u8; 3]| {
            let time = times.entry(*colour).or_default();
            *time = time.saturating_add(1);
            Own { id: id_of(*colour, *time), colour: *colour, began: *colour }
        };
        Palette::from_list(&colours.iter().map(own).collect::<Vec<_>>())
    }

    /// As they are, but for those that two people gave the same colour or id.
    pub fn from_list(list: &[Own]) -> Palette {
        Palette(Arc::new(FewColours::from_list(list, None).map_or(vec![], |few| few.list().to_vec())))
    }

    /// The colours that were found in a picture, in that order, with the changes that the user made in `kept`. A changed colour
    /// stands for the one nearest to how it began. When that is gone it stays, at the end.
    pub fn found(found: &[[u8; 3]], kept: &[Own]) -> Palette {
        let mut list = Palette::new(found).0.to_vec();
        let mut stands = vec![false; list.len()];
        let mut gone = vec![];
        for own in kept.iter().filter(|own| own.colour != own.began) {
            let free = (0..found.len()).filter(|n| !stands[*n]).min_by_key(|n| apart(found[*n], own.began));
            match free.filter(|n| apart(found[*n], own.began) <= SAME) {
                Some(n) => (stands[n], list[n]) = (true, *own),
                None => gone.push(*own),
            }
        }
        list.extend(gone);
        Palette::from_list(&list)
    }

    /// How they look.
    pub fn colours(&self) -> Vec<[u8; 3]> {
        self.0.iter().map(|own| own.colour).collect()
    }

    /// How much of these pictures each takes, when every pixel goes to the one that began nearest to it.
    pub(crate) fn shares_of(&self, pictures: &[&Pixels]) -> Shares {
        let mut counts = vec![0_usize; self.0.len()];
        for [r, g, b, _] in together(pictures).into_iter().filter(|pixel| pixel[3] > 0) {
            if let Some(n) = nearest_of(self.0.iter().map(|own| own.began), [r, g, b]) {
                counts[n] += 1;
            }
        }
        let all = counts.iter().sum::<usize>().max(1) as f32;
        Shares(self.0.iter().zip(counts).map(|(own, count)| (own.colour, count as f32 / all)).collect())
    }

    /// A picture in these colours. Each pixel gets the one that began nearest to it, so that it goes along when that is changed.
    /// Where the picture has others, `dither`, from 0 to 1, mixes them in a fine pattern.
    pub(crate) fn index(&self, pixels: &Pixels, dither: f32) -> Pixels {
        let near = |[r, g, b, a]: Pixel| {
            let found = nearest_of(self.0.iter().map(|own| own.began), [r, g, b]).filter(|_| a > 0);
            let [r, g, b] = found.map_or([r, g, b], |n| self.0[n].colour);
            [r, g, b, a]
        };
        if dither <= 0.0 || self.0.is_empty() {
            return pixels.map(near);
        }
        // As far as two colours of an even palette of this size are from each other.
        let step = 255.0 / (self.0.len() as f32).cbrt() * dither;
        let mut moved = pixels.clone();
        moved.change(pixels.area(), |part, square| {
            for ([x, y], row) in part.rows() {
                for (pixel, x) in square[row].iter_mut().zip(x..).filter(|(pixel, _)| pixel[3] > 0) {
                    let by = (ordered(x, y) - 0.5) * step;
                    for v in &mut pixel[..3] {
                        *v = (f32::from(*v) + by).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        });
        moved.map(near)
    }
}

/// The id of a colour that is there for the so many-th time. The number in front tells them from what else has a fixed id.
fn id_of([r, g, b]: [u8; 3], time: u8) -> Id {
    const PALETTE: u128 = 0x7061_6c65_7474_6500 << 64;
    Id::fixed(PALETTE | u128::from(u32::from_be_bytes([time, r, g, b])))
}

/// A picture with fewer pixels, each one of its own, as its colours are found in that.
pub(crate) fn looked_at(pixels: &Pixels) -> Vec<Pixel> {
    smaller(pixels).1
}

/// The same with its size.
pub(crate) fn smaller(pixels: &Pixels) -> ([u32; 2], Vec<Pixel>) {
    let size = pixels.size();
    let scale = (LOOKED_AT as f32 / size[0].max(size[1]).max(1) as f32).min(1.0);
    if scale == 1.0 {
        return (size, pixels.read(pixels.area()));
    }
    let to = size.map(|side| ((side as f32 * scale) as u32).max(1));
    let from = |n: u32, axis: usize| u64::from(n) * u64::from(size[axis]) / u64::from(to[axis]);
    let row = |y: u32| {
        let row = pixels.read(Area::new(0, from(y, 1) as i32, size[0] as i32, 1));
        (0..to[0]).map(|x| row[from(x, 0) as usize]).collect::<Vec<_>>()
    };
    (to, (0..to[1]).into_par_iter().flat_map_iter(row).collect())
}

/// The main colours of a picture that look different, `most` at most, the one that takes most of it first.
pub fn main_of(pixels: &Pixels, most: usize) -> Vec<[u8; 3]> {
    main_shares(looked_at(pixels).as_flattened(), most).into_iter().map(|(colour, _)| colour).collect()
}

/// As many colours as it is asked for, to draw the whole picture in them. Some look alike, and a large plain area gives the same
/// one several times.
pub(crate) fn many_of(pixels: &Pixels, most: usize) -> Vec<[u8; 3]> {
    main_colours(looked_at(pixels).as_flattened(), most)
}

/// The pixels of several pictures, where each counts the same, whatever its size.
fn together(pictures: &[&Pixels]) -> Vec<Pixel> {
    let mut all: Vec<Vec<Pixel>> = pictures.iter().map(|pixels| looked_at(pixels)).collect();
    let least = all.iter().map(Vec::len).min().unwrap_or_default();
    if all.len() > 1 {
        for picture in &mut all {
            *picture = (0..least).map(|n| picture[n * picture.len() / least]).collect();
        }
    }
    all.concat()
}

/// The main colours of several pictures.
pub(crate) fn main_of_all(pictures: &[&Pixels], most: usize) -> Shares {
    Shares(main_shares(together(pictures).as_flattened(), most))
}
