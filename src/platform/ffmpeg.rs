use anyhow::Context as _;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

pub fn local_dir() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|d| d.join("ffmpeg"))
}
fn exe_name(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}
pub fn exe(name: &str) -> PathBuf {
    if let Some(p) = local_dir().map(|d| d.join(exe_name(name))).filter(|p| p.is_file()) {
        return p;
    }
    PathBuf::from(name)
}
pub fn command(name: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = crate::quiet_command::quiet_command(exe(name));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}
pub const CAN_DOWNLOAD: bool = cfg!(windows);
pub fn install_hint() -> &'static str {
    if cfg!(windows) {
        "Download it here with one click (saved in Kiln's own folder), or install it yourself: winget install ffmpeg"
    } else {
        "Install it with your package manager, e.g. sudo pacman -S ffmpeg (Arch / CachyOS), sudo apt install ffmpeg (Ubuntu / Debian) or sudo dnf install ffmpeg (Fedora), then press Check again"
    }
}

static STATE: AtomicU8 = AtomicU8::new(0);
static PROGRESS: AtomicU32 = AtomicU32::new(0);
static ERROR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn download_state() -> (u8, f32, String) {
    (STATE.load(Ordering::Relaxed), PROGRESS.load(Ordering::Relaxed) as f32 / 1000.0, ERROR.lock().map(|e| e.clone()).unwrap_or_default())
}

// Pinned build, checked before use (docs/dependencies.md). BtbN deletes daily builds after a few weeks but keeps
// each month's last one, so pin a month-end build. GPL build: Cut renders MP4 with libx264, which LGPL builds lack;
// ffmpeg runs as a separate program, never linked into Kiln.
const WIN_ZIP: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n9.1-7-gb19b76de55-win64-gpl-9.1.zip";
const WIN_ZIP_SHA256: &str = "9eed0a1d7afe36f2ecb44c03104a545c62ef87cc017f7d862ea18bffe0204a14";
pub fn download(ctx: &egui::Context) {
    if STATE.load(Ordering::Relaxed) == 1 || STATE.load(Ordering::Relaxed) == 2 {
        return;
    }
    STATE.store(1, Ordering::Relaxed);
    PROGRESS.store(0, Ordering::Relaxed);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> anyhow::Result<()> {
            let dir = local_dir().context("no data folder")?;
            std::fs::create_dir_all(&dir)?;
            let mut resp = ureq::get(WIN_ZIP).header("User-Agent", "kiln").call().map_err(|e| anyhow::anyhow!("download failed: {e}"))?;
            let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let tmp = dir.join("download.zip");
            let mut f = std::fs::File::create(&tmp)?;
            let mut body = resp.body_mut().with_config().limit(1 << 31).reader();
            let mut buf = vec![0u8; 1 << 16];
            let mut got = 0u64;
            let mut digest = <sha2::Sha256 as sha2::Digest>::new();
            loop {
                let n = std::io::Read::read(&mut body, &mut buf)?;
                if n == 0 {
                    break;
                }
                std::io::Write::write_all(&mut f, &buf[..n])?;
                sha2::Digest::update(&mut digest, &buf[..n]);
                got += n as u64;
                if total > 0 {
                    PROGRESS.store((got * 1000 / total).min(1000) as u32, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            }
            drop(f);
            if crate::util::text::hex_bytes(&sha2::Digest::finalize(digest)) != WIN_ZIP_SHA256 {
                let _ = std::fs::remove_file(&tmp);
                return Err(anyhow::anyhow!("the ffmpeg download does not match its checksum, so it was not used"));
            }
            STATE.store(2, Ordering::Relaxed);
            ctx.request_repaint();
            let mut z = zip::ZipArchive::new(std::fs::File::open(&tmp)?).map_err(|e| anyhow::anyhow!("bad zip: {e}"))?;
            let mut found = 0;
            for i in 0..z.len() {
                let mut e = z.by_index(i)?;
                let name = e.name()?.replace('\\', "/");
                let Some(file) = ["ffmpeg.exe", "ffprobe.exe"].into_iter().find(|f| name.ends_with(&format!("bin/{f}"))) else { continue };
                let mut out = std::fs::File::create(dir.join(file))?;
                std::io::copy(&mut e, &mut out)?;
                found += 1;
            }
            let _ = std::fs::remove_file(&tmp);
            if found < 2 {
                return Err(anyhow::anyhow!("ffmpeg.exe was not in the download"));
            }
            Ok(())
        })();
        match r {
            Ok(()) => {
                crate::texgen::animenc::refresh_ffmpeg();
                STATE.store(3, Ordering::Relaxed);
            }
            Err(e) => {
                if let Ok(mut x) = ERROR.lock() {
                    *x = format!("{e:#}");
                }
                STATE.store(4, Ordering::Relaxed);
            }
        }
        ctx.request_repaint();
    });
}
