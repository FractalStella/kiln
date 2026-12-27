use super::*;

#[test]
fn the_import_tells_how_far_it_is() {
    assert_eq!(import_percent("[  38% ] \u{1b}[90m[1mreimport[22m | tree.png[39m[0m"), Some(38));
    assert_eq!(import_percent("[ 100% ] reimport | tree.png"), Some(100));
    assert_eq!(import_percent("[  38% ] update_scripts_classes | tree.gd"), None, "another step, which starts from 0 again");
    assert_eq!(import_percent("ERROR: Failed loading resource: 50% reimport"), None);
}

#[test]
fn two_imports_of_a_game_never_run_at_once() {
    use std::sync::atomic::AtomicUsize;
    let game = tempfile::tempdir().unwrap();
    let (running, runs) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let import = || {
        assert_eq!(running.fetch_add(1, Ordering::SeqCst), 0, "another one is still running");
        std::thread::sleep(std::time::Duration::from_millis(300));
        runs.fetch_add(1, Ordering::SeqCst);
        running.fetch_sub(1, Ordering::SeqCst);
        Ok(())
    };
    std::thread::scope(|threads| {
        threads.spawn(|| one_at_a_time(game.path(), import).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(100));
        // Both were asked for while the first ran: it may have missed their files, but one more run does for both.
        threads.spawn(|| one_at_a_time(game.path(), import).unwrap());
        threads.spawn(|| one_at_a_time(game.path(), import).unwrap());
    });
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    one_at_a_time(game.path(), import).unwrap();
    assert_eq!(runs.load(Ordering::SeqCst), 3, "asked for again later, it runs again");
}
