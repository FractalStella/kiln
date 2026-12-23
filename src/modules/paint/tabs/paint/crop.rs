//! The Crop tool: a frame dragged over the canvas and adjusted by its sides, corners or inside, with the part that goes
//! shaded. Apply (Enter) in the tool bar cuts every layer to it, Cancel (Esc) drops it. Also Trim, which cuts to what
//! is drawn. Both go through `crop_to`, like Crop to selection.
use super::cursor::Look;
use super::transform::{HANDLES, handle_box};
use super::*;

/// How close to a handle, on screen, a press takes it.
const GRAB: f32 = 14.0;
/// How dark the part outside the frame gets.
const SHADE: u8 = 150;

/// The frame, in whole canvas pixels, always inside the canvas.
pub struct Crop {
    doc: u32,
    /// The canvas size it was drawn on: any change of it (undo, resize) drops the frame.
    size: (i32, i32),
    pub r: Rect,
    grip: Option<Grip>,
}

/// What a drag changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// A new frame, from this corner.
    New((f32, f32)),
    /// A handle: which side or corner (-1, 0 or 1 across and down), and the frame when it was taken.
    Handle((i32, i32), Rect),
    /// The whole frame, taken at this point.
    Move((f32, f32), Rect),
}

/// The frame from corner `a` to `b`, cut to a `w` by `h` canvas; `square` makes both sides the longer one, as far as
/// the canvas has room.
fn span(a: (f32, f32), b: (f32, f32), square: bool, (w, h): (i32, i32)) -> Rect {
    let inside = |v: f32, top: i32| (v.round() as i32).clamp(0, top);
    let (ax, ay) = (inside(a.0, w), inside(a.1, h));
    let (mut bx, mut by) = (inside(b.0, w), inside(b.1, h));
    if square {
        let room = |from: i32, to: i32, top: i32| if to < from { from } else { top - from };
        let side = (bx - ax).abs().max((by - ay).abs()).min(room(ax, bx, w)).min(room(ay, by, h));
        bx = if bx < ax { ax - side } else { ax + side };
        by = if by < ay { ay - side } else { ay + side };
    }
    Rect::new(ax.min(bx), ay.min(by), (bx - ax).abs(), (by - ay).abs())
}

/// The frame while `grip` is dragged to `at`.
pub fn dragged(grip: Grip, at: (f32, f32), square: bool, size: (i32, i32)) -> Rect {
    match grip {
        Grip::New(from) => span(from, at, square, size),
        Grip::Move(from, r) => {
            let slide = |start: i32, by: f32, len: i32, top: i32| (start + by.round() as i32).clamp(0, (top - len).max(0));
            Rect { x: slide(r.x, at.0 - from.0, r.w, size.0), y: slide(r.y, at.1 - from.1, r.h, size.1), ..r }
        }
        Grip::Handle((kx, ky), r) => {
            let (left, top, right, bottom) = (r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32);
            // The far side stays; a side handle leaves the other direction as it was.
            let ((ax, bx), (ay, by)) = (
                match kx {
                    0 => (left, right),
                    k => (if k < 0 { right } else { left }, at.0),
                },
                match ky {
                    0 => (top, bottom),
                    k => (if k < 0 { bottom } else { top }, at.1),
                },
            );
            span((ax, ay), (bx, by), square && kx != 0 && ky != 0, size)
        }
    }
}

/// Where handle `k` of `r` is, in canvas pixels.
fn spot(r: Rect, k: (i32, i32)) -> (f32, f32) {
    let along = |start: i32, len: i32, k: i32| start as f32 + len as f32 * (k + 1) as f32 / 2.0;
    (along(r.x, r.w, k.0), along(r.y, r.h, k.1))
}

impl Paint {
    /// Drops a frame that no longer fits: another tool, canvas or canvas size.
    pub(super) fn crop_upkeep(&mut self, d: &Doc, held: bool) {
        let fits = |c: &Crop| self.tool == Tool::Crop && c.doc == d.id && c.size == (d.buf.w, d.buf.h);
        if self.pick.crop.as_ref().is_some_and(|c| !fits(c)) {
            self.pick.crop = None;
        }
        // A release that never came (let go outside the window) still ends the drag.
        if !held {
            self.crop_release();
        }
    }

    fn crop_release(&mut self) -> bool {
        let Some(c) = &mut self.pick.crop else { return false };
        let was = c.grip.take().is_some();
        if c.r.is_empty() {
            self.pick.crop = None;
        }
        was
    }

    /// The handle under the screen point `p`.
    fn crop_handle(&self, p: Pos2) -> Option<(i32, i32)> {
        let r = self.pick.crop.as_ref()?.r;
        let far = |k: &(i32, i32)| {
            let s = spot(r, *k);
            self.to_screen(s.0, s.1).distance(p)
        };
        HANDLES.into_iter().filter(|k| far(k) <= GRAB).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The frame's part of a canvas event; `inside` is whether a press may start on the canvas. True when used.
    pub(super) fn crop_event(&mut self, e: &egui::Event, d: &Doc, inside: bool, shift: bool) -> bool {
        if self.tool != Tool::Crop || self.pick.xform.is_some() || self.live.is_some() || self.drag.is_some() {
            return false;
        }
        let size = (d.buf.w, d.buf.h);
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if inside => {
                let (_, at) = self.snapped(d, self.to_texel(*pos), self.to_texel_f(*pos), None);
                let within = |r: Rect| r.contains(at.0.floor() as i32, at.1.floor() as i32);
                let (grip, r) = match (self.crop_handle(*pos), self.pick.crop.as_ref().map(|c| c.r)) {
                    (Some(k), Some(r)) => (Grip::Handle(k, r), r),
                    (None, Some(r)) if within(r) => (Grip::Move(at, r), r),
                    _ => (Grip::New(at), Rect::default()),
                };
                self.pick.crop = Some(Crop { doc: d.id, size, r, grip: Some(grip) });
                true
            }
            egui::Event::PointerMoved(pos) => {
                let (_, at) = self.snapped(d, self.to_texel(*pos), self.to_texel_f(*pos), None);
                let Some((c, grip)) = self.pick.crop.as_mut().and_then(|c| c.grip.map(|g| (c, g))) else { return false };
                let r = dragged(grip, at, shift, size);
                // Pushed flat against its far side, a frame keeps its last size; a new one may still be a point.
                if !r.is_empty() || matches!(grip, Grip::New(_)) {
                    c.r = r;
                }
                true
            }
            egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: false, .. } => self.crop_release(),
            // The other button does nothing with this tool, rather than starting an empty stroke.
            egui::Event::PointerButton { button: egui::PointerButton::Secondary, .. } => inside,
            _ => false,
        }
    }

    pub(super) fn crop_draw(&self, painter: &egui::Painter, d: &Doc) {
        let Some(c) = &self.pick.crop else { return };
        let (w, h) = (d.buf.w as f32, d.buf.h as f32);
        let (x0, y0, x1, y1) = (c.r.x as f32, c.r.y as f32, (c.r.x + c.r.w) as f32, (c.r.y + c.r.h) as f32);
        // Corners go through `to_screen` one by one, so the frame turns with the view.
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|p| self.to_screen(p.0, p.1)).to_vec();
        let shade = crate::theme::a(crate::theme::BACKGROUND, SHADE);
        for (ax, ay, bx, by) in [(0.0, 0.0, w, y0), (0.0, y1, w, h), (0.0, y0, x0, y1), (x1, y0, w, y1)] {
            if bx > ax && by > ay {
                painter.add(egui::Shape::convex_polygon(quad(ax, ay, bx, by), shade, EStroke::NONE));
            }
        }
        painter.add(egui::Shape::closed_line(quad(x0, y0, x1, y1), EStroke::new(3.0, crate::theme::BACKGROUND)));
        painter.add(egui::Shape::closed_line(quad(x0, y0, x1, y1), EStroke::new(1.5, crate::theme::ACCENT)));
        for k in HANDLES {
            let s = spot(c.r, k);
            handle_box(painter, self.to_screen(s.0, s.1));
        }
    }

    /// The pointer over the frame: an arrow over a handle, the move cross inside it.
    pub(super) fn crop_cursor(&self, at: Pos2) -> Option<Look> {
        let r = self.pick.crop.as_ref()?.r;
        if let Some(k) = self.crop_handle(at) {
            let (s, mid) = (spot(r, k), spot(r, (0, 0)));
            return Some(Look::Resize((self.to_screen(s.0, s.1) - self.to_screen(mid.0, mid.1)).angle()));
        }
        let p = self.to_texel(at);
        r.contains(p.0, p.1).then_some(Look::Move)
    }

    /// The tool bar's values: the frame's place and size in pixels, to type.
    pub(super) fn crop_values(&mut self, ui: &mut egui::Ui) {
        // A frame being started has no size yet, and the fields would give it one.
        let Some(c) = self.pick.crop.as_mut().filter(|c| !c.r.is_empty()) else { return };
        let (w, h) = c.size;
        let r = &mut c.r;
        tool_bar::number(ui, &mut r.x, 0..=w - r.w, "X ", "", "Left edge of the frame, in canvas pixels");
        tool_bar::number(ui, &mut r.y, 0..=h - r.h, "Y ", "", "Top edge of the frame, in canvas pixels");
        tool_bar::number(ui, &mut r.w, 1..=w - r.x, "W ", " px", "Width of the frame (Shift while dragging keeps it square)");
        tool_bar::number(ui, &mut r.h, 1..=h - r.y, "H ", " px", "Height of the frame (Shift while dragging keeps it square)");
    }

    pub(super) fn crop_commit(&mut self, d: &mut Doc) {
        if let Some(c) = self.pick.crop.take() {
            self.crop_to(d, c.r, "Crop");
        }
    }

    /// Cuts every layer, mask and the picture to `r`, as one undo step called `label`.
    pub(super) fn crop_to(&mut self, d: &mut Doc, r: Rect, label: &'static str) {
        let r = r.clip(d.buf.w, d.buf.h);
        if r.is_empty() || r == d.buf.full() {
            return;
        }
        self.reshape_canvas(d, ("fit", label), Some(((1.0, 1.0), (-r.x, -r.y))), move |i| ops::crop_rect(i, r));
    }

    /// Cuts the see-through edges off: the canvas becomes as big as what shows on it.
    pub(super) fn trim(&mut self, d: &mut Doc) {
        // The picture itself, even while the canvas shows a mask in grey.
        let mask_view = std::mem::take(&mut d.stack.mask_view);
        let px = d.stack.flat(&d.buf);
        d.stack.mask_view = mask_view;
        match PixBuf::new(d.buf.w, d.buf.h, px).drawn_area() {
            None => self.status = "Nothing to trim: the canvas is empty".into(),
            Some(r) if r == d.buf.full() => self.status = "Nothing to trim: the picture reaches every edge".into(),
            Some(r) => self.crop_to(d, r, "Trim"),
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/crop/tests.rs"]
mod tests;
