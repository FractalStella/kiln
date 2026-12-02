use super::*;

#[test]
fn files_pick_their_language_server() {
    assert_eq!(spec_for(Path::new("main.rs")).unwrap().key, "rust");
    assert_eq!(spec_for(Path::new("a.HPP")).unwrap().key, "cpp");
    assert_eq!(spec_for(Path::new("x.py")).unwrap().key, "python");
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
