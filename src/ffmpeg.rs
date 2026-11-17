//! Finding and running ffmpeg / ffprobe. A copy downloaded into Kiln's data folder (Windows: one click in the export window) wins over the
//! system one; on Windows the commands run without flashing a console window.
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};

/// Kiln's own ffmpeg folder (holds ffmpeg / ffprobe after a download).
pub fn local_dir() -> Option<PathBuf> { crate::shell::data_dir(false).map(|d| d.join("ffmpeg")) }
fn exe_name(name: &str) -> String { if cfg!(windows) { format!("{name}.exe") } else { name.to_string() } }
/// The program to run: Kiln's downloaded copy when there is one, else whatever `name` finds on the PATH.
pub fn exe(name: &str) -> PathBuf {
    if let Some(p) = local_dir().map(|d| d.join(exe_name(name))).filter(|p| p.is_file()) { return p; }
    PathBuf::from(name)
}
/// A command for `ffmpeg` / `ffprobe` (no console window on Windows).
pub fn command(name: &str) -> Command {
    #[allow(unused_mut)] let mut c = Command::new(exe(name));
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }   // CREATE_NO_WINDOW
    c
}
/// Kiln can fetch ffmpeg itself on Windows; on Linux the package manager's ffmpeg is the better choice.
pub const CAN_DOWNLOAD: bool = cfg!(windows);
/// How to install ffmpeg on this system, in one line.
pub fn install_hint() -> &'static str {
    if cfg!(windows) { "Download it here with one click (saved in Kiln's own folder), or install it yourself: winget install ffmpeg" }
    else { "Install it with your package manager, e.g. sudo pacman -S ffmpeg (Arch / CachyOS), sudo apt install ffmpeg (Ubuntu / Debian) or sudo dnf install ffmpeg (Fedora), then press Check again" }
}

/// Download state: 0 idle, 1 downloading, 2 extracting, 3 done, 4 failed. Progress in 1/1000.
static STATE: AtomicU8 = AtomicU8::new(0);
static PROGRESS: AtomicU32 = AtomicU32::new(0);
static ERROR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn download_state() -> (u8, f32, String) { (STATE.load(Ordering::Relaxed), PROGRESS.load(Ordering::Relaxed) as f32 / 1000.0, ERROR.lock().map(|e| e.clone()).unwrap_or_default()) }

const WIN_ZIP: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";
/// Fetch a static ffmpeg build (BtbN, GPL, x264 / VP9 / ProRes included) and keep only ffmpeg.exe and ffprobe.exe. Runs on its own thread.
pub fn download(ctx: &egui::Context) {
    if STATE.load(Ordering::Relaxed) == 1 || STATE.load(Ordering::Relaxed) == 2 { return; }
    STATE.store(1, Ordering::Relaxed); PROGRESS.store(0, Ordering::Relaxed); let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            let dir = local_dir().ok_or("no data folder")?; std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut resp = ureq::get(WIN_ZIP).header("User-Agent", "kiln").call().map_err(|e| format!("download failed: {e}"))?;
            let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let tmp = dir.join("download.zip"); let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            let mut body = resp.body_mut().with_config().limit(1 << 31).reader(); let mut buf = vec![0u8; 1 << 16]; let mut got = 0u64;
            loop { let n = std::io::Read::read(&mut body, &mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } std::io::Write::write_all(&mut f, &buf[..n]).map_err(|e| e.to_string())?; got += n as u64;
                if total > 0 { PROGRESS.store((got * 1000 / total).min(1000) as u32, Ordering::Relaxed); ctx.request_repaint(); } }
            drop(f); STATE.store(2, Ordering::Relaxed); ctx.request_repaint();
            let mut z = zip::ZipArchive::new(std::fs::File::open(&tmp).map_err(|e| e.to_string())?).map_err(|e| format!("bad zip: {e}"))?;
            let mut found = 0;
            for i in 0..z.len() {
                let mut e = z.by_index(i).map_err(|e| e.to_string())?; let name = e.name().map_err(|e| e.to_string())?.replace('\\', "/");
                let Some(file) = ["ffmpeg.exe", "ffprobe.exe"].into_iter().find(|f| name.ends_with(&format!("bin/{f}"))) else { continue };
                let mut out = std::fs::File::create(dir.join(file)).map_err(|e| e.to_string())?; std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?; found += 1;
            }
            let _ = std::fs::remove_file(&tmp);
            if found < 2 { return Err("ffmpeg.exe was not in the download".into()); }
            Ok(())
        })();
        match r { Ok(()) => { crate::texgen::animenc::refresh_ffmpeg(); STATE.store(3, Ordering::Relaxed); } Err(e) => { if let Ok(mut x) = ERROR.lock() { *x = e; } STATE.store(4, Ordering::Relaxed); } }
        ctx.request_repaint();
    });
}
