use super::*;
use eframe::egui::{Color32, Rect, Stroke, pos2, vec2};
use std::sync::Mutex;

#[derive(Clone, Default)]
struct CurveData {
    for_key: (String, String),
    data: Value,
}

static CURVE: Mutex<Option<CurveData>> = Mutex::new(None);

fn get() -> CurveData {
    CURVE.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

fn put(state: CurveData) {
    if let Ok(mut g) = CURVE.lock() {
        *g = Some(state);
    }
}

pub fn store(reply: &Value) {
    let mut state: CurveData = get();
    if reply["ok"] == Value::Bool(true) {
        state.data = reply.clone();
    }
    put(state);
}

impl Engine {
    pub(super) fn curve_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut state: CurveData = get();
        let key: (String, String) = (self.sel.clone(), self.sub.join("/"));
        if state.for_key != key {
            state.for_key = key.clone();
            state.data = Value::Null;
            acts.push(Act::Call("curve", json!([self.sel.clone(), self.sub.clone(), "get"]), Rk::Curve));
        }
        super::traits_card::card(ui, "Curve", super::kinds::Glyph::Path, |ui| {
            if state.data.is_null() {
                ui.label("Reading the curve…");
                return;
            }
            let points: Vec<(f32, f32)> = state.data["pts"]
                .as_array()
                .map(|list| list.iter().map(|p| (p[0].as_f64().unwrap_or(0.0) as f32, p[1].as_f64().unwrap_or(0.0) as f32)).collect())
                .unwrap_or_default();
            let line: Vec<f32> = state.data["line"]
                .as_array()
                .map(|list| list.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect())
                .unwrap_or_default();
            let (min_x, max_x): (f32, f32) =
                (state.data["min_x"].as_f64().unwrap_or(0.0) as f32, state.data["max_x"].as_f64().unwrap_or(1.0) as f32);
            let (min_y, max_y): (f32, f32) =
                (state.data["min"].as_f64().unwrap_or(0.0) as f32, state.data["max"].as_f64().unwrap_or(1.0) as f32);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), 150.0), egui::Sense::click_and_drag());
            let painter = ui.painter();
            painter.rect_filled(rect, 3.0, theme::INK0);
            let inner: Rect = rect.shrink(8.0);
            let to_screen = |x: f32, y: f32| {
                pos2(
                    inner.left() + (x - min_x) / (max_x - min_x).max(1e-6) * inner.width(),
                    inner.bottom() - (y - min_y) / (max_y - min_y).max(1e-6) * inner.height(),
                )
            };
            let to_curve = |p: egui::Pos2| {
                (
                    (p.x - inner.left()) / inner.width() * (max_x - min_x) + min_x,
                    (inner.bottom() - p.y) / inner.height() * (max_y - min_y) + min_y,
                )
            };
            for step in 0..=4 {
                let t: f32 = step as f32 / 4.0;
                painter.line_segment(
                    [pos2(inner.left(), inner.top() + t * inner.height()), pos2(inner.right(), inner.top() + t * inner.height())],
                    Stroke::new(1.0, Color32::from_white_alpha(14)),
                );
                painter.line_segment(
                    [pos2(inner.left() + t * inner.width(), inner.top()), pos2(inner.left() + t * inner.width(), inner.bottom())],
                    Stroke::new(1.0, Color32::from_white_alpha(14)),
                );
            }
            if line.len() > 1 {
                let shape: Vec<egui::Pos2> = line
                    .iter()
                    .enumerate()
                    .map(|(i, v)| to_screen(min_x + (max_x - min_x) * i as f32 / (line.len() - 1) as f32, *v))
                    .collect();
                painter.add(egui::Shape::line(shape, Stroke::new(2.0, theme::EMBER_HI)));
            }
            let id: egui::Id = ui.id().with("curve_drag");
            let mut dragging: Option<usize> = ui.data_mut(|d| d.get_temp::<Option<usize>>(id)).flatten();
            let pointer: Option<egui::Pos2> = response.interact_pointer_pos().or(response.hover_pos());
            let near = |p: egui::Pos2| points.iter().position(|(x, y)| to_screen(*x, *y).distance(p) < 8.0);
            if response.drag_started() {
                if let Some(p) = pointer {
                    dragging = near(p);
                }
            }
            if let (Some(index), true, Some(p)) = (dragging, response.dragged(), pointer) {
                let (x, y) = to_curve(p);
                acts.push(Act::Call(
                    "curve",
                    json!([self.sel.clone(), self.sub.clone(), "set", index, x.clamp(min_x, max_x), y.clamp(min_y, max_y)]),
                    Rk::Curve,
                ));
            }
            if response.drag_stopped() {
                dragging = None;
            }
            if response.clicked() {
                if let Some(p) = pointer {
                    if near(p).is_none() {
                        let (x, y) = to_curve(p);
                        acts.push(Act::Call(
                            "curve",
                            json!([self.sel.clone(), self.sub.clone(), "add", 0, x.clamp(min_x, max_x), y.clamp(min_y, max_y)]),
                            Rk::Curve,
                        ));
                    }
                }
            }
            if response.secondary_clicked() {
                if let Some(index) = pointer.and_then(near) {
                    if points.len() > 1 {
                        acts.push(Act::Call("curve", json!([self.sel.clone(), self.sub.clone(), "del", index]), Rk::Curve));
                    }
                }
            }
            for (i, (x, y)) in points.iter().enumerate() {
                let on: bool = dragging == Some(i);
                painter.circle_filled(to_screen(*x, *y), if on { 6.0 } else { 4.5 }, if on { theme::EMBER_HI } else { Color32::WHITE });
            }
            ui.data_mut(|d| d.insert_temp(id, dragging));
            ui.label(
                egui::RichText::new("Click to add a point, drag to move it, right-click a point to delete it.")
                    .size(11.0)
                    .color(theme::BONE3),
            );
        });
        put(state);
    }
}
