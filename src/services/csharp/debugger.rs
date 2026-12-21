use super::install::{fetch, file_digest, staged, unpack_tar_gz, unpack_zip};
use anyhow::Context as _;
use sha2::Sha256;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const VERSION: &str = "3.2.0-1092";

const ASSET: &str = if cfg!(windows) {
    "netcoredbg-win64.zip"
} else if cfg!(target_arch = "aarch64") {
    "netcoredbg-linux-arm64.tar.gz"
} else {
    "netcoredbg-linux-amd64.tar.gz"
};

const SHA256: &str = if cfg!(windows) {
    "3c410a45fa502415203a94fcb88654af65bf8e3dac158a5527a722e7a6b9274a"
} else if cfg!(target_arch = "aarch64") {
    "065ff49badec8a695dbea2de6ab6a330c774a191e426a217ab8cc05250627ccb"
} else {
    "080eb3b2d2152465f599d3b33d1ee6e747794e11cc0a3773ec689f5e5f2c5afa"
};

pub fn url() -> String {
    format!("https://github.com/Samsung/netcoredbg/releases/download/{VERSION}/{ASSET}")
}

pub fn dir(setup: &super::Setup) -> PathBuf {
    setup.root.join("netcoredbg")
}

pub fn binary_in(dir: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "netcoredbg.exe" } else { "netcoredbg" };
    [dir.join(name), dir.join("netcoredbg").join(name)].into_iter().find(|p| p.is_file())
}

pub fn binary(setup: &super::Setup) -> Option<PathBuf> {
    binary_in(&dir(setup))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Idle,
    Busy,
    Done,
    Failed(String),
}

static JOB: Mutex<Job> = Mutex::new(Job::Idle);

pub fn job() -> Job {
    JOB.lock().map(|j| j.clone()).unwrap_or(Job::Idle)
}

fn set(j: Job) {
    if let Ok(mut g) = JOB.lock() {
        *g = j;
    }
}

pub fn install(setup: &super::Setup) -> anyhow::Result<PathBuf> {
    let target = dir(setup);
    std::fs::create_dir_all(&setup.root)?;
    let archive = setup.root.join(ASSET);
    fetch(&url(), &archive)?;
    let got = file_digest::<Sha256>(&archive)?;
    if got != SHA256 {
        let _ = std::fs::remove_file(&archive);
        return Err(anyhow::anyhow!("The debugger download did not match its checksum"));
    }
    let unpacked =
        staged(&target, |stage| if ASSET.ends_with(".zip") { unpack_zip(&archive, stage) } else { unpack_tar_gz(&archive, stage) });
    let _ = std::fs::remove_file(&archive);
    unpacked?;
    let bin = binary_in(&target).context("The debugger package had no netcoredbg program")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755));
    }
    Ok(bin)
}

pub fn start_install(setup: super::Setup, wake: impl Fn() + Send + 'static) {
    if job() == Job::Busy {
        return;
    }
    set(Job::Busy);
    std::thread::spawn(move || {
        set(match install(&setup) {
            Ok(_) => Job::Done,
            Err(e) => Job::Failed(format!("{e:#}")),
        });
        wake();
    });
}
