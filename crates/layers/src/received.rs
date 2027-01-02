//! A picture that came from elsewhere, laid on the canvas: moved, scaled, turned, or pulled by its corners. Only where it lies
//! belongs to the drawing. The picture itself comes again from where it was made.

use std::collections::BTreeSet;

use kiln_nodes::id::Id;
use rayon::prelude::*;

use crate::area::Area;
use crate::correction::Correction;
use crate::few::FewColours;
use crate::layer::{Brought, Kind, Layer};
use crate::layers::{Layers, Place};
use crate::pixels::{Pixel, Pixels};
use crate::removed::Removed;

/// A point on the canvas, across and down.
type Point = [f32; 2];

/// Where a picture lies on a canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    /// The size of the picture that `corners` was set for: one of another size lies at the same scale. Nothing by nothing as
    /// long as no picture came: then all corners are the point that it will lie round.
    pub size: [u32; 2],
    /// Where its corners are: top left, top right, bottom right, bottom left.
    pub corners: [Point; 4],
    /// Scaled and turned smoothly. Off, its pixels stay hard, for pixel art.
    pub smooth: bool,
}

/// The picture of a layer that comes from elsewhere.
#[derive(Clone, Debug)]
pub struct Received {
    lies: Lies,
    /// As it came.
    source: Option<Pixels>,
    /// Laid on the canvas, in the colours of the canvas.
    pixels: Pixels,
}

/// What a wire brings to a layer.
#[derive(Clone, Debug)]
pub enum Came {
    /// It brings nothing any more.
    Nothing,
    Picture(Pixels),
    Correction(Correction),
}

/// What came is no part of the drawing: it is not in its file, and another picture is no step to undo.
impl PartialEq for Received {
    fn eq(&self, other: &Received) -> bool {
        self.lies == other.lies
    }
}

impl From<Option<Pixels>> for Came {
    fn from(picture: Option<Pixels>) -> Came {
        picture.map_or(Came::Nothing, Came::Picture)
    }
}

impl Lies {
    /// In the middle of a canvas, for a picture that is still to come.
    pub fn waiting([w, h]: [u32; 2]) -> Lies {
        Lies { size: [0, 0], corners: [[w as f32 / 2.0, h as f32 / 2.0]; 4], smooth: true }
    }

    /// In the upper left corner, as large as it is.
    pub fn plain(size: [u32; 2]) -> Lies {
        Lies { size, corners: rectangle([0.0, 0.0], size.map(|side| side as f32)), smooth: true }
    }

    /// Whether no picture came yet.
    pub fn is_waiting(&self) -> bool {
        self.size.contains(&0)
    }

    /// As large as the picture is, round the point where it was waited for.
    fn settled(self, size: [u32; 2]) -> Lies {
        let [x, y] = self.corners[0];
        let [w, h] = size.map(|side| side as f32);
        let (left, top) = ((x - w / 2.0).floor(), (y - h / 2.0).floor());
        Lies { size, corners: rectangle([left, top], [w, h]), ..self }
    }

    /// The corners of a picture of this size.
    fn corners_for(&self, size: [u32; 2]) -> [Point; 4] {
        if self.size == size {
            return self.corners;
        }
        let part = |n: usize| size[n] as f32 / self.size[n].max(1) as f32;
        let (u, v) = (part(0), part(1));
        [[0.0, 0.0], [u, 0.0], [u, v], [0.0, v]].map(|at| point_in(&self.corners, at))
    }

    /// The same place for what is now of this size, with each corner where `to` puts it.
    pub fn moved(&self, to: impl Fn(Point) -> Point) -> Lies {
        Lies { corners: self.corners.map(to), ..*self }
    }

    /// Its middle.
    pub fn middle(&self) -> Point {
        point_in(&self.corners, [0.5, 0.5])
    }
}

fn rectangle([x, y]: Point, [w, h]: Point) -> [Point; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

/// How far a picture was moved by whole pixels, when that is all that was done to it.
fn only_moved(corners: &[Point; 4], size: [u32; 2]) -> Option<[i32; 2]> {
    let [x, y] = corners[0];
    let is_plain = *corners == rectangle([x, y], size.map(|side| side as f32)) && x.fract() == 0.0 && y.fract() == 0.0;
    is_plain.then_some([x as i32, y as i32])
}

impl Received {
    /// One that lies there, for a canvas of this size. Nothing shows before its picture comes.
    pub fn new(lies: Lies, canvas: [u32; 2]) -> Received {
        Received { lies, source: None, pixels: Pixels::new(canvas) }
    }

    pub fn lies(&self) -> Lies {
        self.lies
    }

    /// The picture as it came.
    pub fn source(&self) -> Option<&Pixels> {
        self.source.as_ref()
    }

    /// The picture as it lies on the canvas.
    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }

    /// Takes the picture that comes now, or None when nothing does any more.
    pub(crate) fn take(&mut self, source: Option<Pixels>, colours: Option<&FewColours>) {
        let before = std::mem::replace(&mut self.source, source);
        if let Some(now) = &self.source
            && self.lies.is_waiting()
        {
            self.lies = self.lies.settled(now.size());
        } else if let (Some(before), Some(now), None) = (&before, &self.source, colours)
            && before.size() == now.size()
            && before.empty() == now.empty()
            && let Some(by) = only_moved(&self.lies.corners_for(now.size()), now.size())
        {
            // Most often a stroke was added, so the rest stays and need not go to the graphics card again.
            let changed = now.changed_since(before);
            return changed.iter().for_each(|part| copy(now, part.area, by, &mut self.pixels));
        }
        self.lay(colours);
    }

    /// Lays it somewhere else.
    pub(crate) fn place(&mut self, lies: Lies, colours: Option<&FewColours>) {
        self.lies = lies;
        self.lay(colours);
    }

    /// Makes what shows on the canvas again. With few colours, in those.
    pub(crate) fn lay(&mut self, colours: Option<&FewColours>) {
        let canvas = self.pixels.size();
        let laid = self.source.as_ref().filter(|source| !source.size().contains(&0)).map(|source| {
            let corners = self.lies.corners_for(source.size());
            match only_moved(&corners, source.size()) {
                Some([0, 0]) if source.size() == canvas => source.clone(),
                Some(by) => {
                    let mut laid = Pixels::new(canvas);
                    copy(source, source.area(), by, &mut laid);
                    laid
                }
                None => stretched(source, &corners, self.lies.smooth, canvas),
            }
        });
        let laid = laid.unwrap_or_else(|| Pixels::new(canvas));
        self.pixels = colours.map_or_else(|| laid.clone(), |colours| colours.take_in(&laid));
    }
}

/// A layer that went with its wire.
pub struct Lost {
    removed: Removed,
    /// The empty layer that came for it, as a canvas always has one.
    instead: Option<Id>,
}

impl Lost {
    /// About how much memory it needs.
    pub fn bytes(&self) -> usize {
        self.removed.layers().filter_map(Layer::pixels).map(|pixels| pixels.bytes_beside(None)).sum()
    }
}

impl Layers {
    /// Gives a layer what its wire brings now. False for a layer that takes nothing by a wire. A correction stays as it is when
    /// nothing comes any more.
    pub fn receive(&mut self, id: Id, came: impl Into<Came>, version: Option<u64>) -> bool {
        let colours = self.colours().cloned();
        let Some(layer) = self.get_mut(id) else { return false };
        match (&mut layer.kind, came.into()) {
            (Kind::Received(received), Came::Picture(picture)) => received.take(Some(picture), colours.as_deref()),
            (Kind::Received(received), _) => received.take(None, colours.as_deref()),
            (Kind::Correction(correction), Came::Correction(newest)) => {
                // A name that the user did not give says what the node does now.
                let number =
                    layer.name.strip_prefix(correction.label()).filter(|rest| rest.trim_start().chars().all(|c| c.is_ascii_digit()));
                if let Some(number) = number.filter(|_| correction.key() != newest.key()) {
                    layer.name = format!("{}{number}", newest.label());
                }
                *correction = newest;
            }
            (Kind::Correction(_), _) => {}
            _ => return false,
        }
        layer.brought = Brought(version);
        true
    }

    /// Lays the picture of a layer that came by a wire somewhere else. False for any other layer.
    pub fn place_received(&mut self, id: Id, lies: Lies) -> bool {
        let colours = self.colours().cloned();
        let Some(Kind::Received(received)) = self.get_mut(id).map(|layer| &mut layer.kind) else { return false };
        received.place(lies, colours.as_deref());
        true
    }

    /// Takes a layer away whose wire is cut. None when it is not there. When nothing else is left, an empty layer with the id
    /// `instead` comes for it.
    pub fn lose(&mut self, id: Id, instead: Id) -> Option<Lost> {
        let own = self.get(id).filter(|layer| layer.from.is_some())?.id;
        let instead = (self.list().len() == 1).then(|| {
            let empty = Layer::new(self.free_name("Layer"), Kind::Paint(Pixels::new(self.size())));
            self.add(Layer { id: instead, ..empty }, Place::Below, own)
        });
        Some(Lost { removed: self.remove(&[own])?, instead: instead.flatten() })
    }

    /// Puts it back.
    pub fn give_back(&mut self, lost: &Lost) {
        self.bring_back(&lost.removed);
        // Something can be painted on it since then.
        let is_empty = |layer: &&Layer| matches!(&layer.kind, Kind::Paint(pixels) if *pixels == Pixels::new(pixels.size()));
        if let Some(instead) = lost.instead.and_then(|id| self.get(id)).filter(is_empty).map(|layer| layer.id) {
            self.remove(&[instead]);
        }
    }

    /// Wires are joined and cut on the board, which has an undo of its own. So when older layers take the place of these, all
    /// the wires stay as they are in `now`, and so does what they bring, but for the layers in `but`.
    pub fn keep_wires(&mut self, now: &Layers, but: &BTreeSet<Id>) {
        let is_wired = |layer: &&Layer| layer.from.is_some() && !but.contains(&layer.id);
        let gone: Vec<Id> = self.list().iter().filter(is_wired).filter(|layer| now.get(layer.id).is_none()).map(|layer| layer.id).collect();
        for (at, layer) in now.list().iter().enumerate().filter(|(_, layer)| is_wired(layer)) {
            if self.get(layer.id).is_none() {
                // Above the one that it is above now.
                let below = now.list()[..at].iter().rev().find(|below| below.folder == layer.folder && self.get(below.id).is_some());
                let inside = || layer.folder.filter(|folder| self.get(*folder).is_some_and(Layer::is_folder));
                let (place, to) = match (below, inside()) {
                    (Some(below), _) => (Place::Above, below.id),
                    (None, Some(folder)) => (Place::Into, folder),
                    (None, None) => (Place::Below, self.list()[0].id),
                };
                self.add(layer.clone(), place, to);
                if place == Place::Into {
                    // `Into` is the top of a folder, and this was its lowest.
                    while self.shift(layer.id, false) {}
                }
                continue;
            }
            let colours = self.colours().cloned();
            let Some(own) = self.get_mut(layer.id) else { continue };
            own.from = layer.from.clone();
            let is_as_new = std::mem::replace(&mut own.brought, layer.brought).0 == layer.brought.0;
            match (&mut own.kind, &layer.kind) {
                (Kind::Received(own), Kind::Received(newest)) if !is_as_new || own.source != newest.source => {
                    let lies = own.lies;
                    *own = newest.clone();
                    // A picture that came meanwhile said how large it is.
                    if !lies.is_waiting() {
                        own.place(lies, colours.as_deref());
                    }
                }
                (Kind::Correction(own), Kind::Correction(newest)) => own.clone_from(newest),
                _ => {}
            }
        }
        for id in gone {
            self.lose(id, Id::random());
        }
    }
}

/// Copies a part of a picture to a canvas, moved by so many pixels.
fn copy(from: &Pixels, area: Area, [x, y]: [i32; 2], to: &mut Pixels) {
    let area = Area { x: area.x + x, y: area.y + y, ..area }.meet(&to.area());
    to.change(area, |part, square| {
        let rows = from.read(Area { x: part.area.x - x, y: part.area.y - y, ..part.area });
        for (row, (_, to)) in rows.chunks_exact(part.area.w as usize).zip(part.rows()) {
            square[to].copy_from_slice(row);
        }
    });
    to.tidy(area);
}

/// What takes a point of a square of one by one to the four corners, as numbers of a three by three matrix, row by row. None
/// when they have no room between them.
fn to_corners(corners: &[Point; 4]) -> Option<[f64; 9]> {
    /// Nearer to nothing than this is nothing.
    const NONE: f64 = 1e-9;
    let [a, b, c, d] = corners.map(|corner| corner.map(f64::from));
    let (sx, sy) = (a[0] - b[0] + c[0] - d[0], a[1] - b[1] + c[1] - d[1]);
    let (g, h) = if sx.abs() < NONE && sy.abs() < NONE {
        (0.0, 0.0)
    } else {
        let (x1, x2, y1, y2) = (b[0] - c[0], d[0] - c[0], b[1] - c[1], d[1] - c[1]);
        let all = x1 * y2 - x2 * y1;
        if all.abs() < NONE {
            return None;
        }
        ((sx * y2 - x2 * sy) / all, (x1 * sy - sx * y1) / all)
    };
    let row = |n: usize| [b[n] - a[n] + g * b[n], d[n] - a[n] + h * d[n], a[n]];
    let ([xu, xv, x], [yu, yv, y]) = (row(0), row(1));
    Some([xu, xv, x, yu, yv, y, g, h, 1.0])
}

/// The way back. None when there is none.
fn back(m: [f64; 9]) -> Option<[f64; 9]> {
    let c = [
        m[4] * m[8] - m[5] * m[7],
        m[2] * m[7] - m[1] * m[8],
        m[1] * m[5] - m[2] * m[4],
        m[5] * m[6] - m[3] * m[8],
        m[0] * m[8] - m[2] * m[6],
        m[2] * m[3] - m[0] * m[5],
        m[3] * m[7] - m[4] * m[6],
        m[1] * m[6] - m[0] * m[7],
        m[0] * m[4] - m[1] * m[3],
    ];
    let much = m[0] * c[0] + m[1] * c[3] + m[2] * c[6];
    (much.abs() >= 1e-12).then(|| c.map(|v| v / much))
}

/// Where a point of the picture is on the canvas. `u` and `v` go from 0 to 1 over the picture.
fn point_in(corners: &[Point; 4], [u, v]: Point) -> Point {
    if let Some(m) = to_corners(corners) {
        let (u, v) = (f64::from(u), f64::from(v));
        let w = m[6] * u + m[7] * v + m[8];
        if w.abs() > 1e-12 {
            return [((m[0] * u + m[1] * v + m[2]) / w) as f32, ((m[3] * u + m[4] * v + m[5]) / w) as f32];
        }
    }
    let between = |a: Point, b: Point, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    between(between(corners[0], corners[1], u), between(corners[3], corners[2], u), v)
}

/// A picture as rows, to read pixels between its pixels.
struct Rows {
    size: [i32; 2],
    pixels: Vec<Pixel>,
}

impl Rows {
    /// A pixel with its colour multiplied by its opacity. Clear outside the picture.
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let [w, h] = self.size;
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        let [r, g, b, a] = self.pixels[(y * w + x) as usize].map(f32::from);
        [r * a, g * a, b * a, a]
    }

    /// What is at a point: a mix of the four pixels round it when it is smooth, or else the pixel that it is in.
    fn sample(&self, u: f32, v: f32, smooth: bool) -> [f32; 4] {
        if !smooth {
            /// A point on the edge of two pixels is in the second, also when counting made it a little less.
            const EDGE: f32 = 1e-4;
            return self.at((u + EDGE).floor() as i32, (v + EDGE).floor() as i32);
        }
        let (u, v) = (u - 0.5, v - 0.5);
        let (x, y) = (u.floor(), v.floor());
        let (right, low) = (u - x, v - y);
        let mut sum = [0.0; 4];
        let round = [(0, 0, (1.0 - right) * (1.0 - low)), (1, 0, right * (1.0 - low)), (0, 1, (1.0 - right) * low), (1, 1, right * low)];
        for (across, down, much) in round {
            let pixel = self.at(x as i32 + across, y as i32 + down);
            (0..4).for_each(|n| sum[n] += pixel[n] * much);
        }
        sum
    }

    /// The mean of each so many pixels across and down, so that a picture that is drawn smaller loses none of them.
    fn reduced(&self, [across, down]: [i32; 2]) -> Rows {
        let [w, h] = self.size;
        let size = [(w + across - 1) / across, (h + down - 1) / down];
        let mut pixels = vec![[0; 4]; (size[0] * size[1]) as usize];
        pixels.par_chunks_mut(size[0] as usize).zip(0..size[1]).for_each(|(row, y)| {
            for (pixel, x) in row.iter_mut().zip(0..) {
                let (mut sum, mut count) = ([0.0_f32; 4], 0.0_f32);
                for from_y in y * down..((y + 1) * down).min(h) {
                    for from_x in x * across..((x + 1) * across).min(w) {
                        let one = self.at(from_x, from_y);
                        (0..4).for_each(|n| sum[n] += one[n]);
                        count += 1.0;
                    }
                }
                let [r, g, b, a] = sum;
                *pixel = straight([r, g, b, a], a / count);
            }
        });
        Rows { size, pixels }
    }
}

/// A stored pixel again, from colours multiplied by the opacity `sum[3]`, with this opacity.
fn straight([r, g, b, all]: [f32; 4], opacity: f32) -> Pixel {
    if all <= 0.0 {
        return [0; 4];
    }
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [byte(r / all), byte(g / all), byte(b / all), byte(opacity)]
}

/// How much larger the picture is drawn across and down: the mean of the sides across from each other.
fn scale(corners: &[Point; 4], size: [i32; 2]) -> [f32; 2] {
    let far = |a: usize, b: usize| {
        let ([ax, ay], [bx, by]) = (corners[a], corners[b]);
        ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt()
    };
    [(far(0, 1) + far(3, 2)) / 2.0 / size[0].max(1) as f32, (far(0, 3) + far(1, 2)) / 2.0 / size[1].max(1) as f32]
}

/// The picture stretched between four corners on a clear canvas.
fn stretched(source: &Pixels, corners: &[Point; 4], smooth: bool, canvas: [u32; 2]) -> Pixels {
    let mut out = Pixels::new(canvas);
    let end = |pick: fn(f32, f32) -> f32, n: usize| corners.iter().map(|corner| corner[n]).reduce(pick).unwrap_or_default();
    let (left, top) = (end(f32::min, 0).floor() as i32, end(f32::min, 1).floor() as i32);
    let (right, bottom) = (end(f32::max, 0).ceil() as i32, end(f32::max, 1).ceil() as i32);
    let area = Area::new(left, top, right.saturating_sub(left), bottom.saturating_sub(top)).meet(&out.area());
    let Some(m) = to_corners(corners).and_then(back).filter(|_| !area.is_empty()) else { return out };
    let whole = Rows { size: source.size().map(|side| side as i32), pixels: source.read(source.area()) };
    let steps = scale(corners, whole.size).map(|scale| (1.0 / scale.max(1e-3)).floor().max(1.0) as i32);
    let steps = if smooth { [steps[0].min(whole.size[0]), steps[1].min(whole.size[1])] } else { [1, 1] };
    // The whole picture in pixels of the reduced one: no round number when the last step was cut short at the edge.
    let size = [whole.size[0] as f32 / steps[0] as f32, whole.size[1] as f32 / steps[1] as f32];
    let rows = if steps == [1, 1] { whole } else { whole.reduced(steps) };
    // What is behind the horizon of a picture that leans away is not in it.
    let middle = [0, 1].map(|n| corners.iter().map(|corner| f64::from(corner[n])).sum::<f64>() / 4.0);
    let side = (m[6] * middle[0] + m[7] * middle[1] + m[8]).signum();
    out.change(area, |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let w = m[6] * x + m[7] * y + m[8];
                if w * side <= 1e-12 {
                    continue;
                }
                let u = ((m[0] * x + m[1] * y + m[2]) / w) as f32 * size[0];
                let v = ((m[3] * x + m[4] * y + m[5]) / w) as f32 * size[1];
                let sample = rows.sample(u, v, smooth);
                *pixel = straight(sample, sample[3]);
            }
        }
    });
    out.tidy(area);
    out
}
