use anyhow::Context as _;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

pub const VERSION: &str = "5.2.5";
const FOLDER: &str = if cfg!(windows) { "blender-5.2.5-windows-x64" } else { "blender-5.2.5-linux-x64" };
const FILE: &str = if cfg!(windows) { "blender-5.2.5-windows-x64.zip" } else { "blender-5.2.5-linux-x64.tar.xz" };
const URL: &str = if cfg!(windows) {
    "https://download.blender.org/release/Blender5.2/blender-5.2.5-windows-x64.zip"
} else {
    "https://download.blender.org/release/Blender5.2/blender-5.2.5-linux-x64.tar.xz"
};
const SHA256: &str = if cfg!(windows) {
    "1fad54a676c3bb08fdcb5a2ae1eaaf02f8c492af02bd5ca292bcdbb28b6bb29a"
} else {
    "6a93f1316ea794dec3027129fbc05f48b368184be25a8f993dd0301a6020a204"
};
pub const DOWNLOAD_MB: u32 = if cfg!(windows) { 406 } else { 384 };
pub const DISK_GB: &str = "1.3";

pub fn supported() -> bool {
    cfg!(all(any(target_os = "linux", target_os = "windows"), target_arch = "x86_64"))
}

#[derive(Clone, PartialEq, Debug)]
pub enum Job {
    Idle,
    Downloading,
    Unpacking,
    Done,
    Failed(String),
}

impl Job {
    pub fn working(&self) -> bool {
        matches!(self, Job::Downloading | Job::Unpacking)
    }
}

static JOB: Mutex<Job> = Mutex::new(Job::Idle);
static THOUSANDTHS: AtomicU32 = AtomicU32::new(0);
static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn job() -> Job {
    JOB.lock().map(|j| j.clone()).unwrap_or(Job::Idle)
}

fn set(job: Job) {
    if let Ok(mut held) = JOB.lock() {
        *held = job;
    }
}

pub fn fraction() -> f32 {
    THOUSANDTHS.load(Ordering::Relaxed) as f32 / 1000.0
}

pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

pub fn root() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("blender-app"))
}

fn program_in(root: &Path) -> PathBuf {
    root.join(FOLDER).join(if cfg!(windows) { "blender.exe" } else { "blender" })
}

pub fn installed() -> Option<PathBuf> {
    Some(program_in(&root()?)).filter(|p| p.is_file())
}

pub fn remove() -> anyhow::Result<()> {
    let root = root().context("There is no data folder")?;
    if job().working() {
        return Err(anyhow::anyhow!("Blender is still downloading"));
    }
    if root.exists() {
        std::fs::remove_dir_all(root)?;
    }
    set(Job::Idle);
    super::refresh();
    Ok(())
}

pub fn start(ctx: eframe::egui::Context) {
    if !supported() || job().working() {
        return;
    }
    let Some(root) = root() else {
        set(Job::Failed("There is no data folder to put it in".into()));
        return;
    };
    CANCEL.store(false, Ordering::Relaxed);
    THOUSANDTHS.store(0, Ordering::Relaxed);
    set(Job::Downloading);
    std::thread::spawn(move || {
        let done = install(&root, &ctx);
        let _ = std::fs::remove_file(root.join(FILE));
        let _ = std::fs::remove_dir_all(root.join("unpacking"));
        match done {
            Ok(()) => set(Job::Done),
            Err(_) if CANCEL.load(Ordering::Relaxed) => set(Job::Idle),
            Err(e) => set(Job::Failed(format!("{e:#}"))),
        }
        super::refresh();
        ctx.request_repaint();
    });
}

fn cancelled() -> anyhow::Result<()> {
    if CANCEL.load(Ordering::Relaxed) { Err(anyhow::anyhow!("Cancelled")) } else { Ok(()) }
}

fn install(root: &Path, ctx: &eframe::egui::Context) -> anyhow::Result<()> {
    std::fs::create_dir_all(root)?;
    let archive = root.join(FILE);
    download(&archive, ctx)?;
    set(Job::Unpacking);
    ctx.request_repaint();
    let stage = root.join("unpacking");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;
    unpack(&archive, &stage)?;
    cancelled()?;
    let target = root.join(FOLDER);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(stage.join(FOLDER), &target).map_err(|e| anyhow::anyhow!("Could not put Blender in place: {e}"))?;
    if super::version(&program_in(root)).is_none() {
        let _ = std::fs::remove_dir_all(&target);
        return Err(anyhow::anyhow!("The downloaded Blender does not start on this computer. Use a copy installed by your system instead"));
    }
    super::forget_choice();
    Ok(())
}

fn download(to: &Path, ctx: &eframe::egui::Context) -> anyhow::Result<()> {
    let mut response =
        ureq::get(URL).header("User-Agent", "kiln").call().map_err(|e| anyhow::anyhow!("Could not reach download.blender.org: {e}"))?;
    let total: u64 = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(DOWNLOAD_MB as u64 * 1_000_000);
    let mut reader = response.body_mut().with_config().limit(2_000_000_000).reader();
    let mut file = std::fs::File::create(to)?;
    let (mut digest, mut got, mut buffer) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        cancelled()?;
        let n = reader.read(&mut buffer).map_err(|e| anyhow::anyhow!("The download stopped: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(|e| anyhow::anyhow!("Could not save the download: {e}"))?;
        digest.update(&buffer[..n]);
        got += n as u64;
        THOUSANDTHS.store((got * 1000 / total.max(1)).min(1000) as u32, Ordering::Relaxed);
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
    if crate::util::text::hex_bytes(&digest.finalize()) != SHA256 {
        return Err(anyhow::anyhow!("The download does not match Blender's official checksum, so it was thrown away. Try again"));
    }
    Ok(())
}

fn unpack(archive: &Path, into: &Path) -> anyhow::Result<()> {
    if cfg!(windows) {
        return crate::csharp::install::unpack_zip(archive, into);
    }
    let ran = crate::quiet_command::quiet_command("tar")
        .arg("-xJf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .output()
        .map_err(|e| anyhow::anyhow!("Unpacking needs the system's tar program: {e}"))?;
    if ran.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    Err(anyhow::anyhow!("Could not unpack Blender: {}", said.lines().last().unwrap_or("no message")))
}
