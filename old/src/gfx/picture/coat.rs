//! One stroke on a model. It is drawn over the view with any brush, as on a canvas, and from there laid on the pictures
//! of the surface under it: the colour and, with the same shape, how rough, metal and high it is.
use super::buf::{PixBuf, Rect};
use super::layers::Edit;
use super::maps::{Map, Painting};
use crate::gfx::brush::live::{erased, over};
use crate::gfx::gfx3d::cast::{Look, Sheet, Texel};
use crate::util::color::BlendSpace;
use glam::Vec2;
use std::{collections::HashMap, sync::Arc};

mod seen;
use seen::Seen;

/// How many texels `Inks::blend` works out at a time.
const PART: usize = 1 << 18;

/// What a stroke lays down.
#[derive(Clone, PartialEq, Default, Hash)]
pub struct Inks {
    /// The brush's own colours go on the colour.
    pub colour: bool,
    /// The grey for each map, in `Map::ALL`'s order; None leaves the map as it is.
    pub greys: [Option<u8>; 3],
    /// It takes away from all of these instead.
    pub erase: bool,
}

pub struct Coat {
    /// The stroke so far, over the view: always drawn as paint, also when it takes away (`Inks::erase`).
    pub over: PixBuf,
    /// The paint on each place of the texels that several places share: such a texel shows the strongest of them.
    places: HashMap<u32, Vec<(Place, [f32; 4])>>,
    /// What `over` began as, for a brush that works on the paint that is there: only what became of it is laid.
    began: Option<Seen>,
    /// The texels a stroke over the flat picture keeps to; None for all of them.
    within: Option<Arc<Vec<bool>>>,
}

/// The look and the triangle a texel is seen through.
type Place = (usize, u32);

/// Notes that `place` of a texel now has `paint`, and says what the texel shows.
fn strongest(places: &mut Vec<(Place, [f32; 4])>, place: Place, paint: [f32; 4], by: fn(&[f32; 4]) -> f32) -> [f32; 4] {
    places.retain(|(p, _)| *p != place);
    if by(&paint) > 0.0 {
        places.push((place, paint));
    }
    places.iter().map(|(_, p)| *p).max_by(|a, b| by(a).total_cmp(&by(b))).unwrap_or(paint)
}
fn strength(paint: &[f32; 4]) -> f32 {
    paint[3]
}
fn most(change: &[f32; 4]) -> f32 {
    change.iter().fold(0.0, |most, v| v.abs().max(most))
}

/// A colour times its strength, each 0 to 255: what can be added and mixed.
fn weighed(c: [u8; 4]) -> [f32; 4] {
    let a = f32::from(c[3]);
    [f32::from(c[0]) * a / 255.0, f32::from(c[1]) * a / 255.0, f32::from(c[2]) * a / 255.0, a]
}
fn unweighed(c: [f32; 4]) -> [u8; 4] {
    // Not limited before the colours are divided by it: they are too strong by as much.
    let a = c[3];
    let byte = |v: f32| if a > 0.0 { (v * 255.0 / a).clamp(0.0, 255.0).round() as u8 } else { 0 };
    [byte(c[0]), byte(c[1]), byte(c[2]), a.clamp(0.0, 255.0).round() as u8]
}
/// A texel after a `Coat::change`: of its weighed colour, or under alpha lock of the plain one.
fn changed(was: [u8; 4], change: [f32; 4], keeps_alpha: bool) -> [u8; 4] {
    if keeps_alpha {
        let [r, g, b] = [0, 1, 2].map(|k| (f32::from(was[k]) + change[k]).clamp(0.0, 255.0).round() as u8);
        return [r, g, b, was[3]];
    }
    let was = weighed(was);
    unweighed([0, 1, 2, 3].map(|k| was[k] + change[k]))
}
/// What of the view changes the texels under it: those between the pixels at the edge take a share of them.
fn reach(drawn: Rect) -> (Vec2, Vec2) {
    let lo = Vec2::new(drawn.x as f32, drawn.y as f32) - 1.0;
    (lo, lo + Vec2::new(drawn.w as f32, drawn.h as f32) + 2.0)
}
/// The four pixels around a place, with the share of each.
fn around(at: Vec2) -> [(i32, i32, f32); 4] {
    let at = at - 0.5;
    let (corner, part) = (at.floor(), at - at.floor());
    [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
        let share = (if dx == 1 { part.x } else { 1.0 - part.x }) * (if dy == 1 { part.y } else { 1.0 - part.y });
        (corner.x as i32 + dx, corner.y as i32 + dy, share)
    })
}

/// Writes only what changes: a pixel written as it was would still count as painted.
fn put(buf: &mut PixBuf, (x, y): (i32, i32), c: [u8; 4]) {
    if buf.get(x, y) != c {
        buf.put(x, y, c);
    }
}

/// A picture as large as the sheet, `paint`, as a view shows it: `places` is what `Look::places` found.
pub fn shown(size: (i32, i32), places: &[Vec2], paint: seen::Paint) -> Vec<u8> {
    seen::seen(size, places, paint).px
}
/// Makes a picture `px`, as part of a stroke.
fn renew(buf: &mut PixBuf, px: &[u8]) {
    buf.begin();
    let wide = buf.w as usize * 4;
    for (y, row) in px.chunks_exact(wide).enumerate() {
        if buf.px[y * wide..][..wide] == *row {
            continue;
        }
        for (x, c) in row.chunks_exact(4).enumerate() {
            put(buf, (x as i32, y as i32), [c[0], c[1], c[2], c[3]]);
        }
    }
}

impl Inks {
    /// Fills whole texels of the current layer, by their places, as part of the open stroke.
    pub fn fill(&self, texels: &[u32], [r, g, b]: [u8; 3], painting: &mut Painting) {
        let ink = [f32::from(r), f32::from(g), f32::from(b), 1.0];
        self.put_down(texels.iter().map(|i| (*i, ink)), painting);
    }
    /// Lays a colour of its own on each of `spots`, texels with a place each, as part of the open stroke.
    pub fn blend(&self, spots: &[(u32, Vec2)], colour: impl Fn(Vec2) -> [u8; 4] + Sync, painting: &mut Painting) {
        use rayon::prelude::*;
        let ink = |(i, at): &(u32, Vec2)| {
            let [r, g, b, a] = colour(*at).map(f32::from);
            (*i, [r, g, b, a / 255.0])
        };
        // In parts, as a large sheet has millions of texels.
        let mut paint = Vec::with_capacity(spots.len().min(PART));
        for part in spots.chunks(PART) {
            part.par_iter().map(ink).collect_into_vec(&mut paint);
            self.put_down(paint.iter().copied(), painting);
        }
    }
    /// Lays paint, a colour (0 to 255) and its strength for each place, on what the current layer was before the
    /// stroke. A layer that takes no paint stays as it is.
    fn put_down(&self, paint: impl Iterator<Item = (u32, [f32; 4])> + Clone, painting: &mut Painting) {
        if painting.stack.why_not(Edit::Paint).is_some() {
            return;
        }
        let is_empty = paint.clone().all(|(_, p)| p[3] <= 0.0);
        let w = painting.size().0;
        let mask = painting.stack.editing_mask();
        let layer = &painting.stack.list[painting.stack.active];
        let (space, keep) = (painting.stack.blend, layer.keep_alpha && !mask);
        let place = |i: u32| (i as i32 % w, i as i32 / w);
        if self.colour || mask {
            for (i, [r, g, b, a]) in paint.clone() {
                let (x, y) = place(i);
                let was = painting.live.before(x, y);
                let c = [r, g, b].map(|v| v.round() as u8);
                put(&mut painting.live, (x, y), if self.erase { erased(was, a) } else { over(was, c, a, keep, space) });
            }
        }
        if mask {
            return;
        }
        for (map, grey) in Map::ALL.into_iter().zip(self.greys) {
            let Some(grey) = grey else { continue };
            if !painting.is_open(map) && (is_empty || self.erase) {
                continue;
            }
            let buf = painting.open(map);
            for (i, [.., a]) in paint.clone() {
                let (x, y) = place(i);
                let was = buf.before(x, y);
                // The greys are amounts, not light: they mix as plain numbers.
                let grey = if self.erase { erased(was, a) } else { over(was, [grey; 3], a, false, BlendSpace::Gamma) };
                put(buf, (x, y), grey);
            }
        }
    }
}

impl Coat {
    /// Begins a stroke over a view of `size`.
    pub fn new(size: (i32, i32)) -> Coat {
        let mut over = PixBuf::new(size.0, size.1, vec![0; (size.0 * size.1 * 4) as usize]);
        over.dirty = None;
        over.begin();
        Coat { over, places: HashMap::new(), began: None, within: None }
    }
    /// Keeps a stroke over the flat picture to the texels of `within`, by their number.
    pub fn within(self, within: Option<Arc<Vec<bool>>>) -> Coat {
        Coat { within, ..self }
    }
    pub fn size(&self) -> (i32, i32) {
        (self.over.w, self.over.h)
    }
    /// Begins a stroke of a brush that works on the paint that is there, such as one that smudges, over one view of the
    /// sheet. `places` says which texel shows in each pixel of it (`Look::places`).
    pub fn on_paint(size: (i32, i32), places: &[Vec2], painting: &Painting) -> Coat {
        Coat::over(size, seen::seen(size, places, (&painting.live.px, painting.size())))
    }
    /// As `on_paint`, over the flat picture itself.
    pub fn on_flat(painting: &Painting) -> Coat {
        Coat::over(painting.size(), Seen { px: painting.live.px.to_vec(), shows: vec![] })
    }
    fn over(size: (i32, i32), began: Seen) -> Coat {
        let mut over = PixBuf::new(size.0, size.1, began.px.clone());
        over.dirty = None;
        over.begin();
        Coat { over, places: HashMap::new(), began: Some(began), within: None }
    }
    /// Lays what was drawn since the last call on the current layer of `painting`. Each of `looks` is a view of
    /// `sheet`: more than one paints with symmetry. Every texel is made again from what it was before the stroke, so
    /// going over it twice in one stroke is as on a canvas. A layer that takes no paint stays as it is
    /// (`Stack::why_not` says why), and so does a painting of another size than the sheet. Not for a coat that began
    /// `on_paint`: see `lay_sides`.
    pub fn lay(&mut self, looks: &[Look], sheet: &Sheet, painting: &mut Painting, inks: &Inks) {
        if painting.size() == sheet.size() {
            let paint = self.paint(looks, sheet);
            inks.put_down(paint.iter().copied(), painting);
        }
    }
    /// What was drawn since the last call, on the texels under it.
    fn paint(&mut self, looks: &[Look], sheet: &Sheet) -> Vec<(u32, [f32; 4])> {
        let Some(drawn) = self.over.dirty.take() else { return vec![] };
        let (lo, hi) = reach(drawn);
        let mut paint: Vec<(u32, [f32; 4])> = vec![];
        for (n, look) in looks.iter().enumerate() {
            for t in look.texels(sheet, lo, hi) {
                let mut p = self.under(&t);
                // With symmetry, a texel near the middle lies under both sides of the stroke.
                if (looks.len() > 1 || sheet.is_shared(t.i)) && (p[3] > 0.0 || self.places.contains_key(&t.i)) {
                    p = strongest(self.places.entry(t.i).or_default(), (n, t.tri), p, strength);
                }
                paint.push((t.i, p));
            }
        }
        paint
    }
    /// Makes the current layer of `painting` anew from this coat alone, as part of the open stroke. `over` is what `lay`
    /// takes; None for a coat of the flat picture. It does not ask whether the layer takes paint.
    pub fn lay_alone(&mut self, over: Option<(&[Look], &Sheet)>, painting: &mut Painting, inks: &Inks) {
        let size = painting.size();
        let paint = match over {
            Some((looks, sheet)) if sheet.size() == size => self.paint(looks, sheet),
            None if self.size() == size => self.flat_paint(),
            _ => return,
        };
        painting.stack.edit_mask(&mut painting.live, false);
        let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        let strong = |a: f32| byte(a * 255.0);
        let texels = size.0 as usize * size.1 as usize;
        let mut px = vec![0; texels * 4];
        if inks.colour {
            for (i, [r, g, b, a]) in &paint {
                px[*i as usize * 4..][..4].copy_from_slice(&[byte(*r), byte(*g), byte(*b), strong(*a)]);
            }
        }
        renew(&mut painting.live, &px);
        for (map, grey) in Map::ALL.into_iter().zip(inks.greys) {
            if grey.is_none() && !painting.is_open(map) {
                continue;
            }
            px.fill(0);
            if let Some(grey) = grey {
                for (i, [.., a]) in &paint {
                    px[*i as usize * 4..][..4].copy_from_slice(&[grey, grey, grey, strong(*a)]);
                }
            }
            renew(painting.open(map), &px);
        }
    }
    /// As `lay`, for a stroke drawn over the flat picture itself, pixel for pixel.
    pub fn lay_flat(&mut self, painting: &mut Painting, inks: &Inks) {
        let size = (self.over.w, self.over.h);
        let Some(drawn) = self.over.dirty.take().filter(|_| painting.size() == size) else { return };
        let area = drawn.clip(size.0, size.1);
        let within = self.within.clone();
        let takes = |x: i32, y: i32| within.as_ref().is_none_or(|w| w[(y * size.0 + x) as usize]);
        if self.began.is_some() {
            if painting.stack.why_not(Edit::Paint).is_none() {
                for y in area.y..area.y + area.h {
                    (area.x..area.x + area.w).filter(|x| takes(*x, y)).for_each(|x| put(&mut painting.live, (x, y), self.over.get(x, y)));
                }
            }
            return;
        }
        inks.put_down(self.flat_part(area).iter().copied(), painting);
    }
    fn flat_paint(&mut self) -> Vec<(u32, [f32; 4])> {
        let size = self.size();
        self.over.dirty.take().map_or_else(Vec::new, |drawn| self.flat_part(drawn.clip(size.0, size.1)))
    }
    fn flat_part(&self, area: Rect) -> Vec<(u32, [f32; 4])> {
        let takes = |i: usize| self.within.as_ref().is_none_or(|w| w[i]);
        let mut paint = Vec::with_capacity((area.w * area.h).max(0) as usize);
        for y in area.y..area.y + area.h {
            for x in area.x..area.x + area.w {
                let i = (y * self.over.w + x) as usize;
                if takes(i) {
                    let [r, g, b, a] = self.over.get(x, y).map(f32::from);
                    paint.push((i as u32, [r, g, b, a / 255.0]));
                }
            }
        }
        paint
    }
    /// As `lay`, for a brush that works on the paint that is there: `sides` has a coat for each view, as each shows other
    /// paint. Adds to each texel what became of the paint over it, so that a texture finer than the view keeps what the
    /// brush did not touch.
    pub fn lay_sides(sides: &mut [(&mut Coat, &Look)], sheet: &Sheet, painting: &mut Painting) {
        if painting.size() != sheet.size() || painting.stack.why_not(Edit::Paint).is_some() {
            return;
        }
        let is_one = sides.len() == 1;
        let Some((first, _)) = sides.first_mut() else { return };
        // Of a texel that several sides reach, the greatest change shows, whichever side was drawn last.
        let mut places = std::mem::take(&mut first.places);
        let (w, keeps) = (painting.size().0, painting.stack.keeps_alpha());
        for (n, (coat, look)) in sides.iter_mut().enumerate() {
            let Some(drawn) = coat.over.dirty.take() else { continue };
            let (lo, hi) = reach(drawn);
            for t in look.texels(sheet, lo, hi) {
                let mut change = coat.change(&t, keeps);
                if (!is_one || sheet.is_shared(t.i)) && (most(&change) > 0.0 || places.contains_key(&t.i)) {
                    change = strongest(places.entry(t.i).or_default(), (n, t.tri), change, most);
                }
                let (x, y) = (t.i as i32 % w, t.i as i32 / w);
                let was = painting.live.before(x, y);
                put(&mut painting.live, (x, y), if most(&change) > 0.0 { changed(was, change, keeps) } else { was });
            }
        }
        if let Some((first, _)) = sides.first_mut() {
            first.places = places;
        }
    }
    /// What became of the paint where a texel lies in the view: what `changed` adds.
    fn change(&self, t: &Texel, keeps_alpha: bool) -> [f32; 4] {
        let (mut sum, mut shares) = ([0.0; 4], 0.0);
        let Some(Seen { px, shows }) = &self.began else { return sum };
        for (x, y, share) in around(t.at) {
            if x < 0 || y < 0 || x >= self.over.w || y >= self.over.h {
                continue;
            }
            let k = y as usize * self.over.w as usize + x as usize;
            if !shows[k] {
                continue;
            }
            let (was, now) = ([0, 1, 2, 3].map(|n| px[k * 4 + n]), self.over.get(x, y));
            let (was, now) = if keeps_alpha { (was.map(f32::from), now.map(f32::from)) } else { (weighed(was), weighed(now)) };
            (0..4).for_each(|n| sum[n] += (now[n] - was[n]) * share);
            shares += share;
        }
        if shares > 0.0 { sum.map(|v| v / shares * t.takes) } else { sum }
    }
    /// The stroke's colour (0 to 255) and strength where a texel lies in the view, between the four pixels around it.
    fn under(&self, t: &Texel) -> [f32; 4] {
        let (mut sum, mut strength) = ([0.0; 3], 0.0);
        for (x, y, share) in around(t.at) {
            if x < 0 || y < 0 || x >= self.over.w || y >= self.over.h {
                continue;
            }
            let px = self.over.get(x, y);
            let a = px[3] as f32 / 255.0 * share;
            strength += a;
            for k in 0..3 {
                sum[k] += px[k] as f32 * a;
            }
        }
        if strength <= 0.0 {
            return [0.0; 4];
        }
        let c = sum.map(|v| v / strength);
        [c[0], c[1], c[2], strength * t.takes]
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/coat/tests.rs"]
mod tests;
