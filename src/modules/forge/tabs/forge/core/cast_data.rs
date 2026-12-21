//! The game's characters (Narration package), kept as a Godot resource `res://kiln/cast.tres` (KilnCharacters holding
//! KilnCharacter sub-resources) so they can be edited in Godot's inspector too. Forge edits them as JSON:
//! [{"id", "name", "color": "#rrggbb", "portraits": {}, "text_speed", "blip", "blip_pitch", "mouths": {}, "outfits": {},
//! "voice", "voice_clips": [], "notes"}]. Dictionaries and arrays are written as JSON, which Godot's text format reads as is.

use super::tres_data::{get, lines, literal, refs};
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
    super::tres_data::save(project, FILE, &to_tres(cast), "Characters")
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
            literal(&v)
        };
        let mut props = vec![("id", s("id")), ("name", s("name"))];
        if let Some(rgb) = c["color"].as_str().and_then(hex_rgb) {
            props.push(("color", color(&rgb, 1.0)));
        }
        props.push(("portraits", raw("portraits", json!({}))));
        props.push(("text_speed", num(c["text_speed"].as_f64().unwrap_or(1.0) as f32)));
        if let Some(blip) = c["blip"].as_str().filter(|b| !b.is_empty()) {
            props.push(("blip", text(blip)));
            props.push(("blip_pitch", num(c["blip_pitch"].as_f64().unwrap_or(1.0) as f32)));
        }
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

fn color_hex(v: &str) -> Option<String> {
    let inner = v.trim().strip_prefix("Color(")?.strip_suffix(')')?;
    let parts: Vec<f32> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    let b = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u8;
    (parts.len() >= 3).then(|| format!("#{:02x}{:02x}{:02x}", b(parts[0]), b(parts[1]), b(parts[2])))
}

pub(super) fn from_tres(file: &str) -> Vec<Value> {
    let doc = super::parts::parse_tscn(file);
    let subs: Vec<(String, Vec<(String, String)>)> =
        doc.sections.iter().filter(|s| s.tag == "sub_resource").map(|s| (s.unquoted("id").unwrap_or_default(), lines(&s.body))).collect();
    let main = doc.sections.iter().find(|s| s.tag == "resource").map(|m| lines(&m.body)).unwrap_or_default();
    let mut out = vec![];
    for cid in refs(&get(&main, "characters").unwrap_or_default()) {
        let Some((_, p)) = subs.iter().find(|s| s.0 == cid) else { continue };
        let s = |k: &str| get(p, k).map(|v| super::tres_data::read_text(&v)).unwrap_or_default();
        let raw = |k: &str, empty: Value| get(p, k).map(|v| super::tres_data::value(&v)).unwrap_or(empty);
        let mut c = json!({
            "id": s("id"),
            "name": s("name"),
            "portraits": raw("portraits", json!({})),
            "text_speed": get(p, "text_speed").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0),
            "mouths": raw("mouths", json!({})),
            "outfits": raw("outfits", json!({})),
            "voice": s("voice_folder"),
            "voice_clips": raw("voice_clips", json!([])),
            "notes": s("notes"),
        });
        if let Some(blip) = get(p, "blip") {
            c["blip"] = json!(super::tres_data::read_text(&blip));
            c["blip_pitch"] = json!(get(p, "blip_pitch").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0));
        }
        // Godot leaves a property out when it has its default value: the default name colour.
        c["color"] = json!(color_hex(&get(p, "color").unwrap_or_default()).unwrap_or_else(|| "#ff7a2e".into()));
        out.push(c);
    }
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/cast_data/tests.rs"]
mod tests;
