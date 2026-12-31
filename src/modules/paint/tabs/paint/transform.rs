//! Free transform (QA-0092, QA-0163, QA-0158): Ctrl+T lifts the selection (or the drawn part of the layer) into a box
//! with handles, as in other raster programs. Drag a corner or an edge to resize, the inside to move, just outside to
//! turn; Enter or a click away applies, Esc cancels. The layer is redrawn from the lifted piece on every change, inside
//! one undo step. A picture imported as a layer starts here too, so it can be placed and sized before it stays.
mod input;

use super::buf::Rect;
use super::lasso;
use super::ops::Img;
use super::warp::{self, Field, Liq, MESH_LEN};
use super::{Doc, Paint, Tool};
use eframe::egui::{self, Pos2, vec2};
use std::rc::Rc;

/// The eight handles: which side each one pulls, as (x, y) in -1, 0 or 1.
pub(super) const HANDLES: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
/// A square handle of a box on the canvas (Transform, Crop), centred on `c`.
pub(super) fn handle_box(painter: &egui::Painter, c: Pos2) {
    let r = egui::Rect::from_center_size(c, vec2(14.0, 14.0));
    painter.rect_filled(r, 2.0, crate::theme::TEXT);
    painter.rect_stroke(r, 2.0, egui::Stroke::new(2.0, crate::theme::ACCENT), egui::StrokeKind::Outside);
}
const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
/// The four sides as the pair of corners each joins (top, right, bottom, left).
const EDGES: [(usize, usize); 4] = [(0, 1), (1, 2), (2, 3), (3, 0)];
const NO_QUAD: [(f32, f32); 4] = [(0.0, 0.0); 4];
/// How close, in screen pixels, a press must be to a handle, and how far outside the box it still turns.
const GRAB: f32 = 14.0;
const TURN_REACH: f32 = 48.0;
/// How far outside each corner, in screen pixels, its round turn handle sits (QA-0212), and that handle's radius.
const TURN_OUT: f32 = 20.0;
const TURN_HANDLE_R: f32 = 6.0;
const MIN_SCALE: f32 = 0.02;
/// A Twirl, Pinch, Bloat or Restore dab's share of the strength (a stroke lays many), and how many dabs' worth a
/// second of holding the brush still adds (Liquify keeps working while held).
const LIQ_DAB: f32 = 0.3;
const LIQ_PER_SECOND: f32 = 20.0;

/// What the handles do (QA-0193): Free resizes, Skew slides a side along itself, Distort drags a corner anywhere,
/// Perspective drags a corner and moves its neighbours the other way. Warp bends the piece
/// with a grid of points and Liquify reshapes its pixels with a brush (QA-0197, `warp.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Free,
    Skew,
    Distort,
    Perspective,
    Warp,
    Liquify,
}

#[derive(Clone, Copy)]
enum Grab {
    Move,
    Turn,
    Scale(i32, i32),
    Corner(usize),
    Edge(usize),
    /// A warp grid point, by its index row by row.
    Mesh(usize),
    /// A Liquify stroke.
    Liquify,
}

/// What a drag started from: the box as it was and where the pointer pressed.
struct Held {
    grab: Grab,
    c: (f32, f32),
    scale: (f32, f32),
    deg: f32,
    quad: [(f32, f32); 4],
    mesh: [(f32, f32); MESH_LEN],
    at: (f32, f32),
}

/// A piece being transformed. `area` and `shape` are where it came from, cleared from the layer under it; an
/// imported picture has no source.
pub struct Xform {
    pub(super) doc: u32,
    layer: usize,
    tool: Tool,
    area: Option<Rect>,
    shape: Option<lasso::Shape>,
    src: Img,
    pub c: (f32, f32),
    pub scale: (f32, f32),
    pub deg: f32,
    /// Smooth resampling; off keeps hard pixels, for pixel art.
    pub smooth: bool,
    pub mode: Mode,
    /// How far each corner (top left, top right, bottom right, bottom left) has been pulled from the box's own
    /// corner, in canvas pixels along the box's axes. All zero is a plain box.
    pub quad: [(f32, f32); 4],
    /// Warp grid: points along each side (4 to `warp::MESH_MAX`) and each point's pull, in halves of the box's width and
    /// height along its axes, row by row.
    pub mesh_n: usize,
    pub mesh: [(f32, f32); MESH_LEN],
    /// Liquify: the field (None = untouched), the piece read through it, and the finished strokes' fields for undo
    /// (`liq_ver` is 1 + the index of the one shown, 0 for none).
    liq: Option<Field>,
    liq_img: Option<Img>,
    liq_ver: u32,
    liq_store: Vec<Option<Rc<Field>>>,
    /// Where the stroke's last dab was (canvas texels), whether Alt turns it the other way, and whether it changed
    /// the field yet.
    liq_last: (f32, f32),
    liq_rev: bool,
    liq_touched: bool,
    /// The part of the piece (x0, y0, x1, y1) Liquify dabs changed since the layer was last drawn, and the pose it
    /// was drawn in: with the box not moved, turned or bent only that part is drawn again (B6).
    liq_patch: Option<(i32, i32, i32, i32)>,
    drawn: Option<Pose>,
    held: Option<Held>,
    dirty: bool,
    /// Where the piece was last laid on the canvas: a Liquify dab redraws only its part of it (B6).
    bounds: Rect,
    /// The lifted selection's coverage as alpha (all of the piece for a rectangle or an import), flipped with it:
    /// the selection the transform leaves.
    mask: Img,
    hist: Hist,
    /// The piece is a linked layer: only its four corners are kept, so it can't be bent.
    whole: bool,
    /// How the piece is flipped now (left to right, top to bottom), so undo can flip it back.
    flipped: (bool, bool),
}

/// The box as one undo step sees it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub c: (f32, f32),
    pub scale: (f32, f32),
    pub deg: f32,
    pub smooth: bool,
    pub quad: [(f32, f32); 4],
    pub mesh_n: usize,
    pub mesh: [(f32, f32); MESH_LEN],
    pub liq: u32,
    /// Flipped left to right, top to bottom.
    pub flip: (bool, bool),
}

/// Undo and redo inside the box (QA-0211): each finished change (a drag, a typed value, a flip) is one step; undoing
/// past the first one is what cancels the transform.
#[derive(Default)]
pub struct Hist {
    last: Option<Pose>,
    past: Vec<Pose>,
    future: Vec<Pose>,
}

impl Hist {
    /// Notes the pose once the change is finished; `busy` while a drag or a pointer press is still going.
    pub fn settle(&mut self, now: Pose, busy: bool) {
        let Some(last) = self.last else {
            self.last = Some(now);
            return;
        };
        if busy || last == now {
            return;
        }
        self.past.push(last);
        self.future.clear();
        self.last = Some(now);
    }
    /// The pose one step back, or None when there is none (the next undo cancels).
    pub fn back(&mut self, now: Pose) -> Option<Pose> {
        let prev = self.past.pop()?;
        self.future.push(now);
        self.last = Some(prev);
        Some(prev)
    }
    /// Every Liquify field (`Pose::liq`) the history can still come back to.
    fn liq_reachable(&self) -> impl Iterator<Item = u32> + '_ {
        self.last.iter().chain(&self.past).chain(&self.future).map(|p| p.liq)
    }
    pub fn forward(&mut self, now: Pose) -> Option<Pose> {
        let next = self.future.pop()?;
        self.past.push(now);
        self.last = Some(next);
        Some(next)
    }
}

/// Whether `p` lies inside the convex quad `c`.
fn inside_quad(c: &[(f32, f32); 4], p: (f32, f32)) -> bool {
    let side = |i: usize| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
    };
    let s: Vec<f32> = (0..4).map(side).collect();
    s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
}

/// How far `p` is from the segment `a`-`b`.
fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= f32::EPSILON { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) };
    ((p.0 - a.0 - dx * t).powi(2) + (p.1 - a.1 - dy * t).powi(2)).sqrt()
}

/// A scale kept at least `MIN_SCALE` across, keeping its sign (negative mirrors the piece).
fn least_scale(s: f32) -> f32 {
    if s.abs() < MIN_SCALE { MIN_SCALE.copysign(s) } else { s }
}

fn turn(v: (f32, f32), deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

impl Xform {
    fn pose(&self) -> Pose {
        Pose {
            c: self.c,
            scale: self.scale,
            deg: self.deg,
            smooth: self.smooth,
            quad: self.quad,
            mesh_n: self.mesh_n,
            mesh: self.mesh,
            liq: self.liq_ver,
            flip: self.flipped,
        }
    }
    fn set_pose(&mut self, p: Pose) {
        self.c = p.c;
        self.scale = p.scale;
        self.deg = p.deg;
        self.smooth = p.smooth;
        self.quad = p.quad;
        self.mesh_n = p.mesh_n;
        self.mesh = p.mesh;
        if p.flip.0 != self.flipped.0 {
            self.flip(true);
        }
        if p.flip.1 != self.flipped.1 {
            self.flip(false);
        }
        if p.liq != self.liq_ver {
            self.liq_ver = p.liq;
            self.liq = p.liq.checked_sub(1).and_then(|i| self.liq_store.get(i as usize)).and_then(|f| f.as_deref().cloned());
        }
        self.liq_img = None;
        self.dirty = true;
    }
    /// Whether the warp grid bends the piece.
    pub fn has_mesh(&self) -> bool {
        let n = self.mesh_n.min(warp::MESH_MAX);
        n >= 2 && self.mesh[..n * n].iter().any(|o| *o != (0.0, 0.0))
    }
    /// The warp grid in canvas texels, row by row, with `per` steps between two control points; and its side.
    pub fn mesh_grid(&self, per: usize) -> (Vec<(f32, f32)>, usize) {
        let n = self.mesh_n.clamp(2, warp::MESH_MAX);
        let side = (n - 1) * per.max(1) + 1;
        let c = self.corners();
        let m = lasso::square_to_quad(c);
        let (hw, hh) = self.half();
        let mut pts = Vec::with_capacity(side * side);
        for j in 0..side {
            for i in 0..side {
                let (u, v) = (i as f32 / (side - 1) as f32, j as f32 / (side - 1) as f32);
                let b = warp::quad_at(m, c, u, v);
                let o = if self.mesh_n >= 2 { warp::surface(&self.mesh[..n * n], n, u, v) } else { (0.0, 0.0) };
                let t = turn((o.0 * hw, o.1 * hh), self.deg);
                pts.push((b.0 + t.0, b.1 + t.1));
            }
        }
        (pts, side)
    }
    /// Where canvas point `p` falls on the lifted piece, in its own texels; None off a warped piece.
    pub fn to_src(&self, p: (f32, f32)) -> Option<(f32, f32)> {
        let size = (self.src.w, self.src.h);
        if self.has_mesh() {
            let (pts, side) = self.mesh_grid(warp::FINE);
            warp::mesh_locate(&pts, side, p).map(|(u, v)| (u * size.0 as f32, v * size.1 as f32))
        } else if !self.is_plain() {
            lasso::quad_source(self.corners(), size, p.0, p.1)
        } else {
            let l = self.local(p);
            Some((l.0 / self.scale.0 + size.0 as f32 / 2.0, l.1 / self.scale.1 + size.1 as f32 / 2.0))
        }
    }
    /// One Liquify dab from canvas point `from` to `to`, with the brush `size` across in canvas pixels.
    fn liq_dab(&mut self, from: (f32, f32), to: (f32, f32), kind: Liq, size: f32, strength: f32, reverse: bool) {
        let Some(s1) = self.to_src(to) else { return };
        let s0 = if kind == Liq::Push { self.to_src(from).unwrap_or(s1) } else { s1 };
        let r = size / 2.0 / ((self.scale.0.abs() + self.scale.1.abs()) / 2.0).max(MIN_SCALE);
        let (w, h) = (self.src.w, self.src.h);
        let field = self.liq.get_or_insert_with(|| Field::new(w, h));
        let Some(b) = warp::dab(field, kind, s1, r, strength, (s1.0 - s0.0, s1.1 - s0.1), reverse) else { return };
        match self.liq_img.as_mut() {
            Some(img) => {
                warp::liquify_region(&self.src, field, self.smooth, img, b);
                self.liq_patch = Some(match self.liq_patch {
                    Some(p) => (p.0.min(b.0), p.1.min(b.1), p.2.max(b.2), p.3.max(b.3)),
                    None => b,
                });
            }
            None => self.liq_img = Some(warp::liquify(&self.src, field, self.smooth)),
        }
        self.dirty = true;
        self.liq_touched = true;
    }
    /// Ends the drag in progress, with what it did so far.
    fn let_go(&mut self) {
        self.held = None;
        self.liq_end();
    }
    /// One change back or forward; false when there is none. A drag in progress ends first, as the newest change.
    fn step(&mut self, back: bool) -> bool {
        self.let_go();
        let now = self.pose();
        self.hist.settle(now, false);
        let to = if back { self.hist.back(now) } else { self.hist.forward(now) };
        to.map(|p| self.set_pose(p)).is_some()
    }
    /// Ends a Liquify stroke: keeps its field so undo can come back to it.
    fn liq_end(&mut self) {
        if !std::mem::take(&mut self.liq_touched) {
            return;
        }
        if let Some(f) = &self.liq {
            self.liq_store.push(Some(Rc::new(f.clone())));
            self.liq_ver = self.liq_store.len() as u32;
        }
    }
    /// Frees the Liquify fields no pose of the undo history (or the box itself) names any more, so a long session of
    /// strokes after undos does not keep every field it ever made. Indices stay put (poses name them), so the slot
    /// is emptied, not removed.
    fn free_liq(&mut self) {
        let shown = self.liq_ver;
        let live: Vec<u32> = self.hist.liq_reachable().chain([shown]).collect();
        for (i, f) in self.liq_store.iter_mut().enumerate() {
            if f.is_some() && !live.contains(&(i as u32 + 1)) {
                *f = None;
            }
        }
    }
    fn half(&self) -> (f32, f32) {
        (self.src.w as f32 * self.scale.0 / 2.0, self.src.h as f32 * self.scale.1 / 2.0)
    }
    /// A point of the box (in its own frame, from its middle) in canvas texels.
    pub fn at(&self, l: (f32, f32)) -> (f32, f32) {
        let r = turn(l, self.deg);
        (self.c.0 + r.0, self.c.1 + r.1)
    }
    /// A canvas point in the box's own frame.
    fn local(&self, p: (f32, f32)) -> (f32, f32) {
        turn((p.0 - self.c.0, p.1 - self.c.1), -self.deg)
    }
    /// The four corners then the eight handles' places, in canvas texels.
    pub fn corners(&self) -> [(f32, f32); 4] {
        let (hw, hh) = self.half();
        let mut out = [(0.0, 0.0); 4];
        for (i, k) in CORNERS.iter().enumerate() {
            out[i] = self.at((k.0 as f32 * hw + self.quad[i].0, k.1 as f32 * hh + self.quad[i].1));
        }
        out
    }
    /// The box is not as it was opened.
    fn moved(&self) -> bool {
        let still = |a: Rect| self.c == (a.x as f32 + a.w as f32 / 2.0, a.y as f32 + a.h as f32 / 2.0);
        !self.untransformed() || self.flipped != (false, false) || !self.area.is_some_and(still)
    }
    /// Where the box takes the canvas point `p`, for a piece lifted from `area`.
    fn carried(&self, area: Rect, p: (f32, f32)) -> (f32, f32) {
        let part = |p: f32, from: i32, size: i32, flipped: bool| {
            let t = (p - from as f32) / size.max(1) as f32;
            if flipped { 1.0 - t } else { t }
        };
        let at = self.corners();
        let (u, v) = (part(p.0, area.x, area.w, self.flipped.0), part(p.1, area.y, area.h, self.flipped.1));
        warp::quad_at(lasso::square_to_quad(at), at, u, v)
    }
    pub fn is_plain(&self) -> bool {
        self.quad == NO_QUAD
    }
    /// The piece lands as it is, pixel for pixel: not turned, scaled, pulled or bent.
    fn untransformed(&self) -> bool {
        self.deg == 0.0 && self.scale == (1.0, 1.0) && self.is_plain() && !self.has_mesh()
    }
    /// The place of handle `k` (-1, 0 or 1 each way): a corner, the middle of a side, or the middle of the box, found
    /// between the four corners so a pulled box keeps its handles on it.
    pub fn handle(&self, k: (i32, i32)) -> (f32, f32) {
        let c = self.corners();
        let (u, v) = ((k.0 + 1) as f32 / 2.0, (k.1 + 1) as f32 / 2.0);
        let top = (c[0].0 + (c[1].0 - c[0].0) * u, c[0].1 + (c[1].1 - c[0].1) * u);
        let bottom = (c[3].0 + (c[2].0 - c[3].0) * u, c[3].1 + (c[2].1 - c[3].1) * u);
        (top.0 + (bottom.0 - top.0) * v, top.1 + (bottom.1 - top.1) * v)
    }
    fn side_middle(&self, e: usize) -> (f32, f32) {
        let c = self.corners();
        let (a, b) = EDGES[e];
        ((c[a].0 + c[b].0) / 2.0, (c[a].1 + c[b].1) / 2.0)
    }
    /// A canvas point in the box's own frame minus the box's own corner geometry: the pull `drag` adds to a corner.
    fn pull(&self, h: &Held, p: (f32, f32)) -> (f32, f32) {
        let (a, b) = (turn((p.0 - h.c.0, p.1 - h.c.1), -h.deg), turn((h.at.0 - h.c.0, h.at.1 - h.c.1), -h.deg));
        (a.0 - b.0, a.1 - b.1)
    }
    /// The round turn handle outside corner `k`, on the line from the middle through that corner, `out` canvas pixels
    /// past it.
    pub fn turn_handle(&self, k: (i32, i32), out: f32) -> (f32, f32) {
        let (cx, cy) = self.handle(k);
        let (dx, dy) = (cx - self.c.0, cy - self.c.1);
        let len = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
        (cx + dx / len * out, cy + dy / len * out)
    }
    /// What a press at canvas point `at` grabs: a resize handle, a turn handle, the inside, or the ring just outside
    /// that also turns. `zoom` is screen pixels per canvas pixel.
    fn grab_at(&self, at: (f32, f32), zoom: f32) -> Option<Grab> {
        let dist = |a: (f32, f32)| ((a.0 - at.0).powi(2) + (a.1 - at.1).powi(2)).sqrt() * zoom;
        let c = self.corners();
        match self.mode {
            Mode::Liquify => return Some(Grab::Liquify),
            Mode::Warp => {
                let (pts, _) = self.mesh_grid(1);
                if let Some(k) = (0..pts.len()).find(|k| dist(pts[*k]) <= GRAB) {
                    return Some(Grab::Mesh(k));
                }
            }
            Mode::Free => {
                if let Some(k) = HANDLES.iter().find(|k| dist(self.handle(**k)) <= GRAB) {
                    return Some(Grab::Scale(k.0, k.1));
                }
            }
            Mode::Skew => {
                if let Some(e) = (0..4).find(|e| dist(self.side_middle(*e)) <= GRAB) {
                    return Some(Grab::Edge(e));
                }
            }
            Mode::Distort => {
                if let Some(i) = (0..4).find(|i| dist(c[*i]) <= GRAB) {
                    return Some(Grab::Corner(i));
                }
                if let Some(e) = (0..4).find(|e| dist(self.side_middle(*e)) <= GRAB) {
                    return Some(Grab::Edge(e));
                }
            }
            Mode::Perspective => {
                if let Some(i) = (0..4).find(|i| dist(c[*i]) <= GRAB) {
                    return Some(Grab::Corner(i));
                }
            }
        }
        if CORNERS.iter().any(|k| dist(self.turn_handle(*k, TURN_OUT / zoom)) <= GRAB) {
            return Some(Grab::Turn);
        }
        let inside = if self.has_mesh() { self.to_src(at).is_some() } else { inside_quad(&c, at) };
        if inside {
            Some(Grab::Move)
        } else if (0..4).map(|i| seg_dist(at, c[i], c[(i + 1) % 4])).fold(f32::MAX, f32::min) * zoom <= TURN_REACH {
            Some(Grab::Turn)
        } else {
            None
        }
    }
    /// Whether the box still shows the lifted piece exactly where and as it was.
    fn left_alone(&self, buf: &super::buf::PixBuf) -> bool {
        let Some(area) = self.area else { return false };
        let middle = (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0);
        let still =
            self.c == middle && self.scale == (1.0, 1.0) && self.deg == 0.0 && self.is_plain() && !self.has_mesh() && self.liq.is_none();
        // A flip changes the piece itself, so compare it with what it was lifted from.
        still && {
            let now = lasso::crop(buf, area, self.shape.as_ref());
            (now.w, now.h) == (self.src.w, self.src.h) && now.d == self.src.d
        }
    }
    /// `img` (the piece or something the same size, such as its mask) drawn through the box onto a `canvas`-sized
    /// area: the part that shows and its top left corner.
    fn render(&self, img: &Img, canvas: (i32, i32)) -> (Img, i32, i32) {
        if self.has_mesh() {
            let (pts, side) = self.mesh_grid(warp::FINE);
            warp::mesh_render(img, &pts, side, self.smooth, canvas)
        } else if self.is_plain() {
            lasso::transform(img, self.deg, self.scale.0, self.scale.1, self.smooth, self.c, canvas)
        } else {
            lasso::warp(img, self.corners(), self.smooth, canvas)
        }
    }
    /// The selection after the transform: the lifted shape (the whole piece for a rectangle or an import) taken
    /// through the box like the pixels. None when none of it is on the canvas.
    fn moved_shape(&self, canvas: (i32, i32)) -> Option<lasso::Shape> {
        let liquified = self.liq.as_ref().map(|f| warp::liquify(&self.mask, f, self.smooth));
        let (made, px, py) = self.render(liquified.as_ref().unwrap_or(&self.mask), canvas);
        let bits = made.d.chunks_exact(4).map(|p| p[3]).collect();
        lasso::Shape::from_coverage(Rect::new(px, py, made.w, made.h), bits, canvas.0, canvas.1)
    }
    /// Scales the box to `to`, from when its scale was `was` and its corner pulls (Skew, Distort, Perspective) `quad`:
    /// those are in canvas pixels, so they scale with it.
    fn rescale(&mut self, to: (f32, f32), was: (f32, f32), quad: [(f32, f32); 4]) {
        self.scale = (least_scale(to.0), least_scale(to.1));
        let (rx, ry) = (self.scale.0 / was.0, self.scale.1 / was.1);
        self.quad = quad.map(|(x, y)| (x * rx, y * ry));
    }
    fn flip(&mut self, horizontal: bool) {
        if horizontal {
            self.flipped.0 = !self.flipped.0;
        } else {
            self.flipped.1 = !self.flipped.1;
        }
        if horizontal {
            super::ops::flip_h(&mut self.src);
            super::ops::flip_h(&mut self.mask);
        } else {
            self.src = super::ops::flip_v(&self.src);
            self.mask = super::ops::flip_v(&self.mask);
        }
        if let Some(f) = self.liq.as_mut() {
            *f = f.flipped(horizontal);
        }
        self.liq_store = self.liq_store.iter().map(|f| f.as_ref().map(|f| Rc::new(f.flipped(horizontal)))).collect();
        self.liq_img = None;
        self.dirty = true;
    }
    /// What dragging the box with `grab` from `held` does at canvas point `p`.
    fn drag(&mut self, h: &Held, p: (f32, f32), alt: bool, shift: bool) {
        match h.grab {
            Grab::Move => self.c = (h.c.0 + p.0 - h.at.0, h.c.1 + p.1 - h.at.1),
            Grab::Turn => {
                let a0 = (h.at.1 - h.c.1).atan2(h.at.0 - h.c.0);
                let a1 = (p.1 - h.c.1).atan2(p.0 - h.c.0);
                let mut deg = h.deg + (a1 - a0).to_degrees();
                if shift {
                    deg = (deg / 15.0).round() * 15.0;
                }
                self.deg = (deg + 180.0).rem_euclid(360.0) - 180.0;
            }
            Grab::Corner(i) => {
                let d = self.pull(h, p);
                self.quad = h.quad;
                if self.mode == Mode::Perspective {
                    self.quad[i] = (h.quad[i].0 + d.0, h.quad[i].1 + d.1);
                    self.quad[i ^ 1].0 = h.quad[i ^ 1].0 - d.0;
                    self.quad[3 - i].1 = h.quad[3 - i].1 - d.1;
                } else {
                    self.quad[i] = (h.quad[i].0 + d.0, h.quad[i].1 + d.1);
                }
            }
            Grab::Edge(e) => {
                let mut d = self.pull(h, p);
                if self.mode == Mode::Skew {
                    d = if e % 2 == 0 { (d.0, 0.0) } else { (0.0, d.1) };
                }
                self.quad = h.quad;
                let (a, b) = EDGES[e];
                self.quad[a] = (h.quad[a].0 + d.0, h.quad[a].1 + d.1);
                self.quad[b] = (h.quad[b].0 + d.0, h.quad[b].1 + d.1);
                if alt && self.mode == Mode::Skew {
                    let (a, b) = EDGES[(e + 2) % 4];
                    self.quad[a] = (h.quad[a].0 - d.0, h.quad[a].1 - d.1);
                    self.quad[b] = (h.quad[b].0 - d.0, h.quad[b].1 - d.1);
                }
            }
            Grab::Mesh(k) => {
                let d = self.pull(h, p);
                let (hw, hh) = self.half();
                self.mesh = h.mesh;
                if k < MESH_LEN {
                    // The halves carry the scale's sign (a mirrored box), so only their size is kept off zero.
                    let (hw, hh) = (hw.abs().max(f32::EPSILON).copysign(hw), hh.abs().max(f32::EPSILON).copysign(hh));
                    self.mesh[k] = (h.mesh[k].0 + d.0 / hw, h.mesh[k].1 + d.1 / hh);
                }
            }
            Grab::Liquify => return,
            Grab::Scale(kx, ky) => {
                let (w0, h0) = (self.src.w as f32 * h.scale.0, self.src.h as f32 * h.scale.1);
                // By how far the pointer went, not where it is: a handle is seldom pressed right in its middle.
                let d = self.pull(h, p);
                // Signed: pulling a handle past the opposite side mirrors the piece instead of stopping.
                let size = |k: i32, d: f32, full: f32| full + d * k as f32 * if alt { 2.0 } else { 1.0 };
                let (mut w, mut hh) = (size(kx, d.0, w0), size(ky, d.1, h0));
                if shift && kx != 0 && ky != 0 {
                    let r = (w / w0).abs().max((hh / h0).abs());
                    (w, hh) = (w0 * r * (w / w0).signum(), h0 * r * (hh / h0).signum());
                }
                self.rescale((w / self.src.w as f32, hh / self.src.h as f32), h.scale, h.quad);
                let (w, hh) = (self.scale.0 * self.src.w as f32, self.scale.1 * self.src.h as f32);
                let off = |k: i32, new: f32, old: f32| if k == 0 || alt { 0.0 } else { k as f32 * (new - old) / 2.0 };
                let c = turn((off(kx, w, w0), off(ky, hh, h0)), h.deg);
                self.c = (h.c.0 + c.0, h.c.1 + c.1);
            }
        }
        self.dirty = true;
    }
}

impl Paint {
    /// Ctrl+T: lifts the selection (the drawn part of the layer when nothing is selected) into the transform box.
    pub(super) fn start_transform(&mut self, doc: &mut Doc) {
        if self.pick.xform.is_some() {
            self.xform_commit(doc);
        }
        if self.refuse(doc, super::layers::Edit::Transform) || self.refuse_part(doc) {
            return;
        }
        self.sel_edit();
        if self.pick.sel.is_none() {
            let Some(drawn) = doc.buf.drawn_area() else {
                crate::modules::notify(crate::modules::Level::Info, "Nothing to transform: draw on this layer or select an area first");
                return;
            };
            self.pick.shape = None;
            self.pick.sel = Some(drawn);
        }
        // Only the part on the canvas is lifted, so the box is centred on that part.
        let Some(area) = self.pick.sel.map(|r| r.clip(doc.buf.w, doc.buf.h)).filter(|r| !r.is_empty()) else {
            crate::modules::notify(crate::modules::Level::Info, "Nothing to transform: the selection is off the canvas");
            return;
        };
        let shape = self.active_shape();
        let src = lasso::crop(&doc.buf, area, shape.as_ref());
        let c = (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0);
        self.open_xform(doc, src, Some(area), shape, c, (1.0, 1.0));
    }

    /// An imported picture as a new layer: centred, shrunk to fit if it is bigger than the canvas, ready to move,
    /// size and turn before it stays (QA-0158).
    pub(super) fn place_import(&mut self, doc: &mut Doc, img: Img) {
        self.xform_commit(doc);
        let fit = (doc.buf.w as f32 / img.w as f32).min(doc.buf.h as f32 / img.h as f32).min(1.0);
        let c = (doc.buf.w as f32 / 2.0, doc.buf.h as f32 / 2.0);
        self.deselect();
        self.open_xform(doc, img, None, None, c, (fit, fit));
    }

    fn open_xform(&mut self, doc: &mut Doc, src: Img, area: Option<Rect>, shape: Option<lasso::Shape>, c: (f32, f32), scale: (f32, f32)) {
        self.sel_edit();
        if !self.tool.selects() {
            self.tool = Tool::Select;
            self.spring = None;
        }
        self.pick.float = None;
        self.drag = None;
        doc.buf.guard = None;
        doc.buf.lock_alpha = false;
        self.note("Transform: drag a handle to resize, the inside to move, just outside to turn. Enter applies, Esc cancels");
        let mut mask = Img::new(src.w, src.h);
        for (i, px) in mask.d.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i as i32) % src.w.max(1), (i as i32) / src.w.max(1));
            let cover = match (&shape, area) {
                (Some(s), Some(a)) => s.cover(a.x + x, a.y + y),
                _ => 255,
            };
            px.copy_from_slice(&[255, 255, 255, cover]);
        }
        self.pick.xform = Some(Xform {
            doc: doc.id,
            layer: doc.stack.active,
            tool: self.tool,
            area,
            shape,
            src,
            c,
            scale,
            deg: 0.0,
            smooth: true,
            mode: Mode::Free,
            quad: NO_QUAD,
            mesh_n: self.opts.warp_grid.clamp(4, warp::MESH_MAX),
            mesh: [(0.0, 0.0); MESH_LEN],
            liq: None,
            liq_img: None,
            liq_ver: 0,
            liq_store: Vec::new(),
            liq_last: (0.0, 0.0),
            liq_rev: false,
            liq_touched: false,
            liq_patch: None,
            drawn: None,
            held: None,
            dirty: true,
            bounds: Rect::new(0, 0, 0, 0),
            mask,
            hist: Hist::default(),
            whole: area.is_some() && doc.stack.linked_here().is_some(),
            flipped: (false, false),
        });
        self.pick.sel = None;
        self.xform_paint(doc);
    }

    /// Redraws the layer from the lifted piece when the box changed.
    pub(super) fn xform_paint(&mut self, doc: &mut Doc) {
        let Some(x) = self.pick.xform.as_mut().filter(|x| x.dirty) else { return };
        x.dirty = false;
        // Liquify moves the pen, not the stroke's tick (the pose's `liq` counts finished strokes).
        let pose = Pose { liq: 0, ..x.pose() };
        let patch = x.liq_patch.take();
        if let Some(b) = patch
            && x.drawn == Some(pose)
            && x.untransformed()
            && let Some(img) = &x.liq_img
        {
            // Put back the layer under the dab's part, clear it as the lift did, and lay that part of the piece.
            let (bx, by) = (x.bounds.x, x.bounds.y);
            let r = Rect::new(bx + b.0, by + b.1, b.2 - b.0, b.3 - b.1).meet(&doc.buf.full());
            for y in r.y..r.y + r.h {
                for xx in r.x..r.x + r.w {
                    let p = doc.buf.before(xx, y);
                    doc.buf.put(xx, y, p);
                }
            }
            if let Some(area) = x.area {
                lasso::clear(&mut doc.buf, area.meet(&r), x.shape.as_ref());
            }
            let mut part = Img::new(r.w.max(0), r.h.max(0));
            for y in 0..part.h {
                let from = (((r.y - by + y) * img.w + r.x - bx) * 4) as usize;
                let to = (y * part.w * 4) as usize;
                part.d[to..to + (part.w * 4) as usize].copy_from_slice(&img.d[from..from + (part.w * 4) as usize]);
            }
            lasso::stamp(&mut doc.buf, &part, r.x, r.y);
            return;
        }
        x.drawn = Some(pose);
        doc.buf.revert();
        doc.buf.begin();
        if x.left_alone(&doc.buf) {
            // Clearing a soft-edged piece and stamping it back would not give the pixels back (1 - c + c²).
            return;
        }
        if let Some(area) = x.area {
            lasso::clear(&mut doc.buf, area, x.shape.as_ref());
        }
        if x.liq_img.is_none() {
            x.liq_img = x.liq.as_ref().map(|f| warp::liquify(&x.src, f, x.smooth));
        }
        let img = if x.liq.is_some() { x.liq_img.as_ref().unwrap_or(&x.src) } else { &x.src };
        if x.untransformed() {
            // Laid as it is (what `lasso::transform` would make of it, without the copy), so a part drawn again
            // after a Liquify dab matches.
            let (px, py) = ((x.c.0 - img.w as f32 / 2.0).round() as i32, (x.c.1 - img.h as f32 / 2.0).round() as i32);
            lasso::stamp(&mut doc.buf, img, px, py);
            x.bounds = Rect::new(px, py, img.w, img.h);
            return;
        }
        let (made, px, py) = x.render(img, (doc.buf.w, doc.buf.h));
        lasso::stamp(&mut doc.buf, &made, px, py);
        x.bounds = Rect::new(px, py, made.w, made.h);
    }

    /// Keeps what was drawn, as one undo step, and selects the result: the selection's own shape, moved and
    /// reshaped with the piece.
    pub(super) fn xform_commit(&mut self, doc: &mut Doc) {
        self.xform_paint(doc);
        let Some(x) = self.pick.xform.take() else { return };
        if let Some(area) = x.area.filter(|_| x.whole) {
            // Its picture is laid anew where the box is, from the canvas it comes from.
            // The pixels were put back when the box is where it was opened.
            if x.moved() {
                doc.stack.place_linked(&mut doc.buf, |l| {
                    l.smooth = x.smooth;
                    l.place(|p| x.carried(area, p));
                });
                Self::mark_changed(doc);
            }
            doc.buf.end_quiet();
            // Nothing was selected before the box opened.
            self.take_sel_edit(doc.id);
            self.status.clear();
            return;
        }
        let wrote = doc.buf.end();
        // The selection as it was before the box opened (its edit, recorded when the box opened): with pixels
        // written it rides on the transform's own step, otherwise it is filed as a selection step.
        let pending = self.take_sel_edit(doc.id);
        let before = pending.clone().unwrap_or((x.area, x.shape.clone()));
        let shape = x.moved_shape((doc.buf.w, doc.buf.h));
        let after: super::selection::SelState = (shape.as_ref().map(|s| s.area), shape.clone());
        if wrote {
            doc.stack.wrote_moving(super::aids::Aid::Selection(before), super::aids::Aid::Selection(after));
            Self::mark_changed(doc);
        } else if let Some(before) = pending {
            self.edit_aid(doc.id, super::aids::Aid::Selection(before));
        }
        self.pick.shape = shape;
        self.pick.sel = self.pick.shape.as_ref().map(|s| s.area);
        self.status.clear();
    }

    /// Liquify keeps working while the brush is held still (Twirl, Pinch, Bloat, Restore); called every frame.
    pub(super) fn xform_tick(&mut self, ctx: &egui::Context) {
        let (kind, size, strength) = (self.opts.liq_kind, self.opts.liq_size, self.opts.liq_strength);
        let Some(x) = self.pick.xform.as_mut() else { return };
        if kind == Liq::Push || !matches!(x.held.as_ref().map(|h| h.grab), Some(Grab::Liquify)) {
            return;
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let (at, rev) = (x.liq_last, x.liq_rev);
        x.liq_dab(at, at, kind, size, strength * LIQ_DAB * LIQ_PER_SECOND * dt, rev);
        ctx.request_repaint();
    }

    /// Notes a finished change of the box as an undo step; called every frame.
    pub(super) fn xform_settle(&mut self, pointer_down: bool) {
        if let Some(x) = self.pick.xform.as_mut() {
            let busy = pointer_down || x.held.is_some();
            let now = x.pose();
            x.hist.settle(now, busy);
            x.free_liq();
        }
    }

    /// Ctrl+Z while the box is up: one change back, or the cancel when nothing is left.
    pub(super) fn xform_undo(&mut self, doc: &mut Doc) {
        let Some(x) = self.pick.xform.as_mut() else { return };
        if !x.step(true) {
            self.xform_cancel(doc);
        }
    }

    pub(super) fn xform_redo(&mut self) {
        let Some(x) = self.pick.xform.as_mut() else { return };
        x.step(false);
    }

    /// Puts the layer back as it was before Ctrl+T.
    pub(super) fn xform_cancel(&mut self, doc: &mut Doc) {
        let Some(x) = self.pick.xform.take() else { return };
        // Cancel, not revert: the open stroke must go, or the next undo is a step that changes nothing.
        doc.buf.cancel();
        // The selection goes back to how it was before the box opened, and so makes no step.
        (self.pick.sel, self.pick.shape) = self.take_sel_edit(doc.id).unwrap_or((x.area, x.shape));
        self.status.clear();
    }

    /// Ends the transform when the canvas, the layer or the tool changed under it.
    pub(super) fn xform_check(&mut self, doc: Option<&mut Doc>) {
        let Some(x) = &self.pick.xform else { return };
        match doc {
            Some(d) if d.id == x.doc && d.stack.active == x.layer && (self.tool == x.tool || x.held.is_some()) => {}
            Some(d) if d.id == x.doc && d.stack.active == x.layer => self.xform_commit(d),
            Some(d) if d.id == x.doc => self.pick.xform = None,
            // Its canvas is no longer the one shown: the piece is kept there, as its own undo step.
            _ => {
                let id = x.doc;
                match self.canvases.docs.remove(&id) {
                    Some(mut other) => {
                        // Its selection belongs to that canvas, not to the one shown.
                        let shown = (self.pick.sel, self.pick.shape.take());
                        self.xform_commit(&mut other);
                        self.canvases.docs.insert(id, other);
                        match self.pick.sel {
                            Some(sel) => self.pick.sels.insert(id, (sel, self.pick.shape.take())),
                            None => self.pick.sels.remove(&id),
                        };
                        (self.pick.sel, self.pick.shape) = shown;
                    }
                    None => self.pick.xform = None,
                }
            }
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
impl Xform {
    /// Pulls the handle `k` to the canvas point `to`, as a drag would.
    pub(super) fn pull_for_test(&mut self, k: (i32, i32), to: (f32, f32)) {
        let h = Held {
            grab: Grab::Scale(k.0, k.1),
            c: self.c,
            scale: self.scale,
            deg: self.deg,
            quad: self.quad,
            mesh: self.mesh,
            at: self.handle(k),
        };
        self.drag(&h, to, false, false);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/transform/tests.rs"]
mod tests;
