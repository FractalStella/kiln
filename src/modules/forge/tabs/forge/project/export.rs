use super::*;
use anyhow::Context as _;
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
        "[preset.{index}]\n\nname=\"{platform}\"\nplatform=\"{platform}\"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=\"\"\nexport_filter=\"all_resources\"\ninclude_filter=\"*.inkjson\"\nexclude_filter=\"builds/*\"\nexport_path=\"{export_path}\"\n\n[preset.{index}.options]\n\n{extra}"
    )
}

pub(super) fn add_preset(project: &Path, platform: &str) -> anyhow::Result<String> {
    let (_, path, _) = PLATFORMS.iter().find(|p| p.0 == platform).context("Unknown platform")?;
    let f = project.join("export_presets.cfg");
    let old = crate::util::files::read_or_empty(&f)?;
    if old.contains(&format!("name=\"{platform}\"")) {
        return Err(anyhow::anyhow!("There is already a {platform} preset"));
    }
    let n = old.lines().filter(|l| l.starts_with("[preset.") && !l.contains(".options")).count();
    let mut t = old.trim_end().to_string();
    if !t.is_empty() {
        t.push_str("\n\n");
    }
    t.push_str(&preset_text(n, platform, path));
    crate::util::files::save_file(&f, t)?;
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
    p: &crate::project::repo::folder::Preset,
    profile: &Value,
    log: &(dyn Fn(String) + Sync),
) -> anyhow::Result<PathBuf> {
    use crate::project::release as rel;
    let _ = super::lean::apply(path);
    let is_web = p.platform == "Web";
    if is_web {
        crate::project::release::check_export(path, &p.platform, false)?;
        super::web::prepare(path)?;
        let _ = super::lean::apply(path);
    }
    let debug = profile["debug"].as_bool().unwrap_or(false);
    let pack = match profile["pack"].as_str().unwrap_or("") {
        "pck" => "pck",
        "zip" => "zip",
        _ => "",
    };
    crate::project::release::check_export(path, &p.platform, debug)?;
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
    crate::platform::quiet_command::run(
        crate::quiet_command::quiet_command(crate::project::repo::folder::godot_tool_for(path)?)
            .args(["--headless", "--path"])
            .arg(path)
            .args([export_args(debug, pack), p.name.as_str()])
            .arg(&target),
        log,
    )?;
    if !target.exists() {
        return Err(anyhow::anyhow!("The export finished but made no file. Check the export templates are installed"));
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
pub(super) fn templates_dir(version: &str) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Godot"))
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
    let tool = crate::project::repo::folder::godot_tool()?;
    if let Some((_, v)) = KNOWN.lock().ok().and_then(|k| k.clone()).filter(|k| k.0 == tool) {
        return Some(v);
    }
    let o = crate::quiet_command::quiet_command(&tool).arg("--version").output().ok()?;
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
/// Another patch release of the same minor version (4.8.2 for 4.8) can export for this engine: link it instead of downloading again.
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

/// Kiln's export templates come as three downloads in kiln-releases, built from the patched engine by tools/release.sh.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pack {
    Desktop,
    Web,
    Android,
}
impl Pack {
    pub(super) fn asset(self) -> &'static str {
        match self {
            Pack::Desktop => "kiln-templates-desktop.zip",
            Pack::Web => "kiln-templates-web.zip",
            Pack::Android => "kiln-templates-android.zip",
        }
    }
    /// The file with the id of the engine patches the pack was built from (tools/pack_templates.sh).
    fn stamp(self) -> &'static str {
        match self {
            Pack::Desktop => "kiln-patches-desktop.txt",
            Pack::Web => "kiln-patches-web.txt",
            Pack::Android => "kiln-patches-android.txt",
        }
    }
    pub(super) fn what(self) -> &'static str {
        match self {
            Pack::Desktop => "Linux and Windows",
            Pack::Web => "the web",
            Pack::Android => "Android",
        }
    }
    /// The download an export to `platform` (a preset's platform name) needs.
    pub(super) fn for_platform(platform: &str) -> Pack {
        match platform {
            "Web" => Pack::Web,
            "Android" => Pack::Android,
            _ => Pack::Desktop,
        }
    }
}

/// Whether the pack is there and built from this Kiln's engine patches. A game exported with older templates misses what
/// the engine gained since (Ink, Ember) and stops at the first script that uses it.
pub(super) fn has_pack(version: &str, pack: Pack) -> bool {
    templates_dir(version).is_some_and(|dir| pack_in(&dir, pack, env!("KILN_ENGINE_PATCHES")))
}
fn pack_in(dir: &Path, pack: Pack, patches: &str) -> bool {
    let files: &[&str] = match pack {
        Pack::Desktop => &["linux_release.x86_64", "windows_release_x86_64.exe"],
        Pack::Web => &["web_release.zip", "web_nothreads_release.zip"],
        Pack::Android => &["android_release.apk"],
    };
    files.iter().any(|f| dir.join(f).exists())
        && !crate::platform::engine::stamp_differs(patches, &std::fs::read_to_string(dir.join(pack.stamp())).unwrap_or_default())
}

pub(super) fn unpack_kiln_templates(zip: &Path, dest: &Path) -> anyhow::Result<usize> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip)?)?;
    let mut count = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let Some(name) = f.enclosed_name() else { continue };
        if f.is_dir() {
            continue;
        }
        let out = dest.join(&name);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let _ = std::fs::remove_file(&out);
        let mut to = std::fs::File::create(&out)?;
        std::io::copy(&mut f, &mut to)?;
        #[cfg(unix)]
        if name.extension().is_some_and(|x| x == "x86_64") {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755))?;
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

/// Downloads one of Kiln's template packs from the newest kiln-releases release that has it, checks it against GitHub's SHA256, unpacks it into Kiln's data folder and links it where the engine looks.
pub(super) fn install_pack(pack: Pack, log: &(dyn Fn(String) + Sync), progress: &(dyn Fn(f32) + Sync)) -> anyhow::Result<String> {
    let v = tool_version().context("Kiln's own engine program was not found (reinstall Kiln)")?;
    let want = templates_dir(&v).context("No templates folder")?;
    if adopt_close_templates(&v) && has_pack(&v, pack) {
        return Ok(format!("The {} templates for {v} are already installed", pack.what()));
    }
    let (release, url, size, digest) =
        super::engine_dl::release_asset(pack.asset())?.with_context(|| format!("No Kiln release has the {} templates yet", pack.what()))?;
    let digest = digest.context("GitHub gives no checksum for the templates, so they were not downloaded")?;
    let base = crate::shell::data_dir(false).context("No data folder")?.join("engine").join("templates");
    log(format!("Downloading the {} templates from Kiln {release} ({} MB)…", pack.what(), size / 1_000_000));
    let mut r = ureq::get(&url).call().map_err(|e| anyhow::anyhow!("Download failed: {e}"))?;
    let tmp = std::env::temp_dir().join(format!("kiln-templates-{}.zip", std::process::id()));
    let done = (|| {
        {
            let mut f = std::fs::File::create(&tmp)?;
            let total = if size > 0 {
                size
            } else {
                r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0)
            };
            let mut rd = r.body_mut().with_config().limit(3_000_000_000).reader();
            copy_reporting(&mut rd, &mut f, total, progress).map_err(|e| anyhow::anyhow!("The download stopped: {e}"))?;
        }
        if file_sha256(&tmp)? != digest {
            return Err(anyhow::anyhow!("The download is damaged (checksum differs). Try again"));
        }
        log("Unpacking…".into());
        unpack_kiln_templates(&tmp, &base)
    })();
    let _ = std::fs::remove_file(&tmp);
    done?;
    let got = base.join(&v);
    if !got.join("version.txt").is_file() {
        return Err(anyhow::anyhow!("Kiln {release}'s templates are not for this engine ({v}): download the newest engine first"));
    }
    // A link to another version's folder (adopt_in) is dropped, so the files go into this version's own folder.
    if std::fs::symlink_metadata(&want).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::remove_file(&want).or_else(|_| std::fs::remove_dir(&want))?;
    }
    link_tree(&got, &want)?;
    if !has_pack(&v, pack) {
        return Err(anyhow::anyhow!(
            "The newest {} templates ({release}) do not fit this Kiln. Update Kiln, or wait for the next release",
            pack.what()
        ));
    }
    Ok(format!("Installed the {} templates for {v}", pack.what()))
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
            continue;
        }
        // Replaced, not written over: copying onto an old hard link of the same file would empty it.
        let _ = std::fs::remove_file(&b);
        if std::fs::hard_link(&a, &b).is_err() {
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

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/export/dump.rs"]
mod dump;
#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/export/tests.rs"]
mod tests;
