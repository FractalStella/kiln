//! The one curve editor and curve picture (docs/architecture.md, Reuse first): Paint's Curves and pen pressure, a
//! brush dynamic's response, Forge's Curve resources and the mesh falloff all draw here. A caller gives the line it
//! wants shown and, for an editor, its points; it gets back what the user did and applies it where the curve lives
//! (`apply` for points kept in Kiln). Curves of keys over time belong to the timeline, not here.

use crate::theme::{self, size};
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::ops::RangeInclusive;

/// What the user did to the points, in the curve's own values.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edit {
    Add([f32; 2]),
    Move(usize, [f32; 2]),
    Delete(usize),
}

/// The point being dragged and the x values it may move between, fixed when the drag starts: a curve held by another
/// program answers a few frames late, so its points cannot be trusted during the drag.
#[derive(Clone, Copy)]
struct Grab {
    index: usize,
    lo: f32,
    hi: f32,
}

/// How close two points may come in x, as a share of the whole range.
const GAP: f32 = 1.0 / 255.0;
const POINT_R: f32 = 3.5;

pub struct CurveView<'a> {
    x: RangeInclusive<f32>,
    y: RangeInclusive<f32>,
    size: Vec2,
    square: bool,
    line: &'a [[f32; 2]],
    points: Option<&'a [[f32; 2]]>,
    colour: Color32,
    histogram: Option<&'a [u32; 256]>,
    diagonal: bool,
    marker: Option<[f32; 2]>,
    min_points: usize,
    keep_ends: bool,
}

impl<'a> CurveView<'a> {
    /// A picture of `line`, in the values `x` by `y`, across the width and `height` tall.
    pub fn new(x: RangeInclusive<f32>, y: RangeInclusive<f32>, line: &'a [[f32; 2]], height: f32) -> Self {
        Self {
            x,
            y,
            size: vec2(f32::INFINITY, height),
            square: false,
            line,
            points: None,
            colour: theme::ACCENT,
            histogram: None,
            diagonal: false,
            marker: None,
            min_points: 1,
            keep_ends: false,
        }
    }

    /// A width of its own instead of all there is.
    pub fn width(mut self, width: f32) -> Self {
        self.size.x = width;
        self
    }

    /// As wide as tall, `side` at most.
    pub fn square(mut self, side: f32) -> Self {
        self.size = vec2(side, side);
        self.square = true;
        self
    }

    /// Makes it an editor: drag a point, click or drag elsewhere to add one, right-click a point to take it away.
    pub fn points(mut self, points: &'a [[f32; 2]]) -> Self {
        self.points = Some(points);
        self
    }

    /// The first and last point cannot be removed.
    pub fn keep_ends(mut self) -> Self {
        self.keep_ends = true;
        self
    }

    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = colour;
        self
    }

    /// Counts per step of x, drawn faintly behind the line.
    pub fn histogram(mut self, counts: &'a [u32; 256]) -> Self {
        self.histogram = Some(counts);
        self
    }

    /// The straight line from corner to corner, to compare against.
    pub fn diagonal(mut self) -> Self {
        self.diagonal = true;
        self
    }

    /// A dot that follows something live (the pen's pressure).
    pub fn marker(mut self, at: Option<[f32; 2]>) -> Self {
        self.marker = at;
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> (Response, Option<Edit>) {
        let sense = if self.points.is_some() { Sense::click_and_drag() } else { Sense::hover() };
        let wide = self.size.x.min(ui.available_width());
        let (rect, resp) = if self.square {
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), wide), sense);
            (Rect::from_center_size(row.center(), vec2(wide, wide)), resp)
        } else {
            ui.allocate_exact_size(vec2(wide, self.size.y), sense)
        };
        let resp = if self.points.is_some() { theme::kit::name(ui, resp, "Curve") } else { resp };
        let inner = rect.shrink(size::GAP_S);
        let (x0, x1, y0, y1) = (*self.x.start(), *self.x.end(), *self.y.start(), *self.y.end());
        let (wx, wy) = ((x1 - x0).max(1e-6), (y1 - y0).max(1e-6));
        let to_screen =
            |q: [f32; 2]| pos2(inner.left() + (q[0] - x0) / wx * inner.width(), inner.bottom() - (q[1] - y0) / wy * inner.height());
        let to_value = |s: Pos2| {
            [
                (x0 + (s.x - inner.left()) / inner.width() * wx).clamp(x0, x1),
                (y0 + (inner.bottom() - s.y) / inner.height() * wy).clamp(y0, y1),
            ]
        };
        let edit = self.points.and_then(|pts| self.edit(ui, &resp, pts, &to_screen, &to_value));

        crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Preview);
        let p = ui.painter();
        p.rect_filled(rect, size::GAP_S, theme::BACKGROUND);
        if let Some(counts) = self.histogram {
            let top = counts.iter().copied().max().unwrap_or(0).max(1) as f32;
            let col = Stroke::new(1.0, theme::a(theme::TEXT_MUTED, 60));
            for (i, &n) in counts.iter().enumerate() {
                if n > 0 {
                    let x = inner.left() + i as f32 / 255.0 * inner.width();
                    let h = (n as f32 / top).sqrt() * inner.height() * 0.5;
                    p.line_segment([pos2(x, inner.bottom()), pos2(x, inner.bottom() - h)], col);
                }
            }
        }
        let faint = Stroke::new(1.0, theme::a(theme::TEXT_MUTED, 50));
        for k in 1..4 {
            let t = k as f32 / 4.0;
            let (x, y) = (inner.left() + t * inner.width(), inner.top() + t * inner.height());
            p.line_segment([pos2(x, inner.top()), pos2(x, inner.bottom())], faint);
            p.line_segment([pos2(inner.left(), y), pos2(inner.right(), y)], faint);
        }
        if self.diagonal {
            p.line_segment([inner.left_bottom(), inner.right_top()], faint);
        }
        if self.line.len() > 1 {
            let line: Vec<Pos2> = self.line.iter().map(|q| to_screen(*q)).collect();
            p.add(egui::Shape::line(line, Stroke::new(1.5, self.colour)));
        }
        for q in self.points.unwrap_or_default() {
            p.circle_filled(to_screen(*q), POINT_R, self.colour);
            p.circle_stroke(to_screen(*q), POINT_R, Stroke::new(1.0, theme::BACKGROUND));
        }
        if let Some(at) = self.marker {
            p.circle_filled(to_screen(at), POINT_R, theme::TEXT);
        }
        p.rect_stroke(rect, size::GAP_S, Stroke::new(1.0, theme::SEPARATOR), StrokeKind::Inside);
        (resp, edit)
    }

    fn edit(
        &self,
        ui: &egui::Ui,
        resp: &Response,
        pts: &[[f32; 2]],
        to_screen: &dyn Fn([f32; 2]) -> Pos2,
        to_value: &dyn Fn(Pos2) -> [f32; 2],
    ) -> Option<Edit> {
        let near = |s: Pos2| pts.iter().position(|q| to_screen(*q).distance(s) <= size::SNAP_REACH);
        let (x0, x1) = (*self.x.start(), *self.x.end());
        let gap = (x1 - x0) * GAP;
        // The neighbours of point `i`, or of a new point at `i` (`after` is then the point that moves up).
        let grab = |i: usize, after: usize| {
            let lo = if i == 0 { x0 } else { pts[i - 1][0] + gap };
            let hi = pts.get(after).map_or(x1, |q| q[0] - gap);
            Grab { index: i, lo, hi: hi.max(lo) }
        };
        let grab_id = resp.id.with("grab");
        let at = resp.interact_pointer_pos();
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(s) = ui.input(|i| i.pointer.press_origin()).or(at)
        {
            let (held, add) = match near(s) {
                Some(i) => (grab(i, i + 1), None),
                None => {
                    let v = to_value(s);
                    let i = pts.iter().filter(|q| q[0] < v[0]).count();
                    (grab(i, i), Some(Edit::Add(v)))
                }
            };
            ui.data_mut(|d| d.insert_temp(grab_id, held));
            return add;
        }
        if resp.dragged_by(egui::PointerButton::Primary)
            && let (Some(held), Some(s)) = (ui.data(|d| d.get_temp::<Grab>(grab_id)), at)
        {
            let v = to_value(s);
            return Some(Edit::Move(held.index, [v[0].clamp(held.lo, held.hi), v[1]]));
        }
        if resp.drag_stopped() {
            ui.data_mut(|d| d.remove::<Grab>(grab_id));
        }
        if resp.clicked()
            && let Some(s) = at
            && near(s).is_none()
        {
            return Some(Edit::Add(to_value(s)));
        }
        if resp.secondary_clicked()
            && let Some(i) = at.and_then(near)
            && removable(i, pts.len(), self.min_points, self.keep_ends)
        {
            return Some(Edit::Delete(i));
        }
        None
    }
}

/// Whether point `i` of `len` may be taken away.
pub fn removable(i: usize, len: usize, min: usize, keep_ends: bool) -> bool {
    len > min && !(keep_ends && (i == 0 || i + 1 == len))
}

/// Does `edit` to points kept sorted by x.
pub fn apply(points: &mut Vec<[f32; 2]>, edit: Edit) {
    match edit {
        Edit::Add(v) => {
            let i = points.iter().filter(|q| q[0] < v[0]).count();
            points.insert(i, v);
        }
        Edit::Move(i, v) => {
            if let Some(q) = points.get_mut(i) {
                *q = v;
            }
        }
        Edit::Delete(i) => {
            if i < points.len() {
                points.remove(i);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/curve/tests.rs"]
mod tests;
