//! The game's relationship characters (Relationships package), kept as a Godot resource
//! `res://kiln/relations.tres` (KilnPeople holding KilnPerson and KilnRelationLevel sub-resources)
//! so they can be edited in Godot's inspector too. Forge edits them as JSON:
//! {id: {"name", "start", "max", "levels": [{"name", "at"}], "likes", "dislikes", "gift", "talk"}}.

use crate::project::tres::{Tres, text};
use serde_json::{Map, Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/relations.tres";
const PACKAGE_RES: &str = "res://addons/kiln_relations";

/// The characters of the game in `project`, or `{}` when it has none.
pub(super) fn read(project: &Path) -> Value {
    std::fs::read_to_string(project.join(FILE)).map(|t| from_tres(&t)).unwrap_or_else(|_| json!({}))
}

pub(super) fn to_tres(people: &Value) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let mut person_ids = vec![];
    let mut level_n = 0;
    let int = |v: &Value, d: i64| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(d).to_string();
    let strings = |v: &Value| -> String {
        let items: Vec<String> = v.as_array().into_iter().flatten().filter_map(Value::as_str).map(text).collect();
        format!("PackedStringArray({})", items.join(", "))
    };
    for (n, (id, p)) in people.as_object().into_iter().flatten().enumerate() {
        let mut level_ids = vec![];
        for l in p["levels"].as_array().into_iter().flatten() {
            level_n += 1;
            let name = text(l["name"].as_str().unwrap_or(""));
            level_ids.push(tres.sub(&format!("level_{level_n}"), "relation_level.gd", vec![("name", name), ("at", int(&l["at"], 0))]));
        }
        let levels = tres.list("relation_level.gd", &level_ids);
        let props = vec![
            ("id", text(id)),
            ("name", text(p["name"].as_str().unwrap_or(id))),
            ("start", int(&p["start"], 0)),
            ("max_points", int(&p["max"], 100)),
            ("levels", levels),
            ("likes", strings(&p["likes"])),
            ("dislikes", strings(&p["dislikes"])),
            ("gift_points", int(&p["gift"], 3)),
            ("talk_points", int(&p["talk"], 1)),
        ];
        person_ids.push(tres.sub(&format!("person_{}", n + 1), "person.gd", props));
    }
    let list = tres.list("person.gd", &person_ids);
    tres.finish("KilnPeople", "people.gd", vec![("people", list)])
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = crate::project::scene_text::parse_tscn(file);
    let props = |body: &[String]| -> Vec<(String, String)> {
        body.iter().filter_map(|l| l.split_once(" = ").map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect()
    };
    let strings = |v: &str| -> Vec<Value> {
        let inner = v.trim().strip_prefix("PackedStringArray(").and_then(|r| r.strip_suffix(')')).unwrap_or("");
        split_quoted(inner).into_iter().map(|s| json!(crate::project::scene_text::unquote(&s))).collect()
    };
    let refs = |v: &str| -> Vec<String> {
        v.split("SubResource(").skip(1).filter_map(|p| p.split(')').next()).map(crate::project::scene_text::unquote).collect()
    };
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), props(&s.body))).collect();
    let get = |p: &[(String, String)], k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let num = |v: String, d: i64| v.parse::<i64>().unwrap_or(d);
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| props(&m.body)).unwrap_or_default();
    let mut people = Map::new();
    for pid in refs(&get(&main, "people")) {
        let Some((_, p)) = subs.iter().find(|s| s.0 == pid) else { continue };
        let mut levels = vec![];
        for lid in refs(&get(p, "levels")) {
            if let Some((_, l)) = subs.iter().find(|s| s.0 == lid) {
                levels.push(json!({"name": crate::project::scene_text::unquote(&get(l, "name")), "at": num(get(l, "at"), 0)}));
            }
        }
        let id = crate::project::scene_text::unquote(&get(p, "id"));
        people.insert(
            id.clone(),
            json!({
                "name": crate::project::scene_text::unquote(&get(p, "name")),
                "start": num(get(p, "start"), 0),
                "max": num(get(p, "max_points"), 100),
                "levels": levels,
                "likes": strings(&get(p, "likes")),
                "dislikes": strings(&get(p, "dislikes")),
                "gift": num(get(p, "gift_points"), 3),
                "talk": num(get(p, "talk_points"), 1),
            }),
        );
    }
    Value::Object(people)
}

/// Splits `"a", "b, c"` on the commas outside quotes (also used by time_data.rs).
pub(super) fn split_quoted(inner: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in inner.chars() {
        if escaped {
            cur.push(c);
            escaped = false;
            continue;
        }
        match c {
            '\\' => {
                cur.push(c);
                escaped = true;
            }
            '"' => {
                cur.push(c);
                quoted = !quoted;
            }
            ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/relations_data/tests.rs"]
mod tests;
