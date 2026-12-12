use super::*;

// Rig 2D .glb files used to name kiln_rig_import.gd as their import script; Kiln's engine now does that work itself
// (godot/patches/module/kiln_gltf.h), so the old line is blanked or the fixes would run twice.
pub fn rig_import_cleared(existing: Option<&str>) -> Option<String> {
    let text = existing?;
    let line = text.lines().find(|l| l.starts_with("import_script/path=") && l.contains("kiln_rig_import.gd"))?;
    Some(text.replacen(line, "import_script/path=\"\"", 1))
}

pub(super) fn sfx_clips(doc: &Doc) -> Vec<(String, &[crate::sfx::SfxEvent])> {
    clip_names(doc).into_iter().zip(&doc.anims).map(|(n, a)| (n, a.sfx.as_slice())).collect()
}

pub fn sfx_files(doc: &Doc) -> Vec<(String, Vec<u8>)> {
    crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx").map(|t| t.1).unwrap_or_default()
}

pub fn godot_scene(name: &str, res_dir: &str) -> String {
    let stem = name.trim_end_matches(".glb");
    let dir = res_dir.trim_end_matches('/');
    let dir = if dir == "res:" { "res:/" } else { dir };
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{dir}/{name}\" id=\"1_model\"]\n\n[node name=\"{stem}\" type=\"Node3D\"]\n\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"1_model\")]\n"
    )
}

pub fn res_path(dir: &std::path::Path) -> String {
    match dir.ancestors().find(|a| a.join(crate::project::godot::GAME_FILE).exists()) {
        Some(root) => {
            let rel = dir.strip_prefix(root).unwrap_or(std::path::Path::new("")).to_string_lossy().replace('\\', "/");
            if rel.is_empty() { "res://".into() } else { format!("res://{rel}") }
        }
        None => format!("res://{}", dir.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())),
    }
}
