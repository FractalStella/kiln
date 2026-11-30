use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const KEYRING: &str = "keyring:";
const WINDOWS: &str = "dpapi:";
static KNOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static UNREADABLE: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const RETRY: Duration = Duration::from_secs(120);
const PATIENCE: Duration = Duration::from_secs(5);

pub fn is_sealed(stored: &str) -> bool {
    stored.starts_with(KEYRING) || stored.starts_with(WINDOWS)
}
#[cfg(any(test, windows))]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
#[cfg(any(test, windows))]
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

#[cfg(windows)]
mod system {
    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            name: *const u16,
            entropy: *const Blob,
            reserved: *const u8,
            prompt: *const u8,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            name: *mut *mut u16,
            entropy: *const Blob,
            reserved: *const u8,
            prompt: *const u8,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut u8) -> *mut u8;
    }
    fn run(input: &[u8], protect: bool) -> Option<Vec<u8>> {
        let source = Blob { len: input.len() as u32, data: input.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        let ok = unsafe {
            if protect {
                CryptProtectData(&source, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 1, &mut out)
            } else {
                CryptUnprotectData(&source, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 1, &mut out)
            }
        };
        if ok == 0 || out.data.is_null() {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(out.data, out.len as usize).to_vec() };
        unsafe { LocalFree(out.data) };
        Some(bytes)
    }
    pub fn store(_name: &str, value: &str) -> Option<String> {
        run(value.as_bytes(), true).map(|b| format!("{}{}", super::WINDOWS, super::hex(&b)))
    }
    pub fn read(stored: &str) -> Option<String> {
        let bytes = super::unhex(stored.strip_prefix(super::WINDOWS)?)?;
        String::from_utf8(run(&bytes, false)?).ok()
    }
}

#[cfg(not(windows))]
mod system {
    use std::{io::Write, process::Stdio};
    fn tool() -> std::process::Command {
        crate::engine_command::engine_command("secret-tool")
    }
    pub fn store(name: &str, value: &str) -> Option<String> {
        let mut child = tool()
            .args(["store", "--label", &format!("Kiln: {name}"), "application", "kiln", "key", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        child.stdin.take()?.write_all(value.as_bytes()).ok()?;
        child.wait().ok()?.success().then(|| format!("{}{name}", super::KEYRING)).filter(|marker| read(marker).as_deref() == Some(value))
    }
    pub fn read(stored: &str) -> Option<String> {
        let name = stored.strip_prefix(super::KEYRING)?;
        let mut command = tool();
        command.args(["lookup", "application", "kiln", "key", name]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let out = super::output_within(command, super::PATIENCE).filter(|o| o.status.success())?;
        String::from_utf8(out.stdout).ok().map(|s| s.trim_end_matches('\n').to_string()).filter(|s| !s.is_empty())
    }
}

#[cfg(not(windows))]
fn output_within(mut command: std::process::Command, limit: Duration) -> Option<std::process::Output> {
    let mut child = command.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().ok(),
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn failed_lately(stored: &str) -> bool {
    UNREADABLE.lock().ok().is_some_and(|u| u.as_ref().and_then(|u| u.get(stored)).is_some_and(|at| at.elapsed() < RETRY))
}

pub fn open(stored: &str) -> String {
    if !is_sealed(stored) {
        return stored.to_string();
    }
    if let Some(value) = KNOWN.lock().ok().and_then(|k| k.as_ref().and_then(|k| k.get(stored).cloned())) {
        return value;
    }
    if failed_lately(stored) {
        return String::new();
    }
    match system::read(stored) {
        Some(value) => {
            if let Ok(mut known) = KNOWN.lock() {
                known.get_or_insert_with(Default::default).insert(stored.to_string(), value.clone());
            }
            value
        }
        None => {
            if let Ok(mut lost) = UNREADABLE.lock() {
                lost.get_or_insert_with(Default::default).insert(stored.to_string(), Instant::now());
            }
            String::new()
        }
    }
}

pub fn seal(name: &str, value: &str, previous: &str) -> String {
    if value.is_empty() {
        let unreadable = UNREADABLE.lock().ok().and_then(|u| u.as_ref().map(|u| u.contains_key(previous))).unwrap_or(false);
        return if unreadable { previous.to_string() } else { String::new() };
    }
    if is_sealed(previous) && open(previous) == value {
        return previous.to_string();
    }
    if cfg!(test) {
        return value.to_string();
    }
    if let Ok(mut known) = KNOWN.lock() {
        *known = None;
    }
    if let Ok(mut lost) = UNREADABLE.lock() {
        *lost = None;
    }
    system::store(name, value).unwrap_or_else(|| value.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/platform/secret/tests.rs"]
mod tests;
