use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

// Markers of tokens saved before keyring-core (see legacy below).
const KEYRING: &str = "keyring:";
const WINDOWS: &str = "dpapi:";
static KNOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static UNREADABLE: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const RETRY: Duration = Duration::from_secs(120);
const PATIENCE: Duration = Duration::from_secs(5);

// Tokens live in the system password store (Windows Credential Manager, Linux Secret
// Service) through keyring-core; the settings file keeps only a "store:<name>" marker.
const STORE: &str = "store:";
const SERVICE: &str = "kiln";

/// Marks a value that no store took: Kiln has it until it closes, and the settings file never holds it.
const SESSION: &str = "session:";
static HELD: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Whether `stored` is lost once Kiln closes.
pub fn only_this_session(stored: &str) -> bool {
    stored.starts_with(SESSION)
}

fn hold(name: &str, value: &str) -> String {
    let marker = format!("{SESSION}{name}");
    if let Ok(mut held) = HELD.lock() {
        held.get_or_insert_with(Default::default).insert(marker.clone(), value.to_string());
    }
    marker
}

pub fn is_sealed(stored: &str) -> bool {
    [STORE, KEYRING, WINDOWS].iter().any(|p| stored.starts_with(p))
}

// The store is set up once; None when the system has none (no Secret Service running).
fn ready() -> bool {
    static READY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READY.get_or_init(|| {
        #[cfg(windows)]
        let store = windows_native_keyring_store::Store::new();
        #[cfg(target_os = "linux")]
        let store = zbus_secret_service_keyring_store::Store::new();
        // The closure coerces Arc<Store> into the Arc<dyn ...> set_default_store takes.
        store.map(|s| keyring_core::set_default_store(s)).is_ok()
    })
}

// A locked keyring may wait on an unlock prompt; give up after `limit` instead of freezing the UI.
fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx.recv_timeout(limit).ok().flatten()
}

mod system {
    use keyring_core::Entry;
    pub fn store(name: &str, value: &str) -> Option<String> {
        if !super::ready() {
            return None;
        }
        let (name, value) = (name.to_string(), value.to_string());
        super::within(super::PATIENCE, move || {
            Entry::new(super::SERVICE, &name).ok()?.set_password(&value).ok()?;
            let marker = format!("{}{name}", super::STORE);
            (read(&marker).as_deref() == Some(value.as_str())).then_some(marker)
        })
    }
    pub fn read(stored: &str) -> Option<String> {
        if let Some(name) = stored.strip_prefix(super::STORE) {
            if !super::ready() {
                return None;
            }
            let name = name.to_string();
            return super::within(super::PATIENCE, move || Entry::new(super::SERVICE, &name).ok()?.get_password().ok());
        }
        super::legacy::read(stored)
    }
    /// Takes the entry behind a marker out of the system's store. False when it is still there.
    pub fn delete(stored: &str) -> bool {
        let Some(name) = stored.strip_prefix(super::STORE).map(str::to_string) else { return super::legacy::delete(stored) };
        super::ready()
            && super::within(super::PATIENCE, move || match Entry::new(super::SERVICE, &name).ok()?.delete_credential() {
                Ok(()) | Err(keyring_core::Error::NoEntry) => Some(()),
                Err(_) => None,
            })
            .is_some()
    }
}

// Legacy: reads tokens saved before keyring-core (secret-tool on Linux, DPAPI on Windows).
// They are moved to the store the next time settings are saved. Remove after the beta.
mod legacy {
    #[cfg(target_os = "linux")]
    pub fn read(stored: &str) -> Option<String> {
        let name = stored.strip_prefix(super::KEYRING)?.to_string();
        if !super::ready() {
            return None;
        }
        super::within(super::PATIENCE, move || {
            let spec = std::collections::HashMap::from([("application", "kiln"), ("key", name.as_str())]);
            keyring_core::Entry::search(&spec).ok()?.first()?.get_password().ok()
        })
    }
    /// A DPAPI value lives in its marker, so only Linux has an entry to delete.
    pub fn delete(stored: &str) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(name) = stored.strip_prefix(super::KEYRING).map(str::to_string) {
            return super::ready()
                && super::within(super::PATIENCE, move || {
                    let spec = std::collections::HashMap::from([("application", "kiln"), ("key", name.as_str())]);
                    keyring_core::Entry::search(&spec).ok()?.iter().try_for_each(|e| e.delete_credential()).ok()
                })
                .is_some();
        }
        let _ = stored;
        true
    }
    #[cfg(windows)]
    pub fn read(stored: &str) -> Option<String> {
        #[repr(C)]
        struct Blob {
            len: u32,
            data: *mut u8,
        }
        #[link(name = "crypt32")]
        unsafe extern "system" {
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
        let bytes = crate::util::text::unhex_bytes(stored.strip_prefix(super::WINDOWS)?)?;
        let source = Blob { len: bytes.len() as u32, data: bytes.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        // Flag 1 = CRYPTPROTECT_UI_FORBIDDEN, as the old writer used.
        let ok =
            unsafe { CryptUnprotectData(&source, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 1, &mut out) };
        if ok == 0 || out.data.is_null() {
            return None;
        }
        let plain = unsafe { std::slice::from_raw_parts(out.data, out.len as usize).to_vec() };
        unsafe { LocalFree(out.data) };
        String::from_utf8(plain).ok()
    }
}

fn failed_lately(stored: &str) -> bool {
    UNREADABLE.lock().ok().is_some_and(|u| u.as_ref().and_then(|u| u.get(stored)).is_some_and(|at| at.elapsed() < RETRY))
}

pub fn open(stored: &str) -> String {
    if only_this_session(stored) {
        return HELD.lock().ok().and_then(|h| h.as_ref().and_then(|h| h.get(stored).cloned())).unwrap_or_default();
    }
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
        if only_this_session(previous) {
            if let Ok(mut held) = HELD.lock()
                && let Some(held) = held.as_mut()
            {
                held.remove(previous);
            }
            return String::new();
        }
        let unreadable = UNREADABLE.lock().ok().and_then(|u| u.as_ref().map(|u| u.contains_key(previous))).unwrap_or(false);
        if unreadable {
            return previous.to_string();
        }
        // Signed out: the store must not keep it.
        if is_sealed(previous) && !cfg!(test) {
            if !system::delete(previous) {
                eprintln!("The password store did not delete {name}");
            }
            if let Ok(mut known) = KNOWN.lock() {
                *known = None;
            }
        }
        return String::new();
    }
    // Legacy markers are not kept, so the token moves to the store.
    if (previous.starts_with(STORE) || only_this_session(previous)) && open(previous) == value {
        return previous.to_string();
    }
    if cfg!(test) {
        return value.to_string();
    }
    // Asked before what is known is dropped: an older place that has the value is better than none.
    let safe = is_sealed(previous) && open(previous) == value;
    if let Ok(mut known) = KNOWN.lock() {
        *known = None;
    }
    if let Ok(mut lost) = UNREADABLE.lock() {
        *lost = None;
    }
    system::store(name, value).unwrap_or_else(|| if safe { previous.to_string() } else { hold(name, value) })
}

#[cfg(test)]
#[path = "../../tests/unit/platform/secret/tests.rs"]
mod tests;
