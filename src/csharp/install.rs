use super::Setup;
use sha2::{Digest, Sha256, Sha512};
use std::{io::Read, path::{Component, Path, PathBuf}, sync::{atomic::{AtomicU32, Ordering}, Mutex}};

pub const PACK_NAME: &str = if cfg!(windows) { "kiln-csharp-windows-x86_64.tar.gz" } else { "kiln-csharp-linux-x86_64.tar.gz" };
const SDK_URL: &str = if cfg!(windows) { "https://builds.dotnet.microsoft.com/dotnet/Sdk/10.0.404/dotnet-sdk-10.0.404-win-x64.zip" } else { "https://builds.dotnet.microsoft.com/dotnet/Sdk/10.0.404/dotnet-sdk-10.0.404-linux-x64.tar.gz" };
const SDK_SHA512: &str = if cfg!(windows) { "330ddd2665b43cd2e428216a0d8ea1ac7bb19b5434fdc530e62010dc3b52823a620bf95489d628e1ed6f5122401793ee4887cca4a019122361a1231497f632ee" } else { "577d0eb17fec33d029104c5c63a1ab0accc3e28776274abef2218dbac5af18d2109b5406d26b31d76f5c245215e3ba0926a94c20246c672c41847c9e1eb1dc50" };
const ROSLYN_URL: &str = if cfg!(windows) { "https://api.nuget.org/v3-flatcontainer/roslyn-language-server.win-x64/5.11.0/roslyn-language-server.win-x64.5.11.0.nupkg" } else { "https://api.nuget.org/v3-flatcontainer/roslyn-language-server.linux-x64/5.11.0/roslyn-language-server.linux-x64.5.11.0.nupkg" };
const ROSLYN_SHA256: &str = if cfg!(windows) { "c06d68dda27dfb5ec314b49e59c3daf5140ee6b7f168199a86e99238e5d899d4" } else { "9680fd63baf9512bf8ff937260fda3e8c402903310baa11bb5f24d6afdf6eac6" };
pub const SDK_MB: u32 = if cfg!(windows) { 304 } else { 243 };
pub const ROSLYN_MB: u32 = 69;
const RELEASES: &str = "https://api.github.com/repos/FractalStella/kiln-releases/releases?per_page=12";

pub fn supported() -> bool { cfg!(all(any(target_os = "linux", target_os = "windows"), target_arch = "x86_64")) }

#[derive(Clone, PartialEq, Debug)]
pub enum Job { Idle, Working(String), Done, Failed(String) }

static JOB: Mutex<Job> = Mutex::new(Job::Idle);
static PERCENT: AtomicU32 = AtomicU32::new(0);
pub fn job() -> Job { JOB.lock().map(|j| j.clone()).unwrap_or(Job::Idle) }
fn set(j: Job) { if let Ok(mut g) = JOB.lock() { *g = j; } }
pub fn fraction() -> f32 { PERCENT.load(Ordering::Relaxed) as f32 / 1000.0 }

fn fetch(url: &str, to: &Path) -> Result<(), String> {
    let mut response = ureq::get(url).header("User-Agent", "kiln-csharp").call().map_err(|e| format!("Could not download {url}: {e}"))?;
    let total: u64 = response.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = response.body_mut().with_config().limit(2_000_000_000).reader();
    let part = to.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let (mut got, mut buffer) = (0u64, vec![0u8; 1 << 16]);
    loop { let n = reader.read(&mut buffer).map_err(|e| format!("The download stopped: {e}"))?; if n == 0 { break; } std::io::Write::write_all(&mut file, &buffer[..n]).map_err(|e| e.to_string())?; got += n as u64; if total > 0 { PERCENT.store((got * 1000 / total) as u32, Ordering::Relaxed); } }
    drop(file); std::fs::rename(&part, to).map_err(|e| e.to_string())
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
fn file_digest<D: Digest>(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?; let mut digest = D::new(); let mut buffer = vec![0u8; 1 << 16];
    loop { let n = file.read(&mut buffer).map_err(|e| e.to_string())?; if n == 0 { break; } digest.update(&buffer[..n]); }
    Ok(hex(&digest.finalize()))
}

fn safe(path: &Path) -> bool { path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) }

pub fn unpack_tar_gz(archive: &Path, into: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(std::io::BufReader::new(file)));
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    for entry in tar.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if !safe(&path) { return Err(format!("The package has an unsafe file name: {}", path.display())); }
        if !entry.unpack_in(into).map_err(|e| format!("Could not unpack {}: {e}", path.display()))? { return Err(format!("The package tried to write outside its folder: {}", path.display())); }
    }
    Ok(())
}

pub fn unpack_zip(archive: &Path, into: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = PathBuf::from(item.name().map_err(|e| e.to_string())?.into_owned());
        if !safe(&name) { return Err(format!("The package has an unsafe file name: {}", name.display())); }
        let out = into.join(&name);
        if item.is_dir() { std::fs::create_dir_all(&out).map_err(|e| e.to_string())?; continue; }
        if let Some(parent) = out.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
        let mut target = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut item, &mut target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn staged(final_dir: &Path, fill: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let stage = final_dir.with_extension("new"); let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    if let Err(e) = fill(&stage) { let _ = std::fs::remove_dir_all(&stage); return Err(e); }
    let _ = std::fs::remove_dir_all(final_dir);
    std::fs::rename(&stage, final_dir).map_err(|e| e.to_string())
}

pub fn install_pack(setup: &Setup, archive: &Path) -> Result<(), String> {
    let stage = setup.root.join("pack.new"); let _ = std::fs::remove_dir_all(&stage);
    let result = (|| {
        unpack_tar_gz(archive, &stage)?;
        if !stage.join("engine").join(super::ENGINE_BINARY).is_file() || !stage.join("engine").join("GodotSharp").is_dir() || !stage.join("nupkgs").is_dir() { return Err("This file is not a Kiln C# package".to_string()); }
        for part in ["engine", "nupkgs", "templates"] {
            let from = stage.join(part); if !from.is_dir() { continue; }
            let to = setup.root.join(part); let _ = std::fs::remove_dir_all(&to); std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_dir_all(setup.packages());
        install_template(setup, super::export_template_dir().filter(|_| !cfg!(test)))?;
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&stage);
    result
}

pub fn install_template(setup: &Setup, into: Option<PathBuf>) -> Result<(), String> {
    let Some(dir) = into else { return Ok(()) };
    let Ok(shipped) = std::fs::read_dir(setup.root.join("templates")) else { return Ok(()) };
    for entry in shipped.flatten().filter(|e| e.path().is_file()) {
        let to = dir.join(entry.file_name()); if to.exists() { continue; }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::copy(entry.path(), &to).map_err(|e| format!("Could not install the export template: {e}"))?;
    }
    let version = dir.join("version.txt"); if dir.is_dir() && !version.exists() { std::fs::write(version, "4.7.stable.mono\n").map_err(|e| e.to_string())?; }
    Ok(())
}

fn find_pack() -> Result<(String, Option<String>), String> {
    let list: serde_json::Value = ureq::get(RELEASES).header("User-Agent", "kiln-csharp").header("Accept", "application/vnd.github+json").call().map_err(|e| format!("Could not reach the download page: {e}"))?.body_mut().read_json().map_err(|e| e.to_string())?;
    for release in list.as_array().into_iter().flatten().filter(|r| r["draft"].as_bool() != Some(true)) {
        if let Some(asset) = release["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == PACK_NAME)) && let Some(url) = asset["browser_download_url"].as_str() {
            return Ok((url.to_string(), asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_lowercase)));
        }
    }
    Err("The C# engine is not on the download page yet. If someone gave you the file, use 'Install from a file'.".into())
}

pub fn run(setup: &Setup, local_pack: Option<&Path>) -> Result<(), String> {
    if !supported() { return Err("C# support is made for 64-bit Windows and Linux".into()); }
    let work = setup.root.join("download"); std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let step = |text: &str| { PERCENT.store(0, Ordering::Relaxed); set(Job::Working(text.to_string())); };
    if !setup.engine_binary().is_file() || !setup.parts()[3].1 {
        match local_pack {
            Some(file) => { step("Unpacking the C# engine"); install_pack(setup, file)?; }
            None => {
                step("Looking for the C# engine"); let (url, digest) = find_pack()?;
                let file = work.join(PACK_NAME); step("Downloading the C# engine"); fetch(&url, &file)?;
                if let Some(want) = digest && file_digest::<Sha256>(&file)? != want { return Err("The C# engine download is damaged (its checksum does not match)".into()); }
                step("Unpacking the C# engine"); install_pack(setup, &file)?;
            }
        }
    }
    if !setup.dotnet_binary().is_file() {
        let file = work.join("dotnet-sdk.tar.gz"); step("Downloading the .NET SDK from Microsoft"); fetch(SDK_URL, &file)?;
        if file_digest::<Sha512>(&file)? != SDK_SHA512 { return Err("The .NET SDK download is damaged (its checksum does not match)".into()); }
        step("Unpacking the .NET SDK"); staged(&setup.dotnet, |to| if cfg!(windows) { unpack_zip(&file, to) } else { unpack_tar_gz(&file, to) })?;
    }
    if !setup.language_server().is_file() {
        let file = work.join("roslyn.nupkg"); step("Downloading the C# checker from nuget.org"); fetch(ROSLYN_URL, &file)?;
        if file_digest::<Sha256>(&file)? != ROSLYN_SHA256 { return Err("The C# checker download is damaged (its checksum does not match)".into()); }
        step("Unpacking the C# checker"); staged(&setup.root.join("roslyn"), |to| unpack_zip(&file, to))?;
    }
    let _ = std::fs::remove_dir_all(&work);
    if !setup.ready() { return Err("Some C# parts are still missing after installing".into()); }
    setup.write_launcher().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn start(setup: Setup, local_pack: Option<PathBuf>, wake: impl Fn() + Send + 'static) {
    if matches!(job(), Job::Working(_)) { return; }
    set(Job::Working("Starting".into()));
    std::thread::spawn(move || { let result = run(&setup, local_pack.as_deref()); let _ = std::fs::remove_dir_all(setup.root.join("download")); set(match result { Ok(()) => Job::Done, Err(e) => Job::Failed(e) }); wake(); });
}

pub fn remove(setup: &Setup) -> Result<(), String> {
    for dir in [&setup.root, &setup.dotnet] { if dir.is_dir() { std::fs::remove_dir_all(dir).map_err(|e| format!("Could not remove {}: {e}", dir.display()))?; } }
    set(Job::Idle); Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pack(path: &Path, files: &[&str]) {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(path).unwrap(), flate2::Compression::fast()));
        for name in files { let mut header = tar::Header::new_gnu(); header.set_size(1); header.set_mode(0o755); header.set_cksum(); builder.append_data(&mut header, name, &b"x"[..]).unwrap(); }
        builder.into_inner().unwrap().finish().unwrap();
    }
    #[test] #[ignore] fn the_real_package_installs() {
        let archive = PathBuf::from(std::env::var("KILN_CSHARP_PACK").expect("KILN_CSHARP_PACK")); let d = std::env::temp_dir().join(format!("kiln-csreal-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        let setup = Setup::at(&d); install_pack(&setup, &archive).unwrap(); let have = setup.parts(); assert!(have[2].1 && have[3].1, "{have:?}");
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert!(std::fs::metadata(setup.engine_binary()).unwrap().permissions().mode() & 0o111 != 0, "the engine is not runnable"); }
        for file in ["linux_release.x86_64", "windows_release_x86_64.exe"] { assert!(setup.root.join("templates").join(file).is_file(), "{file}"); }
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn a_pack_installs_removes_and_wrong_files_change_nothing() {
        let d = std::env::temp_dir().join(format!("kiln-cspack-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        let setup = Setup::at(&d);
        pack(&d.join("wrong.tar.gz"), &["readme.txt"]); assert!(install_pack(&setup, &d.join("wrong.tar.gz")).is_err()); assert!(!setup.engine_dir().exists() && !setup.root.join("pack.new").exists());
        let program = format!("engine/{}", crate::csharp::ENGINE_BINARY); pack(&d.join("good.tar.gz"), &[program.as_str(), "engine/GodotSharp/Api/a.dll", "nupkgs/Godot.NET.Sdk.4.7.0.nupkg"]);
        install_pack(&setup, &d.join("good.tar.gz")).unwrap();
        let have = setup.parts(); assert!(have[2].1 && have[3].1 && !have[0].1 && !setup.ready());
        remove(&setup).unwrap(); assert!(!setup.root.exists() && d.join("good.tar.gz").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
