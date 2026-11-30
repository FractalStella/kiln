use super::*;
use eframe::egui::{Color32, RichText};
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Gm {
    pub on: bool,
    pub item: i64,
    pub floor: i64,
    pub turns: i64,
    pub boxed: bool,
    pub info: Value,
    pub info_for: String,
}

static GM: Mutex<Option<Gm>> = Mutex::new(None);

pub fn get() -> Gm {
    GM.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

pub fn set(state: Gm) {
    if let Ok(mut g) = GM.lock() {
        *g = Some(state);
    }
}

pub fn painting() -> bool {
    get().on
}

impl Engine {
    pub(super) fn gridmap_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut state: Gm = get();
        if state.info_for != self.sel {
            state.info_for = self.sel.clone();
            state.info = Value::Null;
            acts.push(Act::Call("gm_info", json!([self.sel.clone()]), Rk::GmInfo));
        }
        let items: Vec<(i64, String)> = state.info["items"]
            .as_array()
            .map(|list| {
                list.iter().map(|item| (item["id"].as_i64().unwrap_or(0), item["name"].as_str().unwrap_or("").to_string())).collect()
            })
            .unwrap_or_default();
        super::traits_card::card(ui, "Paint tiles", super::kinds::Glyph::Tiles, |ui| {
            if items.is_empty() {
                ui.label(
                    RichText::new(
                        "This GridMap has no tiles yet. Give it a MeshLibrary (File > Export as MeshLibrary makes one from a scene).",
                    )
                    .size(11.5)
                    .color(super::theme::BONE3),
                );
            } else {
                ui.checkbox(&mut state.on, "Paint with the mouse in the 3D view");
                ui.label(
                    RichText::new("Click or drag to place the tile. Shift erases. The tile goes on the floor level below.")
                        .size(11.5)
                        .color(super::theme::BONE3),
                );
                egui::ComboBox::from_id_salt("gm_item")
                    .selected_text(items.iter().find(|i| i.0 == state.item).map(|i| i.1.clone()).unwrap_or_else(|| "Pick a tile".into()))
                    .show_ui(ui, |ui| {
                        for (id, name) in &items {
                            ui.selectable_value(&mut state.item, *id, name);
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label("Floor level");
                    ui.add(egui::DragValue::new(&mut state.floor).speed(0.2));
                    if crate::theme::small(ui, "▲").clicked() {
                        state.floor += 1;
                    }
                    if crate::theme::small(ui, "▼").clicked() {
                        state.floor -= 1;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Turn");
                    for (turns, name) in [(0i64, "0°"), (1, "90°"), (2, "180°"), (3, "270°")] {
                        ui.selectable_value(&mut state.turns, turns, name);
                    }
                });
                ui.checkbox(&mut state.boxed, "Fill a box: drag from one corner to the other");
                let cells: i64 = state.info["used"].as_i64().unwrap_or(0);
                ui.label(
                    RichText::new(format!("{cells} cell{} filled", if cells == 1 { "" } else { "s" }))
                        .size(11.0)
                        .color(Color32::from_gray(150)),
                );
            }
        });
        set(state);
    }
}
