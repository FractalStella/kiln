//! Free transform (QA-0092, QA-0163, QA-0158): Ctrl+T lifts the selection (or the drawn part of the layer) into a box
//! with handles, as in other raster programs. Drag a corner or an edge to resize, the inside to move, just outside to
//! turn; Enter or a click away applies, Esc cancels. The layer is redrawn from the lifted piece on every change, inside
//! one undo step. A picture imported as a layer starts here too, so it can be placed and sized before it stays.
use super::buf::Rect;
use super::lasso;
use super::ops::Img;
use super::{Doc, Paint, Tool};
use eframe::egui::{self, Pos2, vec2};

/// The eight handles: which side each one pulls, as (x, y) in -1, 0 or 1.
const HANDLES: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
/// How close, in screen pixels, a press must be to a handle, and how far outside the box it still turns.
const GRAB: f32 = 14.0;
const TURN_REACH: f32 = 48.0;
/// How far outside each corner, in screen pixels, its round turn handle sits (QA-0212), and that handle's radius.
const TURN_OUT: f32 = 20.0;
const TURN_HANDLE_R: f32 = 6.0;
const MIN_SCALE: f32 = 0.02;
/// Width of a number in the tool bar while the box is up.
const VALUE_W: f32 = 74.0;

#[derive(Clone, Copy)]
enum Grab {
    Move,
    Turn,
    Scale(i32, i32),
}

/// What a drag started from: the box as it was and where the pointer pressed.
struct Held {
    grab: Grab,
    c: (f32, f32),
    scale: (f32, f32),
    deg: f32,
    at: (f32, f32),
}

/// A piece being transformed. `area` and `shape` are where it came from, cleared from the layer under it; an
/// imported picture has no source.
pub struct Xform {
    doc: u32,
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
    held: Option<Held>,
    dirty: bool,
    bounds: Rect,
    hist: Hist,
}

/// The box as one undo step sees it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub c: (f32, f32),
    pub scale: (f32, f32),
    pub deg: f32,
    pub smooth: bool,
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
    pub fn forward(&mut self, now: Pose) -> Option<Pose> {
        let next = self.future.pop()?;
        self.past.push(now);
        self.last = Some(next);
        Some(next)
    }
}

fn turn(v: (f32, f32), deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

impl Xform {
    fn pose(&self) -> Pose {
        Pose { c: self.c, scale: self.scale, deg: self.deg, smooth: self.smooth }
    }
    fn set_pose(&mut self, p: Pose) {
        self.c = p.c;
        self.scale = p.scale;
        self.deg = p.deg;
        self.smooth = p.smooth;
        self.dirty = true;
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
        [self.at((-hw, -hh)), self.at((hw, -hh)), self.at((hw, hh)), self.at((-hw, hh))]
    }
    pub fn handle(&self, k: (i32, i32)) -> (f32, f32) {
        let (hw, hh) = self.half();
        self.at((k.0 as f32 * hw, k.1 as f32 * hh))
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
        if let Some(k) = HANDLES.iter().find(|k| dist(self.handle(**k)) <= GRAB) {
            return Some(Grab::Scale(k.0, k.1));
        }
        if CORNERS.iter().any(|k| dist(self.turn_handle(*k, TURN_OUT / zoom)) <= GRAB) {
            return Some(Grab::Turn);
        }
        let (l, (hw, hh)) = (self.local(at), self.half());
        let out = ((l.0.abs() - hw).max(0.0).powi(2) + (l.1.abs() - hh).max(0.0).powi(2)).sqrt() * zoom;
        if l.0.abs() <= hw && l.1.abs() <= hh {
            Some(Grab::Move)
        } else if out <= TURN_REACH {
            Some(Grab::Turn)
        } else {
            None
        }
    }
    fn flip(&mut self, horizontal: bool) {
        if horizontal {
            super::ops::flip_h(&mut self.src);
        } else {
            self.src = super::ops::flip_v(&self.src);
        }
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
            Grab::Scale(kx, ky) => {
                let (w0, h0) = (self.src.w as f32 * h.scale.0, self.src.h as f32 * h.scale.1);
                let q = turn((p.0 - h.c.0, p.1 - h.c.1), -h.deg);
                let size = |k: i32, q: f32, full: f32| -> f32 {
                    if k == 0 {
                        full
                    } else if alt {
                        (q * k as f32 * 2.0).max(1.0)
                    } else {
                        ((q + k as f32 * full / 2.0) * k as f32).max(1.0)
                    }
                };
                let (mut w, mut hh) = (size(kx, q.0, w0), size(ky, q.1, h0));
                if shift && kx != 0 && ky != 0 {
                    let r = (w / w0).max(hh / h0);
                    (w, hh) = (w0 * r, h0 * r);
                }
                let off = |k: i32, new: f32, old: f32| if k == 0 || alt { 0.0 } else { k as f32 * (new - old) / 2.0 };
                let c = turn((off(kx, w, w0), off(ky, hh, h0)), h.deg);
                self.c = (h.c.0 + c.0, h.c.1 + c.1);
                self.scale = ((w / self.src.w as f32).max(MIN_SCALE), (hh / self.src.h as f32).max(MIN_SCALE));
            }
        }
        self.dirty = true;
    }
}

impl Paint {
    /// Ctrl+T: lifts the selection (the drawn part of the layer when nothing is selected) into the transform box.
    pub(super) fn start_transform(&mut self, doc: &mut Doc) {
        if self.xform.is_some() {
            self.xform_commit(doc);
        }
        if self.refuse_folder(doc) {
            return;
        }
        let layer = &doc.stack.list[doc.stack.active];
        if layer.refuses_paint() || layer.lock_pos {
            self.status = "This layer is locked: unlock it in the Layers panel to transform it".into();
            return;
        }
        if self.sel.is_none() {
            let Some(drawn) = doc.buf.drawn_area() else {
                crate::modules::notify(crate::modules::Level::Info, "Nothing to transform: draw on this layer or select an area first");
                return;
            };
            self.shape = None;
            self.sel = Some(drawn);
        }
        let Some(area) = self.sel else { return };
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
        if !matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand) {
            self.tool = Tool::Select;
            self.spring = None;
        }
        self.float = None;
        self.drag = None;
        doc.buf.guard = None;
        doc.buf.lock_alpha = false;
        self.props_open = true;
        self.status = "Transform: drag a handle to resize, the inside to move, just outside to turn. Enter applies, Esc cancels".into();
        self.xform = Some(Xform {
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
            held: None,
            dirty: true,
            bounds: Rect::new(0, 0, 0, 0),
            hist: Hist::default(),
        });
        self.sel = None;
        self.xform_paint(doc);
    }

    /// Redraws the layer from the lifted piece when the box changed.
    pub(super) fn xform_paint(&mut self, doc: &mut Doc) {
        let Some(x) = self.xform.as_mut().filter(|x| x.dirty) else { return };
        x.dirty = false;
        doc.buf.revert();
        doc.buf.begin();
        if let Some(area) = x.area {
            lasso::clear(&mut doc.buf, area, x.shape.as_ref());
        }
        let made = lasso::transform(&x.src, x.deg, x.scale.0, x.scale.1, x.smooth);
        let (px, py) = ((x.c.0 - made.w as f32 / 2.0).round() as i32, (x.c.1 - made.h as f32 / 2.0).round() as i32);
        lasso::stamp(&mut doc.buf, &made, px, py);
        x.bounds = Rect::new(px, py, made.w, made.h);
    }

    /// Keeps what was drawn, as one undo step, and selects the result.
    pub(super) fn xform_commit(&mut self, doc: &mut Doc) {
        self.xform_paint(doc);
        let Some(x) = self.xform.take() else { return };
        if doc.buf.end() {
            doc.stack.wrote();
            Self::mark_changed(doc);
        }
        self.shape = None;
        self.sel = Some(x.bounds.clip(doc.buf.w, doc.buf.h)).filter(|r| !r.is_empty());
        self.status.clear();
    }

    /// Notes a finished change of the box as an undo step; called every frame.
    pub(super) fn xform_settle(&mut self, pointer_down: bool) {
        if let Some(x) = self.xform.as_mut() {
            let busy = pointer_down || x.held.is_some();
            let now = x.pose();
            x.hist.settle(now, busy);
        }
    }

    /// Ctrl+Z while the box is up: one change back, or the cancel when nothing is left.
    pub(super) fn xform_undo(&mut self, doc: &mut Doc) {
        self.xform_settle(false);
        let Some(x) = self.xform.as_mut() else { return };
        x.held = None;
        let now = x.pose();
        match x.hist.back(now) {
            Some(p) => x.set_pose(p),
            None => self.xform_cancel(doc),
        }
    }

    pub(super) fn xform_redo(&mut self) {
        self.xform_settle(false);
        let Some(x) = self.xform.as_mut() else { return };
        x.held = None;
        let now = x.pose();
        if let Some(p) = x.hist.forward(now) {
            x.set_pose(p);
        }
    }

    /// Puts the layer back as it was before Ctrl+T.
    pub(super) fn xform_cancel(&mut self, doc: &mut Doc) {
        let Some(x) = self.xform.take() else { return };
        doc.buf.revert();
        self.sel = x.area;
        self.shape = x.shape;
        self.status.clear();
    }

    /// Ends the transform when the canvas, the layer or the tool changed under it.
    pub(super) fn xform_check(&mut self, doc: Option<&mut Doc>) {
        let Some(x) = &self.xform else { return };
        match doc {
            Some(d) if d.id == x.doc && d.stack.active == x.layer && (self.tool == x.tool || x.held.is_some()) => {}
            Some(d) if d.id == x.doc && d.stack.active == x.layer => self.xform_commit(d),
            _ => self.xform = None,
        }
    }

    /// The pointer the box asks for at screen point `pos`: what a drag there would do, or what the held drag does.
    pub(super) fn xform_cursor(&self, pos: Pos2) -> Option<super::cursor::Look> {
        let x = self.xform.as_ref()?;
        let grab = match &x.held {
            Some(h) => h.grab,
            None => x.grab_at(self.to_texel_f(pos), self.zoom)?,
        };
        let centre = self.to_screen(x.c.0, x.c.1);
        Some(match grab {
            Grab::Move => super::cursor::Look::Move,
            Grab::Turn => super::cursor::Look::Rotate,
            Grab::Scale(kx, ky) => {
                let h = x.handle((kx, ky));
                super::cursor::Look::Resize((self.to_screen(h.0, h.1) - centre).angle())
            }
        })
    }

    /// One pointer event while the box is up. True when the box used it.
    pub(super) fn xform_event(&mut self, e: &egui::Event, doc: &mut Doc, inside: bool, space: bool, mods: egui::Modifiers) -> bool {
        let Some(held) = self.xform.as_ref().map(|x| x.held.is_some()) else { return false };
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if inside && !space => {
                let at = self.to_texel_f(*pos);
                let Some(x) = self.xform.as_ref() else { return false };
                let grab = x.grab_at(at, self.zoom);
                match grab {
                    Some(grab) => {
                        let x = self.xform.as_mut().unwrap();
                        x.held = Some(Held { grab, c: x.c, scale: x.scale, deg: x.deg, at });
                    }
                    None => self.xform_commit(doc),
                }
                true
            }
            egui::Event::PointerMoved(pos) if held => {
                let p = self.to_texel_f(*pos);
                let (alt, shift) = (mods.alt, mods.shift);
                let x = self.xform.as_mut().unwrap();
                let h = x.held.take().unwrap();
                x.drag(&h, p, alt, shift);
                x.held = Some(h);
                true
            }
            egui::Event::PointerButton { pressed: false, .. } if held => {
                self.xform.as_mut().unwrap().held = None;
                true
            }
            _ => false,
        }
    }

    /// The box and its handles over the canvas.
    pub(super) fn xform_draw(&self, painter: &egui::Painter) {
        let Some(x) = &self.xform else { return };
        let mut pts: Vec<Pos2> = x.corners().iter().map(|p| self.to_screen(p.0, p.1)).collect();
        pts.push(pts[0]);
        painter.add(egui::Shape::line(pts.clone(), egui::Stroke::new(4.0, crate::theme::BACKGROUND)));
        painter.add(egui::Shape::line(pts, egui::Stroke::new(2.0, crate::theme::ACCENT)));
        for k in HANDLES {
            let c = self.to_screen(x.handle(k).0, x.handle(k).1);
            let r = egui::Rect::from_center_size(c, vec2(14.0, 14.0));
            painter.rect_filled(r, 2.0, crate::theme::TEXT);
            painter.rect_stroke(r, 2.0, egui::Stroke::new(2.0, crate::theme::ACCENT), egui::StrokeKind::Outside);
        }
        for k in CORNERS {
            let t = x.turn_handle(k, TURN_OUT / self.zoom);
            let c = self.to_screen(t.0, t.1);
            painter.circle_filled(c, TURN_HANDLE_R + 1.0, crate::theme::BACKGROUND);
            painter.circle_filled(c, TURN_HANDLE_R, crate::theme::TEXT);
            super::cursor::turn_arrow(painter, c, TURN_HANDLE_R * 0.55, crate::theme::BACKGROUND);
        }
    }

    /// The tool bar's values while the box is up: where it is, its size in percent and its turn.
    pub(super) fn xform_values(&mut self, ui: &mut egui::Ui) {
        let Some(x) = self.xform.as_mut() else { return };
        let (w, h) = (x.src.w as f32 * x.scale.0, x.src.h as f32 * x.scale.1);
        let (mut left, mut top) = (x.c.0 - w / 2.0, x.c.1 - h / 2.0);
        let (mut sw, mut sh) = (x.scale.0 * 100.0, x.scale.1 * 100.0);
        let mut deg = x.deg;
        let mut changed = false;
        let mut num = |ui: &mut egui::Ui, v: &mut f32, pre: &str, suf: &str, tip: &str| {
            changed |= ui
                .add_sized(
                    [VALUE_W, crate::theme::size::CONTROL],
                    crate::theme::drag_value(v).prefix(pre).suffix(suf).max_decimals(0).speed(1.0),
                )
                .on_hover_text(tip)
                .changed();
        };
        num(ui, &mut left, "X ", "", "Left edge of the box, in canvas pixels");
        num(ui, &mut top, "Y ", "", "Top edge of the box, in canvas pixels");
        num(ui, &mut sw, "W ", " %", "Width of the piece, in percent of its own size");
        num(ui, &mut sh, "H ", " %", "Height of the piece, in percent of its own size");
        let (r, _) = ui.allocate_exact_size(vec2(crate::theme::size::ICON, crate::theme::size::CONTROL), egui::Sense::hover());
        crate::theme::glyph(ui.painter(), "rotate", r.center(), crate::theme::TEXT_SECONDARY);
        num(ui, &mut deg, "", "°", "Turn, in degrees (drag a round handle outside a corner)");
        if changed {
            x.scale = ((sw / 100.0).max(MIN_SCALE), (sh / 100.0).max(MIN_SCALE));
            let (w, h) = (x.src.w as f32 * x.scale.0, x.src.h as f32 * x.scale.1);
            x.c = (left + w / 2.0, top + h / 2.0);
            x.deg = (deg + 180.0).rem_euclid(360.0) - 180.0;
            x.dirty = true;
        }
    }

    /// The tool bar's switches while the box is up: flip the piece either way.
    pub(super) fn xform_switches(&mut self, ui: &mut egui::Ui) {
        use crate::theme::GROUP_5;
        let Some(x) = self.xform.as_mut() else { return };
        if crate::theme::segmented(
            ui,
            &mut x.smooth,
            &[(true, "Smooth", "Smooth resampling, for painted pictures"), (false, "Pixel", "Hard pixels, for pixel art")],
        ) {
            x.dirty = true;
        }
        if crate::theme::btn_icon(ui, "mirror", GROUP_5, "Flip horizontally").on_hover_text("Mirror the piece left to right").clicked() {
            x.flip(true);
        }
        if crate::theme::btn_icon(ui, "rotate", GROUP_5, "Flip vertically").on_hover_text("Mirror the piece top to bottom").clicked() {
            x.flip(false);
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
impl Xform {
    /// Pulls the handle `k` to the canvas point `to`, as a drag would.
    pub(super) fn pull_for_test(&mut self, k: (i32, i32), to: (f32, f32)) {
        let h = Held { grab: Grab::Scale(k.0, k.1), c: self.c, scale: self.scale, deg: self.deg, at: self.handle(k) };
        self.drag(&h, to, false, false);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/transform/tests.rs"]
mod tests;
