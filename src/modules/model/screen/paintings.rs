//! The paintings of the scene's sheets, and the pictures that the view, the map and the game make of them. The scene
//! only counts the steps of a painting (`Sheet::painted`), so undo takes strokes and everything else in one order.
use crate::{
    gfx::{
        gfx3d::render::Touched,
        picture::{
            buf::{PixBuf, Rect},
            bumps,
            layers::Stack,
            maps::{Map, Painting},
            packed::{self, Key, Picture, Pngs},
        },
    },
    modules::{
        LaterEntries, PictureTags, SharedTex,
        model::doc::{
            Doc, Id,
            sheets::{Normals, Sheet, Skin, Skins},
        },
        sheet_link::Lent,
    },
    project::entries::{Entries, Loaded},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// The renderer knows pictures by number: those of a sheet are its own number with one of these.
const SURFACE: u32 = 1 << 30;
const NORMAL: u32 = 1 << 31;
/// Of the one map that shows alone.
const ALONE: u32 = SURFACE | NORMAL;
/// Bumps where nobody painted any: the surface itself.
const LEVEL: u8 = 128;

/// Which of a sheet's maps the views show.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Shows {
    /// Together, as in the game.
    #[default]
    All,
    Colour,
    /// As plain greys.
    One(Map),
}
impl Shows {
    /// One for each.
    pub fn number(self) -> u64 {
        match self {
            Shows::All => 0,
            Shows::Colour => 1,
            Shows::One(map) => 2 + map as u64,
        }
    }
}

/// A finished picture as the renderer takes it, with where it changed last.
struct Shown {
    picture: SharedTex,
    touched: Touched,
}
impl Shown {
    fn new(id: u32, (w, h): (i32, i32), linear: bool) -> Shown {
        let (w, h) = (w as u32, h as u32);
        let tags = PictureTags { linear, ..Default::default() };
        let rgba = Arc::new(vec![u8::MAX; w as usize * h as usize * 4]);
        let rev = crate::modules::model::doc::stamp() as u32;
        Shown { picture: SharedTex { id, name: String::new(), w, h, rgba, rev, tags }, touched: Touched { since: rev, area: [0; 4] } }
    }
    fn write(&mut self, area: Rect, write: impl FnOnce(&mut [u8])) {
        // While a file is being made of it, that has the old one and this a copy.
        write(Arc::make_mut(&mut self.picture.rgba).as_mut_slice());
        let area = [area.x, area.y, area.w, area.h].map(|n| n as u32);
        self.touched = Touched { since: self.picture.rev, area };
        self.picture.rev = crate::modules::model::doc::stamp() as u32;
    }
}

/// What the scene says of a sheet that shows in its pictures.
#[derive(Clone, Copy, PartialEq)]
struct Base {
    colour: [u8; 3],
    roughness: f32,
    metal: f32,
    depth: f32,
    is_solid: bool,
    /// Which bumps the painted ones lie on.
    under: Option<u64>,
}
impl Base {
    fn of(doc: &Doc, sheet: &Sheet) -> Base {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let Sheet { roughness, metal, depth, .. } = *sheet;
        Base {
            colour: sheet.colour.map(byte),
            roughness,
            metal,
            depth,
            is_solid: doc.is_solid(sheet.id),
            under: sheet.under.as_ref().map(Normals::key),
        }
    }
}

struct Painted {
    painting: Painting,
    lent: Lent,
    /// As of the last pictures.
    base: Option<Base>,
    colour: Shown,
    surface: Option<Shown>,
    bumps: Option<Shown>,
    /// The map that shows alone, with the change of the picture it was read from: None for one without a picture.
    alone: Option<(Map, Option<u32>, Shown)>,
    /// The painted heights, all layers together.
    heights: Vec<u8>,
    /// Room for the greys of a map that are being mixed.
    grey: Vec<u8>,
}

/// `under` where a picture says nothing, by how much it does.
fn mix(under: f32, over: &[u8]) -> f32 {
    under + (f32::from(over[0]) - under) * f32::from(over[3]) / 255.0
}

impl Painted {
    fn new(id: Id, painting: Painting) -> Painted {
        let colour = Shown::new(id, painting.size(), false);
        Painted {
            painting,
            lent: Lent::default(),
            base: None,
            colour,
            surface: None,
            bumps: None,
            alone: None,
            heights: vec![],
            grey: vec![],
        }
    }
    fn from_skin(id: Id, skin: &Skin) -> Painted {
        let [w, h] = skin.size.map(|n| n as i32);
        let mut painting = Painting::new(Stack::default(), PixBuf::new(w, h, skin.colour.to_vec()));
        let uid = painting.stack.list[0].uid;
        for (map, part) in [(Map::Rough, 1), (Map::Metal, 2)] {
            if let Some(px) = &skin.surface {
                let grey = px.chunks_exact(4).flat_map(|p| [p[part], p[part], p[part], u8::MAX]).collect();
                painting.put_picture(map, uid, PixBuf::new(w, h, grey));
            }
        }
        painting.stack.track(true);
        Painted::new(id, painting)
    }
    /// Makes its pictures again where the painting or what the scene says of it changed.
    fn refresh(&mut self, base: Base, under: Option<&Normals>) {
        let id = self.colour.picture.id;
        let (w, h) = self.painting.size();
        let whole = Rect::new(0, 0, w, h);
        let is_new = self.base != Some(base);
        self.base = Some(base);
        let changed = |p: &mut Painting, map: Option<Map>, is_there: bool| {
            let area = p.changed(map).map(|r| r.clip(w, h)).filter(|r| !r.is_empty());
            if is_new || !is_there { Some(whole) } else { area }
        };
        if let Some(area) = changed(&mut self.painting, None, true) {
            let painting = &self.painting;
            self.colour.write(area, |px| {
                painting.stack.compose_into(&painting.live, px, area);
                if base.is_solid {
                    each(px, w, area, |_, p| {
                        for k in 0..3 {
                            p[k] = mix(f32::from(base.colour[k]), &[p[k], 0, 0, p[3]]).round() as u8;
                        }
                        p[3] = u8::MAX;
                    });
                }
            });
        }
        let has = |p: &Painting, maps: [Map; 2]| maps.iter().any(|m| p.has(*m));
        let grey = &mut self.grey;
        if has(&self.painting, [Map::Rough, Map::Metal]) {
            let shown = self.surface.get_or_insert_with(|| Shown::new(id | SURFACE, (w, h), true));
            // One that was just made is all white, which is as wrong as an old one.
            let is_there = shown.touched.area != [0; 4];
            let maps = [(Map::Rough, 1, base.roughness), (Map::Metal, 2, base.metal)];
            let areas = maps.map(|(map, ..)| changed(&mut self.painting, Some(map), is_there));
            // One change for both, as the renderer only follows the last one.
            if let Some(both) = areas.into_iter().flatten().reduce(|a, b| a.union(&b)) {
                grey.resize(w as usize * h as usize * 4, 0);
                let painting = &self.painting;
                shown.write(both, |px| {
                    for ((map, part, under), area) in maps.into_iter().zip(areas) {
                        let Some(area) = area else { continue };
                        painting.compose_map(map, grey, area);
                        each(px, w, area, |i, p| p[part] = mix(under * 255.0, &grey[i..i + 4]).round() as u8);
                    }
                });
            }
        } else {
            self.surface = None;
        }
        if self.painting.has(Map::Bumps) || under.is_some() {
            let shown = self.bumps.get_or_insert_with(|| Shown::new(id | NORMAL, (w, h), true));
            let is_there = shown.touched.area != [0; 4];
            self.heights.resize(w as usize * h as usize, LEVEL);
            if let Some(area) = changed(&mut self.painting, Some(Map::Bumps), is_there) {
                grey.resize(w as usize * h as usize * 4, 0);
                self.painting.compose_map(Map::Bumps, grey, area);
                for y in area.y..area.y + area.h {
                    for x in area.x..area.x + area.w {
                        let i = y as usize * w as usize + x as usize;
                        self.heights[i] = mix(f32::from(LEVEL), &grey[i * 4..i * 4 + 4]).round() as u8;
                    }
                }
                let around = Rect::new(area.x - 1, area.y - 1, area.w + 2, area.h + 2).clip(w, h);
                let heights = &self.heights;
                let height = |x: i32, y: i32| {
                    let i = y.clamp(0, h - 1) as usize * w as usize + x.clamp(0, w - 1) as usize;
                    f32::from(heights[i]) / 255.0
                };
                let under = under.map(|n| n.px().as_slice()).filter(|px| px.len() == w as usize * h as usize * 4);
                shown.write(around, |px| bumps::normals(height, base.depth, under, px, w, around));
            }
        } else {
            self.bumps = None;
        }
    }
    /// Makes the picture of the map that shows alone, after `refresh`.
    fn refresh_alone(&mut self, shows: Shows, is_new: bool) {
        let (Shows::One(map), Some(base)) = (shows, self.base) else {
            self.alone = None;
            return;
        };
        let (from, part, plain) = match map {
            Map::Rough => (self.surface.as_ref(), 1, base.roughness),
            Map::Metal => (self.surface.as_ref(), 2, base.metal),
            Map::Bumps => (self.bumps.as_ref(), 0, f32::from(LEVEL) / 255.0),
        };
        let (w, h) = self.painting.size();
        let whole = Rect::new(0, 0, w, h);
        let rev = from.map(|s| s.picture.rev);
        let was = self.alone.as_ref().filter(|(m, ..)| *m == map).map(|(_, rev, _)| *rev);
        let area = match (was, from) {
            (Some(was), None) if was.is_none() && !is_new => return,
            (Some(was), Some(_)) if was == rev => return,
            (Some(was), Some(s)) if was == Some(s.touched.since) => {
                let [x, y, w, h] = s.touched.area.map(|n| n as i32);
                Rect::new(x, y, w, h)
            }
            _ => whole,
        };
        let id = self.colour.picture.id | ALONE;
        let mut shown = self.alone.take().map_or_else(|| Shown::new(id, (w, h), false), |(.., shown)| shown);
        let heights = &self.heights;
        shown.write(area, |px| {
            each(px, w, area, |i, p| {
                let grey = match from {
                    None => (plain.clamp(0.0, 1.0) * 255.0).round() as u8,
                    Some(_) if map == Map::Bumps => heights[i / 4],
                    Some(s) => s.picture.rgba[i + part],
                };
                p.copy_from_slice(&[grey, grey, grey, u8::MAX]);
            });
        });
        self.alone = Some((map, rev, shown));
    }
    fn skin(&self) -> Skin {
        let (w, h) = self.painting.size();
        let px = |shown: &Shown| shown.picture.rgba.clone();
        Skin {
            size: [w as u32, h as u32],
            colour: px(&self.colour),
            surface: self.surface.as_ref().map(px),
            roughness: self.base.map_or(1.0, |b| b.roughness),
            metal: self.base.map_or(0.0, |b| b.metal),
            normal: self.bumps.as_ref().map(px),
        }
    }
}
/// Every pixel of `area` in a picture `w` wide, with where it begins.
fn each(px: &mut [u8], w: i32, area: Rect, mut f: impl FnMut(usize, &mut [u8])) {
    for y in area.y..area.y + area.h {
        for x in area.x..area.x + area.w {
            let i = (y as usize * w as usize + x as usize) * 4;
            f(i, &mut px[i..i + 4]);
        }
    }
}

#[derive(Default)]
pub struct Paintings {
    painted: HashMap<Id, Painted>,
    /// The files of pictures made for the last save.
    files: Pngs,
    /// Which maps the views show. `follow` makes what it takes.
    pub shows: Shows,
}

const NORMAL_FILE: &str = "normal.png";
/// No buffer has a length of 0, so this name is no other picture's.
fn normals_key(n: &Normals) -> Key {
    (usize::MAX, 0, n.key())
}
fn folder(id: Id) -> String {
    format!("sheet/{id}/")
}

impl Paintings {
    pub fn get(&self, sheet: Id) -> Option<&Painting> {
        self.painted.get(&sheet).map(|p| &p.painting)
    }
    pub fn get_mut(&mut self, sheet: Id) -> Option<&mut Painting> {
        self.painted.get_mut(&sheet).map(|p| &mut p.painting)
    }
    /// A sheet's painting, with what ties it to the canvas in Paint.
    pub fn lent(&mut self, sheet: Id) -> Option<(&mut Painting, &mut Lent)> {
        self.painted.get_mut(&sheet).map(|p| (&mut p.painting, &mut p.lent))
    }
    /// Takes the finished pictures of an imported file as paintings of its sheets.
    pub fn add(&mut self, sheet: Id, skin: &Skin) {
        self.painted.insert(sheet, Painted::from_skin(sheet, skin));
    }
    /// Begins an empty painting for a new sheet. One of an undone sheet that had this number before is forgotten.
    pub fn begin(&mut self, sheet: &Sheet) {
        let [w, h] = sheet.size.map(|n| n as i32);
        let mut stack = Stack::default();
        stack.track(true);
        let live = PixBuf::new(w, h, vec![0; w as usize * h as usize * 4]);
        self.painted.insert(sheet.id, Painted::new(sheet.id, Painting::new(stack, live)));
    }
    /// Brings every painting to the step that the scene has it at, and makes the pictures that changed. Call it before
    /// the scene is drawn. One whose sheet is gone stays, as undo can bring that back.
    pub fn follow(&mut self, doc: &Doc) {
        for sheet in doc.sheets() {
            if !self.painted.contains_key(&sheet.id) {
                self.begin(sheet);
            }
            let Some(p) = self.painted.get_mut(&sheet.id) else { continue };
            while p.painting.at() > sheet.painted && p.painting.undo() {}
            while p.painting.at() < sheet.painted && p.painting.redo() {}
            let base = Base::of(doc, sheet);
            let is_new = p.base != Some(base);
            p.refresh(base, sheet.under.as_ref());
            p.refresh_alone(self.shows, is_new);
        }
    }
    /// Whether a step between two scenes only takes back or makes again strokes that the paintings no longer keep.
    pub fn is_lost(&self, from: &Doc, to: &Doc) -> bool {
        let (mut same, mut any) = (to.clone(), false);
        for now in from.sheets() {
            let Some(oldest) = self.get(now.id).map(Painting::oldest) else { continue };
            let Some(s) = same.sheet_mut(now.id) else { continue };
            if s.painted != now.painted && s.painted.max(now.painted) <= oldest {
                (s.painted, any) = (now.painted, true);
            }
        }
        any && same == *from
    }
    fn shown(&self, picture: u32) -> Option<&Shown> {
        let p = self.painted.get(&(picture & !(SURFACE | NORMAL)))?;
        match picture & (SURFACE | NORMAL) {
            ALONE => p.alone.as_ref().map(|(.., shown)| shown),
            SURFACE => p.surface.as_ref(),
            NORMAL => p.bumps.as_ref(),
            _ => Some(&p.colour),
        }
    }
    pub fn picture(&self, picture: u32) -> Option<&SharedTex> {
        self.shown(picture).map(|s| &s.picture)
    }
    pub fn touched(&self, picture: u32) -> Option<Touched> {
        self.shown(picture).map(|s| s.touched)
    }
    /// The numbers of a sheet's pictures: the colour, the surface and the normal map, where it has them.
    pub fn pictures_of(&self, sheet: Id) -> [Option<u32>; 3] {
        [sheet, sheet | SURFACE, sheet | NORMAL].map(|id| self.picture(id).map(|p| p.id))
    }
    /// The number of the picture that shows it flat: its colour, or the map that shows alone.
    pub fn flat_of(&self, sheet: Id) -> u32 {
        if let Shows::One(_) = self.shows { sheet | ALONE } else { sheet }
    }
    /// What its roughness and metal picture is multiplied by, or how rough and metal it is without one.
    pub fn numbers_of(&self, sheet: Id) -> Option<(f32, f32)> {
        let p = self.painted.get(&sheet)?;
        Some(if p.surface.is_some() { (1.0, 1.0) } else { p.base.map_or((1.0, 0.0), |b| (b.roughness, b.metal)) })
    }
    /// The finished pictures of every sheet, for a file. They cost nothing to keep.
    pub fn skins(&self, doc: &Doc) -> Skins {
        doc.sheets().iter().filter_map(|s| Some((s.id, self.painted.get(&s.id)?.skin()))).collect()
    }

    /// The files of every sheet. The pictures that are not packed yet are only copied here, as the rest is slow.
    pub fn save(&self, doc: &Doc) -> LaterEntries {
        let mut used = HashSet::new();
        let mut sheets = vec![];
        for sheet in doc.sheets() {
            let Some(p) = self.painted.get(&sheet.id) else { continue };
            let [w, h] = sheet.size;
            let mut picture = |key: Key, px: &dyn Fn() -> Arc<Vec<u8>>| {
                used.insert(key);
                let made = packed::lock(&self.files).get(&key).cloned();
                made.map_or_else(|| Picture::Pixels { key, w, h, px: px() }, Picture::Packed)
            };
            let flat = picture(p.painting.flat_key(), &|| Arc::new(p.painting.flat()));
            let normal = sheet.under.as_ref().map(|n| picture(normals_key(n), &|| n.px().clone()));
            let layers = p.painting.save(flat, &mut |b| Ok(picture(packed::key(b), &|| Arc::new(crate::util::bytes::copied(&b.px)))));
            match layers {
                Ok(mut files) => {
                    files.extend(normal.map(|n| (NORMAL_FILE.to_string(), n)));
                    sheets.push((folder(sheet.id), sheet.name.clone(), files));
                }
                Err(why) => crate::project::entries::failed(&sheet.name, &why),
            }
        }
        packed::lock(&self.files).retain(|key, _| used.contains(key));
        let made = self.files.clone();
        Box::new(move || {
            let mut out = Entries::new();
            for (folder, sheet, files) in sheets {
                for (name, picture) in files {
                    match picture.pack(&made) {
                        Ok(file) => _ = out.bytes(&format!("{folder}{name}"), file.to_vec()),
                        Err(why) => crate::project::entries::failed(&sheet, &why),
                    }
                }
            }
            out.into_vec()
        })
    }
    /// Reads the paintings, and gives the sheets of the scene the bumps under them.
    pub fn load(doc: &mut Doc, from: &Loaded) -> Paintings {
        let mut out = Paintings::default();
        for sheet in doc.sheets_mut() {
            let folder = folder(sheet.id);
            let name = |file: &str| format!("{folder}{file}");
            let read = Painting::load(|file| from.bytes(&name(file)));
            let Some(painting) = read.filter(|p| p.size() == (sheet.size[0] as i32, sheet.size[1] as i32)) else {
                // It comes back empty.
                crate::project::note_damage(name(""));
                continue;
            };
            let normal = Some(name(NORMAL_FILE)).filter(|n| from.has(n)).and_then(|n| from.picture(&n));
            let normal = normal.filter(|(w, h, _)| (*w as i32, *h as i32) == painting.size());
            sheet.under = normal.map(|(.., px)| Normals::new(Arc::new(px)));
            out.painted.insert(sheet.id, Painted::new(sheet.id, painting));
        }
        out
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/paintings/tests.rs"]
mod tests;
