use super::{ink, ink_compile, model::*};
use crate::formats::dialogue::GAME_EXT;
use crate::modules::{Level, notify};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::Write,
    path::Path,
};

pub fn build_files(d: &Dialogue, name: &str, image_png: &dyn Fn(u32) -> Option<Vec<u8>>) -> Vec<(String, Vec<u8>)> {
    // KilnDialogueBox shows the lines through the Narration package, so both go with every export.
    let mut files: Vec<(String, Vec<u8>)> =
        ["dialogue", "narration"].iter().filter_map(|id| crate::project::packages::package(id)).flat_map(|p| p.game_files("")).collect();
    let png: HashMap<u32, Vec<u8>> =
        d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).filter_map(|t| image_png(t).map(|b| (t, b))).collect();
    match game_file(d, name, &|t| png.contains_key(&t)) {
        Ok(story) => files.push((format!("dialogue/{name}.{GAME_EXT}"), story)),
        Err(e) => notify(Level::Error, format!("The story {name} did not go to the game: its ink cannot be compiled. {e}")),
    }
    for (c, paths) in d.characters.iter().zip(portrait_paths(d)) {
        for (p, path) in c.portraits.iter().zip(paths) {
            if let Some(b) = p.tex.and_then(|t| png.get(&t)) {
                files.push((format!("dialogue/{}", path), b.clone()));
            }
        }
    }
    files
}
/// The story for a game: Ink's compiled JSON, with what the ink cannot say under "story".
fn game_file(d: &Dialogue, name: &str, has_image: &dyn Fn(u32) -> bool) -> Result<Vec<u8>, String> {
    let ink = ink::game_ink(d, name);
    let Value::Object(compiled) = serde_json::from_str(&ink_compile::compile(&ink.source)?).map_err(|e| e.to_string())? else {
        return Err("The compiler wrote no story".into());
    };
    let mut story = story_data(d, name, has_image);
    for g in story["graphs"].as_array_mut().into_iter().flatten() {
        let knot = g["id"].as_str().and_then(|id| ink.knots.get(id)).cloned();
        g["knot"] = json!(knot);
    }
    story["ink_functions"] = json!(ink.functions.iter().map(|(own, ink)| (ink, own)).collect::<BTreeMap<_, _>>());
    let mut file = Map::new();
    file.insert("kiln".into(), json!(KIND));
    file.insert("format".into(), json!(VERSION));
    file.extend(compiled);
    file.insert("story".into(), story);
    Ok(crate::project::canonical::to_vec(&Value::Object(file)))
}
pub fn sample_scene(name: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://addons/kiln_dialogue/kiln_dialogue_box.gd\" id=\"1\"]\n\n[node name=\"KilnDialogueBox\" type=\"Node\"]\nscript = ExtResource(\"1\")\ndialogue_file = \"res://dialogue/{name}.{GAME_EXT}\"\n"
    )
}
pub fn write_dir(root: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
    for (p, b) in files {
        crate::util::files::save_file(root.join(p), b)?;
    }
    Ok(())
}
pub fn write_zip(path: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
    crate::util::files::save_with(path, |file| {
        let mut z = zip::ZipWriter::new(file);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (n, b) in files {
            z.start_file(n, opt)?;
            z.write_all(b)?;
        }
        z.finish()?;
        Ok(())
    })
}
pub fn slug(s: &str) -> String {
    let name = crate::formats::dialogue::model::plain_name(s);
    if name.is_empty() { "unnamed".into() } else { name }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/addon/tests.rs"]
mod tests;
