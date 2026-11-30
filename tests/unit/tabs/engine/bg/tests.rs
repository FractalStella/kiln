use super::*;
#[test]
fn values_arrive_later_and_refresh_only_when_the_revision_moves() {
    let ctx = eframe::egui::Context::default();
    let calls = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let key = format!("test:{}", std::process::id());
    let mk = |n: u32, calls: Arc<std::sync::atomic::AtomicU32>| {
        move || {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            n
        }
    };
    assert_eq!(cached(&key, 1, Duration::ZERO, &ctx, mk(7, calls.clone())), None);
    let t = Instant::now();
    let got = loop {
        if let Some(v) = cached(&key, 1, Duration::ZERO, &ctx, mk(8, calls.clone())) {
            break v;
        }
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(got, 7);
    assert_eq!(cached(&key, 1, Duration::ZERO, &ctx, mk(9, calls.clone())), Some(7));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    let _ = cached(&key, 2, Duration::ZERO, &ctx, mk(10, calls.clone()));
    let t = Instant::now();
    while cached(&key, 2, Duration::from_secs(1000), &ctx, mk(11, calls.clone())) != Some(10) {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    forget("test:");
}
