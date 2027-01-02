//! What is selected of a canvas: how much of each pixel, and the line round it.

use std::sync::{Arc, OnceLock};

use kiln_base::blur;
use kiln_base::nearest::nearest;
use kiln_layers::corners::Point;
use kiln_layers::{Area, Pixels};
use serde::{Deserialize, Serialize};

/// From this on, a pixel counts as selected where there is only yes or no: for the line round it, and to grow it.
const HALF: u8 = 128;

/// A piece of the line round a selection, from the corner of one pixel to that of another.
pub type Line = [Point; 2];

/// A selection. It can reach past the canvas after it was moved. There is always something in it.
#[derive(Clone, Debug)]
pub struct Selection {
    area: Area,
    /// How much of each pixel of the area is selected, row by row. None when that is all of it.
    cover: Option<Arc<Vec<u8>>>,
    /// The line round it, from the corner of the area, once someone asked for it.
    lines: Arc<OnceLock<Vec<Line>>>,
}

impl PartialEq for Selection {
    fn eq(&self, other: &Selection) -> bool {
        self.area == other.area && self.cover == other.cover
    }
}

/// How a new selection joins the one that is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Join {
    /// It takes its place.
    #[default]
    Replace,
    Add,
    /// The new one is cut out.
    Take,
    /// Only what is in both stays.
    Both,
}

impl Selection {
    fn new(area: Area, cover: Option<Vec<u8>>) -> Selection {
        let cover = cover.filter(|cover| cover.iter().any(|much| *much < u8::MAX));
        Selection { area, cover: cover.map(Arc::new), lines: Arc::default() }
    }

    pub fn rectangle(area: Area) -> Option<Selection> {
        (!area.is_empty()).then(|| Selection::new(area, None))
    }

    /// The ellipse that fills an area, in whole pixels.
    pub fn ellipse(area: Area) -> Option<Selection> {
        let half = [area.w, area.h].map(|side| side as f32 / 2.0);
        let is_in = |x: i32, y: i32| {
            let [across, down] = [(x, half[0]), (y, half[1])].map(|(at, half)| (at as f32 + 0.5 - half) / half);
            across * across + down * down <= 1.0
        };
        let row = |y| (0..area.w).map(move |x| if is_in(x, y) { u8::MAX } else { 0 });
        (!area.is_empty()).then(|| Selection::new(area, Some((0..area.h).flat_map(row).collect())))
    }

    /// From how much of each pixel of an area is selected, as far as it is on the canvas.
    pub fn from_cover(area: Area, cover: Vec<u8>, canvas: [u32; 2]) -> Option<Selection> {
        let on = area.meet(&Area::whole(canvas));
        if on == area {
            return Selection::trimmed(area, cover);
        }
        let row = |y: i32| {
            let first = ((y - area.y) * area.w + on.x - area.x) as usize;
            &cover[first..first + on.w as usize]
        };
        (!on.is_empty()).then(|| (on.y..on.end()[1]).flat_map(row).copied().collect()).and_then(|cover| Selection::trimmed(on, cover))
    }

    /// Cut down to the smallest area with everything in it that is selected at all.
    fn trimmed(area: Area, cover: Vec<u8>) -> Option<Selection> {
        let wide = area.w.max(1) as usize;
        let used = cover.chunks_exact(wide).enumerate().fold(Area::default(), |all, (y, row)| {
            let Some(first) = row.iter().position(|much| *much > 0) else { return all };
            let last = row.iter().rposition(|much| *much > 0).unwrap_or(first);
            all.join(&Area::new(first as i32, y as i32, (last - first) as i32 + 1, 1))
        });
        if used.is_empty() {
            return None;
        }
        let (at, rows) = (used.x as usize, used.y as usize..used.end()[1] as usize);
        let cut = match used.w == area.w && used.h == area.h {
            true => cover,
            false => rows.flat_map(|y| &cover[y * wide + at..y * wide + at + used.w as usize]).copied().collect(),
        };
        Some(Selection::new(Area { x: area.x + used.x, y: area.y + used.y, ..used }, Some(cut)))
    }

    /// As much of each pixel as it can be seen: what is drawn on a layer.
    pub fn of_pixels(pixels: &Pixels) -> Option<Selection> {
        let area = pixels.drawn();
        Selection::trimmed(area, pixels.read(area).iter().map(|pixel| pixel[3]).collect())
    }

    /// What is inside a loop through these points, as far as it is in `within`. With `smooth` it is known how much of each pixel
    /// on the edge that is. Without, a pixel is in it when its middle is.
    pub fn in_loop(points: &[Point], within: Area, smooth: bool) -> Option<Selection> {
        /// How many lines are measured through each row of pixels. Along a line it is exact.
        const LINES: i32 = 8;
        if points.len() < 3 {
            return None;
        }
        let end = |pick: fn(f32, f32) -> f32, n: usize| points.iter().map(|point| point[n]).reduce(pick).unwrap_or_default();
        let [left, top] = [0, 1].map(|n| end(f32::min, n).floor() as i32);
        let [right, bottom] = [0, 1].map(|n| end(f32::max, n).ceil() as i32);
        let area = Area::new(left, top, right.saturating_sub(left), bottom.saturating_sub(top)).meet(&within);
        if area.is_empty() {
            return None;
        }
        let ([left, top], [right, bottom]) = ([area.x, area.y], area.end());
        // A long loop has thousands of sides, and a small part of it meets a few.
        let sides: Vec<[Point; 2]> = (0..points.len())
            .map(|n| [points[n], points[(n + 1) % points.len()]])
            .filter(|[a, b]| a[1].min(b[1]) <= bottom as f32 && a[1].max(b[1]) >= top as f32)
            .collect();
        // Where a level line goes into the loop and out of it again.
        let crossings = |at: f32| {
            let crosses = |[a, b]: &[Point; 2]| ((a[1] > at) != (b[1] > at)).then(|| a[0] + (at - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            let mut found: Vec<f32> = sides.iter().filter_map(crosses).collect();
            found.sort_by(f32::total_cmp);
            found
        };
        let mut cover = vec![0; area.w as usize * area.h as usize];
        let mut inside = vec![0.0_f32; area.w as usize];
        for (row, y) in cover.chunks_exact_mut(area.w as usize).zip(top..) {
            if !smooth {
                for pair in crossings(y as f32 + 0.5).as_chunks::<2>().0 {
                    let [from, to] = pair.map(|at| ((at - 0.5).ceil() as i32).clamp(left, right));
                    row[(from - left) as usize..(to.max(from) - left) as usize].fill(u8::MAX);
                }
                continue;
            }
            inside.fill(0.0);
            for line in 0..LINES {
                for [from, to] in crossings(y as f32 + (line as f32 + 0.5) / LINES as f32).as_chunks::<2>().0 {
                    let (from, to) = (from.max(left as f32), to.min(right as f32));
                    for x in from.floor() as i32..to.ceil() as i32 {
                        inside[(x - left) as usize] += (to.min(x as f32 + 1.0) - from.max(x as f32)).max(0.0);
                    }
                }
            }
            row.iter_mut().zip(&inside).for_each(|(much, part)| *much = (part / LINES as f32 * 255.0).round() as u8);
        }
        cover.iter().any(|much| *much > 0).then(|| Selection::new(area, Some(cover)))
    }

    /// The smallest area with all of it.
    pub fn area(&self) -> Area {
        self.area
    }

    /// Whether it is a rectangle of whole pixels.
    pub fn is_rectangle(&self) -> bool {
        self.cover.is_none()
    }

    /// How much of a pixel is selected, up to 255.
    pub fn cover(&self, at: [i32; 2]) -> u8 {
        match &self.cover {
            _ if !self.area.contains(at) => 0,
            Some(cover) => cover[((at[1] - self.area.y) * self.area.w + at[0] - self.area.x) as usize],
            None => u8::MAX,
        }
    }

    /// How much of each pixel of an area is selected, row by row.
    pub fn covers(&self, area: Area) -> Vec<u8> {
        (area.y..area.end()[1]).flat_map(|y| (area.x..area.end()[0]).map(move |x| self.cover([x, y]))).collect()
    }

    /// The line round it, in pieces, from the corner of its area. Where it is soft, the line goes where half is selected.
    pub fn lines(&self) -> &[Line] {
        self.lines.get_or_init(|| lines_of(self, [self.area.w, self.area.h]))
    }

    /// The same one somewhere else.
    pub fn moved(&self, [x, y]: [i32; 2]) -> Selection {
        Selection { area: Area { x: self.area.x + x, y: self.area.y + y, ..self.area }, ..self.clone() }
    }

    /// The part that is on a canvas. None when nothing is.
    pub fn on(&self, canvas: [u32; 2]) -> Option<Selection> {
        let on = self.area.meet(&Area::whole(canvas));
        if on == self.area {
            return Some(self.clone());
        }
        match &self.cover {
            Some(cover) => Selection::from_cover(self.area, cover.to_vec(), canvas),
            None => Selection::rectangle(on),
        }
    }

    /// What is there after another one joined it. None when nothing is left.
    pub fn joined(&self, other: &Selection, how: Join) -> Option<Selection> {
        let area = match how {
            Join::Replace => return Some(other.clone()),
            Join::Add => self.area.join(&other.area),
            Join::Take => self.area,
            Join::Both => self.area.meet(&other.area),
        };
        if how == Join::Both && self.is_rectangle() && other.is_rectangle() {
            return Selection::rectangle(area);
        }
        let one = |at| {
            let (own, new) = (self.cover(at), other.cover(at));
            match how {
                Join::Take => (u32::from(own) * (255 - u32::from(new)) / 255) as u8,
                Join::Both => own.min(new),
                Join::Add | Join::Replace => own.max(new),
            }
        };
        Selection::trimmed(area, (area.y..area.end()[1]).flat_map(|y| (area.x..area.end()[0]).map(move |x| [x, y])).map(one).collect())
    }

    /// Everything else of the canvas. None when that is nothing.
    pub fn inverted(&self, canvas: [u32; 2]) -> Option<Selection> {
        let area = Area::whole(canvas);
        Selection::trimmed(area, self.covers(area).into_iter().map(|much| u8::MAX - much).collect())
    }

    /// With an edge that goes over softly, so many pixels to both sides. Past the canvas its edge goes on, so what is selected up
    /// to there stays so.
    pub fn softened(&self, by: u32, canvas: [u32; 2]) -> Option<Selection> {
        let on = self.area.meet(&Area::whole(canvas));
        if on.is_empty() {
            return None;
        }
        let by = by.max(1);
        let area = on.grown(blur::soft_reach(by) as i32);
        let [last_x, last_y] = canvas.map(|side| side as i32 - 1);
        let places = (area.y..area.end()[1]).flat_map(|y| (area.x..area.end()[0]).map(move |x| [x.clamp(0, last_x), y.clamp(0, last_y)]));
        let mut cover: Vec<f32> = places.map(|at| f32::from(self.cover(at))).collect();
        blur::soft(&mut cover, area.w as usize, area.h as usize, by);
        Selection::from_cover(area, cover.iter().map(|much| much.round().clamp(0.0, 255.0) as u8).collect(), canvas)
    }

    /// So many pixels larger, or smaller when that is below zero, with round corners. Made smaller, it stays up to the edge of the
    /// canvas where it was.
    pub fn grown(&self, by: i32, canvas: [u32; 2]) -> Option<Selection> {
        self.resized(by, canvas, true)
    }

    /// What is less than so many pixels from its edge, or from that of the canvas, on the inside.
    pub fn border(&self, wide: u32, canvas: [u32; 2]) -> Option<Selection> {
        match self.resized(-(wide.max(1) as i32), canvas, false) {
            Some(inside) => self.on(canvas)?.joined(&inside, Join::Take),
            None => self.on(canvas),
        }
    }

    /// By the distance to its edge. `goes_on` says whether what is past the canvas counts as selected when it is made smaller.
    fn resized(&self, by: i32, canvas: [u32; 2], goes_on: bool) -> Option<Selection> {
        let (grows, reach, whole) = (by > 0, f64::from(by.unsigned_abs()), Area::whole(canvas));
        let mut area = self.area.grown(if grows { by } else { 1 });
        if grows {
            // What is past the canvas counts only as far as it grows onto it.
            area = area.meet(&whole.grown(by));
        }
        if area.is_empty() {
            return None;
        }
        let at = |x: usize, y: usize| [area.x + x as i32, area.y + y as i32];
        let is_marked = |x: usize, y: usize| {
            let (is_in, is_on) = (self.cover(at(x, y)) >= HALF, whole.contains(at(x, y)));
            match (grows, goes_on) {
                (true, _) => is_in,
                (false, true) => !is_in && is_on,
                (false, false) => !is_in || !is_on,
            }
        };
        let cover = nearest(area.w as usize, area.h as usize, is_marked, |y, near, row: &mut [u8]| {
            for (x, much) in row.iter_mut().enumerate() {
                let (far, was) = (near[x].d.sqrt(), self.cover(at(x, y)));
                let part = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                *much = if grows { was.max(part(reach + 1.0 - far)) } else { was.min(part(far - reach)) };
            }
        });
        Selection::from_cover(area, cover, canvas)
    }

    /// About how much memory it takes.
    pub fn bytes(&self) -> usize {
        size_of::<Selection>() + self.cover.as_ref().map_or(0, |cover| cover.len())
    }
}

/// The lines between pixels that are selected and others, each as long as it goes straight on.
fn lines_of(selection: &Selection, [w, h]: [i32; 2]) -> Vec<Line> {
    if selection.is_rectangle() {
        let [w, h] = [w as f32, h as f32];
        return vec![[[0.0, 0.0], [w, 0.0]], [[w, 0.0], [w, h]], [[w, h], [0.0, h]], [[0.0, h], [0.0, 0.0]]];
    }
    let [left, top] = [selection.area.x, selection.area.y];
    let is_in = |x: i32, y: i32| selection.cover([left + x, top + y]) >= HALF;
    let mut lines = vec![];
    let mut trace = |rows: i32, length: i32, is_edge: &dyn Fn(i32, i32) -> bool, place: fn(f32, f32) -> Point| {
        for row in 0..=rows {
            let mut from = None;
            for at in 0..=length {
                match (at < length && is_edge(row, at), from) {
                    (true, None) => from = Some(at),
                    (false, Some(first)) => {
                        lines.push([place(first as f32, row as f32), place(at as f32, row as f32)]);
                        from = None;
                    }
                    _ => {}
                }
            }
        }
    };
    trace(h, w, &|y, x| is_in(x, y) != is_in(x, y - 1), |along, row| [along, row]);
    trace(w, h, &|x, y| is_in(x, y) != is_in(x - 1, y), |along, row| [row, along]);
    lines
}
