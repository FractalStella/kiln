//! The battle setup (Battles package), kept as a Godot resource `res://kiln/battle.tres` (a KilnBattleSetup holding
//! KilnBattleActor, KilnBattleEnemy, KilnBattleSkill, KilnBattleState and KilnBattleTroop sub-resources) so it can be
//! edited in Godot's inspector too. Forge's data editor edits it as JSON, {"actors": {id: {fields}}, ...}: each field
//! becomes a property of the same name, written by its JSON type (lists and dictionaries as JSON, which Godot's text
//! format reads as is). Fields a class does not declare are dropped by Godot.

use super::tres_data::{lines, literal, refs, value};
use crate::project::tres::{Tres, text};
use serde_json::{Map, Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/battle.tres";
const PACKAGE_RES: &str = "res://addons/kiln_battle";
const SECTIONS: [(&str, &str); 5] = [
    ("actors", "battle_actor.gd"),
    ("enemies", "battle_enemy.gd"),
    ("skills", "battle_skill.gd"),
    ("states", "battle_state.gd"),
    ("troops", "battle_troop.gd"),
];

/// The setup of the game in `project`, or `{}` when it has none.
pub(super) fn read(project: &Path) -> Value {
    std::fs::read_to_string(project.join(FILE)).map(|t| from_tres(&t)).unwrap_or_else(|_| json!({}))
}

pub(super) fn to_tres(setup: &Value) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let mut lists = vec![];
    for (section, script) in SECTIONS {
        let mut ids = vec![];
        for (n, (id, entry)) in setup[section].as_object().into_iter().flatten().enumerate() {
            let mut props: Vec<(&str, String)> = vec![("id", text(id))];
            for (k, v) in entry.as_object().into_iter().flatten() {
                if k != "id" && !v.is_null() {
                    props.push((k.as_str(), literal(v)));
                }
            }
            ids.push(tres.sub(&format!("{section}_{}", n + 1), script, props));
        }
        lists.push((section, tres.list(script, &ids)));
    }
    tres.finish("KilnBattleSetup", "battle_setup.gd", lists)
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = crate::project::scene_text::parse_tscn(file);
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), lines(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| lines(&m.body)).unwrap_or_default();
    let mut out = Map::new();
    for (section, _) in SECTIONS {
        let list = main.iter().find(|x| x.0 == section).map(|x| x.1.clone()).unwrap_or_default();
        let mut entries = Map::new();
        for sid in refs(&list) {
            let Some((_, props)) = subs.iter().find(|s| s.0 == sid) else { continue };
            let mut fields = Map::new();
            let mut id = String::new();
            for (k, v) in props {
                match k.as_str() {
                    "script" | "metadata/_custom_type_script" => {}
                    "id" => id = super::tres_data::read_text(v),
                    _ => {
                        fields.insert(k.clone(), value(v));
                    }
                }
            }
            entries.insert(id, Value::Object(fields));
        }
        out.insert(section.to_string(), Value::Object(entries));
    }
    Value::Object(out)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/battle_data/tests.rs"]
mod tests;
