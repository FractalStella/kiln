use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

struct Slot { value: Option<Arc<dyn Any + Send + Sync>>, at: Option<Instant>, rev: u64, running: bool }

fn table() -> &'static Mutex<HashMap<String, Slot>> { static T: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new(); T.get_or_init(|| Mutex::new(HashMap::new())) }

/// The last computed value for `key`, never blocking the caller. A fresh one is computed on a worker thread when `rev`
/// moved on (and `min_age` has passed) or the value is older than two minutes. The first call returns None.
pub(super) fn cached<T: Clone + Send + Sync + 'static>(key: &str, rev: u64, min_age: Duration, ctx: &eframe::egui::Context, make: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let mut t = table().lock().ok()?; let slot = t.entry(key.to_string()).or_insert(Slot { value: None, at: None, rev: u64::MAX, running: false });
    let age = slot.at.map(|a| a.elapsed());
    let stale = slot.value.is_none() || age.is_some_and(|a| (slot.rev != rev && a >= min_age) || a > Duration::from_secs(120));
    if stale && !slot.running {
        slot.running = true; let (k, c) = (key.to_string(), ctx.clone());
        std::thread::spawn(move || { let v: Arc<dyn Any + Send + Sync> = Arc::new(make()); if let Ok(mut t) = table().lock() { if let Some(s) = t.get_mut(&k) { s.value = Some(v); s.at = Some(Instant::now()); s.rev = rev; s.running = false; } } c.request_repaint(); });
    }
    slot.value.as_ref().and_then(|v| v.downcast_ref::<T>().cloned())
}


#[cfg(test)]
pub(super) fn forget(prefix: &str) { if let Ok(mut t) = table().lock() { t.retain(|k, _| !k.starts_with(prefix)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn values_arrive_later_and_refresh_only_when_the_revision_moves() {
        let ctx = eframe::egui::Context::default(); let calls = Arc::new(std::sync::atomic::AtomicU32::new(0)); let key = format!("test:{}", std::process::id());
        let mk = |n: u32, calls: Arc<std::sync::atomic::AtomicU32>| move || { calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst); n };
        assert_eq!(cached(&key, 1, Duration::ZERO, &ctx, mk(7, calls.clone())), None);
        let t = Instant::now(); let got = loop { if let Some(v) = cached(&key, 1, Duration::ZERO, &ctx, mk(8, calls.clone())) { break v; } assert!(t.elapsed() < Duration::from_secs(5)); std::thread::sleep(Duration::from_millis(5)); };
        assert_eq!(got, 7); assert_eq!(cached(&key, 1, Duration::ZERO, &ctx, mk(9, calls.clone())), Some(7)); assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let _ = cached(&key, 2, Duration::ZERO, &ctx, mk(10, calls.clone())); let t = Instant::now(); while cached(&key, 2, Duration::from_secs(1000), &ctx, mk(11, calls.clone())) != Some(10) { assert!(t.elapsed() < Duration::from_secs(5)); std::thread::sleep(Duration::from_millis(5)); }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2); forget("test:");
    }
}
