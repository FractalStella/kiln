use super::theme_ed::colour;
use super::*;
use crate::ui::gradient::{self, Edit, Stop};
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
            let byte = |c: [f32; 4]| c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            let stops: Vec<Stop> = state.data["stops"]
                .as_array()
                .map(|list| list.iter().map(|s| Stop { at: s["o"].as_f64().unwrap_or(0.0) as f32, col: byte(colour(&s["c"])) }).collect())
                .unwrap_or_default();
            let line: Vec<[u8; 4]> =
                state.data["line"].as_array().map(|list| list.iter().map(|c| byte(colour(c))).collect()).unwrap_or_default();
            let view = gradient::Editor { stops: &stops, preview: Some(&line), min: 1, ordered: true };
            let call = |op: &str, index: usize, offset: f32, rgba: [f32; 4]| {
                Act::Call("gradient", json!([self.sel.clone(), self.sub.clone(), op, index, offset, rgba]), Rk::Gradient)
            };
            match gradient::editor(ui, egui::Id::unique("forge_gradient"), &view) {
                Some(Edit::Add(at)) => acts.push(call("add", 0, at, [0.0; 4])),
                Some(Edit::Move(index, at)) => acts.push(call("move", index, at, [0.0; 4])),
                Some(Edit::Delete(index)) => acts.push(call("del", index, 0.0, [0.0; 4])),
                Some(Edit::Colour(index, c)) => acts.push(call("color", index, 0.0, c.map(|v| v as f32 / 255.0))),
                Some(Edit::Flip) => acts.push(call("flip", 0, 0.0, [0.0; 4])),
                None => {}
            }
        });
        put(state);
    }
}
