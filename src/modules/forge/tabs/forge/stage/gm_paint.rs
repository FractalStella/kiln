use super::tile_ed::TileTool;
use super::*;
use eframe::egui::RichText;
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Gm {
    /// The tool in the hand; None while clicks pick nodes.
    pub tool: Option<TileTool>,
    pub item: i64,
    pub floor: i64,
    pub turns: i64,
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

/// The tool that clicks and drags on a grid map go to.
pub fn painting() -> Option<TileTool> {
    get().tool
}

pub fn hold(tool: Option<TileTool>) {
    set(Gm { tool, ..get() });
}

/// The host says which tile was clicked with Pick: paint with it.
pub(super) fn picked(reply: &Value) {
    if let (Some(item), Some(turns)) = (reply["item"].as_i64(), reply["turns"].as_i64()) {
        set(Gm { item, turns, tool: Some(TileTool::Paint), ..get() });
    }
}

impl Engine {
    /// Paints or erases the cell under the pointer.
    pub(super) fn gm_dab(&mut self, at: (f32, f32), shift: bool) {
        let state = get();
        if matches!(state.tool, Some(TileTool::Paint | TileTool::Erase)) {
            let erase = shift || state.tool == Some(TileTool::Erase);
            self.call("gm_paint", json!([self.sel, at.0, at.1, state.item, erase, state.floor, state.turns]), Rk::Quiet);
        }
    }

    /// Starts a stroke: what is painted until [Self::gm_release] is one undo step.
    pub(super) fn gm_press(&mut self, at: (f32, f32), shift: bool) {
        self.call("tile_begin", json!([self.sel]), Rk::Quiet);
        self.gm_dab(at, shift);
    }

    pub(super) fn gm_release(&mut self) {
        self.call("tile_end", json!([self.sel]), Rk::Quiet);
        self.need_refresh = true;
    }

    pub(super) fn gm_box(&mut self, from: (f32, f32), to: (f32, f32), erase: bool) {
        let state = get();
        let args = json!([self.sel, from.0, from.1, to.0, to.1, erase, state.floor, state.item, state.turns]);
        self.call("gm_box", args, Rk::Mut);
        self.need_refresh = true;
    }

    /// A click with the tool in the hand.
    pub(super) fn gm_click(&mut self, at: (f32, f32), shift: bool) {
        let state = get();
        match state.tool {
            Some(TileTool::Box) => self.gm_box(at, at, shift),
            Some(TileTool::Fill) => {
                let args = json!([self.sel, at.0, at.1, shift, state.floor, state.item, state.turns]);
                self.call("gm_fill", args, Rk::Mut);
            }
            Some(TileTool::Pick) => self.call("gm_pick", json!([self.sel, at.0, at.1, state.floor]), Rk::GmPick),
            _ => {
                self.gm_press(at, shift);
                self.gm_release();
            }
        }
        self.call("gm_info", json!([self.sel]), Rk::GmInfo);
    }

    /// The tile to paint with. The tools are above the scene (pick_tools.rs).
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
        super::traits_card::card(ui, "Tiles", super::kinds::Glyph::Tiles, |ui| {
            if items.is_empty() {
                ui.label(
                    RichText::new(
                        "This GridMap has no tiles yet. Give it a MeshLibrary (right-click a scene file › Export as MeshLibrary makes one).",
                    )
                    .size(crate::theme::text::BODY)
                    .color(super::theme::TEXT_MUTED),
                );
            } else {
                crate::theme::kit::ComboBox::from_id_salt("gm_item")
                    .selected_text(items.iter().find(|i| i.0 == state.item).map(|i| i.1.clone()).unwrap_or_else(|| "Pick a tile".into()))
                    .show_ui(ui, |ui| {
                        for (id, name) in &items {
                            crate::theme::kit::selectable_value(ui, &mut state.item, *id, name);
                        }
                    });
                let cells: i64 = state.info["used"].as_i64().unwrap_or(0);
                ui.label(
                    RichText::new(format!("{cells} cell{} filled", if cells == 1 { "" } else { "s" }))
                        .size(crate::theme::text::SMALL)
                        .color(crate::theme::TEXT_MUTED),
                );
            }
        });
        set(state);
    }
}
