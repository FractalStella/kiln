use super::{ink, ink_compile, model::*};
use crate::formats::dialogue::GAME_EXT;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::Write,
    path::Path,
};

pub fn build_files(d: &Dialogue, name: &str, image_png: &dyn Fn(u32) -> Option<Vec<u8>>) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    // KilnDialogueBox shows the lines through the Narration package, so both go with every export.
    let mut files: Vec<(String, Vec<u8>)> =
        ["dialogue", "narration"].iter().filter_map(|id| crate::project::packages::package(id)).flat_map(|p| p.game_files("")).collect();
    let png: HashMap<u32, Vec<u8>> =
        d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).filter_map(|t| image_png(t).map(|b| (t, b))).collect();
    let story = game_file(d, name, &|t| png.contains_key(&t))?;
    files.push((format!("dialogue/{name}.{GAME_EXT}"), story));
    for (c, paths) in d.characters.iter().zip(portrait_paths(d)) {
        for (p, path) in c.portraits.iter().zip(paths) {
            if let Some(b) = p.tex.and_then(|t| png.get(&t)) {
                files.push((format!("dialogue/{}", path), b.clone()));
            }
        }
    }
    Ok(files)
}
/// The story for a game: Ink's compiled JSON, with what the ink cannot say under "story".
fn game_file(d: &Dialogue, name: &str, has_image: &dyn Fn(u32) -> bool) -> anyhow::Result<Vec<u8>> {
    let ink = ink::game_ink(d, name);
    let compiled = ink_compile::compile(&ink.source).map_err(|e| {
        // The line is one of a text that nobody sees: it only tells the conversation.
        let place =
            e.line.and_then(|n| ink.conversation_at(d, n)).map_or("The story".into(), |g| format!("The conversation \"{}\"", g.name));
        anyhow::anyhow!("{place} cannot be made into Ink: {}. Correct it, then save or export again", e.what.trim_end_matches('.'))
    })?;
    let compiled: Map<String, Value> = serde_json::from_str(&compiled)?;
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
