use anyhow::Context as _;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

const SCRIPT: &str = include_str!("../../../godot/tools/convert_model.gd");

pub fn engine_reads(ext: &str) -> bool {
    matches!(ext, "fbx" | "dae") && crate::platform::engine::binary().is_some()
}

pub fn to_glb(src: &Path) -> anyhow::Result<PathBuf> {
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("dae")) { dae_to_glb(src) } else { fbx_to_glb(src) }
}

pub fn dae_to_glb(src: &Path) -> anyhow::Result<PathBuf> {
    let bin = crate::platform::engine::binary().context("Reading .dae files needs Kiln's engine")?;
    let base = crate::shell::data_dir(cfg!(test)).unwrap_or_else(std::env::temp_dir).join("engine");
    let dir = base.join(own("convert-dae-"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in"))?;
    std::fs::write(dir.join(crate::project::godot::GAME_FILE), "config_version=5\n\n[application]\n\nconfig/name=\"KilnConvert\"\n")?;
    std::fs::copy(src, dir.join("in").join("model.dae"))?;
    for beside in src.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().take(400) {
        let path = beside.path();
        if path.extension().is_some_and(|e| ["png", "jpg", "jpeg", "tga", "bmp", "webp"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
            let _ = std::fs::copy(&path, dir.join("in").join(beside.file_name()));
        }
    }
    let import = crate::quiet_command::quiet_command(&bin)
        .args(["--headless", "--path"])
        .arg(&dir)
        .arg("--import")
        .output()
        .map_err(|e| anyhow::anyhow!("Could not start the engine: {e}"))?;
    let out = std::env::temp_dir().join(own("kiln-convert-")).with_extension("glb");
    let _ = std::fs::remove_file(&out);
    let ran = run_script(&bin, &dir, Path::new("res://in/model.dae"), &out);
    let _ = std::fs::remove_dir_all(&dir);
    ran.map_err(|why| if import.status.success() { why } else { anyhow::anyhow!("{why:#}; the engine import also failed") })?;
    Ok(out)
}

fn run_script(bin: &Path, dir: &Path, src: &Path, out: &Path) -> anyhow::Result<()> {
    let r = crate::platform::engine::run_script(bin, "convert", SCRIPT, Some(dir), &[src.into(), out.into()])?;
    let text = format!("{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    if out.is_file() && text.contains("KILN_CONVERT_OK") {
        return Ok(());
    }
    let why = text.lines().rev().find(|l| l.contains("KILN_CONVERT_FAIL")).map(|l| l.replace("KILN_CONVERT_FAIL", "").trim().to_string());
    Err(anyhow::anyhow!("The engine could not read the model: {}", why.unwrap_or_else(|| "unknown error".into())))
}

/// A name that no other conversion uses: several files can be converted at once.
fn own(what: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!("{what}{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Converts an .fbx to a .glb with Kiln's engine (no other program needed). Returns the path of the temporary .glb.
pub fn fbx_to_glb(src: &Path) -> anyhow::Result<PathBuf> {
    let bin = crate::platform::engine::binary()
        .context("Reading .fbx files needs Kiln's engine: install it (Engine tab) or export the model as .glb")?;
    let dir = crate::shell::data_dir(false).context("No data folder")?.join("engine").join("convert");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(crate::project::godot::GAME_FILE), "config_version=5\n\n[application]\n\nconfig/name=\"KilnConvert\"\n")?;
    let out = std::env::temp_dir().join(own("kiln-convert-")).with_extension("glb");
    let _ = std::fs::remove_file(&out);
    run_script(&bin, &dir, src, &out).map_err(|why| anyhow::anyhow!("{}: {why}", src.display()))?;
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/convert/tests.rs"]
mod tests;
