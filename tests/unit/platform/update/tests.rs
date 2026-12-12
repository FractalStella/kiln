#[test]
fn versions() {
    assert!(super::newer("v0.2.0", "0.1.9"));
    assert!(super::newer("1.0.10", "1.0.9"));
    assert!(!super::newer("v0.1.0", "0.1.0"));
    assert!(!super::newer("0.0.9", "0.1.0"));
}

#[test]
fn a_breaking_line_is_the_middle_number_before_1_0_and_the_first_after() {
    use super::same_line;
    assert!(same_line("0.33.0-beta.1", "0.33.4"));
    assert!(!same_line("0.32.0-beta.6", "0.33.0-beta.1"));
    assert!(!same_line("0.33.2", "1.0.0"));
    assert!(same_line("1.2.0", "1.7.3-beta.2"));
    assert!(!same_line("1.9.9", "2.0.0"));
}

// Here, not in tools/: the beta workflow's version rule (tools/preview_manifest.py base) must agree with same_line, and
// tools/*_test.sh only run with an engine.
#[test]
fn the_beta_workflow_bumps_from_the_newest_build() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.json");
    std::fs::write(&old, r#"{"builds": [{"version": "0.32.0-beta.6"}]}"#).unwrap();
    let base = |floor: &str, bump: &str, tags: &[&str]| {
        let out = std::process::Command::new(if cfg!(windows) { "python" } else { "python3" })
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/preview_manifest.py"))
            .args(["base", floor])
            .arg(&old)
            .arg(bump)
            .args(tags)
            .output()
            .expect("python");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    assert_eq!(base("0.32.0", "patch", &[]), "0.32.0", "betas of an unreleased version keep it");
    assert_eq!(base("0.32.0", "breaking", &[]), "0.32.0", "0.32.0 already breaks from the 0.31 stables");
    assert_eq!(base("0.32.0", "patch", &["v0.32.0"]), "0.32.1", "after the stable, the next patch");
    assert_eq!(base("0.32.0", "breaking", &["v0.32.0"]), "0.33.0");
    assert_eq!(base("0.34.0", "patch", &[]), "0.34.0", "Cargo.toml's version is the floor");
    assert_eq!(base("1.0.0", "breaking", &["v1.4.2"]), "2.0.0");
    assert_eq!(base("1.0.0", "minor", &["v1.4.2"]), "1.5.0");
    std::fs::write(&old, r#"{"builds": [{"version": "0.32.1-beta.2"}]}"#).unwrap();
    assert_eq!(base("0.32.0", "patch", &["v0.32.0"]), "0.32.1");
    assert_eq!(base("0.32.0", "breaking", &["v0.32.0"]), "0.33.0", "a fixes-only beta line moves up on a breaking change");
}

#[test]
fn preview_versions_sort_before_their_release() {
    assert!(super::newer("0.32.0-alpha.2", "0.32.0-alpha.1"));
    assert!(super::newer("0.32.0-alpha.10", "0.32.0-alpha.9"));
    assert!(super::newer("0.32.0-beta.1", "0.32.0-alpha.9"));
    assert!(super::newer("0.32.0", "0.32.0-beta.3"));
    assert!(super::newer("v0.32.0-alpha.1", "0.31.3"));
    assert!(!super::newer("0.31.9", "0.32.0-alpha.1"));
    assert!(!super::newer("0.32.0-alpha.1", "0.32.0"));
}

#[test]
fn channel_of_a_version() {
    use super::Channel;
    assert_eq!(Channel::of("0.32.0-alpha.3"), Channel::Alpha);
    assert_eq!(Channel::of("v0.32.0-beta.1"), Channel::Beta);
    assert_eq!(Channel::of("0.32.0"), Channel::Stable);
    assert!(super::is_preview("1.0.0-alpha.1") && !super::is_preview("1.0.0"));
}

fn manifest() -> serde_json::Value {
    serde_json::json!({"builds": [
        {"version": "0.32.0-beta.1", "channel": "beta", "notes": "b1",
         "files": {"kiln-linux-x86_64": {"url": "https://x/0.32.0-beta.1/kiln-linux-x86_64", "sha256": "bb"},
                   "kiln-blender-scripts.zip": {"url": "https://x/0.32.0-beta.1/kiln-blender-scripts.zip"}}},
        {"version": "0.32.0-alpha.4", "channel": "alpha", "notes": "a4",
         "files": {"kiln-linux-x86_64": {"url": "https://x/0.32.0-alpha.4/kiln-linux-x86_64", "sha256": "a4"}}},
        {"version": "0.32.0-alpha.5", "channel": "alpha", "notes": "a5",
         "files": {"kiln-windows-x86_64.exe": {"url": "https://x/0.32.0-alpha.5/kiln-windows-x86_64.exe"}}}
    ]})
}

fn stable(ver: &str) -> super::Candidate {
    super::Candidate {
        ver: ver.into(),
        channel: super::Channel::Stable,
        url: "gh".into(),
        scripts: None,
        notes: String::new(),
        sha256: None,
    }
}

#[test]
fn reads_the_preview_manifest() {
    let c = super::preview_candidates(&manifest(), "kiln-linux-x86_64");
    assert_eq!(c.len(), 2, "a build without this computer's file is skipped");
    assert_eq!(c[0].ver, "0.32.0-beta.1");
    assert_eq!(c[0].sha256.as_deref(), Some("bb"));
    assert!(c[0].scripts.as_deref().is_some_and(|s| s.ends_with("kiln-blender-scripts.zip")));
    assert_eq!(c[1].channel, super::Channel::Alpha);
    assert!(super::preview_candidates(&serde_json::json!({}), "kiln-linux-x86_64").is_empty());
}

#[test]
fn picks_the_newest_build_the_channel_takes() {
    use super::Channel;
    let all = || {
        let mut v = super::preview_candidates(&manifest(), "kiln-linux-x86_64");
        v.push(stable("0.31.3"));
        v
    };
    assert_eq!(super::pick(all(), Channel::Alpha, "0.31.3").map(|c| c.ver), Some("0.32.0-beta.1".into()));
    assert_eq!(super::pick(all(), Channel::Alpha, "0.32.0-alpha.1").map(|c| c.ver), Some("0.32.0-beta.1".into()));
    assert_eq!(super::pick(all(), Channel::Beta, "0.31.3").map(|c| c.ver), Some("0.32.0-beta.1".into()));
    assert_eq!(super::pick(all(), Channel::Stable, "0.31.2").map(|c| c.ver), Some("0.31.3".into()));
    assert_eq!(super::pick(all(), Channel::Stable, "0.32.0-alpha.4"), None, "leaving alpha never downgrades");
    let mut only_alpha = super::preview_candidates(&manifest(), "kiln-linux-x86_64");
    only_alpha.retain(|c| c.channel == Channel::Alpha);
    assert_eq!(super::pick(only_alpha.clone(), Channel::Beta, "0.31.3"), None);
    assert_eq!(super::pick(only_alpha, Channel::Alpha, "0.31.3").map(|c| c.ver), Some("0.32.0-alpha.4".into()));
    let mut with_release = all();
    with_release.push(stable("0.32.0"));
    assert_eq!(super::pick(with_release, Channel::Alpha, "0.32.0-beta.1").map(|c| c.ver), Some("0.32.0".into()));
}

#[test]
fn reads_a_github_release() {
    let r = serde_json::json!({"tag_name": "v0.31.3", "body": "notes", "assets": [
        {"name": "kiln-linux-x86_64", "browser_download_url": "https://gh/l", "digest": "sha256:abc"},
        {"name": "kiln-blender-scripts.zip", "browser_download_url": "https://gh/s"}]});
    let c = super::stable_candidate(&r, "kiln-linux-x86_64").expect("release");
    assert_eq!(
        (c.ver.as_str(), c.url.as_str(), c.sha256.as_deref(), c.scripts.as_deref()),
        ("0.31.3", "https://gh/l", Some("abc"), Some("https://gh/s"))
    );
    assert!(super::stable_candidate(&r, "kiln-windows-x86_64.exe").is_err());
}

#[test]
fn test_builds_take_their_own_engine() {
    let m = serde_json::json!({"builds": [
        {"version": "0.32.0-beta.2", "files": {"e.tar.gz": {"url": "u2", "sha256": "b", "size": 2}}},
        {"version": "0.32.0-beta.1", "files": {"e.tar.gz": {"url": "u1", "sha256": "a", "size": 1}}},
        {"version": "0.32.0-alpha.3", "files": {}}
    ]});
    let got = super::preview_asset(&m, "e.tar.gz", "0.32.0-beta.1").unwrap();
    assert_eq!((got.0.as_str(), got.1.as_str(), got.2, got.3.as_deref()), ("0.32.0-beta.1", "u1", 1, Some("a")));
    assert_eq!(super::preview_asset(&m, "e.tar.gz", "0.32.0-beta.5").unwrap().0, "0.32.0-beta.2");
    assert!(super::preview_asset(&m, "e.tar.gz", "0.32.0-alpha.1").is_none());
    assert!(super::preview_asset(&m, "e.tar.gz", "0.32.0").is_none());
}

#[test]
fn a_replaced_program_keeps_its_live_path() {
    use std::path::Path;
    assert_eq!(super::strip_deleted(Path::new("/opt/kiln/kiln-rs (deleted)")), Path::new("/opt/kiln/kiln-rs"));
    assert_eq!(super::strip_deleted(Path::new("/opt/kiln/kiln-rs")), Path::new("/opt/kiln/kiln-rs"));
}

#[test]
fn patient_rename_moves_a_file_and_gives_up_at_once_on_a_missing_one() {
    let dir = tempfile::tempdir().unwrap();
    let (from, to) = (dir.path().join("kiln.new"), dir.path().join("kiln"));
    std::fs::write(&from, b"new").unwrap();
    super::patient_rename(&from, &to).unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), b"new");
    let started = std::time::Instant::now();
    assert!(super::patient_rename(&from, &to).is_err());
    assert!(started.elapsed() < super::RENAME_WAIT, "a missing file must not be retried");
}
