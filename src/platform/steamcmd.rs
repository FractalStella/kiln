//! Valve's steamcmd, which uploads builds to Steam: the installed one, or one that Kiln downloads.
use anyhow::Context as _;
use std::path::{Path, PathBuf};

pub fn steamcmd_dir() -> Option<PathBuf> {
    super::accounts::dir().map(|d| d.join("steamcmd"))
}
pub fn steamcmd_url() -> &'static str {
    if cfg!(windows) {
        "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip"
    } else if cfg!(target_os = "macos") {
        "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_osx.tar.gz"
    } else {
        "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_linux.tar.gz"
    }
}
fn steamcmd_in(folder: &Path) -> PathBuf {
    folder.join(if cfg!(windows) { "steamcmd.exe" } else { "steamcmd.sh" })
}
/// The steamcmd that Kiln downloaded, or else the one that is installed.
pub fn steamcmd_here() -> PathBuf {
    steamcmd_dir().map(|d| steamcmd_in(&d)).filter(|exe| exe.exists()).unwrap_or_else(|| "steamcmd".into())
}
pub fn steamcmd(log: &(dyn Fn(String) + Sync)) -> anyhow::Result<PathBuf> {
    let d = steamcmd_dir().context("No data folder")?;
    let exe = steamcmd_in(&d);
    if exe.exists() {
        return Ok(exe);
    }
    log("Downloading steamcmd from Valve…".into());
    std::fs::create_dir_all(&d)?;
    let mut r = ureq::get(steamcmd_url()).call().map_err(|e| anyhow::anyhow!("Could not download steamcmd: {e}"))?;
    let bytes = r.body_mut().with_config().limit(60 << 20).read_to_vec()?;
    if cfg!(windows) {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        z.extract(&d)?;
    } else {
        let gz = flate2::read::GzDecoder::new(std::io::Cursor::new(bytes));
        tar::Archive::new(gz).unpack(&d)?;
    }
    if exe.exists() { Ok(exe) } else { Err(anyhow::anyhow!("steamcmd archive had no steamcmd program")) }
}
