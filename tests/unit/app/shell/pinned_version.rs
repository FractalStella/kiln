use super::*;

fn made_with(version: &str) -> crate::workspace::Project {
    crate::workspace::Project {
        about: crate::workspace::About { kiln_version: version.into(), ..Default::default() },
        ..Default::default()
    }
}

#[test]
fn only_a_project_saved_by_another_breaking_line_asks_first() {
    let now = crate::update::ver(crate::update::VERSION);
    assert!(asks_first(&made_with("99.0.0")));
    assert!(!asks_first(&made_with(crate::update::VERSION)));
    let newer_patch = format!("{}.{}.{}", now.major, now.minor, now.patch + 3);
    assert!(asks_first(&made_with(&newer_patch)), "a newer patch asks: this Kiln may drop what it added");
    if now.patch > 0 {
        let older_patch = format!("{}.{}.{}", now.major, now.minor, now.patch - 1);
        assert_eq!(
            asks_first(&made_with(&older_patch)),
            crate::update::is_preview(crate::update::VERSION),
            "an older patch asks only a beta"
        );
    }
    assert!(asks_first(&made_with(&format!("{}.{}.{}-beta.999", now.major, now.minor, now.patch))), "another beta asks");
    assert!(!asks_first(&made_with("")));
}

#[test]
fn a_stopped_download_never_starts_the_older_kiln() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Fetch::default();
    fetch.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let err = run_old_kiln(dir.path(), "0.0.1-beta.1", &made_with("0.0.1-beta.1"), &fetch).unwrap_err();
    assert_eq!(err.to_string(), STOPPED);
    assert!(!old_kiln_exe(dir.path(), "0.0.1-beta.1").exists());
    assert!(!dir.path().join("versions").join("0.0.1-beta.1").join("data").exists());
}

#[test]
fn download_sizes_read_in_whole_megabytes() {
    assert_eq!(megabytes(0), "0");
    assert_eq!(megabytes(42_400_000), "42");
    assert_eq!(megabytes(119_600_000), "120");
}
