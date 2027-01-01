//! The settings of a node, each with the control of the kit that fits what it holds.
use super::Desk;
use super::view::BoardView;
use egui::{Rect, Ui};
use kiln_controls::{DropDown, Field, Number, Slider, Tick, colour, field, tip};
use kiln_nodes::board::Place;
use kiln_nodes::fields::{Holds, read_colour};
use kiln_nodes::kind::Setting;
use serde_json::Value;

/// Limits wider than this are none to the user: a slider between them could not be used.
const WIDEST: f64 = 1e6;

impl BoardView {
    /// Shows a setting of a node in `at`, and keeps what the user sets it to.
    pub(super) fn show_setting(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place, setting: &'static Setting, at: Rect) {
        let board = &desk.boards[&place.document];
        let Some(node) = board.nodes.get(&place.item.id()) else { return };
        let Some(kind) = board.kinds.get(&node.kind) else { return };
        let key = setting.field.key;
        let value = kind.value(node, key);
        let is_wired = node.takes.contains_key(key);
        let mut new = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(at).id_salt((place, key)), |ui| {
            ui.set_width(at.width());
            new = tip::group_on_if(ui, !is_wired, "A wire sets it", |ui| control(ui, setting, &value));
        });
        if let Some(new) = new.filter(|new| *new != value) {
            let name = format!("Change {}", setting.name.to_lowercase());
            self.does(desk, &name, format!("{place:?} {key}"), |whole| whole.set(place, key, new).unwrap_or_default());
        }
    }
}

/// Draws the control. Gives the value when the user changes it.
fn control(ui: &mut Ui, setting: &Setting, value: &Value) -> Option<Value> {
    let name = setting.name;
    match setting.field.holds {
        Holds::Amount(least, most) => {
            let mut amount = value.as_f64().unwrap_or_default();
            let unit = unit(setting.unit);
            let hit = if most - least <= WIDEST {
                Slider::new(&mut amount, least..=most, name).name_inside().unit(unit).show(ui)
            } else {
                Number::new(&mut amount, name).range(least..=most).unit(&unit).show(ui)
            };
            hit.changed().then(|| amount.into())
        }
        Holds::Whole(least, most) => {
            let mut whole = value.as_i64().unwrap_or_default();
            let unit = unit(setting.unit);
            let hit = if most.saturating_sub(least) as f64 <= WIDEST {
                Slider::new(&mut whole, least..=most, name).name_inside().unit(unit).show(ui)
            } else {
                Number::new(&mut whole, name).range(least..=most).unit(&unit).show(ui)
            };
            hit.changed().then(|| whole.into())
        }
        Holds::Choice(of) => {
            let list: Vec<(&str, &str)> = of.iter().map(|choice| (choice.key, choice.name)).collect();
            let mut key = of.iter().map(|choice| choice.key).find(|key| value == key).unwrap_or_default();
            DropDown::new(name, "").width(ui.available_width()).pick(ui, &mut key, &list).changed().then(|| key.into())
        }
        Holds::YesNo => {
            let mut yes = value == true;
            Tick::new(&mut yes, name).show(ui).changed().then(|| yes.into())
        }
        Holds::Colour => {
            let mut rgb = value.as_str().and_then(read_colour).unwrap_or_default();
            let row = ui.horizontal(|ui| {
                let hit = colour::button(ui, &mut rgb, name);
                ui.label(name);
                hit
            });
            row.inner.changed().then(|| kiln_base::colour::rgb_hex(rgb).into())
        }
        Holds::Words => {
            let (id, width) = (ui.scope_id().with("words"), ui.available_width());
            let words = value.as_str().unwrap_or_default().to_string();
            field::typed(ui, id, words, |words| Field::line(words, name).hint(name).width(width)).1.map(Value::from)
        }
        // A kind with another type of setting shows it in its picture.
        _ => None,
    }
}

/// The unit as it stands after a number.
fn unit(unit: &str) -> String {
    if unit.is_empty() { String::new() } else { format!(" {unit}") }
}
