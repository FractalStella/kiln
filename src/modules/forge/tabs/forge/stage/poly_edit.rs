use super::nav::{self, Affine};
use super::*;
use eframe::egui::{Color32, Painter, Rect, Stroke, vec2};

pub struct Poly {
    pub on: bool,
    pub data: Value,
    pub shape: Value,
    pub points: Vec<(f32, f32)>,
    pub grab: Option<usize>,
    pub handle: Option<u8>,
    pub for_sel: String,
    pub fetch_at: Instant,
}

impl Default for Poly {
    fn default() -> Self {
        Poly {
            on: false,
            data: Value::Null,
            shape: Value::Null,
            points: Vec::new(),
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
        if self.xf.x.poly.grab.is_none() {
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
            let screen: Vec<egui::Pos2> = self
                .xf
                .x
                .poly
                .points
                .iter()
                .map(|(x, y)| {
                    let (vx, vy): (f32, f32) = affine.apply(*x, *y);
                    to_screen(vx, vy)
                })
                .collect();
            let closed: bool = self.xf.x.poly.data["kind"].as_str() == Some("polygon");
            for index in 0..screen.len().saturating_sub(1) {
                painter.line_segment([screen[index], screen[index + 1]], Stroke::new(1.5, line));
            }
            if closed && screen.len() > 2 {
                painter.line_segment([screen[screen.len() - 1], screen[0]], Stroke::new(1.5, line));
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
            for (index, (x, y)) in self.xf.x.poly.points.iter().enumerate() {
                let (sx, sy): (f32, f32) = affine.apply(*x, *y);
                if ((sx - view_x).powi(2) + (sy - view_y).powi(2)).sqrt() < 10.0 / scale {
                    self.xf.x.poly.grab = Some(index);
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn poly_drag(&mut self, view_x: f32, view_y: f32) {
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
        if self.xf.x.poly.grab.take().is_some() {
            let selected: String = self.sel.clone();
            let points: Vec<[f32; 2]> = self.xf.x.poly.points.iter().map(|point| [point.0, point.1]).collect();
            self.call("poly_set", json!([selected, points]), Rk::Mut);
            self.xf.x.poly.fetch_at = Instant::now() - Duration::from_secs(5);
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
        let selected: String = self.sel.clone();
        if delete {
            for (index, (x, y)) in self.xf.x.poly.points.clone().iter().enumerate() {
                let (sx, sy): (f32, f32) = affine.apply(*x, *y);
                if ((sx - view_x).powi(2) + (sy - view_y).powi(2)).sqrt() < 10.0 / scale && self.xf.x.poly.points.len() > 3 {
                    self.xf.x.poly.points.remove(index);
                    let points: Vec<[f32; 2]> = self.xf.x.poly.points.iter().map(|point| [point.0, point.1]).collect();
                    self.call("poly_set", json!([selected, points]), Rk::Mut);
                    self.xf.x.poly.fetch_at = Instant::now() - Duration::from_secs(5);
                    return true;
                }
            }
            return false;
        }
        let Some((local_x, local_y)) = affine.inverse(view_x, view_y) else { return false };
        let closed: bool = self.xf.x.poly.data["kind"].as_str() == Some("polygon");
        if let Some((insert_at, distance, foot)) = nav::nearest_edge(&self.xf.x.poly.points, (local_x, local_y), closed) {
            let (fx, fy): (f32, f32) = affine.apply(foot.0, foot.1);
            let _ = (fx, fy);
            let screen_distance: f32 = distance * ((affine.a * affine.a + affine.b * affine.b).sqrt()).max(1e-6) * scale;
            if screen_distance < 9.0 {
                self.xf.x.poly.points.insert(insert_at, foot);
                let points: Vec<[f32; 2]> = self.xf.x.poly.points.iter().map(|point| [point.0, point.1]).collect();
                self.call("poly_set", json!([selected, points]), Rk::Mut);
                self.xf.x.poly.fetch_at = Instant::now() - Duration::from_secs(5);
                return true;
            }
        }
        false
    }
}
