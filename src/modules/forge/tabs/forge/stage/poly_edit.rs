use super::nav::{self, Affine};
use super::*;
use eframe::egui::{Color32, Painter, Rect, Stroke, vec2};

/// What a click or drag does to the points of the selected shape or path.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum PointTool {
    #[default]
    Move,
    Add,
    Remove,
    Curve,
    Tilt,
}

/// How near a point or line the pointer must be, in px on the screen.
const POINT_REACH: f32 = 10.0;
const LINE_REACH: f32 = 9.0;
/// The fewest points an outline and a line keep.
const OUTLINE_LEAST: usize = 3;
const LINE_LEAST: usize = 2;
/// A curve handle that is not pulled out yet stands this far on the way to the next point.
const HANDLE_SHARE: f32 = 0.25;
/// The straight pieces a curve is drawn and hit with.
const CURVE_PIECES: usize = 16;
const RING_PIECES: usize = 64;

type Spot = (f32, f32);

fn mix(a: Spot, b: Spot, share: f32) -> Spot {
    (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share)
}

fn plus(a: Spot, b: Spot) -> Spot {
    (a.0 + b.0, a.1 + b.1)
}

/// Cuts a curve in two at `share`: the ends and handles of both halves, seven points in a row.
fn split(curve: [Spot; 4], share: f32) -> [Spot; 7] {
    let [a, b, c, d] = curve;
    let (ab, bc, cd) = (mix(a, b, share), mix(b, c, share), mix(c, d, share));
    let (abc, bcd) = (mix(ab, bc, share), mix(bc, cd, share));
    [a, ab, abc, mix(abc, bcd, share), bcd, cd, d]
}

pub struct Poly {
    pub on: bool,
    pub tool: PointTool,
    pub data: Value,
    pub shape: Value,
    pub points: Vec<(f32, f32)>,
    /// The curve handles of each point of a path, from the point: in x, in y, out x, out y. Empty for other shapes.
    pub bends: Vec<[f32; 4]>,
    /// The curve handle in the hand: its point, and whether it is the one after it.
    pub bend: Option<(usize, bool)>,
    pub grab: Option<usize>,
    pub handle: Option<u8>,
    pub for_sel: String,
    pub fetch_at: Instant,
}

impl Default for Poly {
    fn default() -> Self {
        Poly {
            on: false,
            tool: PointTool::Move,
            data: Value::Null,
            shape: Value::Null,
            points: Vec::new(),
            bends: Vec::new(),
            bend: None,
            grab: None,
            handle: None,
            for_sel: String::new(),
            fetch_at: Instant::now(),
        }
    }
}

fn readings(value: &Value) -> Vec<f32> {
    value.as_array().map(|list| list.iter().map(|number| number.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default()
}

impl Engine {
    pub(super) fn poly_active(&self) -> bool {
        self.xf.x.poly.on
            && (self.xf.x.poly.data["kind"].as_str().is_some_and(|kind| !kind.is_empty())
                || self.xf.x.poly.shape["kind"].as_str().is_some_and(|kind| !kind.is_empty()))
    }

    pub(super) fn poly_sync(&mut self) {
        let wanted: bool = self.xf.x.poly.on && !self.sel.is_empty() && self.scene.is_some() && !self.playing;
        if !wanted {
            return;
        }
        let selection_changed: bool = self.xf.x.poly.for_sel != self.sel;
        if selection_changed
            || (self.xf.x.poly.fetch_at.elapsed() > Duration::from_millis(400)
                && self.xf.x.poly.grab.is_none()
                && self.xf.x.poly.bend.is_none()
                && self.xf.x.poly.handle.is_none())
        {
            self.xf.x.poly.for_sel = self.sel.clone();
            self.xf.x.poly.fetch_at = Instant::now();
            let selected: String = self.sel.clone();
            self.call("poly_get", json!([selected.clone()]), Rk::Poly);
            self.call("shape2d", json!([selected]), Rk::Shape);
        }
    }

    pub(super) fn poly_store(&mut self, data: Value) {
        if self.xf.x.poly.grab.is_none() && self.xf.x.poly.bend.is_none() {
            let bend = |value: &Value| <[f32; 4]>::try_from(readings(value)).unwrap_or_default();
            self.xf.x.poly.bends = data["bends"].as_array().map(|list| list.iter().map(bend).collect()).unwrap_or_default();
            self.xf.x.poly.points = data["pts"]
                .as_array()
                .map(|list| {
                    list.iter().map(|pair| (pair[0].as_f64().unwrap_or(0.0) as f32, pair[1].as_f64().unwrap_or(0.0) as f32)).collect()
                })
                .unwrap_or_default();
        }
        self.xf.x.poly.data = data;
    }

    fn poly_affine(&self) -> Option<Affine> {
        Affine::from_slice(&readings(&self.xf.x.poly.data["gt"]))
    }

    fn shape_affine(&self) -> Option<Affine> {
        Affine::from_slice(&readings(&self.xf.x.poly.shape["gt"]))
    }

    /// Where a curve handle stands, from its point; None where the path has no neighbour on that side.
    fn bend_at(&self, index: usize, after: bool) -> Option<Spot> {
        let poly = &self.xf.x.poly;
        let bend = poly.bends.get(index)?;
        let other = *poly.points.get(if after { index + 1 } else { index.checked_sub(1)? })?;
        let pulled = if after { (bend[2], bend[3]) } else { (bend[0], bend[1]) };
        let point = poly.points[index];
        Some(if pulled == (0.0, 0.0) { mix((0.0, 0.0), (other.0 - point.0, other.1 - point.1), HANDLE_SHARE) } else { pulled })
    }

    /// The curve from a point of a path to the next.
    fn curve_from(&self, index: usize) -> Option<[Spot; 4]> {
        let poly = &self.xf.x.poly;
        let (from, to) = (*poly.points.get(index)?, *poly.points.get(index + 1)?);
        let (leaves, enters) = (poly.bends.get(index)?, poly.bends.get(index + 1)?);
        Some([from, plus(from, (leaves[2], leaves[3])), plus(to, (enters[0], enters[1])), to])
    }

    /// The line through the points as straight pieces, and how many of them lie between two points.
    fn pieces(&self) -> (Vec<Spot>, usize) {
        let points = &self.xf.x.poly.points;
        if self.xf.x.poly.bends.iter().flatten().all(|part| *part == 0.0) {
            return (points.clone(), 1);
        }
        let mut line: Vec<Spot> = points.first().copied().into_iter().collect();
        for curve in (0..points.len()).filter_map(|index| self.curve_from(index)) {
            line.extend((1..=CURVE_PIECES).map(|step| split(curve, step as f32 / CURVE_PIECES as f32)[3]));
        }
        (line, CURVE_PIECES)
    }

    fn poly_closed(&self) -> bool {
        self.xf.x.poly.data["kind"].as_str() == Some("polygon")
    }

    /// Sends the points to the engine and reads them again.
    fn poly_save(&mut self) {
        let poly = &self.xf.x.poly;
        let points: Vec<[f32; 2]> = poly.points.iter().map(|point| [point.0, point.1]).collect();
        let args = if poly.bends.is_empty() { json!([self.sel, points]) } else { json!([self.sel, points, poly.bends]) };
        self.call("poly_set", args, Rk::Mut);
        self.xf.x.poly.fetch_at = Instant::now() - Duration::from_secs(5);
    }

    fn poly_point_under(&self, affine: &Affine, view_x: f32, view_y: f32, scale: f32) -> Option<usize> {
        self.xf.x.poly.points.iter().position(|(x, y)| {
            let (sx, sy) = affine.apply(*x, *y);
            (sx - view_x).hypot(sy - view_y) < POINT_REACH / scale
        })
    }

    fn shape_handles(&self) -> Vec<(u8, (f32, f32))> {
        let shape: &Value = &self.xf.x.poly.shape;
        let w: f32 = shape["w"].as_f64().unwrap_or(0.0) as f32;
        let h: f32 = shape["h"].as_f64().unwrap_or(0.0) as f32;
        let r: f32 = shape["r"].as_f64().unwrap_or(0.0) as f32;
        match shape["kind"].as_str().unwrap_or("") {
            "rect" => vec![(0, (w * 0.5, 0.0)), (1, (0.0, h * 0.5)), (2, (w * 0.5, h * 0.5))],
            "circle" => vec![(0, (r, 0.0))],
            "capsule" => vec![(0, (r, 0.0)), (1, (0.0, h * 0.5))],
            _ => vec![],
        }
    }

    pub(super) fn poly_draw(&self, painter: &Painter, to_screen: &dyn Fn(f32, f32) -> egui::Pos2) {
        if !self.poly_active() {
            return;
        }
        let line: Color32 = crate::theme::GROUP_6;
        if let Some(affine) = self.poly_affine() {
            let place = |spot: &Spot| {
                let (vx, vy) = affine.apply(spot.0, spot.1);
                to_screen(vx, vy)
            };
            let screen: Vec<egui::Pos2> = self.xf.x.poly.points.iter().map(place).collect();
            let along: Vec<egui::Pos2> = self.pieces().0.iter().map(place).collect();
            let stroke = Stroke::new(1.5, line);
            painter.add(if self.poly_closed() { egui::Shape::closed_line(along, stroke) } else { egui::Shape::line(along, stroke) });
            if self.xf.x.poly.tool == PointTool::Curve {
                for (index, point) in self.xf.x.poly.points.iter().enumerate() {
                    for after in [false, true] {
                        let Some(bend) = self.bend_at(index, after) else { continue };
                        let at = place(&plus(*point, bend));
                        let held = self.xf.x.poly.bend == Some((index, after));
                        let ink = if held { theme::ACCENT } else { theme::TEXT };
                        painter.line_segment([screen[index], at], Stroke::new(1.0, ink));
                        painter.circle_filled(at, 4.5, ink);
                    }
                }
            }
            for (index, point) in screen.iter().enumerate() {
                let active: bool = self.xf.x.poly.grab == Some(index);
                painter.rect_filled(
                    Rect::from_center_size(*point, vec2(9.0, 9.0)),
                    2.0,
                    if active { theme::ACCENT } else { crate::theme::TEXT },
                );
                painter.rect_stroke(
                    Rect::from_center_size(*point, vec2(9.0, 9.0)),
                    2.0,
                    Stroke::new(1.0, theme::BACKGROUND),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if let Some(affine) = self.shape_affine() {
            // The host draws the outline of a collision shape, but not how far a light or sound reaches.
            if self.xf.x.poly.shape["range"].as_bool() == Some(true) {
                let r = self.xf.x.poly.shape["r"].as_f64().unwrap_or(0.0) as f32;
                let ring = (0..RING_PIECES).map(|step| {
                    let (sin, cos) = (step as f32 / RING_PIECES as f32 * std::f32::consts::TAU).sin_cos();
                    let (vx, vy) = affine.apply(cos * r, sin * r);
                    to_screen(vx, vy)
                });
                painter.add(egui::Shape::closed_line(ring.collect(), Stroke::new(1.5, line)));
            }
            for (_, (x, y)) in self.shape_handles() {
                let (vx, vy): (f32, f32) = affine.apply(x, y);
                let point: egui::Pos2 = to_screen(vx, vy);
                painter.circle_filled(point, 5.5, theme::ACCENT);
                painter.circle_stroke(point, 5.5, Stroke::new(1.0, theme::BACKGROUND));
            }
        }
    }

    pub(super) fn poly_press(&mut self, view_x: f32, view_y: f32, scale: f32) -> bool {
        if !self.poly_active() {
            return false;
        }
        if let Some(affine) = self.shape_affine() {
            for (id, (x, y)) in self.shape_handles() {
                let (sx, sy): (f32, f32) = affine.apply(x, y);
                if ((sx - view_x).powi(2) + (sy - view_y).powi(2)).sqrt() < 10.0 / scale {
                    self.xf.x.poly.handle = Some(id);
                    return true;
                }
            }
        }
        if let Some(affine) = self.poly_affine() {
            if self.xf.x.poly.tool == PointTool::Curve {
                let sides = (0..self.xf.x.poly.points.len()).flat_map(|index| [(index, false), (index, true)]);
                let under = sides.into_iter().find(|(index, after)| {
                    self.bend_at(*index, *after).is_some_and(|bend| {
                        let at = plus(self.xf.x.poly.points[*index], bend);
                        let (sx, sy) = affine.apply(at.0, at.1);
                        (sx - view_x).hypot(sy - view_y) < POINT_REACH / scale
                    })
                });
                if under.is_some() {
                    self.xf.x.poly.bend = under;
                    return true;
                }
            }
            if let Some(index) = self.poly_point_under(&affine, view_x, view_y, scale) {
                // With Remove a press on a point only waits for the click, so that a small slip moves nothing.
                self.xf.x.poly.grab = (self.xf.x.poly.tool != PointTool::Remove).then_some(index);
                return true;
            }
        }
        false
    }

    /// Pulls a curve handle to `to`, and the one at the other side of the point with it as Mirror handles says.
    fn bend_drag(&mut self, index: usize, after: bool, to: Spot) {
        let (angle, length) = (self.xf.x.pick.mirror_angle, self.xf.x.pick.mirror_length);
        let poly = &mut self.xf.x.poly;
        let (Some(point), Some(bend)) = (poly.points.get(index), poly.bends.get_mut(index)) else { return };
        let pulled = (to.0 - point.0, to.1 - point.1);
        let mut other = if after { (bend[0], bend[1]) } else { (bend[2], bend[3]) };
        let (long, before) = (pulled.0.hypot(pulled.1), other.0.hypot(other.1));
        if angle && long > 0.0 {
            let size = if length || before == 0.0 { long } else { before };
            other = (-pulled.0 / long * size, -pulled.1 / long * size);
        } else if length && before > 0.0 {
            other = (other.0 / before * long, other.1 / before * long);
        }
        *bend = if after { [other.0, other.1, pulled.0, pulled.1] } else { [pulled.0, pulled.1, other.0, other.1] };
    }

    pub(super) fn poly_drag(&mut self, view_x: f32, view_y: f32) {
        if let Some((index, after)) = self.xf.x.poly.bend
            && let Some(to) = self.poly_affine().and_then(|affine| affine.inverse(view_x, view_y))
        {
            self.bend_drag(index, after, to);
        }
        if let (Some(index), Some(affine)) = (self.xf.x.poly.grab, self.poly_affine()) {
            if let Some((lx, ly)) = affine.inverse(view_x, view_y) {
                if let Some(point) = self.xf.x.poly.points.get_mut(index) {
                    *point = (lx, ly);
                }
            }
        }
        if let (Some(handle), Some(affine)) = (self.xf.x.poly.handle, self.shape_affine()) {
            if let Some((lx, ly)) = affine.inverse(view_x, view_y) {
                let selected: String = self.sel.clone();
                let shape: Value = self.xf.x.poly.shape.clone();
                match (shape["kind"].as_str().unwrap_or(""), handle) {
                    ("rect", 0) => self.call("shape2d_set", json!([selected, lx.abs() * 2.0, shape["h"]]), Rk::Quiet),
                    ("rect", 1) => self.call("shape2d_set", json!([selected, shape["w"], ly.abs() * 2.0]), Rk::Quiet),
                    ("rect", _) => self.call("shape2d_set", json!([selected, lx.abs() * 2.0, ly.abs() * 2.0]), Rk::Quiet),
                    ("circle", _) => self.call("shape2d_set", json!([selected, (lx * lx + ly * ly).sqrt()]), Rk::Quiet),
                    ("capsule", 0) => self.call("shape2d_set", json!([selected, lx.abs(), shape["h"]]), Rk::Quiet),
                    ("capsule", _) => self.call("shape2d_set", json!([selected, shape["r"], ly.abs() * 2.0]), Rk::Quiet),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn poly_release(&mut self) {
        let (grab, bend) = (self.xf.x.poly.grab.take(), self.xf.x.poly.bend.take());
        if grab.is_some() || bend.is_some() {
            self.poly_save();
        }
        if self.xf.x.poly.handle.take().is_some() {
            self.xf.x.poly.fetch_at = Instant::now() - Duration::from_secs(5);
        }
    }

    pub(super) fn poly_click(&mut self, view_x: f32, view_y: f32, scale: f32, delete: bool) -> bool {
        if !self.poly_active() {
            return false;
        }
        let Some(affine) = self.poly_affine() else { return false };
        let tool = self.xf.x.poly.tool;
        if delete || tool == PointTool::Remove {
            let least = if self.poly_closed() { OUTLINE_LEAST } else { LINE_LEAST };
            let Some(index) = self.poly_point_under(&affine, view_x, view_y, scale) else { return tool == PointTool::Remove };
            if self.xf.x.poly.points.len() > least {
                self.xf.x.poly.points.remove(index);
                if index < self.xf.x.poly.bends.len() {
                    self.xf.x.poly.bends.remove(index);
                }
                self.poly_save();
            }
            return true;
        }
        let Some(local) = affine.inverse(view_x, view_y) else { return false };
        let to_px = affine.a.hypot(affine.b).max(1e-6) * scale;
        let (line, pieces) = self.pieces();
        let edge = nav::nearest_edge(&line, local, self.poly_closed());
        match edge {
            Some((at, distance, foot)) if distance * to_px < LINE_REACH => {
                self.point_on_line(&line, pieces, at, foot);
            }
            // Away from the line a new point goes after the last one, and into the nearest side of a closed outline.
            _ if tool == PointTool::Add => {
                let at = match edge {
                    Some((at, ..)) if self.poly_closed() => at,
                    _ => self.xf.x.poly.points.len(),
                };
                self.xf.x.poly.points.insert(at, local);
                if self.xf.x.poly.data["bends"].is_array() && !self.poly_closed() && self.sel_class() == "Path2D" {
                    self.xf.x.poly.bends.insert(at, [0.0; 4]);
                }
            }
            _ => return false,
        }
        self.poly_save();
        true
    }

    /// Splits the line at `foot`, in front of piece end `at`. A curve keeps its shape: its handles are cut with it.
    fn point_on_line(&mut self, line: &[Spot], pieces: usize, at: usize, foot: Spot) {
        let before = (at - 1) / pieces;
        // A straight piece stays without handles.
        if pieces > 1
            && let Some(curve) = self.curve_from(before)
        {
            let (from, to) = (line[at - 1], line[at.min(line.len() - 1)]);
            let whole = (to.0 - from.0).hypot(to.1 - from.1).max(f32::EPSILON);
            let part = (foot.0 - from.0).hypot(foot.1 - from.1) / whole;
            let share = (((at - 1) % pieces) as f32 + part) / pieces as f32;
            let [start, a, b, middle, c, d, end] = split(curve, share);
            let away = |from: Spot, to: Spot| (to.0 - from.0, to.1 - from.1);
            let (leaves, into, out, enters) = (away(start, a), away(middle, b), away(middle, c), away(end, d));
            let poly = &mut self.xf.x.poly;
            (poly.bends[before][2], poly.bends[before][3]) = leaves;
            (poly.bends[before + 1][0], poly.bends[before + 1][1]) = enters;
            poly.bends.insert(before + 1, [into.0, into.1, out.0, out.1]);
            poly.points.insert(before + 1, middle);
        } else {
            self.xf.x.poly.points.insert(before + 1, foot);
            if !self.xf.x.poly.bends.is_empty() {
                self.xf.x.poly.bends.insert(before + 1, [0.0; 4]);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/poly_edit/tests.rs"]
mod tests;
