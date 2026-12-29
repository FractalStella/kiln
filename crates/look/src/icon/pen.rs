//! What the icons are drawn with. Every icon is drawn around the middle of a box from -8 to 8, then moved and scaled to
//! where it is shown.
use crate::colours::faded;
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, emath::TSTransform, pos2, vec2};

/// Points of a line, from the middle of the icon.
type Points<'a> = &'a [(f32, f32)];

pub(super) struct Pen<'a> {
    painter: &'a Painter,
    shapes: Vec<Shape>,
    pub col: Color32,
    /// The main lines.
    pub st: Stroke,
    /// The finer lines.
    pub thin: Stroke,
    /// A light fill.
    pub soft: Color32,
}

impl<'a> Pen<'a> {
    /// A pen of one colour. `painter` only measures letters.
    pub fn new(painter: &'a Painter, col: Color32) -> Pen<'a> {
        Pen { painter, shapes: Vec::new(), col, st: Stroke::new(1.5, col), thin: Stroke::new(1.1, col), soft: faded(col, 70) }
    }

    /// What was drawn, made `scale` times as large and moved to `centre`.
    pub fn finish(mut self, centre: Pos2, scale: f32) -> Vec<Shape> {
        let to = TSTransform::new(centre.to_vec2(), scale);
        self.shapes.iter_mut().for_each(|shape| shape.transform(to));
        self.shapes
    }

    /// Makes what was drawn so far larger or smaller.
    pub fn scale(&mut self, scale: f32) {
        self.shapes.iter_mut().for_each(|shape| shape.transform(TSTransform::from_scaling(scale)));
    }

    /// Any shape.
    pub fn add(&mut self, shape: impl Into<Shape>) {
        self.shapes.push(shape.into());
    }

    /// Several shapes.
    pub fn extend(&mut self, shapes: impl IntoIterator<Item = Shape>) {
        self.shapes.extend(shapes);
    }

    /// One straight line.
    pub fn segment(&mut self, from: (f32, f32), to: (f32, f32), stroke: Stroke) {
        self.line_segment([pos2(from.0, from.1), pos2(to.0, to.1)], stroke);
    }

    /// One straight line between two points.
    pub fn line_segment(&mut self, points: [Pos2; 2], stroke: Stroke) {
        self.add(Shape::line_segment(points, stroke));
    }

    /// A line through several points.
    pub fn line(&mut self, points: Points, stroke: Stroke) {
        self.add(Shape::line(positions(points), stroke));
    }

    /// The outline of a shape.
    pub fn ring(&mut self, points: Points, stroke: Stroke) {
        self.add(Shape::closed_line(positions(points), stroke));
    }

    /// A filled shape without dents.
    pub fn shape(&mut self, points: Points, fill: Color32, stroke: Stroke) {
        self.add(Shape::convex_polygon(positions(points), fill, stroke));
    }

    /// The outline of a shape in dashes.
    pub fn dashes(&mut self, points: Points) {
        let all: Vec<Pos2> = positions(points).into_iter().chain(points.first().map(|first| pos2(first.0, first.1))).collect();
        self.extend(Shape::dashed_line(&all, self.thin, 2.2, 1.8));
    }

    /// An outlined box: its top left corner, its size and how round it is.
    pub fn frame(&mut self, x: f32, y: f32, width: f32, height: f32, round: f32, stroke: Stroke) {
        self.rect_stroke(Rect::from_min_size(pos2(x, y), vec2(width, height)), round, stroke, StrokeKind::Inside);
    }

    /// A filled box.
    pub fn block(&mut self, x: f32, y: f32, width: f32, height: f32, round: f32, fill: Color32) {
        self.rect_filled(Rect::from_min_size(pos2(x, y), vec2(width, height)), round, fill);
    }

    /// An outlined box, as egui's painter draws it.
    pub fn rect_stroke(&mut self, rect: Rect, round: impl Into<CornerRadius>, stroke: Stroke, kind: StrokeKind) {
        self.add(Shape::rect_stroke(rect, round, stroke, kind));
    }

    /// A filled box, as egui's painter draws it.
    pub fn rect_filled(&mut self, rect: Rect, round: impl Into<CornerRadius>, fill: Color32) {
        self.add(Shape::rect_filled(rect, round, fill));
    }

    /// A dot in the icon's colour.
    pub fn dot(&mut self, x: f32, y: f32, radius: f32) {
        self.circle_filled(pos2(x, y), radius, self.col);
    }

    /// A circle.
    pub fn circle(&mut self, x: f32, y: f32, radius: f32, stroke: Stroke) {
        self.circle_stroke(pos2(x, y), radius, stroke);
    }

    /// A circle, as egui's painter draws it.
    pub fn circle_stroke(&mut self, centre: Pos2, radius: f32, stroke: Stroke) {
        self.add(Shape::circle_stroke(centre, radius, stroke));
    }

    /// A filled circle, as egui's painter draws it.
    pub fn circle_filled(&mut self, centre: Pos2, radius: f32, fill: Color32) {
        self.add(Shape::circle_filled(centre, radius, fill));
    }

    /// An oval: its middle and how far it reaches each way.
    pub fn oval(&mut self, x: f32, y: f32, across: f32, down: f32, stroke: Stroke) {
        self.add(Shape::ellipse_stroke(pos2(x, y), vec2(across, down), stroke));
    }

    /// A part of a circle, in radians clockwise from the right.
    pub fn arc(&mut self, x: f32, y: f32, radius: f32, from: f32, to: f32, stroke: Stroke) {
        self.add(Shape::line(arc_points(x, y, radius, from, to), stroke));
    }

    /// The open head of an arrow with its tip at `x`, `y`, which points along `dx`, `dy`.
    pub fn head(&mut self, x: f32, y: f32, dx: f32, dy: f32, stroke: Stroke) {
        const SIZE: f32 = 3.0;
        let back = (x - dx * SIZE, y - dy * SIZE);
        self.line(&[(back.0 - dy * SIZE, back.1 + dx * SIZE), (x, y), (back.0 + dy * SIZE, back.1 - dx * SIZE)], stroke);
    }

    /// A plus sign.
    pub fn plus(&mut self, x: f32, y: f32) {
        self.line(&[(x - 2.8, y), (x + 2.8, y)], self.st);
        self.line(&[(x, y - 2.8), (x, y + 2.8)], self.st);
    }

    /// Letters with their middle at `at`.
    pub fn letters(&mut self, at: Pos2, letters: &str, size: f32) {
        let galley = self.painter.layout_no_wrap(letters.into(), FontId::proportional(size), self.col);
        let corner = Align2::CENTER_CENTER.anchor_size(at, galley.size()).min;
        self.add(Shape::galley(corner, galley, self.col));
    }
}

/// Points as egui wants them.
fn positions(points: Points) -> Vec<Pos2> {
    points.iter().map(|point| pos2(point.0, point.1)).collect()
}

/// The points of a part of a circle, in radians clockwise from the right.
pub(super) fn arc_points(x: f32, y: f32, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let at = |step: usize| from + (to - from) * step as f32 / 16.0;
    (0..=16).map(|step| pos2(x + radius * at(step).cos(), y + radius * at(step).sin())).collect()
}
