use super::*;

#[test]
fn files_pick_their_language_server() {
    assert_eq!(spec_for(Path::new("main.rs")).unwrap().key, "rust");
    assert_eq!(spec_for(Path::new("a.HPP")).unwrap().key, "cpp");
    assert_eq!(spec_for(Path::new("x.py")).unwrap().key, "python");
    assert_eq!(spec_for(Path::new("player.ember")).unwrap().key, "ember");
    assert!(spec_for(Path::new("Player.cs")).is_none());
    assert!(spec_for(Path::new("notes.txt")).is_none());
    let cpp = spec_for(Path::new("a.c")).unwrap();
    assert_eq!(language_id(cpp, Path::new("a.c")), "c");
    let ts = spec_for(Path::new("a.js")).unwrap();
    assert_eq!(language_id(ts, Path::new("a.js")), "javascript");
}

#[test]
fn pinned_downloads_have_checksums() {
    for s in SPECS {
        if let Some(d) = s.download {
            assert_eq!(d.sha256.len(), 64, "{}", s.key);
            assert!(d.url.starts_with("https://github.com/"));
        }
    }
}

#[test]
fn an_older_download_still_works_and_gives_way_to_the_new_version() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let dl = Download { version: "2", url: "", sha256: "", pack: Pack::Gz, binary: "helper" };
    assert_eq!(downloaded(dir, &dl), None);
    // Before versions had folders the program lay in the folder itself; half a download is hidden.
    std::fs::create_dir_all(dir.join(".new-1")).unwrap();
    std::fs::write(dir.join(".new-1/helper"), "half").unwrap();
    assert_eq!(downloaded(dir, &dl), None);
    std::fs::write(dir.join("helper"), "old").unwrap();
    assert_eq!(downloaded(dir, &dl), Some((dir.join("helper"), Version::Unknown)));
    let fresh = tempfile::Builder::new().prefix(".new-").tempdir_in(dir).unwrap();
    std::fs::write(fresh.path().join("helper"), "new").unwrap();
    put_in_place(fresh, dir, "2").unwrap();
    assert_eq!(downloaded(dir, &dl), Some((dir.join("2/helper"), Version::Current)));
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1, "only the new version stays");
    // Kiln asks for a newer one after an update.
    let next = Download { version: "3", ..dl };
    assert_eq!(downloaded(dir, &next), Some((dir.join("2/helper"), Version::Older)));
    // An archive with a folder of its own, from before.
    std::fs::rename(dir.join("2"), dir.join("helper_3")).unwrap();
    assert_eq!(downloaded(dir, &next), Some((dir.join("helper_3/helper"), Version::Current)));
}
