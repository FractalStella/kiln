use super::model::*;
use std::{collections::HashMap, io::Write, path::Path};

pub fn build_files(d: &Dialogue, name: &str, image_png: &dyn Fn(u32) -> Option<Vec<u8>>) -> Vec<(String, Vec<u8>)> {
    // KilnDialogueBox shows the lines through the Narration package, so both go with every export.
    let mut files: Vec<(String, Vec<u8>)> =
        ["dialogue", "narration"].iter().filter_map(|id| crate::project::packages::package(id)).flat_map(|p| p.game_files("")).collect();
    let png: HashMap<u32, Vec<u8>> =
        d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).filter_map(|t| image_png(t).map(|b| (t, b))).collect();
    files.push((format!("dialogue/{name}.kdlg"), kdlg_text(&to_kdlg(d, name, &|t| png.contains_key(&t))).into_bytes()));
    for (c, paths) in d.characters.iter().zip(portrait_paths(d)) {
        for (p, path) in c.portraits.iter().zip(paths) {
            if let Some(b) = p.tex.and_then(|t| png.get(&t)) {
                files.push((format!("dialogue/{}", path), b.clone()));
            }
        }
    }
    files
}
pub fn sample_scene(name: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://addons/kiln_dialogue/kiln_dialogue_box.gd\" id=\"1\"]\n\n[node name=\"KilnDialogueBox\" type=\"Node\"]\nscript = ExtResource(\"1\")\ndialogue_file = \"res://dialogue/{name}.kdlg\"\n"
    )
}
pub fn write_dir(root: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
    for (p, b) in files {
        let path = root.join(p);
        if let Some(par) = path.parent() {
            std::fs::create_dir_all(par)?;
        }
        std::fs::write(path, b)?;
    }
    Ok(())
}
pub fn write_zip(path: &Path, files: &[(String, Vec<u8>)]) -> anyhow::Result<()> {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path)?);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (n, b) in files {
        z.start_file(n, opt)?;
        z.write_all(b)?;
    }
    z.finish()?;
    Ok(())
}
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut bad = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
            bad = false;
        } else if !bad {
            out.push('_');
            bad = true;
        }
    }
    let t = out.trim_matches('_');
    if t.is_empty() { "unnamed".into() } else { t.into() }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/addon/tests.rs"]
mod tests;
