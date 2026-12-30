//! The flat canvas: a picture, a drawing or a map that the user zooms and moves over.
mod draw;
mod select;
mod zoom;

pub(crate) use draw::round_step;
pub use draw::{Ruler, grid, step_for, ticks};
pub use select::SelectBox;
pub(crate) use select::{Dragged, draw as draw_box};
pub use zoom::{ZOOM_STEP, ZoomKeys, zoom_buttons};

use crate::hand;
use egui::{Id, Painter, Pos2, Rect, Response, Sense, Ui, Vec2, vec2};
use kiln_controls::by_hand;
use kiln_look::sizes::{CONTROL, gap};
use std::ops::RangeInclusive;

/// Where a canvas stands on screen in this frame, and which part of the picture is in it. Turns places on screen into
/// places in the picture and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The canvas on screen.
    pub rect: Rect,
    /// The place in the picture that is in the middle of it.
    pub middle: Pos2,
    /// Points on screen for one of the picture.
    pub zoom: f32,
}

impl View {
    /// Where a place in the picture is on screen.
    pub fn to_screen(&self, at: Pos2) -> Pos2 {
        self.rect.center() + (at - self.middle) * self.zoom
    }
    /// Which place in the picture is there on screen.
    pub fn to_picture(&self, at: Pos2) -> Pos2 {
        self.middle + (at - self.rect.center()) / self.zoom
    }
    /// A part of the picture, on screen.
    pub fn part_to_screen(&self, part: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(part.min), self.to_screen(part.max))
    }
    /// The part of the picture that is in view, and what is around it.
    pub fn seen(&self) -> Rect {
        Rect::from_min_max(self.to_picture(self.rect.min), self.to_picture(self.rect.max))
    }
}

/// What the next frame does before it draws.
#[derive(Clone, Copy, Debug)]
enum Ask {
    Fit,
    /// Shows this part of the picture whole.
    Part(Rect),
    /// Moves only when this part is not in view.
    Reveal(Rect),
    Middle(Pos2),
    Zoom(f32),
}

/// How far a canvas is zoomed in and moved. The module keeps it; it starts by showing the whole picture.
#[derive(Clone, Debug)]
pub struct Canvas {
    zoom: f32,
    middle: Pos2,
    range: RangeInclusive<f32>,
    fit_most: f32,
    whole_zoom: bool,
    ask: Option<Ask>,
    /// The size of the canvas when Fit was done, until the user moves or zooms: with another size it fits again.
    fitted: Option<Vec2>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

/// What [`Canvas::show`] gives a module to draw and work with.
pub struct Shown {
    pub view: View,
    /// The pointer on the canvas. A tool uses [`Shown::tool`] instead.
    pub resp: Response,
    /// Draws on the canvas and never beside it.
    pub painter: Painter,
    moves_view: bool,
}

impl Shown {
    /// The pointer, for the tool in use; `None` while the hand moves the view.
    pub fn tool(&self) -> Option<&Response> {
        (!self.moves_view).then_some(&self.resp)
    }
}

impl Canvas {
    /// Shows the whole picture at first, and zooms from 2% to 6400%.
    pub fn new() -> Self {
        Canvas {
            zoom: 1.0,
            middle: Pos2::ZERO,
            range: 0.02..=64.0,
            fit_most: f32::INFINITY,
            whole_zoom: false,
            ask: Some(Ask::Fit),
            fitted: None,
        }
    }
    /// How far it zooms out and in; 1 is the size of the picture.
    pub fn zooms(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }
    /// Fit makes small pictures at most this large.
    pub fn fits_up_to(mut self, zoom: f32) -> Self {
        self.fit_most = zoom;
        self
    }
    /// For pixel art: Fit stops at 2, 3 or 4 times the size, so all pixels are as large as each other.
    pub fn whole_pixels(mut self) -> Self {
        self.whole_zoom = true;
        self
    }

    /// How large the picture is drawn; 1 is its own size.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
    /// Where it stands in `rect` as it was left, for what is placed over it.
    pub fn view_in(&self, rect: Rect) -> View {
        View { rect, middle: self.middle, zoom: self.zoom }
    }
    /// Shows the whole picture.
    pub fn fit(&mut self) {
        self.ask = Some(Ask::Fit);
    }
    /// Shows this part of the picture whole, in the middle.
    pub fn show_part(&mut self, part: Rect) {
        self.ask = Some(Ask::Part(part));
    }
    /// Moves over the picture until this part is in view, when it is not yet.
    pub fn reveal(&mut self, part: Rect) {
        self.ask = Some(Ask::Reveal(part));
    }
    /// Puts this place of the picture in the middle.
    pub fn go_to(&mut self, middle: Pos2) {
        self.ask = Some(Ask::Middle(middle));
    }
    /// Puts this place in the middle at this zoom, at once.
    pub(crate) fn stand(&mut self, middle: Pos2, zoom: f32) {
        (self.middle, self.zoom, self.fitted) = (middle, self.within(zoom), None);
        // What a module asked for before the first frame still counts.
        self.ask = self.ask.take().filter(|ask| !matches!(ask, Ask::Fit));
    }
    /// Moves over the picture by this much of it, at once.
    pub(crate) fn slide(&mut self, by: Vec2) {
        if by != Vec2::ZERO {
            self.middle += by;
            self.fitted = None;
        }
    }
    /// Zooms around the middle of the canvas.
    pub fn zoom_to(&mut self, zoom: f32) {
        self.ask = Some(Ask::Zoom(zoom));
    }

    /// Fills the room left in `ui` with a canvas for a picture that takes up `picture`. `name` is what screen readers
    /// call it.
    pub fn show(&mut self, ui: &mut Ui, name: &str, picture: Rect) -> Shown {
        // As small as its panel: a larger one would run past the edge.
        let size = ui.available_size().max(vec2(CONTROL, CONTROL));
        let resp = by_hand::area(ui, size, Sense::click_and_drag(), name);
        kiln_look::see_through::cover(ui, resp.rect);
        let over = resp.contains_pointer();
        let (view, moves_view) = self.step(ui, resp.id, resp.rect, picture, over);
        Shown { view, painter: ui.painter_at(resp.rect), resp, moves_view }
    }

    /// One frame: does what was asked for, then what the hand does. The answer also says whether the hand moves the view.
    pub(crate) fn step(&mut self, ui: &Ui, id: Id, rect: Rect, picture: Rect, over: bool) -> (View, bool) {
        self.answer(rect.size(), picture);
        let hand = hand::read(ui, id, rect, over);
        if hand.did_something() {
            self.fitted = None;
            self.zoom_at(rect, hand.at, self.zoom * hand.zoom);
            self.middle -= hand.slide / self.zoom;
        }
        (self.view_in(rect), hand.moves_view)
    }

    fn answer(&mut self, size: Vec2, picture: Rect) {
        let resized = self.fitted.is_some_and(|fitted| fitted != size);
        let ask = self.ask.take().or(resized.then_some(Ask::Fit));
        if ask.is_some() {
            self.fitted = None;
        }
        match ask {
            Some(Ask::Fit) => {
                self.show_whole(size, picture);
                self.fitted = Some(size);
            }
            Some(Ask::Part(part)) => self.show_whole(size, part),
            Some(Ask::Reveal(part)) => {
                if !Rect::from_center_size(self.middle, size / self.zoom).contains_rect(part) {
                    self.middle = part.center();
                }
            }
            Some(Ask::Middle(middle)) => self.middle = middle,
            Some(Ask::Zoom(zoom)) => self.zoom = self.within(zoom),
            None => {}
        }
    }

    /// Shows all of `part` with a margin, in the middle.
    fn show_whole(&mut self, size: Vec2, part: Rect) {
        self.middle = if part.is_finite() { part.center() } else { Pos2::ZERO };
        // Without a margin in a canvas too small for one.
        let room = (size - Vec2::splat(2.0 * gap::XXL)).max(size / 2.0);
        let zoom = (room / part.size()).min_elem().min(self.fit_most);
        // An empty picture has no size to fit.
        let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
        self.zoom = self.within(if self.whole_zoom && zoom >= 1.0 { zoom.floor() } else { zoom });
    }

    /// Zooms and keeps what is at `at` on screen where it is.
    fn zoom_at(&mut self, rect: Rect, at: Pos2, zoom: f32) {
        let zoom = self.within(zoom);
        let from_middle = at - rect.center();
        self.middle += from_middle / self.zoom - from_middle / zoom;
        self.zoom = zoom;
    }

    fn within(&self, zoom: f32) -> f32 {
        zoom.max(*self.range.start()).min(*self.range.end())
    }
}
