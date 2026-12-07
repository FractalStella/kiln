use super::*;
use std::io::Read;

pub(super) const PLATFORMS: &[(&str, &str, &str)] = &[
    ("Windows Desktop", "builds/windows/game.exe", "game.exe"),
    ("Linux", "builds/linux/game.x86_64", "game.x86_64"),
    ("macOS", "builds/macos/game.zip", "game.zip"),
    ("Web", "builds/web/index.html", "index.html"),
    ("Android", "builds/android/game.apk", "game.apk"),
];

pub(super) fn preset_text(index: usize, platform: &str, export_path: &str) -> String {
    let extra = match platform {
        "Windows Desktop" => "binary_format/architecture=\"x86_64\"\napplication/modify_resources=false\n",
        "Linux" => "binary_format/architecture=\"x86_64\"\n",
        "macOS" => "binary_format/architecture=\"universal\"\napplication/bundle_identifier=\"com.example.game\"\n",
        "Web" => "html/export_icon=true\nvram_texture_compression/for_desktop=true\n",
        "Android" => "gradle_build/use_gradle_build=false\npackage/unique_name=\"com.example.game\"\narchitectures/arm64-v8a=true\n",
        _ => "",
    };
    format!(
        "[preset.{index}]\n\nname=\"{platform}\"\nplatform=\"{platform}\"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=\"\"\nexport_filter=\"all_resources\"\ninclude_filter=\"*.kdlg\"\nexclude_filter=\"builds/*\"\nexport_path=\"{export_path}\"\n\n[preset.{index}.options]\n\n{extra}"
    )
}

pub(super) fn add_preset(project: &Path, platform: &str) -> Result<String, String> {
    let (_, path, _) = PLATFORMS.iter().find(|p| p.0 == platform).ok_or("Unknown platform")?;
    let f = project.join("export_presets.cfg");
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    if old.contains(&format!("name=\"{platform}\"")) {
        return Err(format!("There is already a {platform} preset"));
    }
    let n = old.lines().filter(|l| l.starts_with("[preset.") && !l.contains(".options")).count();
    let mut t = old.trim_end().to_string();
    if !t.is_empty() {
        t.push_str("\n\n");
    }
    t.push_str(&preset_text(n, platform, path));
    crate::util::files::save_file(&f, t).map_err(|e| e.to_string())?;
    Ok(format!("Added the {platform} preset"))
}

pub(super) fn export_args(debug: bool, pack: &str) -> &'static str {
    if !pack.is_empty() {
        "--export-pack"
    } else if debug {
        "--export-debug"
    } else {
        "--export-release"
    }
}
pub(super) fn build(
    path: &Path,
    p: &crate::tabs::projects::core::Preset,
    profile: &Value,
    log: &(dyn Fn(String) + Sync),
) -> Result<PathBuf, String> {
    use crate::tabs::projects::release as rel;
    let _ = super::lean::apply(path);
    let is_web = p.platform == "Web";
    if is_web {
        crate::csharp::check_export(path, &p.platform, false)?;
        super::web::prepare(path)?;
        let _ = super::lean::apply(path);
    }
    let debug = profile["debug"].as_bool().unwrap_or(false);
    let pack = match profile["pack"].as_str().unwrap_or("") {
        "pck" => "pck",
        "zip" => "zip",
        _ => "",
    };
    crate::csharp::check_export(path, &p.platform, debug)?;
    if !debug && pack.is_empty() {
        let out = rel::godot_build(path, p, log)?;
        if is_web {
            super::web::finish(path, &out, log)?;
        }
        return Ok(out);
    }
    let out = rel::new_build_dir(path, p)?;
    let name = rel::project_name(path);
    let target = if !pack.is_empty() {
        out.join(format!("{name}.{pack}"))
    } else if p.platform == "Web" {
        out.join("index.html")
    } else {
        out.join(format!("{name}{}", rel::ext(&p.platform)))
    };
    log(format!(
        "Building {} ({}) -> {}",
        p.name,
        if !pack.is_empty() { pack.to_uppercase() + " only" } else { "debug".into() },
        target.display()
    ));
    crate::tabs::projects::net::run(
        crate::engine_command::engine_command(crate::tabs::projects::core::godot_tool_for(path))
            .args(["--headless", "--path"])
            .arg(path)
            .args([export_args(debug, pack), p.name.as_str()])
            .arg(&target),
        log,
    )?;
    if !target.exists() {
        return Err("Godot finished but made no file. Check the export templates are installed".into());
    }
    if is_web && pack.is_empty() {
        super::web::finish(path, &out, log)?;
    }
    Ok(out)
}

pub(super) fn template_version(version_line: &str) -> Option<String> {
    let mut p = version_line.trim().split('.');
    let (a, b) = (p.next()?, p.next()?);
    let third = p.next()?;
    if third.chars().all(|c| c.is_ascii_digit()) {
        let status = p.next()?;
        Some(format!("{a}.{b}.{third}.{status}"))
    } else {
        Some(format!("{a}.{b}.{third}"))
    }
}
pub(super) fn template_url(version: &str) -> Option<String> {
    let mut p = version.split('.');
    let (a, b, c) = (p.next()?, p.next()?, p.next()?);
    let (tag, status) = if c.chars().all(|x| x.is_ascii_digit()) {
        (format!("{a}.{b}.{c}"), p.next()?.to_string())
    } else {
        (format!("{a}.{b}"), c.to_string())
    };
    Some(format!("https://github.com/godotengine/godot-builds/releases/download/{tag}-{status}/Godot_v{tag}-{status}_export_templates.tpz"))
}
pub(super) fn templates_dir(version: &str) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Godot"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/Godot"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|d| d.join("godot"))
    };
    base.map(|b| b.join("export_templates").join(version))
}
pub(super) fn tool_version() -> Option<String> {
    static KNOWN: std::sync::Mutex<Option<(PathBuf, String)>> = std::sync::Mutex::new(None);
    let tool = PathBuf::from(crate::tabs::projects::core::godot_tool());
    if let Some((_, v)) = KNOWN.lock().ok().and_then(|k| k.clone()).filter(|k| k.0 == tool) {
        return Some(v);
    }
    let o = crate::engine_command::engine_command(&tool).arg("--version").output().ok()?;
    let version = template_version(&String::from_utf8_lossy(&o.stdout))?;
    if let Ok(mut k) = KNOWN.lock() {
        *k = Some((tool, version.clone()));
    }
    Some(version)
}
fn has_templates(dir: &Path) -> bool {
    dir.join("version.txt").exists()
        || dir.join("linux_release.x86_64").exists()
        || dir.join("windows_release_x86_64.exe").exists()
        || dir.join("web_release.zip").exists()
}
/// Another patch release of the same minor version (4.7.2 for 4.7) can export for this engine: link it instead of downloading a gigabyte.
pub(super) fn adopt_close_templates(version: &str) -> bool {
    let Some(want) = templates_dir(version) else { return false };
    let Some(parent) = want.parent() else { return false };
    if let Some(bundled) = bundled_templates(version) {
        if adopt_bundled(&bundled, &want) {
            return true;
        }
    }
    adopt_in(parent, version)
}

pub(super) const KILN_TEMPLATES_VERSION: &str = "4.7.stable";
const KILN_TEMPLATES_URL: &str = "https://kiln.genofrac.com/downloads/kiln-templates-4.7.stable-0.30.0.zip";
const KILN_TEMPLATES_SHA256: &str = "b6653e42669ba4a834a668981e205c5a1325e1aa664a22e0a139286d492ba819";

pub(super) fn has_all_templates(version: &str) -> bool {
    templates_dir(version)
        .is_some_and(|d| ["web_release.zip", "web_nothreads_release.zip", "android_release.apk"].iter().any(|f| d.join(f).exists()))
}

pub(super) fn unpack_kiln_templates(zip: &Path, dest: &Path) -> Result<usize, String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut count = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else { continue };
        if f.is_dir() {
            continue;
        }
        let out = dest.join(&name);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file(&out);
        let mut to = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut to).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if name.extension().is_some_and(|x| x == "x86_64") {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        count += 1;
    }
    Ok(count)
}

fn file_sha256(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub(super) fn install_kiln_templates(log: &(dyn Fn(String) + Sync), progress: &(dyn Fn(f32) + Sync)) -> Result<String, String> {
    let v = tool_version().ok_or("Kiln's own engine program was not found (reinstall Kiln)")?;
    if v != KILN_TEMPLATES_VERSION {
        return Err(format!("Kiln's templates are for {KILN_TEMPLATES_VERSION}, this engine is {v}"));
    }
    let want = templates_dir(&v).ok_or("No templates folder")?;
    if adopt_close_templates(&v) {
        return Ok(format!("Templates for {v} are already installed"));
    }
    let base = crate::shell::data_dir(false).ok_or("No data folder")?.join("engine").join("templates");
    log(format!("Downloading {KILN_TEMPLATES_URL} (138 MB)…"));
    let mut r = ureq::get(KILN_TEMPLATES_URL).call().map_err(|e| format!("Download failed: {e}"))?;
    let tmp = std::env::temp_dir().join(format!("kiln-desktop-templates-{}.zip", std::process::id()));
    let done = (|| {
        {
            let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            let total: u64 = r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
            let mut rd = r.body_mut().with_config().limit(400_000_000).reader();
            copy_reporting(&mut rd, &mut f, total, progress).map_err(|e| format!("The download stopped: {e}"))?;
        }
        if file_sha256(&tmp).map_err(|e| e.to_string())? != KILN_TEMPLATES_SHA256 {
            return Err("The download is damaged (checksum differs). Try again".to_string());
        }
        log("Unpacking…".into());
        unpack_kiln_templates(&tmp, &base)
    })();
    let _ = std::fs::remove_file(&tmp);
    done?;
    if !adopt_bundled(&base.join(&v), &want) {
        return Err("The templates were downloaded but could not be put in place".into());
    }
    Ok(format!("Installed templates for {v} (Linux and Windows)"))
}

pub(super) fn bundled_templates(version: &str) -> Option<PathBuf> {
    let base = crate::shell::data_dir(false)?.join("engine").join("templates").join(version);
    has_templates(&base).then_some(base)
}

pub(super) fn adopt_bundled(bundled: &Path, want: &Path) -> bool {
    if has_templates(want) {
        return true;
    }
    let _ = std::fs::remove_dir_all(want);
    link_tree(bundled, want).is_ok() && has_templates(want)
}
fn adopt_in(parent: &Path, version: &str) -> bool {
    let want = parent.join(version);
    if has_templates(&want) {
        return true;
    }
    let mm = version.split('.').take(2).collect::<Vec<_>>().join(".");
    let Ok(rd) = std::fs::read_dir(parent) else { return false };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n != version && n.starts_with(&format!("{mm}.")) && n.ends_with(".stable") && has_templates(&e.path()) {
            let _ = std::fs::remove_dir(&want);
            #[cfg(unix)]
            {
                if std::os::unix::fs::symlink(e.path(), &want).is_ok() {
                    return true;
                }
            }
            #[cfg(windows)]
            {
                if std::os::windows::fs::symlink_dir(e.path(), &want).is_ok() {
                    return true;
                }
            }
            if link_tree(&e.path(), &want).is_ok() && has_templates(&want) {
                return true;
            }
            let _ = std::fs::remove_dir_all(&want);
        }
    }
    false
}
/// Hard-links every file (no extra disk space, no administrator rights on NTFS); copies when the two folders are on different drives.
fn link_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() {
            link_tree(&a, &b)?;
        } else if std::fs::hard_link(&a, &b).is_err() {
            std::fs::copy(&a, &b)?;
        }
    }
    Ok(())
}
pub(super) fn templates_ready() -> (Option<String>, bool) {
    let v = tool_version();
    let ok = v.as_ref().is_some_and(|v| adopt_close_templates(v));
    (v, ok)
}

pub(super) fn install_templates(log: &(dyn Fn(String) + Sync)) -> Result<String, String> {
    install_templates_with(log, &|_| {})
}

fn copy_reporting(from: &mut dyn Read, to: &mut dyn std::io::Write, total: u64, progress: &(dyn Fn(f32) + Sync)) -> std::io::Result<u64> {
    let mut buffer = vec![0u8; 1 << 16];
    let (mut got, mut told) = (0u64, std::time::Instant::now());
    loop {
        let n = from.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        to.write_all(&buffer[..n])?;
        got += n as u64;
        if total > 0 && told.elapsed().as_millis() > 150 {
            told = std::time::Instant::now();
            progress(got as f32 / total as f32);
        }
    }
    if total > 0 {
        progress(1.0);
    }
    Ok(got)
}

pub(super) fn install_templates_with(log: &(dyn Fn(String) + Sync), progress: &(dyn Fn(f32) + Sync)) -> Result<String, String> {
    let v = tool_version().ok_or("Kiln's own engine program was not found (reinstall Kiln)")?;
    let dir = templates_dir(&v).ok_or("No templates folder")?;
    if adopt_close_templates(&v) && has_all_templates(&v) {
        return Ok(format!("Templates for {v} are already installed"));
    }
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::remove_file(&dir).map_err(|e| e.to_string())?;
    }
    let url = template_url(&v).ok_or("Could not work out the download address")?;
    log(format!("Downloading {url} (about 1 GB)…"));
    let mut r = ureq::get(&url).call().map_err(|e| format!("Download failed: {e}"))?;
    let tmp = std::env::temp_dir().join("kiln-templates.tpz");
    {
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let total: u64 = r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut rd = r.body_mut().with_config().limit(3_000_000_000).reader();
        copy_reporting(&mut rd, &mut f, total, progress).map_err(|e| format!("The download stopped: {e}"))?;
    }
    log("Unpacking…".into());
    let mut z = zip::ZipArchive::new(std::fs::File::open(&tmp).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let count = z.len().max(1);
    for i in 0..z.len() {
        progress(i as f32 / count as f32);
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else { continue };
        let Ok(rel) = name.strip_prefix("templates") else { continue };
        if f.is_dir() || rel.as_os_str().is_empty() {
            continue;
        }
        let out = dir.join(rel);
        if let Some(p) = out.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::remove_file(&out);
        let mut to = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut to).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(&tmp);
    Ok(format!("Installed templates for {v}"))
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/export/dump.rs"]
mod dump;
#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/export/tests.rs"]
mod tests;
