use super::*;
use crate::ui::curve::{CurveView, Edit};
use std::sync::Mutex;

const CURVE_H: f32 = 150.0;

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
            let number = |v: &Value, or: f64| v.as_f64().unwrap_or(or) as f32;
            let points: Vec<[f32; 2]> = state.data["pts"]
                .as_array()
                .map(|list| list.iter().map(|p| [number(&p[0], 0.0), number(&p[1], 0.0)]).collect())
                .unwrap_or_default();
            let (min_x, max_x) = (number(&state.data["min_x"], 0.0), number(&state.data["max_x"], 1.0));
            let (min_y, max_y) = (number(&state.data["min"], 0.0), number(&state.data["max"], 1.0));
            let samples: &[Value] = state.data["line"].as_array().map(|l| l.as_slice()).unwrap_or_default();
            let steps = samples.len().saturating_sub(1).max(1) as f32;
            let line: Vec<[f32; 2]> =
                samples.iter().enumerate().map(|(i, v)| [min_x + (max_x - min_x) * i as f32 / steps, number(v, 0.0)]).collect();
            let (_, edit) = CurveView::new(min_x..=max_x, min_y..=max_y, &line, CURVE_H).points(&points).show(ui);
            let call = |op: &str, index: usize, at: [f32; 2]| {
                Act::Call("curve", json!([self.sel.clone(), self.sub.clone(), op, index, at[0], at[1]]), Rk::Curve)
            };
            match edit {
                Some(Edit::Add(at)) => acts.push(call("add", 0, at)),
                Some(Edit::Move(index, at)) => acts.push(call("set", index, at)),
                Some(Edit::Delete(index)) => acts.push(call("del", index, [0.0; 2])),
                None => {}
            }
        });
        put(state);
    }
}
