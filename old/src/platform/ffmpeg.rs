//! Finding ffmpeg. The download is `tools::ffmpeg` in `downloads/`.
use std::path::PathBuf;
use std::process::Command;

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
