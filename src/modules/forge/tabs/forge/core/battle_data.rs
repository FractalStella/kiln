//! The battle setup (Battles package), kept as a Godot resource `res://kiln/battle.tres` (a KilnBattleSetup holding
//! KilnBattleActor, KilnBattleEnemy, KilnBattleSkill, KilnBattleState and KilnBattleTroop sub-resources) so it can be
//! edited in Godot's inspector too. Forge's data editor edits it as JSON, {"actors": {id: {fields}}, ...}: each field
//! becomes a property of the same name, written by its JSON type (lists and dictionaries as JSON, which Godot's text
//! format reads as is). Fields a class does not declare are dropped by Godot.

use crate::project::tres::{Tres, num, text};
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

fn literal(v: &Value) -> String {
    match v {
        Value::String(s) => text(s),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) if n.is_f64() => num(n.as_f64().unwrap_or(0.0) as f32),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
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

/// The `key = value` lines of a section, with values that Godot spreads over several lines joined.
fn lines(body: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let (mut depth, mut quoted) = (0i32, false);
    for line in body {
        if depth > 0 || quoted {
            if let Some(last) = out.last_mut() {
                last.1.push('\n');
                last.1.push_str(line);
            }
        } else if let Some((k, v)) = line.split_once(" = ") {
            out.push((k.trim().to_string(), v.trim().to_string()));
        } else {
            continue;
        }
        let mut escaped = false;
        for ch in line.chars() {
            match ch {
                _ if escaped => escaped = false,
                '\\' if quoted => escaped = true,
                '"' => quoted = !quoted,
                '{' | '[' | '(' if !quoted => depth += 1,
                '}' | ']' | ')' if !quoted => depth -= 1,
                _ => {}
            }
        }
    }
    out
}

fn value(raw: &str) -> Value {
    let t = raw.trim();
    if t.starts_with('"') {
        return json!(super::parts::unquote(t).replace("\\n", "\n"));
    }
    if t == "true" || t == "false" {
        return json!(t == "true");
    }
    if t.starts_with('{') || t.starts_with('[') {
        return serde_json::from_str(t).unwrap_or(Value::Null);
    }
    // Godot writes a float property with a decimal point, an int without.
    if t.contains('.') || t.contains('e') {
        return t.parse::<f64>().map(|f| json!(f)).unwrap_or(Value::Null);
    }
    t.parse::<i64>().map(|i| json!(i)).unwrap_or_else(|_| json!(t))
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = super::parts::parse_tscn(file);
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), lines(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| lines(&m.body)).unwrap_or_default();
    let mut out = Map::new();
    for (section, _) in SECTIONS {
        let list = main.iter().find(|x| x.0 == section).map(|x| x.1.clone()).unwrap_or_default();
        let mut entries = Map::new();
        for sid in list.split("SubResource(").skip(1).filter_map(|p| p.split(')').next()).map(super::parts::unquote) {
            let Some((_, props)) = subs.iter().find(|s| s.0 == sid) else { continue };
            let mut fields = Map::new();
            let mut id = String::new();
            for (k, v) in props {
                match k.as_str() {
                    "script" | "metadata/_custom_type_script" => {}
                    "id" => id = super::parts::unquote(v),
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/battle_data/tests.rs"]
mod tests;
