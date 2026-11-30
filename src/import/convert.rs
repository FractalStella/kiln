use std::path::{Path, PathBuf};

const SCRIPT: &str = include_str!("../../assets/engine/convert_model.gd");

/// Where the engine binary (Kiln's own Godot) lives, if it is installed.
pub fn engine_bin() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|p| p.is_file()) { return Some(p); }
    crate::shell::data_dir(false).map(|d| d.join("engine").join(if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" })).filter(|p| p.is_file())
}

/// Converts an .fbx to a .glb with Kiln's engine (no other program needed). Returns the path of the temporary .glb.
pub fn fbx_to_glb(src: &Path) -> Result<PathBuf, String> {
    let bin = engine_bin().ok_or("Reading .fbx files needs Kiln's engine: install it (Engine tab) or export the model as .glb")?;
    let dir = crate::shell::data_dir(false).ok_or("No data folder")?.join("engine").join("convert"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"KilnConvert\"\n").map_err(|e| e.to_string())?; std::fs::write(dir.join("convert.gd"), SCRIPT).map_err(|e| e.to_string())?;
    let out = std::env::temp_dir().join(format!("kiln_convert_{}_{}.glb", std::process::id(), src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())); let _ = std::fs::remove_file(&out);
    let r = crate::engine_command::engine_command(&bin).args(["--headless", "--path"]).arg(&dir).args(["--script", "convert.gd", "--"]).arg(src).arg(&out).output().map_err(|e| format!("Could not start the engine: {e}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    if out.is_file() && text.contains("KILN_CONVERT_OK") { Ok(out) } else { Err(format!("The engine could not read {}: {}", src.display(), text.lines().rev().find(|l| l.contains("KILN_CONVERT_FAIL")).map(|l| l.replace("KILN_CONVERT_FAIL", "").trim().to_string()).unwrap_or_else(|| "unknown error".into()))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] #[ignore] fn converts_a_blender_fbx() {
        let (Ok(_), Ok(fbx)) = (std::env::var("KILN_GODOT"), std::env::var("KILN_TEST_FBX")) else { return };
        let out = fbx_to_glb(Path::new(&fbx)).expect("convert"); let bytes = std::fs::read(&out).unwrap(); assert_eq!(&bytes[0..4], b"glTF");
        let gl = gltf::Gltf::from_slice(&bytes).expect("valid glb"); assert!(gl.document.meshes().count() >= 1); let _ = std::fs::remove_file(out);
    }
}
