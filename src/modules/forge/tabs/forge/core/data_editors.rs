use crate::theme;
use eframe::egui::{self, RichText};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum T {
    Text,
    Multi,
    Int,
    Real,
    Bool,
    BoolOn,
    Pick(&'static [&'static str]),
    Path,
    Tags,
    Stats,
    Vars,
    Json,
    Cmds,
    Objs(&'static [Fl]),
    Obj(&'static [Fl]),
    ObjMap(&'static str, &'static [Fl]),
    ListMap(&'static [Fl]),
}

#[derive(Clone, Copy)]
pub(super) struct Fl {
    pub key: &'static str,
    pub label: &'static str,
    pub ty: T,
}

const fn fl(key: &'static str, label: &'static str, ty: T) -> Fl {
    Fl { key, label, ty }
}

#[derive(Clone, Copy)]
pub(super) enum Shape {
    List(&'static [Fl]),
    Keyed(&'static [Fl]),
    Single(&'static [Fl]),
}

pub(super) struct Doc {
    pub id: &'static str,
    pub title: &'static str,
    pub file: &'static str,
    pub kit: &'static str,
    pub sections: &'static [(&'static str, &'static str, Shape)],
}

const TARGETS: &[&str] = &["one_foe", "all_foes", "one_ally", "all_allies", "self"];
const SKILL_TYPES: &[&str] = &["damage", "heal", "revive", "states"];
const RARITIES: &[&str] = &["", "common", "uncommon", "rare", "epic", "legendary"];

const DROP: &[Fl] = &[fl("item", "Item", T::Text), fl("chance", "Chance (0 to 1)", T::Real)];
const ACTION: &[Fl] = &[fl("skill", "Skill", T::Text), fl("weight", "Weight", T::Int), fl("hp_below", "Only below HP (0 to 1)", T::Real)];
const APPLY: &[Fl] = &[fl("state", "State", T::Text), fl("chance", "Chance (0 to 1)", T::Real), fl("turns", "Turns", T::Int)];
const STEP: &[Fl] = &[
    fl("id", "Id", T::Text),
    fl("text", "Text", T::Text),
    fl("map", "Marker: map", T::Text),
    fl("marker", "Marker: spawn point", T::Text),
];
const REWARD: &[Fl] = &[fl("gold", "Gold", T::Int), fl("items", "Items", T::Stats), fl("commands", "Then run", T::Cmds)];
const LEVEL: &[Fl] = &[fl("name", "Level name", T::Text), fl("at", "From points", T::Int)];
const MONTH: &[Fl] = &[fl("name", "Name", T::Text), fl("days", "Days", T::Int)];
const PHASE: &[Fl] = &[fl("name", "Name", T::Text), fl("from", "From (HH:MM)", T::Text)];
const HOLIDAY: &[Fl] = &[fl("name", "Name", T::Text), fl("month", "Month number", T::Int), fl("day", "Day", T::Int)];
const SLOT: &[Fl] = &[
    fl("days", "Days (Mon, Tue…)", T::Tags),
    fl("from", "From (HH:MM)", T::Text),
    fl("to", "To (HH:MM)", T::Text),
    fl("map", "Map", T::Text),
    fl("spawn", "Spawn point", T::Text),
    fl("doing", "Doing", T::Text),
    fl("enter", "Walks in from spawn", T::Text),
    fl("leave", "Walks out to spawn", T::Text),
];
const TINT: &[Fl] = &[fl("phase", "Part of the day", T::Text), fl("color", "Colour (#rrggbb)", T::Text)];
const RECIPE: &[Fl] = &[fl("ingredients", "Ingredients", T::Stats), fl("yields", "Makes", T::Int), fl("station", "Station", T::Text)];

const ACTORS: &[Fl] = &[
    fl("name", "Name", T::Text),
    fl("hp", "HP", T::Int),
    fl("mp", "MP", T::Int),
    fl("stats", "Stats", T::Stats),
    fl("skills", "Skills", T::Tags),
    fl("growth", "Growth per level", T::Stats),
    fl("exp_base", "Exp to level", T::Int),
    fl("portrait", "Portrait picture", T::Path),
    fl("sprite", "Battler picture", T::Path),
    fl("row", "Row", T::Pick(&["", "front", "back"])),
];
const ENEMIES: &[Fl] = &[
    fl("name", "Name", T::Text),
    fl("hp", "HP", T::Int),
    fl("stats", "Stats", T::Stats),
    fl("exp", "Exp", T::Int),
    fl("gold", "Gold", T::Int),
    fl("drops", "Drops", T::Objs(DROP)),
    fl("actions", "Actions", T::Objs(ACTION)),
    fl("weak", "Weak to", T::Stats),
    fl("resist", "Resists", T::Stats),
    fl("immune", "Immune to", T::Tags),
    fl("sprite", "Battler picture", T::Path),
    fl("frames", "Animation frames", T::Int),
    fl("phases", "Boss phases", T::Objs(PHASES)),
];
const PHASES: &[Fl] = &[
    fl("hp_below", "When HP below (0 to 1)", T::Real),
    fl("actions", "Use actions", T::Objs(ACTION)),
    fl("say", "Say", T::Text),
    fl("music", "Music", T::Path),
    fl("commands", "Run", T::Cmds),
];
const SKILLS: &[Fl] = &[
    fl("name", "Name", T::Text),
    fl("mp", "MP cost", T::Int),
    fl("target", "Target", T::Pick(TARGETS)),
    fl("type", "Type", T::Pick(SKILL_TYPES)),
    fl("stat", "Uses stat", T::Text),
    fl("base", "Base power", T::Real),
    fl("scale", "Stat scale", T::Real),
    fl("element", "Element", T::Text),
    fl("hit", "Hit chance (0 to 1)", T::Real),
    fl("states", "Applies states", T::Objs(APPLY)),
    fl("sound", "Sound", T::Path),
    fl("animation", "Effect picture", T::Path),
    fl("summon", "Summons enemy", T::Text),
    fl("combo", "Combo with skills", T::Tags),
];
const STATES: &[Fl] = &[
    fl("name", "Name", T::Text),
    fl("turns", "Turns", T::Int),
    fl("dot", "Damage over time (share of HP)", T::Real),
    fl("mods", "Stat multipliers", T::Stats),
    fl("skip", "Skips the turn", T::Bool),
    fl("no_skills", "Cannot use skills", T::Bool),
    fl("wake_on_hit", "Ends when hit", T::Bool),
    fl("confuse", "Confuses", T::Bool),
];
const TROOPS: &[Fl] = &[
    fl("enemies", "Enemies", T::Tags),
    fl("can_escape", "Can escape", T::BoolOn),
    fl("background", "Background picture", T::Path),
    fl("music", "Music", T::Path),
    fl("win", "On win", T::Cmds),
    fl("lose", "On loss", T::Cmds),
];
const ITEMS: &[Fl] = &[
    fl("id", "Id", T::Text),
    fl("name", "Name", T::Text),
    fl("desc", "Description", T::Multi),
    fl("icon", "Icon", T::Path),
    fl("category", "Category", T::Text),
    fl("rarity", "Rarity", T::Pick(RARITIES)),
    fl("tags", "Tags", T::Tags),
    fl("price", "Price", T::Int),
    fl("max", "Most you can carry", T::Int),
    fl("sell", "Can be sold", T::BoolOn),
    fl("slot", "Equipment slot", T::Text),
    fl("stats", "Stats when worn", T::Stats),
    fl("use", "When used", T::Cmds),
    fl("consume", "Used up", T::BoolOn),
    fl("craft", "Recipe", T::Obj(RECIPE)),
];
const QUESTS: &[Fl] = &[
    fl("title", "Title", T::Text),
    fl("desc", "Description", T::Multi),
    fl("steps", "Steps", T::Objs(STEP)),
    fl("reward", "Reward", T::Obj(REWARD)),
    fl("map", "Marker: map", T::Text),
    fl("marker", "Marker: spawn point", T::Text),
];
const RELATIONS: &[Fl] = &[
    fl("name", "Name", T::Text),
    fl("max", "Most points", T::Int),
    fl("levels", "Levels", T::Objs(LEVEL)),
    fl("likes", "Likes", T::Tags),
    fl("dislikes", "Dislikes", T::Tags),
    fl("gift", "Points per gift", T::Int),
    fl("talk", "Points per talk", T::Int),
];
const TIME: &[Fl] = &[
    fl("start_day", "First day", T::Int),
    fl("start_time", "Start time (HH:MM)", T::Text),
    fl("weekdays", "Weekday names", T::Tags),
    fl("months", "Months", T::Objs(MONTH)),
    fl("year_start", "First year", T::Int),
    fl("phases", "Parts of the day", T::Objs(PHASE)),
    fl("holidays", "Holidays", T::Objs(HOLIDAY)),
    fl("schedules", "Who is where", T::ListMap(SLOT)),
    fl("tint", "Light by part of day", T::Objs(TINT)),
    fl("clock", "Show the clock from the start", T::Bool),
];
const TRACKS: &[Fl] = &[
    fl("id", "Id", T::Text),
    fl("title", "Title", T::Text),
    fl("artist", "Artist", T::Text),
    fl("path", "File", T::Path),
    fl("unlock", "Unlocked by (always or a moment id)", T::Text),
];

const OPTION: &[Fl] = &[fl("label", "Label", T::Text), fl("vars", "Sets variables", T::Vars)];
const MOUTH: &[Fl] = &[
    fl("half", "Half open", T::Path),
    fl("open", "Open", T::Path),
    fl("A", "A", T::Path),
    fl("E", "E", T::Path),
    fl("I", "I", T::Path),
    fl("O", "O", T::Path),
    fl("U", "U", T::Path),
];
pub(super) const CAST_EXTRA: &[Fl] = &[
    fl("text_speed", "Text speed (1 = normal, 0.5 = slow)", T::Real),
    fl("mouths", "Mouth pictures per face (lip sync)", T::ObjMap("face, such as default", MOUTH)),
];

pub(super) const MOMENT_EXTRA: &[Fl] = &[
    fl("cast", "Characters (gallery pages)", T::Tags),
    fl("free_look", "Free camera in the replay", T::Bool),
    fl("cover", "Gallery picture (for thumbnails)", T::Path),
    fl("options", "Choices before the replay", T::Objs(OPTION)),
];

const PRONOUN_SETS: &[Fl] = &[
    fl("she", "she / her / her / hers / herself", T::Tags),
    fl("he", "he / him / his / his / himself", T::Tags),
    fl("they", "they / them / their / theirs / themself", T::Tags),
    fl("it", "it / it / its / its / itself", T::Tags),
];
const LANGUAGE: &[Fl] = &[fl("pronouns", "Pronouns (5 words each)", T::Obj(PRONOUN_SETS)), fl("verbs", "Verbs (singular|plural)", T::Vars)];

pub(super) const DOCS: &[Doc] = &[
    Doc { id: "items", title: "Items", file: "kiln/items.json", kit: "items", sections: &[("", "Items", Shape::List(ITEMS))] },
    Doc {
        id: "battle",
        title: "Battles",
        file: "kiln/battle.json",
        kit: "battle",
        sections: &[
            ("actors", "Party", Shape::Keyed(ACTORS)),
            ("enemies", "Enemies", Shape::Keyed(ENEMIES)),
            ("skills", "Skills", Shape::Keyed(SKILLS)),
            ("states", "States", Shape::Keyed(STATES)),
            ("troops", "Troops", Shape::Keyed(TROOPS)),
        ],
    },
    Doc { id: "quests", title: "Quests", file: "kiln/quests.json", kit: "quests", sections: &[("", "Quests", Shape::Keyed(QUESTS))] },
    Doc {
        id: "relations",
        title: "Relationships",
        file: "kiln/relations.json",
        kit: "relations",
        sections: &[("", "People", Shape::Keyed(RELATIONS))],
    },
    Doc { id: "time", title: "Time", file: "kiln/time.json", kit: "time", sections: &[("", "Calendar", Shape::Single(TIME))] },
    Doc {
        id: "pronouns",
        title: "Pronouns per language",
        file: "kiln/pronouns.json",
        kit: "text",
        sections: &[("", "Languages", Shape::Keyed(LANGUAGE))],
    },
    Doc { id: "music", title: "Music room", file: "kiln/music.json", kit: "music_room", sections: &[("", "Tracks", Shape::List(TRACKS))] },
];

#[derive(Default)]
pub(super) struct DataEditors {
    project: PathBuf,
    doc: usize,
    section: usize,
    loaded: Option<usize>,
    data: Value,
    selected: String,
    new_id: String,
    dirty: bool,
}

fn show(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn set_or_remove(obj: &mut Value, key: &str, value: Option<Value>) {
    match value {
        Some(v) => obj[key] = v,
        None => {
            if let Some(map) = obj.as_object_mut() {
                map.remove(key);
            }
        }
    }
}

fn buffered(ui: &mut egui::Ui, id: egui::Id, current: String, width: f32, hint: &str, multi: bool) -> Option<String> {
    let edit_id = id.with("edit");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let mut buffer: String = if focused { ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone()) } else { current };
    let widget = if multi {
        egui::TextEdit::multiline(&mut buffer).desired_rows(2).desired_width(f32::INFINITY)
    } else {
        egui::TextEdit::singleline(&mut buffer).desired_width(width).hint_text(hint)
    };
    let response = ui.add(widget.id(edit_id));
    if response.has_focus() || response.changed() {
        ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
    }
    response.changed().then_some(buffer)
}

fn number(text: &str, whole: bool) -> Result<Option<Value>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(i) = text.parse::<i64>() {
        return Ok(Some(json!(i)));
    }
    if whole {
        return Err(());
    }
    match text.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(Some(json!(x))),
        _ => Err(()),
    }
}

fn scalar(text: &str) -> Value {
    match number(text, false) {
        Ok(Some(value)) => value,
        _ if text == "true" => json!(true),
        _ if text == "false" => json!(false),
        _ => json!(text),
    }
}

fn caption(ui: &mut egui::Ui, text: &str) {
    crate::forge_ui::left_label(ui, text, 150.0, theme::ROW_H, theme::BONE2);
}

pub(super) fn edit_fields(ui: &mut egui::Ui, obj: &mut Value, fields: &[Fl], files: &[String]) {
    if !obj.is_object() {
        *obj = json!({});
    }
    for fd in fields {
        let id = ui.scope_id().with(("data_field", fd.key));
        edit_field(ui, obj, fd, files, id);
    }
}

fn edit_field(ui: &mut egui::Ui, obj: &mut Value, fd: &Fl, files: &[String], id: egui::Id) {
    match fd.ty {
        T::Text | T::Path => theme::row(ui, |ui| {
            caption(ui, fd.label);
            let width = if matches!(fd.ty, T::Path) { 260.0 } else { 220.0 };
            if let Some(text) = buffered(ui, id, show(&obj[fd.key]), width, "", false) {
                set_or_remove(obj, fd.key, (!text.is_empty()).then(|| json!(text)));
            }
            if matches!(fd.ty, T::Path) && !files.is_empty() {
                ui.menu_button("…", |ui| {
                    egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(240.0).show(ui, |ui| {
                        for file in files {
                            if crate::theme::btn_any(ui, file).clicked() {
                                obj[fd.key] = json!(file);
                                ui.close();
                            }
                        }
                    });
                });
            }
        }),
        T::Multi => theme::row(ui, |ui| {
            caption(ui, fd.label);
            if let Some(text) = buffered(ui, id, show(&obj[fd.key]), 0.0, "", true) {
                set_or_remove(obj, fd.key, (!text.is_empty()).then(|| json!(text)));
            }
        }),
        T::Int | T::Real => theme::row(ui, |ui| {
            caption(ui, fd.label);
            if let Some(text) = buffered(ui, id, show(&obj[fd.key]), 90.0, "", false) {
                if let Ok(value) = number(&text, matches!(fd.ty, T::Int)) {
                    set_or_remove(obj, fd.key, value);
                }
            }
        }),
        T::Bool | T::BoolOn => theme::row(ui, |ui| {
            caption(ui, fd.label);
            let mut on = obj[fd.key].as_bool().unwrap_or(matches!(fd.ty, T::BoolOn));
            if crate::forge_ui::toggle(ui, &mut on, "", "") {
                obj[fd.key] = json!(on);
            }
        }),
        T::Pick(options) => theme::row(ui, |ui| {
            caption(ui, fd.label);
            let current = show(&obj[fd.key]);
            let shown = if current.is_empty() { "(default)".to_string() } else { current.clone() };
            egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
                for option in options {
                    let label = if option.is_empty() { "(default)" } else { option };
                    if ui.selectable_label(current == *option, label).clicked() {
                        set_or_remove(obj, fd.key, (!option.is_empty()).then(|| json!(option)));
                    }
                }
            });
        }),
        T::Json => theme::row(ui, |ui| {
            caption(ui, fd.label);
            let current = match &obj[fd.key] {
                Value::Null => String::new(),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if let Some(text) = buffered(ui, id, current, 220.0, "1.5, [x, y], \"text\"", false) {
                let value = if text.trim().is_empty() {
                    None
                } else {
                    Some(serde_json::from_str::<Value>(&text).unwrap_or_else(|_| scalar(&text)))
                };
                set_or_remove(obj, fd.key, value);
            }
        }),
        T::Tags => theme::row(ui, |ui| {
            caption(ui, fd.label);
            let joined = obj[fd.key].as_array().map(|a| a.iter().map(show).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            if let Some(text) = buffered(ui, id, joined, 260.0, "a, b, c", false) {
                let list: Vec<Value> = text.split(',').map(str::trim).filter(|t| !t.is_empty()).map(|t| json!(t)).collect();
                set_or_remove(obj, fd.key, (!list.is_empty()).then(|| Value::Array(list)));
            }
        }),
        T::Stats => stats_field(ui, obj, fd, id, false),
        T::Vars => stats_field(ui, obj, fd, id, true),
        T::Cmds => {
            ui.label(RichText::new(fd.label).size(crate::theme::text::BODY).color(theme::BONE2));
            let mut list: Vec<Value> = obj[fd.key].as_array().cloned().unwrap_or_default();
            let before = list.clone();
            super::hub::cmd_list(ui, &mut list, files, 0);
            if list != before {
                set_or_remove(obj, fd.key, (!list.is_empty()).then(|| Value::Array(list)));
            }
        }
        T::Objs(fields) => objs_field(ui, obj, fd, fields, files, id),
        T::Obj(fields) => {
            ui.collapsing(fd.label, |ui| {
                let mut sub = if obj[fd.key].is_object() { obj[fd.key].clone() } else { json!({}) };
                let before = sub.clone();
                edit_fields(ui, &mut sub, fields, files);
                if sub != before {
                    let empty = sub.as_object().is_some_and(|m| m.is_empty());
                    set_or_remove(obj, fd.key, (!empty).then_some(sub));
                }
            });
        }
        T::ObjMap(hint, fields) => {
            ui.label(RichText::new(fd.label).size(crate::theme::text::BODY).color(theme::BONE2));
            let mut map: serde_json::Map<String, Value> = obj[fd.key].as_object().cloned().unwrap_or_default();
            let before = map.clone();
            let mut remove: Option<String> = None;
            for key in map.keys().cloned().collect::<Vec<_>>() {
                ui.collapsing(&key, |ui| {
                    let mut sub = if map[&key].is_object() { map[&key].clone() } else { json!({}) };
                    ui.push_id(("objmap", &key), |ui| edit_fields(ui, &mut sub, fields, files));
                    map.insert(key.clone(), sub);
                    if theme::sbtn(ui, "Remove").clicked() {
                        remove = Some(key.clone());
                    }
                });
            }
            if let Some(key) = remove {
                map.remove(&key);
            }
            let new_id = id.with("new_key");
            let mut name: String = ui.data(|d| d.get_temp(new_id)).unwrap_or_default();
            theme::row(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut name).hint_text(hint).desired_width(140.0));
                if ui.add_enabled(!name.trim().is_empty() && !map.contains_key(name.trim()), egui::Button::new("+ Add")).clicked() {
                    map.insert(name.trim().to_string(), json!({}));
                    name.clear();
                }
            });
            ui.data_mut(|d| d.insert_temp(new_id, name));
            if map != before {
                set_or_remove(obj, fd.key, (!map.is_empty()).then(|| Value::Object(map)));
            }
        }
        T::ListMap(fields) => {
            ui.label(RichText::new(fd.label).size(crate::theme::text::BODY).color(theme::BONE2));
            let mut map: serde_json::Map<String, Value> = obj[fd.key].as_object().cloned().unwrap_or_default();
            let before = map.clone();
            let mut remove: Option<String> = None;
            for key in map.keys().cloned().collect::<Vec<_>>() {
                ui.collapsing(&key, |ui| {
                    let mut holder = json!({"entries": map[&key].clone()});
                    let entries = Fl { key: "entries", label: "Entries", ty: T::Objs(fields) };
                    edit_field(ui, &mut holder, &entries, files, id.with(&key));
                    map.insert(key.clone(), holder["entries"].clone());
                    if theme::sbtn(ui, "Remove this person").clicked() {
                        remove = Some(key.clone());
                    }
                });
            }
            if let Some(key) = remove {
                map.remove(&key);
            }
            let new_id = id.with("new_key");
            let mut name: String = ui.data(|d| d.get_temp(new_id)).unwrap_or_default();
            theme::row(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("character id").desired_width(140.0));
                if ui.add_enabled(!name.trim().is_empty() && !map.contains_key(name.trim()), egui::Button::new("+ Add")).clicked() {
                    map.insert(name.trim().to_string(), json!([]));
                    name.clear();
                }
            });
            ui.data_mut(|d| d.insert_temp(new_id, name));
            if map != before {
                set_or_remove(obj, fd.key, (!map.is_empty()).then(|| Value::Object(map)));
            }
        }
    }
}

fn stats_field(ui: &mut egui::Ui, obj: &mut Value, fd: &Fl, id: egui::Id, any: bool) {
    ui.label(RichText::new(fd.label).size(crate::theme::text::BODY).color(theme::BONE2));
    let mut map: serde_json::Map<String, Value> = obj[fd.key].as_object().cloned().unwrap_or_default();
    let before = map.clone();
    let mut remove: Option<String> = None;
    for key in map.keys().cloned().collect::<Vec<_>>() {
        theme::row(ui, |ui| {
            ui.add_space(24.0);
            crate::forge_ui::left_label(ui, &key, 126.0, theme::ROW_H, theme::BONE2);
            if let Some(text) = buffered(ui, id.with(&key), show(&map[&key]), 80.0, "", false) {
                if any {
                    map.insert(key.clone(), scalar(&text));
                } else if let Ok(Some(value)) = number(&text, false) {
                    map.insert(key.clone(), value);
                }
            }
            if theme::sbtn(ui, "x").clicked() {
                remove = Some(key.clone());
            }
        });
    }
    if let Some(key) = remove {
        map.remove(&key);
    }
    let new_id = id.with("new_name");
    let mut name: String = ui.data(|d| d.get_temp(new_id)).unwrap_or_default();
    theme::row(ui, |ui| {
        ui.add_space(24.0);
        ui.add(egui::TextEdit::singleline(&mut name).hint_text("name").desired_width(126.0));
        if ui.add_enabled(!name.trim().is_empty() && !map.contains_key(name.trim()), egui::Button::new("+ Add")).clicked() {
            map.insert(name.trim().to_string(), if any { json!("") } else { json!(0) });
            name.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(new_id, name));
    if map != before {
        set_or_remove(obj, fd.key, (!map.is_empty()).then(|| Value::Object(map)));
    }
}

fn objs_field(ui: &mut egui::Ui, obj: &mut Value, fd: &Fl, fields: &'static [Fl], files: &[String], id: egui::Id) {
    let mut list: Vec<Value> = obj[fd.key].as_array().cloned().unwrap_or_default();
    let before = list.clone();
    theme::row(ui, |ui| {
        caption(ui, fd.label);
        if theme::sbtn(ui, "+ Add").clicked() {
            list.push(json!({}));
        }
    });
    let mut action: Option<(usize, u8)> = None;
    let count = list.len();
    for i in 0..count {
        let first = fields.first().map(|f| show(&list[i][f.key])).unwrap_or_default();
        let title = if first.is_empty() { format!("{}", i + 1) } else { format!("{} · {first}", i + 1) };
        egui::CollapsingHeader::new(title).id_salt(id.with(i)).show(ui, |ui| {
            edit_fields(ui, &mut list[i], fields, files);
            theme::row(ui, |ui| {
                if i > 0 && theme::sbtn(ui, "Up").clicked() {
                    action = Some((i, 0));
                }
                if i + 1 < count && theme::sbtn(ui, "Down").clicked() {
                    action = Some((i, 1));
                }
                if theme::sbtn(ui, "Copy").clicked() {
                    action = Some((i, 2));
                }
                if theme::sbtn(ui, "Delete").clicked() {
                    action = Some((i, 3));
                }
            });
        });
    }
    if let Some((i, what)) = action {
        match what {
            0 => list.swap(i, i - 1),
            1 => list.swap(i, i + 1),
            2 => {
                let copy = list[i].clone();
                list.insert(i + 1, copy);
            }
            _ => {
                list.remove(i);
            }
        }
    }
    if list != before {
        set_or_remove(obj, fd.key, (!list.is_empty()).then(|| Value::Array(list)));
    }
}

fn root_for(shape: Shape) -> Value {
    match shape {
        Shape::List(_) => json!([]),
        _ => json!({}),
    }
}

pub(super) fn problems(doc: &Doc, data: &Value, project: &Path) -> Vec<String> {
    let mut out = vec![];
    for (key, label, shape) in doc.sections {
        let part = if key.is_empty() { data } else { &data[*key] };
        if let (Shape::List(_), Some(list)) = (shape, part.as_array()) {
            let mut seen = std::collections::HashSet::new();
            for entry in list {
                let id = show(&entry["id"]);
                if id.is_empty() {
                    out.push(format!("{label}: an entry has no id"));
                } else if !seen.insert(id.clone()) {
                    out.push(format!("{label}: the id '{id}' is used twice"));
                }
            }
        }
    }
    if doc.id == "battle" {
        let item_ids: Vec<String> = std::fs::read_to_string(project.join("kiln/items.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_array().map(|a| a.iter().map(|e| show(&e["id"])).collect()))
            .unwrap_or_default();
        let known = |section: &str, name: &str| data[section].get(name).is_some();
        let skill_ok = |name: &str| matches!(name, "attack" | "guard") || known("skills", name);
        for (name, actor) in data["actors"].as_object().into_iter().flatten() {
            for skill in actor["skills"].as_array().into_iter().flatten().map(show) {
                if !skill_ok(&skill) {
                    out.push(format!("Party member '{name}' has the unknown skill '{skill}'"));
                }
            }
        }
        for (name, enemy) in data["enemies"].as_object().into_iter().flatten() {
            for action in enemy["actions"].as_array().into_iter().flatten() {
                if !skill_ok(&show(&action["skill"])) {
                    out.push(format!("Enemy '{name}' uses the unknown skill '{}'", show(&action["skill"])));
                }
            }
            for drop in enemy["drops"].as_array().into_iter().flatten() {
                let item = show(&drop["item"]);
                if !item_ids.is_empty() && !item_ids.contains(&item) {
                    out.push(format!("Enemy '{name}' drops the unknown item '{item}'"));
                }
            }
        }
        for (name, troop) in data["troops"].as_object().into_iter().flatten() {
            for enemy in troop["enemies"].as_array().into_iter().flatten().map(show) {
                if !known("enemies", &enemy) {
                    out.push(format!("Troop '{name}' has the unknown enemy '{enemy}'"));
                }
            }
        }
    }
    out
}

impl DataEditors {
    fn load(&mut self, project: &Path) {
        let doc = &DOCS[self.doc];
        let shape = doc.sections[0].2;
        self.data = std::fs::read_to_string(project.join(doc.file))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| root_for(shape));
        if doc.sections.len() > 1 || !matches!(shape, Shape::List(_)) {
            if !self.data.is_object() {
                self.data = json!({});
            }
        } else if !self.data.is_array() {
            self.data = json!([]);
        }
        self.loaded = Some(self.doc);
        self.section = 0;
        self.selected.clear();
        self.dirty = false;
    }

    fn save(&mut self, project: &Path) {
        let text = serde_json::to_string_pretty(&self.data).unwrap_or_default() + "\n";
        match crate::util::files::save_file(project.join(DOCS[self.doc].file), text.as_bytes()) {
            Ok(()) => self.dirty = false,
            Err(why) => crate::modules::notify(crate::modules::Level::Error, format!("Could not save {}: {why}", DOCS[self.doc].file)),
        }
    }

    pub fn available(project: &Path) -> Vec<usize> {
        (0..DOCS.len()).filter(|i| super::hub::kit_state(project, DOCS[*i].kit) != "Not installed").collect()
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, project: &Path, files: &[String]) {
        if self.project != project {
            *self = DataEditors { project: project.to_path_buf(), ..Default::default() };
        }
        let available = Self::available(project);
        if available.is_empty() {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Switch on Items, Battles, Quests, Relationships, Time or Music room in Plugins to edit their data here.",
            );
            return;
        }
        if !available.contains(&self.doc) {
            self.doc = available[0];
            self.loaded = None;
        }
        theme::row(ui, |ui| {
            for index in &available {
                if ui.selectable_label(self.doc == *index, DOCS[*index].title).clicked() && self.doc != *index {
                    if self.dirty {
                        self.save(project);
                    }
                    self.doc = *index;
                    self.loaded = None;
                }
            }
        });
        if self.loaded != Some(self.doc) {
            self.load(project);
        }
        let doc = &DOCS[self.doc];
        let list = problems(doc, &self.data, project);
        for line in list.iter().take(6) {
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, line);
        }
        theme::row(ui, |ui| {
            if doc.sections.len() > 1 {
                for (i, (_, label, _)) in doc.sections.iter().enumerate() {
                    if ui.selectable_label(self.section == i, *label).clicked() {
                        self.section = i;
                        self.selected.clear();
                    }
                }
            }
            if ui.add_enabled(self.dirty, egui::Button::new("Save")).on_disabled_hover_text("Nothing changed").clicked() {
                self.save(project);
            }
        });
        let (key, _, shape) = doc.sections[self.section.min(doc.sections.len() - 1)];
        let before = self.data.clone();
        match shape {
            Shape::Single(fields) => {
                let holder = &mut self.data;
                edit_fields(ui, holder, fields, files);
            }
            Shape::List(fields) => self.entries_ui(ui, key, fields, files, true),
            Shape::Keyed(fields) => self.entries_ui(ui, key, fields, files, false),
        }
        if self.data != before {
            self.dirty = true;
        }
    }

    fn entries_ui(&mut self, ui: &mut egui::Ui, key: &str, fields: &'static [Fl], files: &[String], as_list: bool) {
        let part: &mut Value = if key.is_empty() { &mut self.data } else { &mut self.data[key] };
        if as_list && !part.is_array() {
            *part = json!([]);
        }
        if !as_list && !part.is_object() {
            *part = json!({});
        }
        let names: Vec<String> = if as_list {
            part.as_array().map(|a| a.iter().enumerate().map(|(i, e)| entry_title(e, i)).collect()).unwrap_or_default()
        } else {
            part.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
        };
        if !names.contains(&self.selected) {
            self.selected = names.first().cloned().unwrap_or_default();
        }
        let mut select: Option<String> = None;
        let mut remove = false;
        let mut copy = false;
        let mut add: Option<String> = None;
        let mut rename: Option<String> = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(190.0);
                egui::ScrollArea::vertical().id_salt("data_names").max_height(420.0).show(ui, |ui| {
                    for name in &names {
                        if ui.selectable_label(&self.selected == name, name).clicked() {
                            select = Some(name.clone());
                        }
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut self.new_id).hint_text("new id").desired_width(150.0));
                let wanted = self.new_id.trim().to_string();
                let free = !wanted.is_empty() && (as_list || !names.contains(&wanted));
                if ui.add_enabled(free, egui::Button::new("+ New")).on_disabled_hover_text("Type an id that is not used").clicked() {
                    add = Some(wanted);
                }
            });
            ui.vertical(|ui| {
                if self.selected.is_empty() {
                    ui.label(RichText::new("Nothing here yet. Type an id and press + New.").color(theme::BONE3));
                    return;
                }
                theme::row(ui, |ui| {
                    if theme::sbtn(ui, "Duplicate").clicked() {
                        copy = true;
                    }
                    if theme::sbtn(ui, "Delete").clicked() {
                        remove = true;
                    }
                    if !as_list {
                        let wanted = self.new_id.trim().to_string();
                        let free = !wanted.is_empty() && !names.contains(&wanted);
                        if ui.add_enabled(free, egui::Button::new("Rename to the id typed on the left")).clicked() {
                            rename = Some(wanted);
                        }
                    }
                });
                let part: &mut Value = if key.is_empty() { &mut self.data } else { &mut self.data[key] };
                let target: Option<&mut Value> = if as_list {
                    part.as_array_mut().and_then(|a| names.iter().position(|n| n == &self.selected).and_then(|i| a.get_mut(i)))
                } else {
                    part.get_mut(self.selected.as_str())
                };
                if let Some(entry) = target {
                    egui::ScrollArea::vertical().id_salt("data_form").max_height(520.0).show(ui, |ui| {
                        ui.push_id(&self.selected, |ui| edit_fields(ui, entry, fields, files));
                    });
                }
            });
        });
        let part: &mut Value = if key.is_empty() { &mut self.data } else { &mut self.data[key] };
        if let Some(name) = select {
            self.selected = name;
        }
        if let Some(id) = add {
            if as_list {
                part.as_array_mut().map(|a| a.push(json!({"id": id})));
                self.selected = id;
            } else if let Some(map) = part.as_object_mut() {
                map.insert(id.clone(), json!({}));
                self.selected = id;
            }
            self.new_id.clear();
        }
        let position = names.iter().position(|n| n == &self.selected);
        if as_list {
            if let (Some(list), Some(i)) = (part.as_array_mut(), position) {
                if copy {
                    let mut twin = list[i].clone();
                    twin["id"] = json!(format!("{}_copy", show(&twin["id"])));
                    list.insert(i + 1, twin);
                }
                if remove {
                    list.remove(i);
                }
            }
        } else if let Some(map) = part.as_object_mut() {
            if copy {
                if let Some(original) = map.get(&self.selected).cloned() {
                    let mut name = format!("{}_copy", self.selected);
                    while map.contains_key(&name) {
                        name.push_str("_copy");
                    }
                    map.insert(name.clone(), original);
                    self.selected = name;
                }
            }
            if remove {
                map.remove(&self.selected);
            }
            if let Some(new_name) = rename {
                if let Some(value) = map.remove(&self.selected) {
                    map.insert(new_name.clone(), value);
                    self.selected = new_name;
                    self.new_id.clear();
                }
            }
        }
    }
}

fn entry_title(entry: &Value, index: usize) -> String {
    let id = show(&entry["id"]);
    if id.is_empty() { format!("(no id {})", index + 1) } else { id }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/data_editors/tests.rs"]
mod tests;
