//! A file of its own: the store is set for the whole program.
#![cfg(target_os = "linux")]

use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use kiln_auth::keys::*;

#[test]
fn a_store_that_does_not_answer_is_given_up_on() {
    // It takes the call and never says a word.
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bus");
    let _silent = UnixListener::bind(&path).unwrap();
    // SAFETY: this program has one test, and nothing else runs yet that reads the environment.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", path.display())) };
    let start = Instant::now();
    assert_eq!(read("test stuck"), None);
    assert!(start.elapsed() > Duration::from_secs(4), "the store answered");
    // It is left alone for a while, so this is quick.
    assert_eq!(read("test stuck"), None);
    assert!(start.elapsed() < Duration::from_secs(9));
    // A key saved while an older question waits is newer than its answer.
    let waiting = std::thread::spawn(|| read("test waiting"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(save("test waiting", "ghp_new"), Kept::UntilKilnCloses);
    assert_eq!(waiting.join().unwrap().as_deref(), Some("ghp_new"));
    assert_eq!(read("test waiting").as_deref(), Some("ghp_new"));
    assert!(!forget("test waiting"), "the store can still have it");
    assert_eq!(read("test waiting"), None);
    // A new key still works until Kiln closes.
    assert_eq!(save("test stuck", "ghp_key"), Kept::UntilKilnCloses);
    assert_eq!(read("test stuck").as_deref(), Some("ghp_key"));
}
