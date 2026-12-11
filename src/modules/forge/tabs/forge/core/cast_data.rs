//! The game's characters (Narration package), kept as a Godot resource `res://kiln/cast.tres` (KilnCharacters holding
//! KilnCharacter sub-resources) so they can be edited in Godot's inspector too. Forge edits them as JSON:
//! [{"id", "name", "color": "#rrggbb", "portraits": {}, "text_speed", "mouths": {}, "outfits": {}, "voice",
//! "voice_clips": [], "notes"}]. Dictionaries and arrays are written as JSON, which Godot's text format reads as is.

use crate::project::tres::{Tres, color, num, text};
use serde_json::{Value, json};
use std::path::Path;

pub(super) const FILE: &str = "kiln/cast.tres";
const PACKAGE_RES: &str = "res://addons/kiln_narration";

/// The characters of the game in `project`, or none.
pub(super) fn read(project: &Path) -> Vec<Value> {
    std::fs::read_to_string(project.join(FILE)).map(|t| from_tres(&t)).unwrap_or_default()
}

/// Writes the characters, reporting a failure the way the other Hub files do.
pub(super) fn save(project: &Path, cast: &[Value]) -> bool {
    let wrote = std::fs::create_dir_all(project.join("kiln")).and_then(|_| std::fs::write(project.join(FILE), to_tres(cast)));
    match wrote {
        Ok(()) => true,
        Err(why) => {
            crate::modules::notify(crate::modules::Level::Error, format!("Characters not saved: {why}"));
            false
        }
    }
}

fn hex_rgb(hex: &str) -> Option<[f32; 3]> {
    let h = hex.trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|b| b as f32 / 255.0);
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub(super) fn to_tres(cast: &[Value]) -> String {
    let mut tres = Tres::new(PACKAGE_RES);
    let mut ids = vec![];
    for (n, c) in cast.iter().enumerate() {
        let s = |k: &str| text(c[k].as_str().unwrap_or(""));
        let raw = |k: &str, empty: Value| {
            let v = if c[k].is_null() { empty } else { c[k].clone() };
            serde_json::to_string(&v).unwrap_or_default()
        };
        let mut props = vec![("id", s("id")), ("name", s("name"))];
        if let Some(rgb) = c["color"].as_str().and_then(hex_rgb) {
            props.push(("color", color(&rgb, 1.0)));
        }
        props.push(("portraits", raw("portraits", json!({}))));
        props.push(("text_speed", num(c["text_speed"].as_f64().unwrap_or(1.0) as f32)));
        props.push(("mouths", raw("mouths", json!({}))));
        props.push(("outfits", raw("outfits", json!({}))));
        props.push(("voice_folder", s("voice")));
        props.push(("voice_clips", raw("voice_clips", json!([]))));
        props.push(("notes", s("notes")));
        ids.push(tres.sub(&format!("character_{}", n + 1), "character.gd", props));
    }
    let list = tres.list("character.gd", &ids);
    tres.finish("KilnCharacters", "characters.gd", vec![("characters", list)])
}

/// The `key = value` lines of a section, with values that Godot spreads over several lines (dictionaries, text with
/// line breaks) joined.
fn props(body: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut depth = 0i32;
    let mut quoted = false;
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

fn color_hex(v: &str) -> Option<String> {
    let inner = v.trim().strip_prefix("Color(")?.strip_suffix(')')?;
    let parts: Vec<f32> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    let b = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u8;
    (parts.len() >= 3).then(|| format!("#{:02x}{:02x}{:02x}", b(parts[0]), b(parts[1]), b(parts[2])))
}

pub(super) fn from_tres(file: &str) -> Vec<Value> {
    let doc = super::parts::parse_tscn(file);
    let get = |p: &[(String, String)], k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), props(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| props(&m.body)).unwrap_or_default();
    let refs: Vec<String> =
        get(&main, "characters").split("SubResource(").skip(1).filter_map(|p| p.split(')').next()).map(super::parts::unquote).collect();
    let mut out = vec![];
    for cid in refs {
        let Some((_, p)) = subs.iter().find(|s| s.0 == cid) else { continue };
        let s = |k: &str| super::parts::unquote(&get(p, k));
        let raw = |k: &str, empty: Value| serde_json::from_str::<Value>(&get(p, k)).unwrap_or(empty);
        let mut c = json!({
            "id": s("id"),
            "name": s("name"),
            "portraits": raw("portraits", json!({})),
            "text_speed": get(p, "text_speed").parse::<f64>().unwrap_or(1.0),
            "mouths": raw("mouths", json!({})),
            "outfits": raw("outfits", json!({})),
            "voice": s("voice_folder"),
            "voice_clips": raw("voice_clips", json!([])),
            "notes": s("notes").replace("\\n", "\n"),
        });
        // Godot leaves a property out when it has its default value: the default name colour.
        c["color"] = json!(color_hex(&get(p, "color")).unwrap_or_else(|| "#ff7a2e".into()));
        out.push(c);
    }
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/cast_data/tests.rs"]
mod tests;
