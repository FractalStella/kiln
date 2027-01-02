//! Which pixels look like the one that was clicked: those that touch it, or all of them.

use kiln_layers::{Area, Pixel, Pixels};

use crate::selection::Selection;

/// The widest gap that can be closed, and how far a region can be grown, in pixels.
pub const MOST_REACH: u32 = 12;

/// Some pixels of an area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    area: Area,
    /// Row by row.
    on: Vec<bool>,
}

impl Region {
    /// The pixels of an area for which `is_on`.
    fn new(area: Area, is_on: impl Fn([i32; 2]) -> bool) -> Region {
        let on = (area.y..area.end()[1]).flat_map(|y| (area.x..area.end()[0]).map(move |x| [x, y])).map(is_on).collect();
        Region { area, on }
    }

    pub fn area(&self) -> Area {
        self.area
    }

    pub fn has(&self, at: [i32; 2]) -> bool {
        self.area.contains(at) && self.on[self.place(at)]
    }

    fn place(&self, [x, y]: [i32; 2]) -> usize {
        (y - self.area.y) as usize * self.area.w as usize + (x - self.area.x) as usize
    }

    fn wide(&self) -> usize {
        self.area.w.max(1) as usize
    }

    /// The smallest area with all of its pixels.
    fn used(&self) -> Area {
        let rows = self.on.chunks_exact(self.wide()).zip(self.area.y..);
        rows.fold(Area::default(), |all, (row, y)| {
            let Some(first) = row.iter().position(|on| *on) else { return all };
            let last = row.iter().rposition(|on| *on).unwrap_or(first);
            all.join(&Area::new(self.area.x + first as i32, y, (last - first) as i32 + 1, 1))
        })
    }

    /// Only the pixels that touch the one at `from`, side by side, and the others between.
    fn touching(&self, from: [i32; 2]) -> Region {
        let mut found = Region { area: self.area, on: vec![false; self.on.len()] };
        let (wide, [left, top], [right, bottom]) = (self.wide(), [self.area.x, self.area.y], self.area.end());
        // Parts of rows that are still to be looked at: one for each pixel would take more memory than the canvas.
        let mut waiting = vec![(from[0], from[0], from[1])];
        while let Some((first, last, y)) = waiting.pop() {
            let row = (y - top) as usize * wide;
            let is_new = |found: &Region, x: i32| {
                let place = row + (x - left) as usize;
                self.on[place] && !found.on[place]
            };
            let mut x = first;
            while x <= last {
                if !is_new(&found, x) {
                    x += 1;
                    continue;
                }
                let (mut from, mut to) = (x, x);
                while from > left && is_new(&found, from - 1) {
                    from -= 1;
                }
                while to + 1 < right && is_new(&found, to + 1) {
                    to += 1;
                }
                found.on[row + (from - left) as usize..=row + (to - left) as usize].fill(true);
                waiting.extend([y - 1, y + 1].into_iter().filter(|y| (top..bottom).contains(y)).map(|y| (from, to, y)));
                x = to + 2;
            }
        }
        found
    }

    /// With every pixel that is not farther than `reach` across and down from one of it, as far as the area goes.
    fn spread(&self, reach: u32) -> Region {
        let (wide, high) = (self.wide(), self.area.h.max(0) as usize);
        let mut out = self.clone();
        // How far the last one is, going one way and then the other.
        let line = |places: &mut dyn DoubleEndedIterator<Item = usize>, from: &[bool], to: &mut [bool]| {
            let places: Vec<usize> = places.collect();
            let mut go = |places: &mut dyn Iterator<Item = &usize>| {
                let mut far = u32::MAX;
                for place in places {
                    far = if from[*place] { 0 } else { far.saturating_add(1) };
                    to[*place] |= far <= reach;
                }
            };
            go(&mut places.iter());
            go(&mut places.iter().rev());
        };
        (0..high).for_each(|y| line(&mut (y * wide..(y + 1) * wide), &self.on, &mut out.on));
        let across = out.on.clone();
        (0..wide).for_each(|x| line(&mut (0..high).map(|y| y * wide + x), &across, &mut out.on));
        out
    }

    /// The pixel of it that is nearest to a place, not farther than `reach` across and down.
    fn nearest(&self, [x, y]: [i32; 2], reach: i32) -> Option<[i32; 2]> {
        let around = Area::new(x - reach, y - reach, 2 * reach + 1, 2 * reach + 1).meet(&self.area);
        let places = (around.y..around.end()[1]).flat_map(|y| (around.x..around.end()[0]).map(move |x| [x, y]));
        places.filter(|at| self.has(*at)).min_by_key(|at| (at[0] - x).pow(2) + (at[1] - y).pow(2))
    }

    /// As a selection.
    pub fn selection(&self, canvas: [u32; 2]) -> Option<Selection> {
        Selection::from_cover(self.area, self.on.iter().map(|on| if *on { u8::MAX } else { 0 }).collect(), canvas)
    }
}

/// Which pixels are like the one at a place, in an area. `tolerance` is from 0 to 1: how different they may be.
fn like(picture: &Pixels, at: [i32; 2], tolerance: f32, within: Area) -> Option<Region> {
    let area = within.meet(&picture.area());
    if !picture.area().contains(at) || area.is_empty() {
        return None;
    }
    // By how much each colour can be seen, so that clear pixels are all alike.
    let seen = |pixel: Pixel| {
        let [r, g, b, a] = pixel.map(i32::from);
        [(r * a + 127) / 255, (g * a + 127) / 255, (b * a + 127) / 255, a]
    };
    let (wanted, most) = (seen(picture.get(at)), (tolerance * 255.0 * 4.0) as i32);
    let is_like = |pixel: Pixel| seen(pixel).iter().zip(wanted).map(|(a, b)| (a - b).abs()).sum::<i32>() <= most;
    let mut region = Region { area, on: vec![false; area.w as usize * area.h as usize] };
    let empty = is_like(picture.empty());
    for part in picture.parts(area) {
        let square = picture.square(part.square);
        for (at, row) in part.rows() {
            let first = region.place(at);
            let to = &mut region.on[first..first + row.len()];
            match square {
                Some(square) => to.iter_mut().zip(&square[row]).for_each(|(on, pixel)| *on = is_like(*pixel)),
                None => to.fill(empty),
            }
        }
    }
    Some(region)
}

/// Every pixel that is like the one at a place, wherever it is.
pub fn alike(picture: &Pixels, at: [i32; 2], tolerance: f32) -> Option<Region> {
    like(picture, at, tolerance, picture.area())
}

/// How far a region goes that is found by a click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// From 0 to 1: how different the colours may be.
    pub tolerance: f32,
    /// It does not leak through gaps in the lines that are not wider than this on each side, in pixels.
    pub gap: u32,
    /// It goes on for so many pixels past its edge, so that it lies under the lines.
    pub grow: u32,
}

/// The pixels that are like the one at a place and touch it, in an area.
pub fn touching(picture: &Pixels, at: [i32; 2], reach: Reach, within: Area) -> Option<Region> {
    let all = like(picture, at, reach.tolerance, within).filter(|all| all.has(at))?.touching(at);
    let (gap, grow) = (reach.gap.min(MOST_REACH), reach.grow.min(MOST_REACH));
    if gap == 0 && grow == 0 {
        return Some(all);
    }
    // Nothing farther away can change.
    let around = all.used().grown(gap.max(grow) as i32).meet(&picture.area());
    let mut region = Region::new(around, |at| all.has(at));
    if gap > 0 {
        // Without its edge, it falls apart where it is narrow. The part that was clicked gets its edge back.
        let walls = Region { on: region.on.iter().map(|on| !on).collect(), ..region }.spread(gap);
        let core = Region { area: around, on: region.on.iter().zip(&walls.on).map(|(on, wall)| *on && !wall).collect() };
        // A click beside a line is on its edge.
        if let Some(from) = core.nearest(at, 2 * gap as i32 + 1) {
            let back = core.touching(from).spread(gap);
            region.on.iter_mut().zip(back.on).for_each(|(on, back)| *on &= back);
        }
    }
    if grow > 0 {
        let wide = region.spread(grow);
        region = Region::new(around, |at| wide.has(at) && within.contains(at));
    }
    Some(region)
}
