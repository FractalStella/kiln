//! What the window says about the Blender that Kiln offers. The download is `tools::blender` in `downloads/`.
pub const DOWNLOAD_MB: u32 = if cfg!(windows) { 406 } else { 384 };
pub const DISK_GB: &str = "1.3";

pub fn supported() -> bool {
    cfg!(all(any(target_os = "linux", target_os = "windows"), target_arch = "x86_64"))
}
