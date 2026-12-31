//! One stroke on a model. It is drawn over the view with any brush, as on a canvas, and from there laid on the pictures
//! of the surface under it: the colour and, with the same shape, how rough, metal and high it is.
use super::buf::{PixBuf, Rect};
use super::layers::Edit;
use super::maps::{Map, Painting};
use crate::gfx::brush::live::{erased, over};
use crate::gfx::gfx3d::cast::{Look, Sheet, Texel};
use crate::util::color::BlendSpace;
use glam::Vec2;
use std::collections::HashMap;

/// What a stroke lays down.
#[derive(Clone, Default)]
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
    began: Option<Vec<u8>>,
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
    let a = c[3].clamp(0.0, 255.0);
    let byte = |v: f32| if a > 0.0 { (v * 255.0 / a).clamp(0.0, 255.0).round() as u8 } else { 0 };
    [byte(c[0]), byte(c[1]), byte(c[2]), a.round() as u8]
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

impl Inks {
    /// Fills whole texels of the current layer, by their places, as part of the open stroke.
    pub fn fill(&self, texels: &[u32], [r, g, b]: [u8; 3], painting: &mut Painting) {
        let ink = [f32::from(r), f32::from(g), f32::from(b), 1.0];
        self.put_down(texels.iter().map(|i| (*i, ink)), painting);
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
        Coat { over, places: HashMap::new(), began: None }
    }
    /// Begins a stroke of a brush that works on the paint that is there, such as one that smudges. `places` says which
    /// texel shows in each pixel of the view (`Look::places`).
    pub fn on_paint(size: (i32, i32), places: &[Vec2], painting: &Painting) -> Coat {
        use rayon::prelude::*;
        let (w, h) = painting.size();
        let seen = |at: &Vec2| {
            if !at.is_finite() {
                return [0; 4];
            }
            let mut sum = [0.0; 4];
            for (x, y, share) in around(*at) {
                let c = weighed(painting.live.get(x.rem_euclid(w), y.rem_euclid(h)));
                (0..4).for_each(|k| sum[k] += c[k] * share);
            }
            unweighed(sum)
        };
        let px: Vec<u8> = places.par_iter().flat_map_iter(seen).collect();
        Coat::over(size, px)
    }
    /// As `on_paint`, over the flat picture itself.
    pub fn on_flat(painting: &Painting) -> Coat {
        Coat::over(painting.size(), painting.live.px.to_vec())
    }
    fn over(size: (i32, i32), px: Vec<u8>) -> Coat {
        let mut over = PixBuf::new(size.0, size.1, px.clone());
        over.dirty = None;
        over.begin();
        Coat { over, places: HashMap::new(), began: Some(px) }
    }
    /// Lays what was drawn since the last call on the current layer of `painting`. Each of `looks` is a view of
    /// `sheet`: more than one paints with symmetry. Every texel is made again from what it was before the stroke, so
    /// going over it twice in one stroke is as on a canvas. A layer that takes no paint stays as it is
    /// (`Stack::why_not` says why), and so does a painting of another size than the sheet.
    pub fn lay(&mut self, looks: &[Look], sheet: &Sheet, painting: &mut Painting, inks: &Inks) {
        let Some(drawn) = self.over.dirty.take().filter(|_| painting.size() == sheet.size()) else { return };
        if self.began.is_some() {
            return self.lay_changes(looks, sheet, painting, drawn);
        }
        // Texels between the pixels at its edge take a share of them.
        let lo = Vec2::new(drawn.x as f32, drawn.y as f32) - 1.0;
        let hi = Vec2::new((drawn.x + drawn.w) as f32, (drawn.y + drawn.h) as f32) + 1.0;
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
        inks.put_down(paint.iter().copied(), painting);
    }
    /// As `lay`, for a stroke drawn over the flat picture itself, pixel for pixel.
    pub fn lay_flat(&mut self, painting: &mut Painting, inks: &Inks) {
        let size = (self.over.w, self.over.h);
        let Some(drawn) = self.over.dirty.take().filter(|_| painting.size() == size) else { return };
        let area = drawn.clip(size.0, size.1);
        if self.began.is_some() {
            if painting.stack.why_not(Edit::Paint).is_none() {
                for y in area.y..area.y + area.h {
                    (area.x..area.x + area.w).for_each(|x| put(&mut painting.live, (x, y), self.over.get(x, y)));
                }
            }
            return;
        }
        let mut paint = Vec::with_capacity((area.w * area.h).max(0) as usize);
        for y in area.y..area.y + area.h {
            for x in area.x..area.x + area.w {
                let [r, g, b, a] = self.over.get(x, y).map(f32::from);
                paint.push(((y * size.0 + x) as u32, [r, g, b, a / 255.0]));
            }
        }
        inks.put_down(paint.iter().copied(), painting);
    }
    /// Adds to each texel what became of the paint over it, so that a texture finer than the view keeps what the brush
    /// did not touch.
    fn lay_changes(&mut self, looks: &[Look], sheet: &Sheet, painting: &mut Painting, drawn: Rect) {
        let lo = Vec2::new(drawn.x as f32, drawn.y as f32) - 1.0;
        let hi = Vec2::new((drawn.x + drawn.w) as f32, (drawn.y + drawn.h) as f32) + 1.0;
        let w = painting.size().0;
        for (n, look) in looks.iter().enumerate() {
            for t in look.texels(sheet, lo, hi) {
                let mut change = self.change(&t);
                let was_met = self.places.contains_key(&t.i);
                if most(&change) <= 0.0 && !was_met {
                    continue;
                }
                change = strongest(self.places.entry(t.i).or_default(), (n, t.tri), change, most);
                let (x, y) = (t.i as i32 % w, t.i as i32 / w);
                let was = painting.live.before(x, y);
                let now = if most(&change) > 0.0 {
                    let was = weighed(was);
                    unweighed([0, 1, 2, 3].map(|k| was[k] + change[k]))
                } else {
                    was
                };
                put(&mut painting.live, (x, y), now);
            }
        }
    }
    /// What became of the paint where a texel lies in the view.
    fn change(&self, t: &Texel) -> [f32; 4] {
        let mut sum = [0.0; 4];
        let Some(began) = &self.began else { return sum };
        for (x, y, share) in around(t.at) {
            if x < 0 || y < 0 || x >= self.over.w || y >= self.over.h {
                continue;
            }
            let i = (y as usize * self.over.w as usize + x as usize) * 4;
            let was = weighed([began[i], began[i + 1], began[i + 2], began[i + 3]]);
            let now = weighed(self.over.get(x, y));
            (0..4).for_each(|k| sum[k] += (now[k] - was[k]) * share * t.takes);
        }
        sum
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
