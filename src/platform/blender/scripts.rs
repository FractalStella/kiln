use anyhow::Context as _;
use std::io::{Read, Seek};
use std::path::Path;

pub const ASSET: &str = "kiln-blender-scripts.zip";
const MOST: u64 = 8 << 20;

pub fn url_for(version: &str) -> String {
    if version.contains('-') {
        return format!("{}/{version}/{ASSET}", crate::update::BETA_BASE);
    }
    format!("https://github.com/{}/releases/download/v{version}/{ASSET}", crate::update::REPO)
}

pub fn unpack(zip: impl Read + Seek, into: &Path) -> anyhow::Result<usize> {
    let mut archive = zip::ZipArchive::new(zip).map_err(|e| anyhow::anyhow!("the Blender scripts archive is damaged ({e})"))?;
    let mut files = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let Some(name) = entry.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_os_string())) else { continue };
        if entry.is_dir() {
            continue;
        }
        let mut data = Vec::new();
        entry.take(MOST).read_to_end(&mut data)?;
        files.push((name, data));
    }
    if !files.iter().any(|(n, _)| Path::new(n).extension().is_some_and(|e| e == "py")) {
        return Err(anyhow::anyhow!("the Blender scripts archive holds no scripts"));
    }
    std::fs::create_dir_all(into).map_err(|e| anyhow::anyhow!("cannot make {} ({e})", into.display()))?;
    for (name, data) in &files {
        std::fs::write(into.join(name), data).map_err(|e| anyhow::anyhow!("cannot write the Blender scripts ({e})"))?;
    }
    Ok(files.len())
}

pub fn fetch(url: &str) -> anyhow::Result<()> {
    let mut resp = ureq::get(url).header("User-Agent", "kiln-updater").call().map_err(|e| anyhow::anyhow!("Blender scripts: {e}"))?;
    let data = resp.body_mut().with_config().limit(MOST).read_to_vec().map_err(|e| anyhow::anyhow!("Blender scripts: {e}"))?;
    let folder = crate::shell::data_dir(true).context("there is no Kiln data folder")?.join("blender");
    unpack(std::io::Cursor::new(data), &folder).map(|_| ())
}
