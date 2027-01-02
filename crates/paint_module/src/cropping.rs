//! The Crop tool: a frame that is dragged over the canvas, and what is outside it in the shade. Nothing is cut until it is
//! applied.
use crate::module::Paint;
use crate::moving::draw_handles;
use crate::place::{GRAB, HANDLES};
use crate::points::Point;
use egui::{Pos2, Rect, Shape, Stroke, Ui, ViewportId, pos2};
use kiln_controls::Number;
use kiln_layers::{Area, Reshape};
use kiln_look::colours::{SHADOW, faded};
use kiln_nodes::board::Place;
use kiln_panels::bar::Pending;
use kiln_window::Requests;
use kiln_work::board::Sheet;
use kiln_work::canvas::View;

/// How dark it is outside the frame, of 255.
const SHADE: u8 = 150;

/// The frame, in whole pixels of a canvas and never past it.
pub(crate) struct Frame {
    pub canvas: Place,
    window: ViewportId,
    /// How large the canvas was. When that changes, the frame goes.
    size: [u32; 2],
    pub area: Area,
    grip: Option<Grip>,
}

/// What a drag does with the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// Draws a new one from this corner.
    New([f32; 2]),
    /// Pulls these sides, from the frame as it was.
    Pull([i32; 2], Area),
    /// Moves it, from where it was held.
    Move([f32; 2], Area),
}

/// The frame from one corner to another, inside a canvas. A `square` one has both sides as long as the longer one, as far as there
/// is room.
fn span(from: [f32; 2], to: [f32; 2], square: bool, size: [u32; 2]) -> Area {
    let inside = |at: [f32; 2]| [0, 1].map(|n| (at[n].round() as i32).clamp(0, size[n] as i32));
    let (from, mut to) = (inside(from), inside(to));
    if square {
        let room = [0, 1].map(|n| if to[n] < from[n] { from[n] } else { size[n] as i32 - from[n] });
        let long = [0, 1].map(|n| (to[n] - from[n]).abs());
        let side = long[0].max(long[1]).min(room[0]).min(room[1]);
        to = [0, 1].map(|n| if to[n] < from[n] { from[n] - side } else { from[n] + side });
    }
    Area::new(from[0].min(to[0]), from[1].min(to[1]), (to[0] - from[0]).abs(), (to[1] - from[1]).abs())
}

/// The frame when it is dragged to a place.
pub fn dragged(grip: Grip, to: [f32; 2], square: bool, size: [u32; 2]) -> Area {
    match grip {
        Grip::New(from) => span(from, to, square, size),
        Grip::Move(from, was) => {
            let (at, sides) = ([was.x, was.y], [was.w, was.h]);
            let [x, y] = [0, 1].map(|n| (at[n] + (to[n] - from[n]).round() as i32).clamp(0, (size[n] as i32 - sides[n]).max(0)));
            Area { x, y, ..was }
        }
        Grip::Pull(way, was) => {
            let (first, last) = ([was.x, was.y], was.end());
            // The far side stays, and a side leaves the other direction as it was.
            let ends = [0, 1].map(|n| match way[n] {
                0 => [first[n] as f32, last[n] as f32],
                way => [if way < 0 { last[n] } else { first[n] } as f32, to[n]],
            });
            let is_corner = way[0] != 0 && way[1] != 0;
            span([ends[0][0], ends[1][0]], [ends[0][1], ends[1][1]], square && is_corner, size)
        }
    }
}

impl Frame {
    /// Where a handle is on screen.
    fn handle(&self, view: &View, way: [i32; 2]) -> Pos2 {
        let (at, sides) = ([self.area.x, self.area.y], [self.area.w, self.area.h]);
        let [x, y] = [0, 1].map(|n| at[n] as f32 + sides[n] as f32 * (way[n] + 1) as f32 / 2.0);
        view.to_screen(pos2(x, y))
    }

    /// The handle at a place on screen.
    pub fn handle_at(&self, view: &View, at: Pos2) -> Option<[i32; 2]> {
        let far = |way: &[i32; 2]| self.handle(view, *way).distance(at);
        HANDLES.into_iter().filter(|way| far(way) <= GRAB).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Which way on screen a handle pulls.
    pub fn way(&self, view: &View, way: [i32; 2]) -> egui::Vec2 {
        (self.handle(view, way) - self.handle(view, [0, 0])).normalized()
    }

    /// The handle that is held.
    pub fn held(&self) -> Option<Grip> {
        self.grip
    }
}

impl Paint {
    /// The frame on a canvas.
    pub(crate) fn frame_on(&self, canvas: Place) -> Option<&Frame> {
        self.frame.as_ref().filter(|frame| frame.canvas == canvas)
    }

    pub(crate) fn press_frame(&mut self, canvas: Place, sheet: &Sheet, point: &Point) -> bool {
        let Some(size) = self.canvases.get(&canvas).map(|sheets| sheets.painting.layers().size()) else { return false };
        let at: [f32; 2] = self.lines(canvas, sheet.view.zoom).end(point.pen.at, None).at.into();
        let frame = self.frame.take().filter(|frame| frame.canvas == canvas && frame.size == size);
        let is_in = |frame: &Frame| frame.area.contains(at.map(|at| at.floor() as i32));
        let (grip, area) = match frame {
            Some(frame) => match frame.handle_at(&sheet.view, point.at) {
                Some(way) => (Grip::Pull(way, frame.area), frame.area),
                None if is_in(&frame) => (Grip::Move(at, frame.area), frame.area),
                None => (Grip::New(at), Area::default()),
            },
            None => (Grip::New(at), Area::default()),
        };
        self.frame = Some(Frame { canvas, window: self.ctx.viewport_id(), size, area, grip: Some(grip) });
        true
    }

    pub(crate) fn drag_frame(&mut self, canvas: Place, sheet: &Sheet, point: &Point, square: bool) {
        let at = self.lines(canvas, sheet.view.zoom).end(point.pen.at, None).at.into();
        let Some(frame) = &mut self.frame else { return };
        let Some(grip) = frame.grip else { return };
        let area = dragged(grip, at, square, frame.size);
        // Pushed flat against its other side, it stays as it was last.
        if !area.is_empty() || matches!(grip, Grip::New(_)) {
            frame.area = area;
        }
    }

    pub(crate) fn let_go_of_frame(&mut self) {
        if let Some(frame) = &mut self.frame {
            frame.grip = None;
        }
        self.frame.take_if(|frame| frame.area.is_empty());
    }

    /// Lets go of a frame that fits no more, as its canvas was changed, or left in the window that drew it.
    pub(crate) fn tidy_frame(&mut self, canvas: Option<Place>, window: ViewportId) {
        let size = |canvas: Place| self.canvases.get(&canvas).map(|sheets| sheets.painting.layers().size());
        let fits = self.frame.as_ref().is_none_or(|frame| size(frame.canvas) == Some(frame.size));
        let is_left = self.frame.as_ref().is_some_and(|frame| frame.window == window && Some(frame.canvas) != canvas);
        if !fits || is_left || self.kit.tool() != crate::kit::Tool::Crop {
            self.frame = None;
        }
    }

    pub(crate) fn end_frame(&mut self, asked: Pending, kiln: &mut Requests) {
        let Some(frame) = self.frame.take() else { return };
        if asked == Pending::Apply {
            self.crop_to(frame.canvas, frame.area, "Crop", kiln);
        }
    }

    /// Cuts a canvas to an area.
    pub(crate) fn crop_to(&mut self, canvas: Place, area: Area, name: &str, kiln: &mut Requests) {
        let Some(sheets) = self.canvases.get(&canvas) else { return };
        let whole = Area::whole(sheets.painting.layers().size());
        let area = area.meet(&whole);
        if !area.is_empty() && area != whole {
            self.reshape(canvas, &Reshape::Frame(area), name, kiln);
        }
    }

    pub(crate) fn draw_frame(&self, ui: &Ui, canvas: Place, sheet: &Sheet) {
        let Some(frame) = self.frame_on(canvas) else { return };
        let p = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(sheet.view.rect);
        let [w, h] = frame.size.map(|side| side as f32);
        let ([left, top], [right, bottom]) = ([frame.area.x as f32, frame.area.y as f32], frame.area.end().map(|end| end as f32));
        for (from, to) in [([0.0, 0.0], [w, top]), ([0.0, bottom], [w, h]), ([0.0, top], [left, bottom]), ([right, top], [w, bottom])] {
            if to[0] > from[0] && to[1] > from[1] {
                let corners = sheet.view.corners(Rect::from_min_max(from.into(), to.into()));
                p.add(Shape::convex_polygon(corners.into(), faded(SHADOW, SHADE), Stroke::NONE));
            }
        }
        let corners = sheet.view.corners(Rect::from_min_max(pos2(left, top), pos2(right, bottom)));
        draw_handles(&p, corners.into(), &HANDLES.map(|way| frame.handle(&sheet.view, way)), &[]);
    }

    /// Where the frame is, in numbers.
    pub(crate) fn frame_bar(&mut self, ui: &mut Ui, canvas: Option<Place>) {
        // While it is drawn it has no size yet.
        let frame = self.frame.as_mut().filter(|frame| Some(frame.canvas) == canvas && !frame.area.is_empty());
        let (is_on, mut none) = (frame.is_some(), Area::new(0, 0, 1, 1));
        let (size, area) = frame.map_or(([1; 2], &mut none), |frame| (frame.size.map(|side| side as i32), &mut frame.area));
        let why = "Drag a frame over the canvas first";
        let mut value = |value: &mut i32, most: i32, least: i32, before: &str, name: &str| {
            Number::new(value, name).range(least..=most).before(before).on_if(is_on).why_off(why).show(ui);
        };
        value(&mut area.x, size[0] - area.w, 0, "X ", "Left edge, in pixels");
        value(&mut area.y, size[1] - area.h, 0, "Y ", "Top edge, in pixels");
        value(&mut area.w, size[0] - area.x, 1, "W ", "Width, in pixels. Shift while you drag keeps it square");
        value(&mut area.h, size[1] - area.y, 1, "H ", "Height, in pixels. Shift while you drag keeps it square");
    }
}
