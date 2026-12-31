//! How much memory the computer has, for budgets that must also suit a small one.
use std::sync::OnceLock;

/// The computer's memory in bytes; None when the system does not say. Tests set another with `KILN_MEMORY_MB`.
pub fn total() -> Option<usize> {
    static TOTAL: OnceLock<Option<usize>> = OnceLock::new();
    *TOTAL.get_or_init(|| match crate::dev_env("KILN_MEMORY_MB").ok().and_then(|mb| mb.parse::<usize>().ok()) {
        Some(mb) => Some(mb << 20),
        None => read(),
    })
}

#[cfg(windows)]
fn read() -> Option<usize> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a plain struct of numbers, for which zero is a value.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `status` says its own size and outlives the call.
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys as usize)
}

#[cfg(not(windows))]
fn read() -> Option<usize> {
    from_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// The total in the text of Linux's `/proc/meminfo`, which counts in kB.
#[cfg(not(windows))]
fn from_meminfo(text: &str) -> Option<usize> {
    let kb = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.split_whitespace().next()?;
    kb.parse::<usize>().ok()?.checked_mul(1024)
}

#[cfg(all(test, not(windows)))]
#[path = "../../tests/unit/platform/memory/tests.rs"]
mod tests;
