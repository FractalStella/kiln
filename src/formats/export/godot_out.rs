use super::*;

pub fn refresh_fx_scripts(folder: &std::path::Path) -> usize {
    fn walk(dir: &std::path::Path, depth: u32, seen: &mut usize, written: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            *seen += 1;
            if *seen > 20_000 {
                return;
            }
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if depth < 6 && !name.starts_with('.') && !matches!(name.as_ref(), "target" | "node_modules") {
                    walk(&path, depth + 1, seen, written);
                }
                continue;
            }
            if name != "kiln_fx.gd" {
                continue;
            }
            let Ok(have) = std::fs::read_to_string(&path) else { continue };
            if have != KILN_FX_SCRIPT
                && have.starts_with("@tool")
                && have.contains("# Kiln FX - the screen effects")
                && std::fs::write(&path, KILN_FX_SCRIPT).is_ok()
            {
                *written += 1;
            }
        }
    }
    let (mut seen, mut written) = (0, 0);
    walk(folder, 0, &mut seen, &mut written);
    written
}

pub const KILN_FX_SCRIPT: &str = include_str!("../../../engine/export/kiln_fx.gd");

pub fn glb_has_fx(bytes: &[u8]) -> bool {
    bytes.windows(7).any(|w| w == b"kiln_fx")
}

pub const RIG_IMPORT_SCRIPT: &str = include_str!("../../../engine/export/kiln_rig_import.gd");

pub fn rig_import_file(existing: Option<&str>, script: &str) -> Option<String> {
    let line = format!("import_script/path=\"{script}\"");
    match existing {
        None => Some(format!("[remap]\n\nimporter=\"scene\"\n\n[params]\n\n{line}\n")),
        Some(t) => {
            if t.contains(&line) {
                return None;
            }
            if let Some(l) = t.lines().find(|l| l.starts_with("import_script/path=")) {
                return (l.trim() == "import_script/path=\"\"").then(|| t.replacen(l, &line, 1));
            }
            Some(if t.contains("[params]") {
                t.replacen("[params]\n", &format!("[params]\n\n{line}\n"), 1)
            } else {
                format!("{t}\n[params]\n\n{line}\n")
            })
        }
    }
}

pub fn glb_needs_script(bytes: &[u8]) -> bool {
    glb_has_fx(bytes) || bytes.windows(8).any(|w| w == b"kiln_sfx")
}

pub(super) fn sfx_clips(doc: &Doc) -> Vec<(String, &[crate::sfx::SfxEvent])> {
    clip_names(doc).into_iter().zip(&doc.anims).map(|(n, a)| (n, a.sfx.as_slice())).collect()
}

pub fn sfx_files(doc: &Doc) -> Vec<(String, Vec<u8>)> {
    crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx").map(|t| t.1).unwrap_or_default()
}

pub fn unity_model_doc(doc: &Doc, glb_name: &str, p: crate::unity::Pipeline) -> Vec<u8> {
    let table = crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx");
    let clips: Vec<(String, bool)> = clip_names(doc).into_iter().zip(&doc.anims).map(|(n, a)| (n, a.looping)).collect();
    serde_json::to_vec_pretty(&json!({"kind": "model", "name": glb_name.trim_end_matches(".glb"), "pipeline": p.key(), "glb": glb_name, "sfxFolder": "rig2d_sfx", "clips": crate::unity::clip_events(table.as_ref().map(|t| &t.0), &clips)})).unwrap_or_default()
}

pub fn godot_scene(name: &str, res_dir: &str, with_fx: bool) -> String {
    let stem = name.trim_end_matches(".glb");
    let dir = res_dir.trim_end_matches('/');
    let dir = if dir == "res:" { "res:/" } else { dir };
    let mut s = format!(
        "[gd_scene load_steps={} format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{dir}/{name}\" id=\"1_model\"]\n",
        if with_fx { 3 } else { 2 }
    );
    if with_fx {
        s.push_str(&format!("[ext_resource type=\"Script\" path=\"{dir}/kiln_fx.gd\" id=\"2_fx\"]\n"));
    }
    s.push_str(&format!("\n[node name=\"{stem}\" type=\"Node3D\"]\n"));
    if with_fx {
        s.push_str("script = ExtResource(\"2_fx\")\n");
    }
    s.push_str("\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"1_model\")]\n");
    s
}

pub fn res_path(dir: &std::path::Path) -> String {
    match dir.ancestors().find(|a| a.join("project.godot").exists()) {
        Some(root) => {
            let rel = dir.strip_prefix(root).unwrap_or(std::path::Path::new("")).to_string_lossy().replace('\\', "/");
            if rel.is_empty() { "res://".into() } else { format!("res://{rel}") }
        }
        None => format!("res://{}", dir.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())),
    }
}
