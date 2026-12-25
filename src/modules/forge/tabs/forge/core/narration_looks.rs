//! The game's text box looks (Narration package), kept as a Godot resource
//! `res://kiln/narration_looks.tres` (KilnNarrationLooks holding KilnNarrationSkin
//! sub-resources) so they can be edited in Godot's inspector too. Forge edits them as
//! JSON: {"active": name, "skins": {name: {key: value}}}, with the keys of
//! narration_skin.gd; colours as "#rrggbbaa", font, picture and sound as res:// paths.

use crate::project::tres::{Tres, num, text};
use serde_json::{Map, Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/narration_looks.tres";
const PACKAGE_RES: &str = "res://addons/kiln_narration";
const COLOURS: &[&str] = &["bg", "border", "text", "name_bg", "name_color", "accent", "choice_bg"];
const INTS: &[&str] = &["border_width", "radius", "texture_margin", "font_size", "blip_every"];
const FLOATS: &[&str] = &["left", "right", "top", "bottom", "blip_pitch"];
const FILES: &[(&str, &str)] = &[("font", "Font"), ("texture", "Texture2D"), ("blip", "AudioStream")];

/// The looks of the game in `project`, or `{}` when it has none.
pub(super) fn read(project: &Path) -> Value {
    std::fs::read_to_string(project.join(FILE)).map(|t| from_tres(&t)).unwrap_or_else(|_| json!({}))
}

/// Writes the looks as `kiln/narration_looks.tres`.
pub(super) fn write(project: &Path, looks: &Value) -> std::io::Result<()> {
    crate::util::files::save_file(project.join(FILE), to_tres(looks).as_bytes())
}

pub(super) fn to_tres(looks: &Value) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let mut ids = vec![];
    for (at, (name, look)) in looks["skins"].as_object().into_iter().flatten().enumerate() {
        let mut props: Vec<(&str, String)> = vec![("name", text(name))];
        for key in COLOURS {
            if let Some(c) = look[*key].as_str().and_then(super::kit_editors::parse_colour) {
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                let f = |v: u8| num(f32::from(v) / 255.0);
                props.push((key, format!("Color({}, {}, {}, {})", f(r), f(g), f(b), f(a))));
            }
        }
        for key in INTS {
            if let Some(n) = look[*key].as_f64() {
                props.push((key, format!("{}", n.round() as i64)));
            }
        }
        for key in FLOATS {
            if let Some(n) = look[*key].as_f64() {
                props.push((key, num(n as f32)));
            }
        }
        if let Some(on) = look["blips"].as_bool() {
            props.push(("blips", on.to_string()));
        }
        for (key, kind) in FILES {
            let path = look[*key].as_str().unwrap_or("").trim();
            if !path.is_empty() {
                props.push((key, tres.ext(kind, path)));
            }
        }
        ids.push(tres.sub(&format!("look_{}", at + 1), "narration_skin.gd", props));
    }
    let list = tres.list("narration_skin.gd", &ids);
    tres.finish("KilnNarrationLooks", "narration_looks.gd", vec![("looks", list), ("active", text(looks["active"].as_str().unwrap_or("")))])
}

pub(super) fn from_tres(file: &str) -> Value {
    let doc = crate::project::scene_text::parse_tscn(file);
    let ext: Vec<(String, String)> =
        doc.sections.iter().filter(|s| s.tag == "ext_resource").filter_map(|s| Some((s.unquoted("id")?, s.unquoted("path")?))).collect();
    let props = |body: &[String]| -> Vec<(String, String)> {
        body.iter().filter_map(|l| l.split_once(" = ").map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect()
    };
    let mut subs: Vec<(String, Value)> = vec![];
    for s in doc.sections.iter().filter(|s| s.tag == "sub_resource") {
        let mut look = Map::new();
        let mut name = String::new();
        for (k, v) in props(&s.body) {
            if k == "script" {
                continue;
            } else if k == "name" {
                name = crate::project::scene_text::unquote(&v);
            } else if let Some(inner) = v.strip_prefix("Color(").and_then(|r| r.strip_suffix(')')) {
                let parts: Vec<f32> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                if parts.len() == 4 {
                    let b = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u8;
                    look.insert(k, json!(format!("#{:02x}{:02x}{:02x}{:02x}", b(parts[0]), b(parts[1]), b(parts[2]), b(parts[3]))));
                }
            } else if let Some(id) = v.strip_prefix("ExtResource(").and_then(|r| r.strip_suffix(')')) {
                let id = crate::project::scene_text::unquote(id);
                if let Some((_, path)) = ext.iter().find(|e| e.0 == id) {
                    look.insert(k, json!(path));
                }
            } else if v == "true" || v == "false" {
                look.insert(k, json!(v == "true"));
            } else if let Ok(n) = v.parse::<f64>() {
                look.insert(k, json!(n));
            }
        }
        if look.get("choice_bg").and_then(Value::as_str).is_some_and(|c| c.ends_with("00")) {
            look.insert("choice_bg".into(), json!(""));
        }
        subs.push((s.unquoted("id").unwrap_or_default(), json!({"name": name, "look": look})));
    }
    let main = doc.sections.iter().find(|s| s.tag == "resource");
    let main_props = main.map(|m| props(&m.body)).unwrap_or_default();
    let get = |k: &str| main_props.iter().find(|p| p.0 == k).map(|p| p.1.clone()).unwrap_or_default();
    let mut skins = Map::new();
    for id in get("looks").split("SubResource(").skip(1).filter_map(|p| p.split(')').next()).map(crate::project::scene_text::unquote) {
        if let Some((_, sub)) = subs.iter().find(|s| s.0 == id) {
            skins.insert(sub["name"].as_str().unwrap_or("").to_string(), sub["look"].clone());
        }
    }
    json!({"active": crate::project::scene_text::unquote(&get("active")), "skins": skins})
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/narration_looks/tests.rs"]
mod tests;
