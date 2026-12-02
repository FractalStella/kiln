use super::model::*;
use std::{collections::HashMap, io::Write, path::Path};

pub const ADDON_FILES: [(&str, &str); 8] = [
    ("plugin.cfg", include_str!("addon/plugin.cfg")),
    ("plugin.gd", include_str!("addon/plugin.gd")),
    ("kiln_dialogue_importer.gd", include_str!("addon/kiln_dialogue_importer.gd")),
    ("kiln_dialogue_resource.gd", include_str!("addon/kiln_dialogue_resource.gd")),
    ("kiln_dialogue_runner.gd", include_str!("addon/kiln_dialogue_runner.gd")),
    ("example/dialogue_box.gd", include_str!("addon/example__dialogue_box.gd")),
    ("example/dialogue_box.tscn", include_str!("addon/example__dialogue_box.tscn")),
    ("README.md", include_str!("addon/README.md")),
];

pub fn build_files(d: &Dialogue, name: &str, image_png: &dyn Fn(u32) -> Option<Vec<u8>>) -> Vec<(String, Vec<u8>)> {
    if crate::unity::is_unity() {
        let mut files = crate::unity::package_files("Assets/Kiln/");
        let dir = format!("Assets/KilnDialogue/Resources/KilnDialogue/{name}");
        let png: HashMap<u32, Vec<u8>> = d
            .characters
            .iter()
            .flat_map(|c| c.portraits.iter())
            .filter_map(|p| p.tex)
            .filter_map(|t| image_png(t).map(|b| (t, b)))
            .collect();
        files.push((format!("{dir}/{name}.json"), json_pretty1(&to_kdlg(d, name, &|t| png.contains_key(&t))).into_bytes()));
        for c in &d.characters {
            for p in &c.portraits {
                if let Some(b) = p.tex.and_then(|t| png.get(&t)) {
                    files.push((format!("{dir}/{}", portrait_path(c, p)), b.clone()));
                }
            }
        }
        return files;
    }
    let mut files: Vec<(String, Vec<u8>)> =
        ADDON_FILES.iter().map(|(p, s)| (format!("addons/kiln_dialogue/{p}"), s.as_bytes().to_vec())).collect();
    let png: HashMap<u32, Vec<u8>> =
        d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).filter_map(|t| image_png(t).map(|b| (t, b))).collect();
    files.push((format!("dialogue/{name}.kdlg"), json_pretty1(&to_kdlg(d, name, &|t| png.contains_key(&t))).into_bytes()));
    for c in &d.characters {
        for p in &c.portraits {
            if let Some(b) = p.tex.and_then(|t| png.get(&t)) {
                files.push((format!("dialogue/{}", portrait_path(c, p)), b.clone()));
            }
        }
    }
    files
}
pub fn sample_scene(name: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://addons/kiln_dialogue/example/dialogue_box.gd\" id=\"1\"]\n\n[node name=\"DialogueBox\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\nmouse_filter = 2\nscript = ExtResource(\"1\")\ndialogue_file = \"res://dialogue/{name}.kdlg\"\n"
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
#[path = "../../../tests/unit/modules/dialogue/addon/tests.rs"]
mod tests;
