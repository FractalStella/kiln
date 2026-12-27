use super::*;

#[test]
fn unified_diff_marks_lines() {
    let d = unified("a\nb\nc\n", "a\nB\nc\n");
    assert!(d.iter().any(|(k, t)| *k == '-' && t == "b"));
    assert!(d.iter().any(|(k, t)| *k == '+' && t == "B"));
    assert!(unified("x\n", "x\n").is_empty());
}

#[test]
fn saves_keep_a_capped_history() {
    let dir = std::env::temp_dir().join(format!("kiln_code_history_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::set_var("KILN_CODE_HISTORY", &dir) };
    let file = dir.join("a.cs");
    for i in 0..(KEEP + 3) {
        keep(&file, &format!("v{i}"));
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let all = list(&file);
    assert_eq!(all.len(), KEEP);
    assert_eq!(std::fs::read_to_string(&all[0].1).unwrap(), format!("v{}", KEEP + 2));
    keep(&file, "");
    assert_eq!(list(&file).len(), KEEP);
}
