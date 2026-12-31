//! A painting for a surface: Paint's layers for the colour, and beside each layer the pictures of how rough, how metal
//! and how high it is there. The one `Stack` keeps the layers, so their order, opacity, masks and undo hold for every
//! map at once; the other maps only keep pixels, by the layer's number.
use super::buf::{PixBuf, Rect};
use super::layers::{Aside, Stack};
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

/// What a picture beside the colour says of the surface, in grey.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Map {
    Rough,
    Metal,
    /// How high it stands out: middle grey is the surface itself.
    Bumps,
}

impl Map {
    pub const ALL: [Map; 3] = [Map::Rough, Map::Metal, Map::Bumps];
    pub fn name(self) -> &'static str {
        match self {
            Map::Rough => "Rough",
            Map::Metal => "Metal",
            Map::Bumps => "Bumps",
        }
    }
}

type Tiles = Vec<(Rect, Vec<u8>)>;

/// The maps' pixels on one side of a stroke, as the layers' history holds them.
#[derive(Clone, Default)]
pub struct Patch(Arc<Vec<(Map, u32, Tiles)>>);

impl Aside for Patch {
    fn label(&self, after: &dyn Aside) -> (&'static str, String) {
        let any: &dyn Any = after;
        let one = any.downcast_ref::<Patch>().and_then(|p| p.0.first());
        ("brush", one.map_or("Paint".to_string(), |(map, ..)| format!("Paint {}", map.name().to_lowercase())))
    }
    fn with_pixels(&self) -> (&'static str, &'static str) {
        ("brush", "Paint")
    }
    fn weighs(&self, after: &dyn Aside) -> Vec<(usize, usize)> {
        let any: &dyn Any = after;
        let both = any.downcast_ref::<Patch>().into_iter().chain([self]);
        both.map(|p| (Arc::as_ptr(&p.0) as usize, p.0.iter().flat_map(|(.., t)| t).map(|(_, px)| px.len()).sum())).collect()
    }
}

pub struct Painting {
    pub stack: Stack,
    /// The current layer's colour, as `Stack` wants it: apart from the list.
    pub live: PixBuf,
    maps: HashMap<(Map, u32), PixBuf>,
}

impl Painting {
    pub fn new(stack: Stack, live: PixBuf) -> Painting {
        Painting { stack, live, maps: HashMap::new() }
    }
    pub fn size(&self) -> (i32, i32) {
        (self.live.w, self.live.h)
    }
    /// The current layer's picture for `map`, made when it has none yet.
    pub fn open(&mut self, map: Map) -> &mut PixBuf {
        let (w, h) = self.size();
        let uid = self.stack.list[self.stack.active].uid;
        self.maps.entry((map, uid)).or_insert_with(|| PixBuf::new(w, h, vec![0; (w * h * 4) as usize]))
    }
    /// Every map's own pictures, to save them: the map, the layer's number and its pixels.
    pub fn pictures(&self) -> impl Iterator<Item = (Map, u32, &PixBuf)> {
        self.maps.iter().filter(|((_, uid), _)| self.stack.list.iter().any(|l| l.uid == *uid)).map(|((m, uid), b)| (*m, *uid, b))
    }
    /// Puts back a saved picture of a map; one of another size is left out.
    pub fn put_picture(&mut self, map: Map, uid: u32, buf: PixBuf) {
        if (buf.w, buf.h) == self.size() {
            self.maps.insert((map, uid), buf);
        }
    }
    /// Whether any layer says something of `map`.
    pub fn has(&self, map: Map) -> bool {
        self.pictures().any(|(m, ..)| m == map)
    }
    /// Ends the stroke on every picture it was laid on, as one undo step.
    pub fn end_stroke(&mut self) {
        let uid = self.stack.list[self.stack.active].uid;
        let (mut before, mut after) = (vec![], vec![]);
        for map in Map::ALL {
            let Some(buf) = self.maps.get_mut(&(map, uid)) else { continue };
            let was = buf.end_as_tiles();
            if !was.is_empty() {
                after.push((map, uid, was.iter().map(|(r, _)| (*r, buf.crop(*r).d)).collect()));
                before.push((map, uid, was));
            }
        }
        let (before, after) = (Patch(Arc::new(before)), Patch(Arc::new(after)));
        match (self.live.end(), after.0.is_empty()) {
            (true, true) => self.stack.wrote(),
            (true, false) => self.stack.wrote_moving(before, after),
            (false, false) => self.stack.push_aside(before, after),
            (false, true) => {}
        }
    }
    /// Drops the open stroke from every picture.
    pub fn cancel_stroke(&mut self) {
        self.live.cancel();
        self.maps.values_mut().for_each(PixBuf::cancel);
    }
    pub fn undo(&mut self) -> bool {
        let done = self.stack.undo(&mut self.live);
        self.put_back();
        done
    }
    pub fn redo(&mut self) -> bool {
        let done = self.stack.redo(&mut self.live);
        self.put_back();
        done
    }
    fn put_back(&mut self) {
        let Some(aside) = self.stack.applied.take() else { return };
        let any: &dyn Any = &*aside;
        let Some(Patch(parts)) = any.downcast_ref() else { return };
        for (map, uid, tiles) in &**parts {
            let Some(buf) = self.maps.get_mut(&(*map, *uid)) else { continue };
            for (r, px) in tiles {
                buf.put_tile(*r, px);
            }
        }
    }
    /// Where the shown picture of `map` (None: the colour) changed since this was last asked.
    pub fn changed(&mut self, map: Option<Map>) -> Option<Rect> {
        let Some(map) = map else { return self.live.dirty.take() };
        let parts = self.maps.iter_mut().filter(|((m, _), _)| *m == map).filter_map(|(_, b)| b.dirty.take());
        parts.reduce(|a, b| a.union(&b))
    }
    /// Mixes the shown layers' pictures of `map` into `out` in `area`, by the layers' own opacity, masks and blend
    /// modes. It stays see-through where no layer says anything. The layers lend their places for it, so a map is
    /// mixed by the same code as the colour; what only recolours (effects, layer colour) does not count.
    pub fn compose_map(&mut self, map: Map, out: &mut [u8], area: Rect) {
        let stack = &mut self.stack;
        let on_live = (!stack.editing_mask()).then_some(stack.active);
        let mut live = None;
        let mut were = Vec::with_capacity(stack.list.len());
        for (k, l) in stack.list.iter_mut().enumerate() {
            let own = self.maps.remove(&(map, l.uid));
            let was = (l.shown, std::mem::take(&mut l.effects), std::mem::take(&mut l.tint_on));
            l.shown &= l.folder || own.is_some();
            let buf = if on_live == Some(k) { std::mem::replace(&mut live, own) } else { std::mem::replace(&mut l.buf, own) };
            were.push((was, buf));
        }
        stack.compose_into(live.as_ref().unwrap_or(&self.live), out, area);
        for ((k, l), ((shown, effects, tint_on), buf)) in stack.list.iter_mut().enumerate().zip(were) {
            (l.shown, l.effects, l.tint_on) = (shown, effects, tint_on);
            let own = if on_live == Some(k) { live.take() } else { std::mem::replace(&mut l.buf, buf) };
            if let Some(own) = own {
                self.maps.insert((map, l.uid), own);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/maps/tests.rs"]
mod tests;
