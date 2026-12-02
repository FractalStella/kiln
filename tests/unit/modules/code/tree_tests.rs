use super::*;

#[test]
fn fuzzy_prefers_tight_matches_and_rejects_missing_letters() {
    assert!(fuzzy("d01", "Day01.cs").is_some());
    assert!(fuzzy("xyz", "Day01.cs").is_none());
    let tight = fuzzy("day", "src/Day01.cs").unwrap();
    let loose = fuzzy("day", "src/data/yesterday.txt").unwrap();
    assert!(tight > loose);
    assert_eq!(fuzzy("", "anything"), Some(0));
}

#[test]
fn scan_skips_build_folders_and_lists_folders_first() {
    let dir = std::env::temp_dir().join(format!("kiln_code_tree_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["src", "bin", "obj", ".git"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join("a.cs"), "").unwrap();
    std::fs::write(dir.join("src").join("b.cs"), "").unwrap();
    let entries = scan(&dir, 3);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["src", "a.cs"]);
    let mut all = Vec::new();
    files(&entries, &mut all);
    assert_eq!(all.len(), 2);
    assert_eq!(relative(&dir, &dir.join("src").join("b.cs")), "src/b.cs");
}
