//! The settings of a node, each with the control of the kit that fits what it holds.
use super::Desk;
use super::laid::Card;
use super::view::BoardView;
use egui::{Rect, Ui, UiBuilder};
use kiln_controls::menu::Item;
use kiln_controls::{DropDown, Field, Number, Slider, Tick, colour, field, tip};
use kiln_look::Icon;
use kiln_nodes::board::Place;
use kiln_nodes::fields::{Holds, read_colour};
use kiln_nodes::kind::Setting;
use kiln_nodes::steps::Change;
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
        let row = ui.scope_builder(UiBuilder::new().max_rect(at).id_salt((place, key)), |ui| {
            ui.set_width(at.width());
            new = tip::group_on_if(ui, !is_wired, "A wire sets it", |ui| control(ui, setting, &value));
        });
        if !setting.tip.is_empty() && !is_wired {
            row.response.on_hover_text(setting.tip);
        }
        if let Some(new) = new.filter(|new| *new != value) {
            let name = format!("Change {}", setting.name.to_lowercase());
            self.does(desk, &name, format!("{place:?} {key}"), |whole| whole.set(place, key, new).unwrap_or_default());
        }
    }

    /// Shows what kind a node is, among those that it can be turned into.
    pub(super) fn show_family(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place, card: &Card, at: Rect) {
        let Some(own) = card.kind else { return };
        let mut picked = None;
        ui.scope_builder(UiBuilder::new().max_rect(at).id_salt((place, "family")), |ui| {
            DropDown::new("What it does", own.name).width(at.width()).show(ui, |ui| {
                for kind in &card.family {
                    let item = Item::new(kind.name).tip(kind.tip);
                    let item = match Icon::named(kind.icon) {
                        _ if kind.key == own.key => item.icon(Icon::Check),
                        Some(icon) => item.icon(icon),
                        None => item,
                    };
                    if item.show(ui).clicked() {
                        picked = Some(*kind);
                    }
                }
            });
        });
        if let Some(kind) = picked.filter(|kind| kind.key != own.key) {
            let change = desk.whole().turn_into(place, kind.key);
            self.did(format!("Change to {}", kind.name.to_lowercase()), change);
        }
    }

    /// Shows the settings that the module draws.
    pub(super) fn show_form(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place, at: Rect) {
        let Some(node) = desk.whole().node(place).cloned() else { return };
        let mut inside = ui.new_child(UiBuilder::new().max_rect(at).id_salt((place, "form")));
        inside.set_width(at.width());
        let new = desk.face.form(&mut inside, place, &node, at);
        let Some((key, _)) = new.first() else { return };
        let name = format!("Change {}", desk.whole().name(place).to_lowercase());
        self.does(desk, &name, format!("{place:?} {key}"), |whole| {
            let mut change = Change::default();
            new.into_iter().for_each(|(key, value)| change.and(whole.set(place, key, value).unwrap_or_default()));
            change
        });
    }
}

/// Draws the control. Gives the value when the user changes it.
fn control(ui: &mut Ui, setting: &Setting, value: &Value) -> Option<Value> {
    let name = setting.name;
    match setting.field.holds {
        Holds::Amount(least, most) => {
            let mut amount = value.as_f64().unwrap_or_default();
            let hit = if most - least <= WIDEST {
                slider(Slider::new(&mut amount, least..=most, name), setting).show(ui)
            } else {
                Number::new(&mut amount, name).range(least..=most).unit(&unit(setting.unit)).show(ui)
            };
            hit.changed().then(|| amount.into())
        }
        Holds::Whole(least, most) => {
            let mut whole = value.as_i64().unwrap_or_default();
            let hit = if most.saturating_sub(least) as f64 <= WIDEST {
                slider(Slider::new(&mut whole, least..=most, name), setting).show(ui)
            } else {
                Number::new(&mut whole, name).range(least..=most).unit(&unit(setting.unit)).show(ui)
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

/// A slider as the setting asks for it.
fn slider<'a>(slider: Slider<'a>, setting: &Setting) -> Slider<'a> {
    let slider = slider.name_inside().unit(unit(setting.unit));
    if setting.is_spread { slider.logarithmic() } else { slider }
}

/// The unit as it stands after a number.
fn unit(unit: &str) -> String {
    if unit.is_empty() { String::new() } else { format!(" {unit}") }
}
