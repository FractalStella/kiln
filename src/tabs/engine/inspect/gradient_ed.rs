use super::*;
use eframe::egui::{Color32, Rect, Stroke, pos2, vec2};
use std::sync::Mutex;

#[derive(Clone, Default)]
struct GradientData {
    for_key: (String, String),
    data: Value,
}

static GRADIENT: Mutex<Option<GradientData>> = Mutex::new(None);

fn get() -> GradientData {
    GRADIENT.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

fn put(state: GradientData) {
    if let Ok(mut g) = GRADIENT.lock() {
        *g = Some(state);
    }
}

pub fn store(reply: &Value) {
    let mut state: GradientData = get();
    if reply["ok"] == Value::Bool(true) {
        state.data = reply.clone();
    }
    put(state);
}

fn colour(value: &Value) -> [f32; 4] {
    let get = |index: usize| value[index].as_f64().unwrap_or(1.0) as f32;
    [get(0), get(1), get(2), get(3)]
}

impl Engine {
    pub(super) fn gradient_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut state: GradientData = get();
        let key: (String, String) = (self.sel.clone(), self.sub.join("/"));
        if state.for_key != key {
            state.for_key = key.clone();
            state.data = Value::Null;
            acts.push(Act::Call("gradient", json!([self.sel.clone(), self.sub.clone(), "get"]), Rk::Gradient));
        }
        super::traits_card::card(ui, "Gradient", super::kinds::Glyph::Path, |ui| {
            if state.data.is_null() {
                ui.label("Reading the gradient…");
                return;
            }
            let stops: Vec<(f32, [f32; 4])> = state.data["stops"]
                .as_array()
                .map(|list| list.iter().map(|s| (s["o"].as_f64().unwrap_or(0.0) as f32, colour(&s["c"]))).collect())
                .unwrap_or_default();
            let line: Vec<[f32; 4]> = state.data["line"].as_array().map(|list| list.iter().map(colour).collect()).unwrap_or_default();
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(160.0), 56.0), egui::Sense::click_and_drag());
            let bar: Rect = Rect::from_min_size(rect.left_top() + vec2(8.0, 4.0), vec2(rect.width() - 16.0, 28.0));
            let painter = ui.painter();
            for (i, c) in line.iter().enumerate() {
                let x0: f32 = bar.left() + bar.width() * i as f32 / line.len().max(1) as f32;
                let x1: f32 = bar.left() + bar.width() * (i + 1) as f32 / line.len().max(1) as f32;
                painter.rect_filled(
                    Rect::from_min_max(pos2(x0, bar.top()), pos2(x1 + 0.5, bar.bottom())),
                    0.0,
                    Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255),
                );
            }
            painter.rect_stroke(bar, 2.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
            let marker = |offset: f32| pos2(bar.left() + bar.width() * offset, bar.bottom() + 12.0);
            let id: egui::Id = ui.id().with("gradient_sel");
            let mut selected: usize = ui.data_mut(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(stops.len().saturating_sub(1));
            let pointer: Option<egui::Pos2> = response.interact_pointer_pos().or(response.hover_pos());
            let near = |p: egui::Pos2| stops.iter().position(|(o, _)| marker(*o).distance(p) < 9.0);
            if response.drag_started() || response.clicked() {
                if let Some(index) = pointer.and_then(near) {
                    selected = index;
                }
            }
            if response.dragged() {
                if let Some(p) = pointer {
                    let offset: f32 = ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                    acts.push(Act::Call("gradient", json!([self.sel.clone(), self.sub.clone(), "move", selected, offset]), Rk::Gradient));
                }
            }
            if response.clicked() {
                if let Some(p) = pointer {
                    if near(p).is_none() && p.y < bar.bottom() + 4.0 {
                        let offset: f32 = ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                        acts.push(Act::Call("gradient", json!([self.sel.clone(), self.sub.clone(), "add", 0, offset]), Rk::Gradient));
                    }
                }
            }
            if response.secondary_clicked() {
                if let Some(index) = pointer.and_then(near) {
                    if stops.len() > 1 {
                        acts.push(Act::Call("gradient", json!([self.sel.clone(), self.sub.clone(), "del", index]), Rk::Gradient));
                    }
                }
            }
            for (i, (offset, c)) in stops.iter().enumerate() {
                let at: egui::Pos2 = marker(*offset);
                let on: bool = i == selected;
                painter.add(egui::Shape::convex_polygon(
                    vec![at + vec2(0.0, -8.0), at + vec2(-6.0, 4.0), at + vec2(6.0, 4.0)],
                    Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8),
                    Stroke::new(if on { 2.0 } else { 1.0 }, if on { theme::EMBER_HI } else { Color32::WHITE }),
                ));
            }
            if let Some((offset, c)) = stops.get(selected) {
                ui.horizontal(|ui| {
                    ui.label(format!("Stop at {:.2}", offset));
                    let mut rgba: [f32; 4] = *c;
                    if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                        acts.push(Act::Call(
                            "gradient",
                            json!([self.sel.clone(), self.sub.clone(), "color", selected, 0.0, rgba]),
                            Rk::Gradient,
                        ));
                    }
                });
            }
            ui.data_mut(|d| d.insert_temp(id, selected));
            ui.label(
                egui::RichText::new("Click the bar to add a stop, drag a stop to move it, right-click to delete it.")
                    .size(11.0)
                    .color(theme::BONE3),
            );
        });
        put(state);
    }
}
