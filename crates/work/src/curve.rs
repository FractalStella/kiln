//! The curve picture and the curve editor: how one value answers another, such as the size of a brush the pressure of a
//! pen. The module gives the line and, for an editor, its points, and gets back what the user did ([`Edit`]).
//! Values that change over time are [`crate::time::Graph`].
use crate::hand::{drag_start, shows_grab};
use egui::{Color32, Painter, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_controls::{by_hand, tip};
use kiln_look::colours::{ACCENT, BAR, SEPARATOR, TEXT, TEXT_MUTED, faded};
use kiln_look::sizes::{BORDER, ROUND, gap};
use kiln_look::states;
use std::ops::RangeInclusive;

/// How near two points may come, as a share of the whole width.
const NEAREST: f32 = 1.0 / 255.0;
const DOT: f32 = 3.5;
/// How near a press has to be to a point.
const REACH: f32 = 9.0;
const THICK: f32 = 1.5;

/// What the user did to the points, in the values of the curve.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edit {
    Add([f32; 2]),
    Move(usize, [f32; 2]),
    Delete(usize),
}

impl Edit {
    /// Does it to points that are in order from left to right.
    pub fn apply(self, points: &mut Vec<[f32; 2]>) {
        match self {
            Edit::Add(at) => points.insert(points.iter().filter(|q| q[0] < at[0]).count(), at),
            Edit::Move(n, at) if n < points.len() => points[n] = at,
            Edit::Delete(n) if n < points.len() => _ = points.remove(n),
            _ => {}
        }
    }
}

/// The dragged point and how far left and right it may go. Fixed when the drag starts: when another program holds the
/// curve its answer comes a few frames late.
#[derive(Clone, Copy)]
struct Held {
    point: usize,
    low: f32,
    high: f32,
}

/// Values to places on screen and back.
struct Plot {
    rect: Rect,
    x: RangeInclusive<f32>,
    y: RangeInclusive<f32>,
}

impl Plot {
    fn at(&self, [x, y]: [f32; 2]) -> Pos2 {
        let share = |v: f32, range: &RangeInclusive<f32>| (v - range.start()) / (range.end() - range.start()).max(1e-6);
        pos2(self.rect.left() + share(x, &self.x) * self.rect.width(), self.rect.bottom() - share(y, &self.y) * self.rect.height())
    }
    /// The values at a place, kept inside the curve's.
    fn value(&self, at: Pos2) -> [f32; 2] {
        let value = |share: f32, range: &RangeInclusive<f32>| range.start() + share.clamp(0.0, 1.0) * (range.end() - range.start());
        let size = self.rect.size().max(Vec2::splat(1.0));
        [value((at.x - self.rect.left()) / size.x, &self.x), value((self.rect.bottom() - at.y) / size.y, &self.y)]
    }
}

/// A picture of a curve, or with [`CurveView::points`] its editor.
#[must_use = "call `show`"]
pub struct CurveView<'a> {
    name: &'a str,
    x: RangeInclusive<f32>,
    y: RangeInclusive<f32>,
    size: Vec2,
    square: bool,
    line: &'a [[f32; 2]],
    points: Option<&'a [[f32; 2]]>,
    colour: Color32,
    counts: &'a [u32],
    diagonal: bool,
    marker: Option<[f32; 2]>,
    keep_ends: bool,
}

/// Draws how often each value comes, from the lowest to the highest.
pub fn draw_counts(p: &Painter, at: Rect, counts: &[u32], ink: Color32) {
    let most = counts.iter().copied().max().unwrap_or(0).max(1) as f32;
    let last = counts.len().saturating_sub(1).max(1) as f32;
    for (n, count) in counts.iter().enumerate().filter(|(_, count)| **count > 0) {
        let x = at.left() + n as f32 / last * at.width();
        // The root lifts what is rare, so that one very common value does not hide the rest.
        let height = (*count as f32 / most).sqrt() * at.height();
        p.vline(x, at.bottom() - height..=at.bottom(), Stroke::new(BORDER, ink));
    }
}

impl<'a> CurveView<'a> {
    /// `line` drawn over the values `x` by `y`, as wide as there is room.
    pub fn new(name: &'a str, x: RangeInclusive<f32>, y: RangeInclusive<f32>, line: &'a [[f32; 2]], height: f32) -> Self {
        let size = vec2(f32::INFINITY, height);
        let (points, counts, marker) = (None, &[][..], None);
        CurveView { name, x, y, size, square: false, line, points, colour: ACCENT, counts, diagonal: false, marker, keep_ends: false }
    }
    /// At most this wide.
    pub fn width(mut self, width: f32) -> Self {
        self.size.x = width;
        self
    }
    /// As wide as high, in the middle of the room.
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }
    /// Makes it an editor: a press beside the points adds one, a drag moves it, a right click takes it away. `points`
    /// are in order from left to right.
    pub fn points(mut self, points: &'a [[f32; 2]]) -> Self {
        self.points = Some(points);
        self
    }
    /// The first and the last point cannot be taken away. The very last one never can.
    pub fn keep_ends(mut self) -> Self {
        self.keep_ends = true;
        self
    }
    /// Another colour for the line.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = colour;
        self
    }
    /// How often each value comes, spread evenly from left to right and drawn faintly behind the line.
    pub fn histogram(mut self, counts: &'a [u32]) -> Self {
        self.counts = counts;
        self
    }
    /// The straight line from corner to corner, to compare with.
    pub fn diagonal(mut self) -> Self {
        self.diagonal = true;
        self
    }
    /// A dot for where something is now, such as the pressure of the pen.
    pub fn marker(mut self, at: Option<[f32; 2]>) -> Self {
        self.marker = at;
        self
    }

    /// Draws it: what the user did, if anything. [`Edit::apply`] does it.
    pub fn show(self, ui: &mut Ui) -> (Response, Option<Edit>) {
        let sense = if self.points.is_some() { Sense::click_and_drag() } else { Sense::hover() };
        let room = ui.available_width();
        let (resp, rect) = if self.square {
            let resp = by_hand::area(ui, vec2(room.min(self.size.x), self.size.y.min(room)), sense, self.name);
            let rect = Rect::from_center_size(resp.rect.center(), Vec2::splat(resp.rect.height()));
            (resp, rect)
        } else {
            let resp = by_hand::area(ui, vec2(self.size.x.min(room), self.size.y), sense, self.name);
            let rect = resp.rect;
            (resp, rect)
        };
        let plot = Plot { rect: rect.shrink(gap::S), x: self.x.clone(), y: self.y.clone() };
        let edit = self.points.and_then(|points| self.edit(ui, &resp, points, &plot));
        self.draw(ui, rect, &plot);
        let Some(points) = self.points else { return (resp, None) };
        states::focus_ring(ui, &resp);
        let over = resp.hover_pos().is_some_and(|at| points.iter().any(|q| plot.at(*q).distance(at) <= REACH));
        shows_grab(ui, over, resp.dragged_by(PointerButton::Primary));
        (tip::titled(resp, self.name, "Click to add a point and drag to move it. Right-click takes it away"), edit)
    }

    fn draw(&self, ui: &Ui, rect: Rect, plot: &Plot) {
        let p = ui.painter();
        p.rect_filled(rect, ROUND, BAR);
        let inner = plot.rect;
        let low = inner.with_min_y(inner.center().y);
        draw_counts(p, low, self.counts, faded(TEXT_MUTED, 60));
        let faint = Stroke::new(BORDER, faded(TEXT_MUTED, 50));
        for quarter in [0.25, 0.5, 0.75] {
            let at = inner.min + quarter * inner.size();
            p.vline(at.x, inner.y_range(), faint);
            p.hline(inner.x_range(), at.y, faint);
        }
        if self.diagonal {
            p.line_segment([inner.left_bottom(), inner.right_top()], faint);
        }
        // A curve may go over what fits, and stays inside its box.
        let inside = p.with_clip_rect(rect.intersect(p.clip_rect()));
        inside.add(Shape::line(self.line.iter().map(|q| plot.at(*q)).collect(), Stroke::new(THICK, self.colour)));
        for q in self.points.unwrap_or_default() {
            inside.circle(plot.at(*q), DOT, self.colour, Stroke::new(BORDER, BAR));
        }
        if let Some(at) = self.marker {
            inside.circle_filled(plot.at(at), DOT, TEXT);
        }
        p.rect_stroke(rect, ROUND, Stroke::new(BORDER, SEPARATOR), StrokeKind::Inside);
    }

    fn edit(&self, ui: &Ui, resp: &Response, points: &[[f32; 2]], plot: &Plot) -> Option<Edit> {
        let near = |at: Pos2| {
            let far = |q: &[f32; 2]| plot.at(*q).distance(at);
            let nearest = points.iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
            (far(nearest.1) <= REACH).then_some(nearest.0)
        };
        let apart = (self.x.end() - self.x.start()) * NEAREST;
        // Where point `n` may go, when `next` is the one after it.
        let held = |n: usize, next: usize| {
            let low = if n == 0 { *self.x.start() } else { points[n - 1][0] + apart };
            let high = points.get(next).map_or(*self.x.end(), |q| q[0] - apart);
            Held { point: n, low, high: high.max(low) }
        };
        let id = resp.id.with("held");
        let place = resp.interact_pointer_pos()?;
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(from) = drag_start(resp)
        {
            let (now, add) = match near(from) {
                Some(n) => (held(n, n + 1), None),
                None => {
                    let at = plot.value(from);
                    let n = points.iter().filter(|q| q[0] < at[0]).count();
                    (held(n, n), Some(Edit::Add(at)))
                }
            };
            ui.data_mut(|d| d.insert_temp(id, now));
            return add;
        }
        if resp.dragged_by(PointerButton::Primary) {
            let held: Held = ui.data(|d| d.get_temp(id))?;
            let [x, y] = plot.value(place);
            return Some(Edit::Move(held.point, [x.clamp(held.low, held.high), y]));
        }
        if resp.clicked() && near(place).is_none() {
            return Some(Edit::Add(plot.value(place)));
        }
        if resp.secondary_clicked()
            && let Some(n) = near(place)
        {
            let end = n == 0 || n + 1 == points.len();
            return (points.len() > 1 && !(self.keep_ends && end)).then_some(Edit::Delete(n));
        }
        None
    }
}
