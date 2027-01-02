//! The settings of a node, each with the control of the kit that fits what it holds.
use super::Desk;
use super::laid::Card;
use super::view::BoardView;
use egui::{Rect, Ui, UiBuilder};
use kiln_controls::menu::Item;
use kiln_controls::{DropDown, Field, Number, Slider, Tick, colour, field, tip};
use kiln_nodes::board::{Node, Place};
use kiln_nodes::fields::{Holds, read_colour};
use kiln_nodes::kind::{Kind, Setting};
use kiln_nodes::steps::Change;
use kiln_nodes::wires::Took;
use serde_json::Value;

/// Limits wider than this are none to the user: a slider between them could not be used.
const WIDEST: f64 = 1e6;

impl BoardView {
    /// Shows a setting of a node in `at`, and keeps what the user sets it to.
    pub(super) fn show_setting(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place, setting: &'static Setting, at: Rect) {
        let Some(node) = desk.whole().node(place).cloned() else { return };
        let board = &desk.boards[&place.document];
        let Some(kind) = board.kinds.get(&node.kind) else { return };
        let key = setting.field.key;
        let value = kind.value(&node, key);
        let is_wired = node.takes.contains_key(key);
        let wires = setting.among.and_then(|dot| node.takes.get(dot));
        let among: Option<Vec<String>> = setting.named.map(|names| names(&node)).or(setting.among.map(|_| match wires {
            // Two of them can have the same name.
            Some(Took::Many(wires)) => (1..).zip(wires).map(|(n, (_, from))| format!("{n}. {}", desk.whole().name(from.place))).collect(),
            _ => vec![],
        }));
        let why_off = match &among {
            _ if is_wired => Some("A wire sets it"),
            Some(names) if names.is_empty() => Some("Join something first"),
            _ => off(kind, &node, setting),
        };
        let line = UiBuilder::new().max_rect(at).id_salt((place, key));
        let new = ui
            .scope_builder(line, |ui| {
                ui.set_width(at.width());
                row(ui, setting, &value, among.as_deref(), why_off)
            })
            .inner;
        if let Some(new) = new {
            let name = format!("Change {}", setting.name.to_lowercase());
            self.does(desk, &name, format!("{place:?} {key}"), |whole| whole.set(place, key, new).unwrap_or_default());
        }
    }

    /// Shows what kind a node is, among those that it can be turned into.
    pub(super) fn show_family(&mut self, ui: &mut Ui, desk: &mut Desk, place: Place, card: &Card, at: Rect) {
        let Some(own) = card.kind else { return };
        let mut picked = own.key;
        ui.scope_builder(UiBuilder::new().max_rect(at).id_salt((place, "family")), |ui| {
            DropDown::new("What it does", own.name).width(at.width()).show(ui, |ui| {
                for kind in &card.family {
                    let item = Item::new(kind.name).tip(kind.tip);
                    item.choose(ui, &mut picked, kind.key);
                }
            });
        });
        if let Some(kind) = card.family.iter().find(|kind| kind.key == picked && picked != own.key) {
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

/// Why a setting is off because of another one.
fn off(kind: &Kind, node: &Node, setting: &Setting) -> Option<&'static str> {
    setting.off_while.filter(|[other, _]| kind.is_on(node, other)).map(|[_, why]| why)
}

/// Draws every setting of a node that the kit has a control for, each on a line of its own, for a panel of a module: the node stands
/// on no board and has no wires. True when the user changed one.
pub fn settings(ui: &mut Ui, kind: &Kind, node: &mut Node) -> bool {
    let shown: Vec<&'static Setting> = kind.settings_of(node).filter(|setting| setting.is_plain()).collect();
    let mut is_changed = false;
    for setting in shown {
        let (key, value) = (setting.field.key, kind.value(node, setting.field.key));
        let new = ui.push_id(key, |ui| row(ui, setting, &value, None, off(kind, node, setting))).inner;
        if let Some(new) = new {
            node.settings.insert(key.into(), new);
            is_changed = true;
        }
    }
    is_changed
}

/// Draws the line of a setting, with its tooltip. `among` are the names that it picks from, when it does. Gives the value when the
/// user changes it.
fn row(ui: &mut Ui, setting: &Setting, value: &Value, among: Option<&[String]>, why_off: Option<&str>) -> Option<Value> {
    let shown = ui.scope(|ui| {
        tip::group_on_if(ui, why_off.is_none(), why_off.unwrap_or_default(), |ui| match among {
            Some(names) => picks(ui, setting, value, names),
            None => control(ui, setting, value),
        })
    });
    // A drop-down shows only what is picked.
    let is_choice = among.is_some() || matches!(setting.field.holds, Holds::Choice(_));
    let says = if setting.tip.is_empty() && is_choice { setting.name } else { setting.tip };
    if !says.is_empty() && why_off.is_none() {
        shown.response.on_hover_text(says);
    }
    shown.inner.filter(|new| new != value)
}

/// Draws a drop-down of names, such as of what comes in by the wires of a dot, and gives the number of the one that the user picks.
fn picks(ui: &mut Ui, setting: &Setting, value: &Value, names: &[String]) -> Option<Value> {
    // With fewer wires than that, the last one counts.
    let mut picked = (value.as_u64().unwrap_or(1) as usize).clamp(1, names.len().max(1));
    let shown = names.get(picked - 1).map_or("Nothing is joined", |name| name);
    let was = picked;
    DropDown::new(setting.name, shown).width(ui.available_width()).show(ui, |ui| {
        for (n, name) in names.iter().enumerate() {
            Item::new(name).choose(ui, &mut picked, n + 1);
        }
    });
    (picked != was).then(|| picked.into())
}

/// Draws the control. Gives the value when the user changes it.
fn control(ui: &mut Ui, setting: &Setting, value: &Value) -> Option<Value> {
    let (name, before) = (setting.name, format!("{} ", setting.name));
    match setting.field.holds {
        Holds::Amount(least, most) => {
            let mut amount = value.as_f64().unwrap_or_default();
            let hit = if most - least <= WIDEST {
                slider(Slider::new(&mut amount, least..=most, name), setting).show(ui)
            } else {
                Number::new(&mut amount, name).before(&before).range(least..=most).unit(&unit(setting.unit)).show(ui)
            };
            hit.changed().then(|| amount.into())
        }
        Holds::Whole(least, most) => {
            let mut whole = value.as_i64().unwrap_or_default();
            let hit = if most.saturating_sub(least) as f64 <= WIDEST {
                slider(Slider::new(&mut whole, least..=most, name), setting).show(ui)
            } else {
                Number::new(&mut whole, name).before(&before).range(least..=most).unit(&unit(setting.unit)).show(ui)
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

/// The unit as it stands after a number: 90° and 4 px.
fn unit(unit: &str) -> String {
    if unit.is_empty() || unit == "°" { unit.into() } else { format!(" {unit}") }
}
