use super::repo::folder::Preset;
use crate::platform::{accounts, quiet_command};
use anyhow::Context as _;
use std::path::{Path, PathBuf};

type Log<'a> = &'a (dyn Fn(String) + Sync);

pub fn slug(name: &str) -> String {
    crate::util::text::only(&name.to_lowercase(), "-", char::is_alphanumeric)
}
pub fn channel(p: &Preset) -> String {
    match p.platform.as_str() {
        "Windows Desktop" => "windows".into(),
        "Linux" | "Linux/X11" => "linux".into(),
        "macOS" => "osx".into(),
        "Web" => "html5".into(),
        "Android" => "android".into(),
        _ => slug(&p.name),
    }
}
pub fn ext(platform: &str) -> &'static str {
    match platform {
        "Windows Desktop" => ".exe",
        "Linux" | "Linux/X11" => ".x86_64",
        "macOS" => ".zip",
        "Android" => ".apk",
        _ => "",
    }
}

pub fn project_name(path: &Path) -> String {
    let t = crate::project::godot::settings_text(path);
    let n = t.lines().find_map(|l| l.strip_prefix("config/name=\"").and_then(|v| v.strip_suffix('"'))).unwrap_or("");
    let c: String = n.chars().map(|c| if c.is_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
    if c.trim_matches('_').is_empty() { path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { c }
}

pub fn build_dir(path: &Path, p: &Preset) -> PathBuf {
    accounts::dir()
        .unwrap_or_else(|| std::env::temp_dir().join("kiln-projects"))
        .join("builds")
        .join(path.file_name().unwrap_or_default())
        .join(slug(&p.name))
}

// Forge builds go to <project>/builds/<preset>; Kiln only empties folders carrying this mark. It stays out of what is
// sent to players.
const BUILD_MARK: &str = ".kiln-build";

pub fn project_build_dir(project: &Path, p: &Preset) -> PathBuf {
    let mut out = project.join("builds").join(slug(&p.name));
    let theirs = |d: &Path| d.exists() && !d.join(BUILD_MARK).is_file() && std::fs::read_dir(d).map_or(true, |mut r| r.next().is_some());
    let base = out.clone();
    let mut n = 2;
    while theirs(&out) {
        out = base.with_file_name(format!("{}-kiln{}", slug(&p.name), if n == 2 { String::new() } else { format!("-{n}") }));
        n += 1;
    }
    out
}

pub fn clean_build_dir(out: &Path, inside_project: Option<&Path>) -> anyhow::Result<()> {
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out).map_err(|e| anyhow::anyhow!("Could not make {}: {e}", out.display()))?;
    if let Some(project) = inside_project {
        std::fs::write(
            out.join(BUILD_MARK),
            "This file is written by Kiln. It marks this folder as a Kiln build folder, so Kiln may empty it before each new build.\nFolders without this file are never emptied. It is safe to delete this file, but then Kiln will refuse to build into this folder.\nDo not put your own files in here.\n",
        )?;
        let builds = project.join("builds");
        for (name, text) in [(".gdignore", ""), (".gitignore", "*\n")] {
            let file = builds.join(name);
            if !file.exists() {
                let _ = std::fs::write(file, text);
            }
        }
    }
    Ok(())
}

// Never return a relative path: the engine resolves a relative export path against the game folder.
pub fn new_build_dir(path: &Path, p: &Preset) -> anyhow::Result<PathBuf> {
    let project = crate::workspace::current_folder().filter(|f| path.starts_with(f));
    let out = project.as_deref().map_or_else(|| build_dir(path, p), |f| project_build_dir(f, p));
    clean_build_dir(&out, project.as_deref())?;
    Ok(out)
}

/// Whether the scripts of this game can go to this platform, with what they need made ready.
pub fn check_export(project: &Path, platform: &str, debug: bool) -> anyhow::Result<()> {
    crate::csharp::check_export(project, platform, debug)?;
    crate::lang::dot_ember::check_export(project)
}

pub fn godot_build(path: &Path, p: &Preset, log: Log) -> anyhow::Result<PathBuf> {
    check_export(path, &p.platform, false)?;
    let out = new_build_dir(path, p)?;
    let target = if p.platform == "Web" { out.join("index.html") } else { out.join(format!("{}{}", project_name(path), ext(&p.platform))) };
    log(format!("Building {} -> {}", p.name, target.display()));
    quiet_command::run(
        crate::quiet_command::quiet_command(super::repo::folder::godot_tool_for(path)?)
            .args(["--headless", "--path"])
            .arg(path)
            .args(["--export-release", &p.name])
            .arg(&target),
        log,
    )?;
    if !target.exists() {
        return Err(anyhow::anyhow!("Godot finished but made no file. Check the export templates are installed"));
    }
    Ok(out)
}

/// The folder of the last build made with this preset, while it is still there.
pub fn last_build(pc: &accounts::ProjCfg, p: &Preset) -> Option<PathBuf> {
    pc.last_build.get(&slug(&p.name)).map(PathBuf::from).filter(|folder| folder.is_dir())
}

// Pinned butler, checked before use (docs/dependencies.md). itch publishes no checksum of the zip, so these hashes
// were taken from the downloads themselves.
const BUTLER_VERSION: &str = "15.32.0";
const BUTLER_SHA256_WINDOWS: &str = "5902c488b86bb3518ca00bf4e706d7687f229e3f0f28653cd943348ea9ec8878";
const BUTLER_SHA256_LINUX: &str = "2335971394ef6596f95ded0833e85ee28755e13761716ef4c91d6b11f69162f5";

fn butler() -> anyhow::Result<PathBuf> {
    // One folder per version, so an older unchecked butler from before the pin is never used.
    let d = accounts::dir().context("No data folder")?.join("butler").join(BUTLER_VERSION);
    let exe = d.join(if cfg!(windows) { "butler.exe" } else { "butler" });
    if exe.exists() {
        return Ok(exe);
    }
    let (os, want) = if cfg!(windows) { ("windows-amd64", BUTLER_SHA256_WINDOWS) } else { ("linux-amd64", BUTLER_SHA256_LINUX) };
    let mut r = ureq::get(format!("https://broth.itch.zone/butler/{os}/{BUTLER_VERSION}/archive/default"))
        .call()
        .map_err(|e| anyhow::anyhow!("Could not download butler: {e}"))?;
    let bytes = r.body_mut().with_config().limit(200_000_000).read_to_vec()?;
    if crate::util::text::sha256_hex(&bytes) != want {
        return Err(anyhow::anyhow!("The butler download does not match its checksum, so it was not used"));
    }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    std::fs::create_dir_all(&d)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let Some(name) = f.enclosed_name().and_then(|n| n.file_name().map(|x| x.to_owned())) else { continue };
        if f.is_dir() {
            continue;
        }
        let mut o = std::fs::File::create(d.join(&name))?;
        std::io::copy(&mut f, &mut o)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(d.join(&name), std::fs::Permissions::from_mode(0o755));
        }
    }
    if exe.exists() { Ok(exe) } else { Err(anyhow::anyhow!("butler download had no butler program")) }
}

pub fn itch_push(dir: &Path, target: &str, channel: &str, key: &str, version: &str, log: Log) -> anyhow::Result<()> {
    if target.trim().is_empty() || !target.contains('/') {
        return Err(anyhow::anyhow!("Set the itch target first, like user/game"));
    }
    if key.trim().is_empty() {
        return Err(anyhow::anyhow!("Add your itch.io API key first (Release > Put it online > Set itch.io API key)"));
    }
    log("Getting butler…".into());
    let b = butler()?;
    quiet_command::run(
        crate::quiet_command::quiet_command(b)
            .env("BUTLER_API_KEY", key.trim())
            .arg("push")
            .arg(dir)
            .arg(format!("{target}:{channel}"))
            .args(["--userversion", version, "--ignore", BUILD_MARK]),
        log,
    )
}

pub fn package_zip(dir: &Path, out: &Path, log: Log) -> anyhow::Result<PathBuf> {
    let f = std::fs::File::create(out)?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    fn walk(
        d: &Path,
        base: &Path,
        z: &mut zip::ZipWriter<std::fs::File>,
        o: zip::write::SimpleFileOptions,
        log: Log,
    ) -> anyhow::Result<()> {
        for e in std::fs::read_dir(d)?.flatten() {
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if rel == BUILD_MARK {
                continue;
            }
            if p.is_dir() {
                walk(&p, base, z, o, log)?;
            } else {
                let mut file = std::fs::File::open(&p)?;
                let about = file.metadata()?;
                let o = o.large_file(about.len() > u64::from(u32::MAX));
                // Without its permissions a Linux game does not start after unpacking.
                #[cfg(unix)]
                let o = o.unix_permissions(std::os::unix::fs::PermissionsExt::mode(&about.permissions()));
                z.start_file(rel.clone(), o)?;
                std::io::copy(&mut file, z)?;
                log(format!("+ {rel}"));
            }
        }
        Ok(())
    }
    walk(dir, dir, &mut z, opt, log)?;
    z.finish()?;
    Ok(out.to_path_buf())
}

/// The depot id filled in for a preset, or nothing.
pub fn steam_depot<'a>(pc: &'a accounts::ProjCfg, p: &Preset) -> &'a str {
    pc.steam_depots.get(&slug(&p.name)).map_or("", String::as_str)
}

/// Steam's numbers for the game and the depot its files go to. They become file names too.
pub fn steam_ids<'a>(app: &'a str, depot: &'a str) -> anyhow::Result<(&'a str, &'a str)> {
    let (app, depot) = (app.trim(), depot.trim());
    if [app, depot].iter().any(|id| id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit())) {
        return Err(anyhow::anyhow!("Fill in the Steam app id and depot id first. Both are numbers"));
    }
    Ok((app, depot))
}

/// What one upload to Steam sends: the last build of every preset that has a depot id, with that id. The error says what
/// is still missing.
pub fn steam_builds(pc: &accounts::ProjCfg, presets: &[Preset]) -> anyhow::Result<Vec<(PathBuf, String)>> {
    let mut builds: Vec<(PathBuf, String)> = vec![];
    for p in presets {
        let depot = steam_depot(pc, p).trim();
        if depot.is_empty() {
            continue;
        }
        steam_ids(&pc.steam_app, depot)?;
        if builds.iter().any(|b| b.1 == depot) {
            anyhow::bail!("Two presets have the depot id {depot}. Each needs its own");
        }
        let Some(folder) = last_build(pc, p) else { anyhow::bail!("Build {} first. Everything with a depot id goes together", p.name) };
        builds.push((folder, depot.to_string()));
    }
    if builds.is_empty() {
        steam_ids(&pc.steam_app, "")?;
    }
    Ok(builds)
}

/// The script that Steam's uploader runs for an upload to these depots, beside the build in `dir`.
pub fn steam_script<'a>(dir: &Path, app: &str, depots: impl IntoIterator<Item = &'a str>) -> PathBuf {
    let depots: Vec<&str> = depots.into_iter().collect();
    dir.parent().unwrap_or(dir).join("steam").join(format!("app_build_{app}_{}.vdf", depots.join("_")))
}

/// Writes the files that Steam's uploader reads to send these builds (folder and depot id) as one, and gives the one to
/// run. What goes in them: https://partner.steamgames.com/doc/sdk/uploading. They have the depots in their names, because
/// the builds of one game share the folder.
pub fn steam_files(app: &str, builds: &[(PathBuf, String)], desc: &str) -> anyhow::Result<PathBuf> {
    let (first, _) = builds.first().context("There is no build to send")?;
    let builds = builds.iter().map(|(dir, depot)| Ok((dir, steam_ids(app, depot)?.1))).collect::<anyhow::Result<Vec<_>>>()?;
    let app = app.trim();
    let script = steam_script(first, app, builds.iter().map(|b| b.1));
    let s = script.parent().context("No folder for the build files")?;
    std::fs::create_dir_all(s)?;
    let q = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let mut depots = String::new();
    for (dir, depot) in &builds {
        std::fs::write(
            s.join(format!("depot_build_{depot}.vdf")),
            format!(
                "\"DepotBuild\"\n{{\n\t\"DepotID\" \"{depot}\"\n\t\"ContentRoot\" \"{}\"\n\t\"FileMapping\"\n\t{{\n\t\t\"LocalPath\" \"*\"\n\t\t\"DepotPath\" \".\"\n\t\t\"recursive\" \"1\"\n\t}}\n\t\"FileExclusion\" \"{BUILD_MARK}\"\n}}\n",
                q(dir)
            ),
        )?;
        depots += &format!("\t\t\"{depot}\" \"depot_build_{depot}.vdf\"\n");
    }
    let desc = desc.replace('"', "'");
    std::fs::write(
        &script,
        format!(
            "\"AppBuild\"\n{{\n\t\"AppID\" \"{app}\"\n\t\"Desc\" \"{desc}\"\n\t\"BuildOutput\" \"{}\"\n\t\"Depots\"\n\t{{\n{depots}\t}}\n}}\n",
            q(&s.join("output"))
        ),
    )?;
    Ok(script)
}
pub fn steam_push(vdf: &Path, user: &str, log: Log) -> anyhow::Result<()> {
    if user.trim().is_empty() {
        return Err(anyhow::anyhow!("Enter your Steam build account name"));
    }
    quiet_command::run(
        crate::quiet_command::quiet_command(crate::platform::steamcmd::steamcmd_here())
            .args(["+login", user.trim(), "+run_app_build"])
            .arg(vdf)
            .arg("+quit"),
        log,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/project/release/build_place_tests.rs"]
mod build_place_tests;
#[cfg(test)]
#[path = "../../tests/unit/project/release/tests.rs"]
mod tests;
