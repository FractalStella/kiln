use kiln_auth::keys::*;

/// A name that no other test and no user has.
fn unused(name: &str) -> String {
    format!("test {name} {}", std::process::id())
}

/// Windows always has a password store, and GitHub's Linux machines have none. Both have to work.
#[test]
fn a_key_is_saved_changed_and_forgotten() {
    let name = unused("saved");
    assert_eq!(read(&name), None);
    let kept = save(&name, "ghp_first");
    if cfg!(windows) {
        assert_eq!(kept, Kept::Saved);
    }
    assert_eq!(read(&name).as_deref(), Some("ghp_first"));
    assert_eq!(save(&name, "ghp_sécond"), kept);
    assert_eq!(read(&name).as_deref(), Some("ghp_sécond"));
    assert_eq!(forget(&name), kept == Kept::Saved);
    assert_eq!(read(&name), None);
}

/// Reads with the crate itself, as Kiln would after a restart.
#[test]
fn a_saved_key_is_in_the_store_of_the_computer() {
    let name = unused("in the store");
    let stored = || keyring::Entry::new("kiln", &name).and_then(|entry| entry.get_password()).ok();
    let saved = save(&name, "ghp_key") == Kept::Saved;
    assert_eq!(stored(), saved.then(|| "ghp_key".to_string()));
    forget(&name);
    assert_eq!(stored(), None);
}

#[test]
fn forgetting_a_key_that_was_never_there_is_fine() {
    let name = unused("never");
    let has_store = keyring::Entry::store_status().is_ok();
    assert_eq!(forget(&name), has_store);
    assert_eq!(read(&name), None);
}
