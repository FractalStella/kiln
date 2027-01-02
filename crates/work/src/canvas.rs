//! The flat canvas: a picture, a drawing or a map that the user zooms and moves over.
mod draw;
mod select;
mod zoom;

pub(crate) use draw::round_step;
pub use draw::{RULER, Ruler, grid, step_for, ticks};
pub use select::SelectBox;
pub(crate) use select::{Dragged, draw as draw_box};
pub use zoom::{ZOOM_STEP, ZoomKeys, zoom_buttons};

use crate::hand;
use egui::{CursorIcon, Id, Painter, Pos2, Rect, Response, Sense, Ui, Vec2, vec2};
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
    /// How far it is turned to the right round that middle, as an angle in radians.
    pub turn: f32,
    /// Left and right are swapped, as in a mirror.
    pub flip: bool,
}

impl View {
    /// Upright and not mirrored.
    pub fn new(rect: Rect, middle: Pos2, zoom: f32) -> View {
        View { rect, middle, zoom, turn: 0.0, flip: false }
    }
    /// Where a place in the picture is on screen.
    pub fn to_screen(&self, at: Pos2) -> Pos2 {
        self.rect.center() + self.way_to_screen(at - self.middle)
    }
    /// Which place in the picture is there on screen.
    pub fn to_picture(&self, at: Pos2) -> Pos2 {
        self.middle + self.way_to_picture(at - self.rect.center())
    }
    /// A way in the picture, on screen: mirrored first, then turned.
    pub fn way_to_screen(&self, way: Vec2) -> Vec2 {
        turned(mirrored(way, self.flip), self.turn) * self.zoom
    }
    /// A way on screen, in the picture.
    pub fn way_to_picture(&self, way: Vec2) -> Vec2 {
        mirrored(turned(way, -self.turn), self.flip) / self.zoom
    }
    /// The corners of a part of the picture on screen: upper left, upper right, lower right, lower left of the picture.
    pub fn corners(&self, part: Rect) -> [Pos2; 4] {
        [part.left_top(), part.right_top(), part.right_bottom(), part.left_bottom()].map(|at| self.to_screen(at))
    }
    /// A part of the picture, on screen. Turned, it is the upright box round it.
    pub fn part_to_screen(&self, part: Rect) -> Rect {
        Rect::from_points(&self.corners(part))
    }
    /// The sides of the picture are level and upright on screen.
    pub fn is_upright(&self) -> bool {
        self.turn == 0.0
    }
    /// The part of the picture that is in view, and what is around it.
    pub fn seen(&self) -> Rect {
        let corners = [self.rect.left_top(), self.rect.right_top(), self.rect.right_bottom(), self.rect.left_bottom()];
        Rect::from_points(&corners.map(|at| self.to_picture(at)))
    }
}

fn mirrored(way: Vec2, flip: bool) -> Vec2 {
    if flip { vec2(-way.x, way.y) } else { way }
}

/// Exact when nothing is turned, as a picture that lies on whole points has to stay on them.
fn turned(way: Vec2, by: f32) -> Vec2 {
    if by == 0.0 {
        return way;
    }
    let (sin, cos) = by.sin_cos();
    vec2(way.x * cos - way.y * sin, way.x * sin + way.y * cos)
}

/// How far one press of a button or a key turns it: 15 degrees.
pub const TURN_STEP: f32 = std::f32::consts::PI / 12.0;
/// Less than half a degree off is upright.
const NEARLY_UPRIGHT: f32 = 0.008;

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
    turn: f32,
    flip: bool,
    can_turn: bool,
    /// The key to turn it with is held.
    by_key: bool,
    /// While the hand turns it: the angle of the pointer when it began, and how far the picture was turned then.
    turning: Option<(f32, f32)>,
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
            turn: 0.0,
            flip: false,
            can_turn: false,
            by_key: false,
            turning: None,
        }
    }
    /// The hand turns it with Shift and Space and a drag.
    pub fn turns(mut self) -> Self {
        self.can_turn = true;
        self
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
        View { turn: self.turn, flip: self.flip, ..View::new(rect, self.middle, self.zoom) }
    }
    /// How far it is turned to the right, in radians: from half a turn to the left to half a turn to the right.
    pub fn turn(&self) -> f32 {
        self.turn
    }
    /// Turns it round the middle of what is in view. 0 is upright.
    pub fn turn_to(&mut self, turn: f32) {
        let half = std::f32::consts::PI;
        let turn = if turn.is_finite() { (turn + half).rem_euclid(2.0 * half) - half } else { 0.0 };
        // So near to upright it is meant to be upright, and then every pixel is drawn as it is.
        self.turn = if turn.abs() < NEARLY_UPRIGHT { 0.0 } else { turn };
    }
    /// Whether a drag turns it in the next frame, as the key for it is held.
    pub(crate) fn turns_by_key(&mut self, is_held: bool) {
        self.by_key = is_held;
    }
    /// Shows it as in a mirror, or as it is.
    pub fn flip_to(&mut self, flip: bool) {
        self.flip = flip;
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
    /// Moves over the picture by this much of it, at once.
    pub(crate) fn slide(&mut self, by: Vec2) {
        if by != Vec2::ZERO {
            self.middle += by;
            self.fitted = None;
        }
    }
    /// Stands at this place with this zoom, as it was left.
    pub(crate) fn put(&mut self, middle: Pos2, zoom: f32) {
        (self.middle, self.zoom, self.ask, self.fitted) = (middle, self.within(zoom), None, None);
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
        let mut hand = hand::read(ui, id, rect, over);
        let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        let by_key = self.by_key && !hand.turns && (self.turning.is_some() && down || over && pressed);
        if self.can_turn && (hand.turns || by_key) {
            let steps = by_key && ui.input(|i| i.modifiers.shift);
            self.turn_by_hand(rect, hand.at, steps);
            hand.slide = Vec2::ZERO;
        } else {
            self.turning = None;
        }
        // A tool that is at work goes on when the key is pressed.
        hand.moves_view |= by_key || self.can_turn && self.by_key && over && !down;
        if self.turning.is_some() || self.can_turn && self.by_key && over && !down {
            ui.ctx().set_cursor_icon(CursorIcon::Alias);
        }
        if hand.did_something() {
            self.fitted = None;
            self.zoom_at(rect, hand.at, self.zoom * hand.zoom);
            self.middle -= self.view_in(rect).way_to_picture(hand.slide);
        }
        (self.view_in(rect), hand.moves_view)
    }

    /// Follows the pointer round the middle of the view.
    fn turn_by_hand(&mut self, rect: Rect, at: Pos2, in_steps: bool) {
        let angle = (at - rect.center()).angle();
        let (began, was) = *self.turning.get_or_insert((angle, self.turn));
        let turn = was + angle - began;
        self.turn_to(if in_steps { (turn / TURN_STEP).round() * TURN_STEP } else { turn });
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
                let rect = Rect::from_min_size(Pos2::ZERO, size);
                if !rect.contains_rect(self.view_in(rect).part_to_screen(part)) {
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
        // Turned, its corners need more room.
        let upright = View { turn: self.turn, ..View::new(part, part.center(), 1.0) };
        let whole = if self.turn == 0.0 { part.size() } else { upright.part_to_screen(part).size() };
        let zoom = (room / whole).min_elem().min(self.fit_most);
        // An empty picture has no size to fit.
        let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
        self.zoom = self.within(if self.whole_zoom && zoom >= 1.0 { zoom.floor() } else { zoom });
    }

    /// Zooms and keeps what is at `at` on screen where it is.
    fn zoom_at(&mut self, rect: Rect, at: Pos2, zoom: f32) {
        let zoom = self.within(zoom);
        let under = self.view_in(rect).to_picture(at);
        self.zoom = zoom;
        self.middle += under - self.view_in(rect).to_picture(at);
    }

    fn within(&self, zoom: f32) -> f32 {
        zoom.max(*self.range.start()).min(*self.range.end())
    }
}
