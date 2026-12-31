//! A painting for a surface: Paint's layers for the colour, and beside each layer the pictures of how rough, how metal
//! and how high it is there. The one `Stack` keeps the layers, so their order, opacity, masks and undo hold for every
//! map at once; the other maps only keep pixels, by the layer's number.
use super::buf::{PixBuf, Rect};
use super::layers::{Aside, Copied, Fill, Shares, Source, Stack, Taken};
use crate::util::color::BlendSpace;
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

mod saving;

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

/// One pixel of a map, or one that says nothing.
fn solid(grey: Option<u8>) -> [u8; 4] {
    grey.map_or([0; 4], |g| [g, g, g, u8::MAX])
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
    /// A layer that took another's place (`take_over`) has the pictures of that one, by its number. Both are never in
    /// the list at once.
    heirs: HashMap<u32, u32>,
    /// Where the colour and each map (in `Map::ALL`'s order) changed and nobody asked yet.
    changed: [Option<Rect>; 4],
    /// How often `touch` was called: pictures of all layers together go by it.
    touched: usize,
}

impl Painting {
    pub fn new(stack: Stack, live: PixBuf) -> Painting {
        Painting { stack, live, maps: HashMap::new(), heirs: HashMap::new(), changed: [None; 4], touched: 0 }
    }
    pub fn size(&self) -> (i32, i32) {
        (self.live.w, self.live.h)
    }
    /// The number that a layer's pictures are kept by.
    fn owner(&self, uid: u32) -> u32 {
        self.heirs.get(&uid).copied().unwrap_or(uid)
    }
    fn current(&self) -> u32 {
        self.owner(self.stack.list[self.stack.active].uid)
    }
    /// The current layer's picture for `map`, made when it has none yet.
    pub fn open(&mut self, map: Map) -> &mut PixBuf {
        let (w, h) = self.size();
        let uid = self.current();
        self.maps.entry((map, uid)).or_insert_with(|| PixBuf::new(w, h, vec![0; (w * h * 4) as usize]))
    }
    /// Whether the current layer has a picture for `map`.
    pub fn is_open(&self, map: Map) -> bool {
        self.maps.contains_key(&(map, self.current()))
    }
    /// Every map's own pictures, to save them: the map, the layer's number and its pixels.
    pub fn pictures(&self) -> impl Iterator<Item = (Map, u32, &PixBuf)> {
        let layers = self.stack.list.iter().map(|l| (l.uid, self.owner(l.uid)));
        layers.flat_map(move |(uid, owner)| Map::ALL.into_iter().filter_map(move |m| Some((m, uid, self.maps.get(&(m, owner))?))))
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
    /// The maps a layer has pictures for.
    pub fn maps_of(&self, uid: u32) -> Vec<Map> {
        Map::ALL.into_iter().filter(|m| self.maps.contains_key(&(*m, self.owner(uid)))).collect()
    }
    /// Copies the current layer, or folder with all in it, with its maps.
    pub fn duplicate(&mut self) {
        let uids = |s: &Stack| s.list[s.block(s.active)].iter().map(|l| l.uid).collect::<Vec<u32>>();
        let from = uids(&self.stack);
        self.stack.duplicate(&mut self.live);
        self.copy_maps(from.into_iter().zip(uids(&self.stack)));
    }
    /// Gives layers the maps of others: the number of the one that has them, then of the one that gets a copy.
    fn copy_maps(&mut self, pairs: impl IntoIterator<Item = (u32, u32)>) {
        for (from, to) in pairs {
            for map in Map::ALL {
                let copy = self.maps.get(&(map, self.owner(from))).map(|b| PixBuf::new(b.w, b.h, b.px.clone()));
                if let Some(copy) = copy {
                    self.maps.insert((map, to), copy);
                }
            }
        }
    }
    /// Brings in what changed on another canvas that has these layers (`Stack::take_over`), as one step. They keep the
    /// maps they have here. None when nothing did.
    pub fn take_over(&mut self, from: Copied, shares: &mut Shares) -> Option<Taken> {
        self.end_stroke();
        let taken = self.stack.take_over(&mut self.live, from, shares)?;
        for (old, new) in &taken.replaced {
            let owner = self.owner(*old);
            self.heirs.insert(*new, owner);
        }
        self.copy_maps(taken.returned.iter().copied());
        self.stack.track(true);
        self.end_stroke();
        self.touch();
        Some(taken)
    }
    /// A new layer of one colour that lays `greys` (in `Map::ALL`'s order) on the maps too, with a mask to paint where it shows.
    pub fn add_fill(&mut self, fill: Fill, greys: [Option<u8>; 3]) {
        self.stack.add_fill(&mut self.live, fill);
        let (w, h) = self.size();
        for (map, grey) in Map::ALL.into_iter().zip(greys) {
            if let Some(grey) = grey {
                let px = solid(Some(grey)).repeat(w as usize * h as usize);
                self.put_picture(map, self.stack.list[self.stack.active].uid, PixBuf::new(w, h, px));
            }
        }
        self.stack.add_mask(&mut self.live, None);
    }
    /// What the current layer, a fill layer, lays on `map`.
    pub fn fill_of(&self, map: Map) -> Option<u8> {
        let buf = self.maps.get(&(map, self.current()))?;
        (buf.px[3] > 0).then_some(buf.px[0])
    }
    /// Lays another grey on `map`, or none, all over the current layer. `end_stroke` makes it a step.
    pub fn refill_map(&mut self, map: Map, grey: Option<u8>) {
        let buf = self.open(map);
        buf.begin();
        for y in 0..buf.h {
            (0..buf.w).for_each(|x| buf.put(x, y, solid(grey)));
        }
    }
    /// Why the current layer cannot merge down: the maps would be left behind.
    pub fn merge_why_not(&self) -> Option<&'static str> {
        let under = self.stack.active.checked_sub(1).map(|k| self.stack.list[k].uid);
        let own = Some(self.stack.list[self.stack.active].uid);
        let has_maps = [own, under].into_iter().flatten().any(|uid| !self.maps_of(uid).is_empty());
        has_maps.then_some("layers with rough, metal or bumps cannot merge yet")
    }
    /// Its layers were changed: every picture made of them has to be made again.
    pub fn touch(&mut self) {
        self.live.dirty = Some(self.live.full());
        self.touched += 1;
    }
    /// Ends the stroke on every picture it was laid on, as one undo step.
    pub fn end_stroke(&mut self) {
        let uid = self.current();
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
        self.stack.fit_undo(&mut self.live, super::buf::CANVAS_UNDO_BUDGET);
        self.stack.forget_lost(&self.live);
        let stack = &self.stack;
        self.heirs.retain(|uid, _| stack.may_show(*uid));
        let heirs = &self.heirs;
        self.maps.retain(|(_, uid), _| stack.may_show(*uid) || heirs.values().any(|owner| owner == uid));
    }
    /// Drops the open stroke from every picture.
    pub fn cancel_stroke(&mut self) {
        self.live.cancel();
        self.maps.values_mut().for_each(PixBuf::cancel);
    }
    /// How many steps of it are done: undo takes one off.
    pub fn at(&self) -> u64 {
        self.stack.at()
    }
    /// The step that undo goes back to at most: what was before it is no longer kept.
    pub fn oldest(&self) -> u64 {
        self.stack.oldest()
    }
    pub fn undo(&mut self) -> bool {
        self.end_stroke();
        let done = self.stack.undo(&mut self.live);
        self.put_back();
        done
    }
    pub fn redo(&mut self) -> bool {
        self.end_stroke();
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
        let (w, h) = self.size();
        let mut add = |at: usize, r: Rect| {
            let was = &mut self.changed[at];
            *was = Some(was.map_or(r, |was| was.union(&r)));
        };
        if let Some(r) = self.live.dirty.take() {
            add(0, r);
            // A step on the layers themselves marks the whole colour, and what it does to them shows in every map; so
            // does a mask.
            if self.stack.editing_mask() || (r.w >= w && r.h >= h) {
                (1..=Map::ALL.len()).for_each(|at| add(at, r));
            }
        }
        for ((map, _), buf) in &mut self.maps {
            if let Some(r) = buf.dirty.take() {
                add(1 + *map as usize, r);
            }
        }
        self.changed[map.map_or(0, |m| 1 + m as usize)].take()
    }
    /// Mixes the shown layers' pictures of `map` into `out` in `area`, by the layers' own opacity, masks and blend
    /// modes. It stays see-through where no layer says anything.
    pub fn compose_map(&self, map: Map, out: &mut [u8], area: Rect) {
        // A picture left from before the canvas changed size says nothing any more.
        let own = |uid: u32| self.maps.get(&(map, self.owner(uid))).filter(|b| (b.w, b.h) == self.size());
        let maps: Vec<Option<&PixBuf>> = self.stack.list.iter().map(|l| own(l.uid)).collect();
        // The greys are amounts, not light: they mix as plain numbers.
        let from = Source { live: &self.live, fx: &[], maps: Some(&maps), space: BlendSpace::Gamma };
        self.stack.compose_from(&from, out, area);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/maps/tests.rs"]
mod tests;
