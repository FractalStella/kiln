use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

struct Slot {
    value: Option<Arc<dyn Any + Send + Sync>>,
    at: Option<Instant>,
    rev: u64,
    running: bool,
}

fn table() -> &'static Mutex<HashMap<String, Slot>> {
    static T: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The last computed value for `key`, never blocking the caller. A fresh one is computed on a worker thread when `rev`
/// moved on (and `min_age` has passed) or the value is older than two minutes. The first call returns None.
pub(super) fn cached<T: Clone + Send + Sync + 'static>(
    key: &str,
    rev: u64,
    min_age: Duration,
    ctx: &eframe::egui::Context,
    make: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let mut t = table().lock().ok()?;
    let slot = t.entry(key.to_string()).or_insert(Slot { value: None, at: None, rev: u64::MAX, running: false });
    let age = slot.at.map(|a| a.elapsed());
    let stale = slot.value.is_none() || age.is_some_and(|a| (slot.rev != rev && a >= min_age) || a > Duration::from_secs(120));
    if stale && !slot.running {
        slot.running = true;
        let (k, c) = (key.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let v: Arc<dyn Any + Send + Sync> = Arc::new(make());
            if let Ok(mut t) = table().lock() {
                if let Some(s) = t.get_mut(&k) {
                    s.value = Some(v);
                    s.at = Some(Instant::now());
                    s.rev = rev;
                    s.running = false;
                }
            }
            c.request_repaint();
        });
    }
    slot.value.as_ref().and_then(|v| v.downcast_ref::<T>().cloned())
}

#[cfg(test)]
pub(super) fn forget(prefix: &str) {
    if let Ok(mut t) = table().lock() {
        t.retain(|k, _| !k.starts_with(prefix));
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/bg/tests.rs"]
mod tests;
