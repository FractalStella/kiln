//! The game's achievements (Achievements package), kept as a Godot resource `res://kiln/achievements.tres`
//! (KilnGoals holding KilnGoal sub-resources) so they can be edited in Godot's inspector too. Forge edits them as
//! JSON: [{"id", "name", "desc", "tag", "hidden", "target", "needs": [ids]}].

use crate::project::tres::{Tres, text};
use serde_json::{Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/achievements.tres";
const PACKAGE_RES: &str = "res://addons/kiln_achievements";

/// The goals of the game in `project`, or none.
pub(super) fn read(project: &Path) -> Vec<Value> {
    std::fs::read_to_string(project.join(FILE)).map(|t| from_tres(&t)).unwrap_or_default()
}

pub(super) fn write(project: &Path, goals: &[Value]) -> std::io::Result<()> {
    std::fs::create_dir_all(project.join("kiln"))?;
    crate::util::files::save_file(project.join(FILE), to_tres(goals))
}

pub(super) fn to_tres(goals: &[Value]) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let mut ids = vec![];
    for (n, g) in goals.iter().enumerate() {
        let s = |k: &str| text(g[k].as_str().unwrap_or(""));
        let needs: Vec<String> = g["needs"].as_array().into_iter().flatten().filter_map(Value::as_str).map(text).collect();
        let props = vec![
            ("id", s("id")),
            ("name", s("name")),
            ("description", s("desc")),
            ("hidden", g["hidden"].as_bool().unwrap_or(false).to_string()),
            ("tag", s("tag")),
            ("target", g["target"].as_i64().unwrap_or(0).to_string()),
            ("needs", format!("PackedStringArray({})", needs.join(", "))),
        ];
        ids.push(tres.sub(&format!("goal_{}", n + 1), "goal.gd", props));
    }
    let list = tres.list("goal.gd", &ids);
    tres.finish("KilnGoals", "goals.gd", vec![("goals", list)])
}

pub(super) fn from_tres(file: &str) -> Vec<Value> {
    let doc = crate::project::scene_text::parse_tscn(file);
    let props = |body: &[String]| -> Vec<(String, String)> {
        body.iter().filter_map(|l| l.split_once(" = ").map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect()
    };
    let get = |p: &[(String, String)], k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), props(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| props(&m.body)).unwrap_or_default();
    let refs: Vec<String> = get(&main, "goals")
        .split("SubResource(")
        .skip(1)
        .filter_map(|p| p.split(')').next())
        .map(crate::project::scene_text::unquote)
        .collect();
    let mut out = vec![];
    for gid in refs {
        let Some((_, p)) = subs.iter().find(|s| s.0 == gid) else { continue };
        let needs_raw = get(p, "needs");
        let inner = needs_raw.strip_prefix("PackedStringArray(").and_then(|r| r.strip_suffix(')')).unwrap_or("");
        let needs: Vec<Value> =
            super::relations_data::split_quoted(inner).iter().map(|w| json!(crate::project::scene_text::unquote(w))).collect();
        let s = |k: &str| crate::project::scene_text::unquote(&get(p, k));
        out.push(json!({
            "id": s("id"),
            "name": s("name"),
            "desc": s("description"),
            "tag": s("tag"),
            "hidden": get(p, "hidden") == "true",
            "target": get(p, "target").parse::<i64>().unwrap_or(0),
            "needs": needs,
        }));
    }
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/goals_data/tests.rs"]
mod tests;
