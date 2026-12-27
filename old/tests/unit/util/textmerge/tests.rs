use super::*;

#[test]
fn line_hunks_find_added_changed_and_removed_lines() {
    let a = ["a", "b", "c", "d"];
    let b = ["a", "B", "c", "x", "d", "e"];
    let h = line_hunks(&a, &b).unwrap();
    assert_eq!(h, vec![LineHunk { old: 1..2, new: 1..2 }, LineHunk { old: 3..3, new: 3..4 }, LineHunk { old: 4..4, new: 5..6 }]);
    let gone = line_hunks(&["a", "b", "c"], &["a", "c"]).unwrap();
    assert_eq!(gone, vec![LineHunk { old: 1..2, new: 1..1 }]);
    assert!(line_hunks(&a, &a).unwrap().is_empty());
}

#[test]
fn line_hunks_handle_big_files_with_a_small_edit() {
    let a: Vec<String> = (0..5000).map(|i| format!("line {i}")).collect();
    let mut b = a.clone();
    b[2500] = "changed".into();
    let (a, b): (Vec<&str>, Vec<&str>) = (a.iter().map(String::as_str).collect(), b.iter().map(String::as_str).collect());
    assert_eq!(line_hunks(&a, &b).unwrap(), vec![LineHunk { old: 2500..2501, new: 2500..2501 }]);
}
