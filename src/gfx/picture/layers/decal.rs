//! Decal layers: a picture or words that were put somewhere on a model or on its flat picture. The pixels are made again
//! from these settings at every change, until the layer is rasterized; what makes them is in `modules/model`, as it takes
//! the model to know what lies under it.
use super::super::ops::Img;
use super::kind::{FOLDER_HIDDEN, PIXELS_LOCKED, PLACE_LOCKED};
use super::{LayerKind, Remap, Stack, text_image};
use crate::gfx::lettering::{Block, Look};
use crate::util::text::{b64, unb64};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// How large the letters are drawn, in pixels; the picture is then made as large as it is wanted.
pub const EM: f32 = 256.0;

/// The picture of a decal, as its file and ready to be drawn.
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "(String, String)", into = "(String, String)")]
pub struct Stamp {
    /// That of the file it came from.
    pub name: String,
    pub image: Arc<Img>,
    png: Arc<Vec<u8>>,
    /// Tells it from any other.
    mark: u64,
}
impl PartialEq for Stamp {
    fn eq(&self, other: &Stamp) -> bool {
        self.mark == other.mark
    }
}
impl Stamp {
    pub fn new(name: String, image: Img) -> Option<Stamp> {
        let png = crate::imgfmt::png(image.w as u32, image.h as u32, &image.d, image::ExtendedColorType::Rgba8).ok()?;
        Some(Stamp::of(name, image, png))
    }
    fn of(name: String, image: Img, png: Vec<u8>) -> Stamp {
        let mut mark = std::hash::DefaultHasher::new();
        (&name, &png).hash(&mut mark);
        Stamp { name, image: Arc::new(image), png: Arc::new(png), mark: mark.finish() }
    }
}
impl TryFrom<(String, String)> for Stamp {
    type Error = &'static str;
    fn try_from((name, file): (String, String)) -> Result<Stamp, &'static str> {
        let png = unb64(&file).ok_or("not a picture")?;
        let (w, h, d) = crate::imgfmt::decode_rgba(&png).filter(|(w, h, _)| *w > 0 && *h > 0).ok_or("not a picture")?;
        Ok(Stamp::of(name, Img { w: w as i32, h: h as i32, d }, png))
    }
}
impl From<Stamp> for (String, String) {
    fn from(stamp: Stamp) -> (String, String) {
        (stamp.name, b64(&stamp.png))
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Words {
    pub words: String,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub ink: [u8; 3],
}
impl Words {
    /// None when nothing would show.
    pub fn picture(&self) -> Option<Img> {
        let [r, g, b] = self.ink;
        let look = Look { font: self.font.clone(), size: EM, ink: [r, g, b, 255], bold: self.bold, italic: self.italic, ..Look::default() };
        let mut block = Block::new([0.0; 2], look);
        block.rewrite(&self.words);
        text_image(&block, true)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Shows {
    Picture(Stamp),
    Words(Words),
}

/// A place on an object, in its own space, so that the decal goes along when the object is moved, turned or scaled.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Anchor {
    pub object: u32,
    pub at: [f32; 3],
    /// Which way the surface looks there.
    pub normal: [f32; 3],
    /// Which way was up when it was put there.
    pub up: [f32; 3],
    /// It is on the other side of the object too.
    pub mirror: bool,
}

/// How it lies: its middle and height, how much wider it is than its picture, how far it is turned, in degrees, and
/// whether it shows its picture mirrored. In texels on the flat picture; on a model in the object's own metres, from the
/// anchor.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "([f32; 5], bool)", into = "([f32; 5], bool)")]
pub struct Spot {
    pub middle: Vec2,
    pub height: f32,
    pub wide: f32,
    pub turn: f32,
    pub is_flipped: bool,
}
impl From<([f32; 5], bool)> for Spot {
    fn from(([x, y, height, wide, turn], is_flipped): ([f32; 5], bool)) -> Spot {
        Spot { middle: Vec2::new(x, y), height, wide, turn, is_flipped }
    }
}
impl From<Spot> for ([f32; 5], bool) {
    fn from(Spot { middle, height, wide, turn, is_flipped }: Spot) -> ([f32; 5], bool) {
        ([middle.x, middle.y, height, wide, turn], is_flipped)
    }
}
impl Spot {
    /// Its width and height; `shape` is how wide its picture is for its height.
    pub fn size(&self, shape: f32) -> Vec2 {
        Vec2::new(self.height * shape * self.wide, self.height)
    }
    /// Where the corners of its picture go, row by row: the upper two, then the lower two.
    pub fn corners(&self, shape: f32) -> [Vec2; 4] {
        let mut half = self.size(shape) / 2.0;
        if self.is_flipped {
            half.x = -half.x;
        }
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|c| self.middle + self.turned(half * Vec2::from(c)))
    }
    pub fn turned(&self, way: Vec2) -> Vec2 {
        Vec2::from_angle(self.turn.to_radians()).rotate(way)
    }
    /// Where it lies after its canvas was cropped, resized, turned or flipped.
    pub fn moved(&self, place: &Remap) -> Spot {
        let at = |p: Vec2| Vec2::from(place.at(p.into()));
        let middle = at(self.middle);
        let [across, down] = [Vec2::X, Vec2::Y].map(|way| at(self.middle + self.turned(way)) - middle);
        let is_mirrored = across.perp_dot(down) < 0.0;
        let turned = if is_mirrored { -across } else { across };
        Spot {
            middle,
            height: self.height * down.length(),
            wide: self.wide * across.length() / down.length().max(f32::EPSILON),
            turn: turned.to_angle().to_degrees(),
            is_flipped: self.is_flipped != is_mirrored,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Decal {
    pub shows: Shows,
    /// None on the flat picture.
    pub on: Option<Anchor>,
    pub spot: Spot,
    /// Whether it lays its colours, and a grey on each of the maps (`Map::ALL`'s order).
    pub colour: bool,
    pub greys: [Option<u8>; 3],
}
impl Decal {
    /// Goes along with its canvas. On a model it stays where it is.
    pub(super) fn follow(decal: &mut Arc<Decal>, place: &Remap) {
        if decal.on.is_none() {
            let spot = decal.spot.moved(place);
            Arc::make_mut(decal).spot = spot;
        }
    }
    /// What the unsaved check goes by.
    pub fn mark(&self) -> u64 {
        let mut mark = std::hash::DefaultHasher::new();
        match &self.shows {
            Shows::Picture(stamp) => stamp.mark.hash(&mut mark),
            Shows::Words(w) => (&w.words, &w.font, w.bold, w.italic, w.ink).hash(&mut mark),
        }
        if let Some(on) = &self.on {
            (on.object, on.mirror, [on.at, on.normal, on.up].map(|v| v.map(f32::to_bits))).hash(&mut mark);
        }
        let (spot, is_flipped) = self.spot.into();
        (spot.map(f32::to_bits), is_flipped).hash(&mut mark);
        (self.colour, self.greys).hash(&mut mark);
        mark.finish()
    }
}

impl Stack {
    /// The settings of the current layer when it is a decal.
    pub fn decal(&self) -> Option<&Arc<Decal>> {
        let layer = &self.list[self.active];
        layer.decal.as_ref().filter(|_| layer.kind() == LayerKind::Decal)
    }
    /// Why the settings of the current decal can't change now, or with `moves` where it lies.
    pub fn why_not_decal(&self, moves: bool) -> Option<&'static str> {
        let layer = &self.list[self.active];
        match layer {
            _ if self.hidden_by_folder(self.active) => Some(FOLDER_HIDDEN),
            l if l.lock_pixels => Some(PIXELS_LOCKED),
            l if moves && l.lock_pos => Some(PLACE_LOCKED),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/decal/tests.rs"]
mod tests;
