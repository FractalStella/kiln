use std::path::{Path, PathBuf};

const SCRIPT: &str = include_str!("../../../assets/engine/convert_model.gd");

/// Where the engine binary (Kiln's own Godot) lives, if it is installed.
pub fn engine_bin() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    crate::shell::data_dir(false)
        .map(|d| d.join("engine").join(if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" }))
        .filter(|p| p.is_file())
}

pub fn engine_reads(ext: &str) -> bool {
    matches!(ext, "fbx" | "dae") && engine_bin().is_some()
}

pub fn to_glb(src: &Path) -> Result<PathBuf, String> {
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("dae")) { dae_to_glb(src) } else { fbx_to_glb(src) }
}

pub fn dae_to_glb(src: &Path) -> Result<PathBuf, String> {
    let bin = engine_bin().ok_or("Reading .dae files needs Kiln's engine")?;
    let base = crate::shell::data_dir(cfg!(test)).unwrap_or_else(std::env::temp_dir).join("engine");
    let dir = base.join(format!("convert-dae-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"KilnConvert\"\n")
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("convert.gd"), SCRIPT).map_err(|e| e.to_string())?;
    std::fs::copy(src, dir.join("in").join("model.dae")).map_err(|e| e.to_string())?;
    for beside in src.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().take(400) {
        let path = beside.path();
        if path.extension().is_some_and(|e| ["png", "jpg", "jpeg", "tga", "bmp", "webp"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
            let _ = std::fs::copy(&path, dir.join("in").join(beside.file_name()));
        }
    }
    let import = crate::engine_command::engine_command(&bin)
        .args(["--headless", "--path"])
        .arg(&dir)
        .arg("--import")
        .output()
        .map_err(|e| format!("Could not start the engine: {e}"))?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let out = std::env::temp_dir().join(format!("kiln_convert_{}_{stem}.glb", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let ran = run_script(&bin, &dir, Path::new("res://in/model.dae"), &out);
    let _ = std::fs::remove_dir_all(&dir);
    ran.map_err(|why| if import.status.success() { why } else { format!("{why}; the engine import also failed") })?;
    Ok(out)
}

fn run_script(bin: &Path, dir: &Path, src: &Path, out: &Path) -> Result<(), String> {
    let r = crate::engine_command::engine_command(bin)
        .args(["--headless", "--path"])
        .arg(dir)
        .args(["--script", "convert.gd", "--"])
        .arg(src)
        .arg(out)
        .output()
        .map_err(|e| format!("Could not start the engine: {e}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    if out.is_file() && text.contains("KILN_CONVERT_OK") {
        return Ok(());
    }
    let why = text.lines().rev().find(|l| l.contains("KILN_CONVERT_FAIL")).map(|l| l.replace("KILN_CONVERT_FAIL", "").trim().to_string());
    Err(format!("The engine could not read the model: {}", why.unwrap_or_else(|| "unknown error".into())))
}

/// Converts an .fbx to a .glb with Kiln's engine (no other program needed). Returns the path of the temporary .glb.
pub fn fbx_to_glb(src: &Path) -> Result<PathBuf, String> {
    let bin = engine_bin().ok_or("Reading .fbx files needs Kiln's engine: install it (Engine tab) or export the model as .glb")?;
    let dir = crate::shell::data_dir(false).ok_or("No data folder")?.join("engine").join("convert");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"KilnConvert\"\n")
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("convert.gd"), SCRIPT).map_err(|e| e.to_string())?;
    let out = std::env::temp_dir().join(format!(
        "kiln_convert_{}_{}.glb",
        std::process::id(),
        src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    ));
    let _ = std::fs::remove_file(&out);
    run_script(&bin, &dir, src, &out).map_err(|why| format!("{}: {why}", src.display()))?;
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/convert/tests.rs"]
mod tests;
