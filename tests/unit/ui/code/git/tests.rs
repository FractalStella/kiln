use super::*;

#[test]
fn edits_become_gutter_marks() {
    let head = "a\nb\nc\nd\n";
    let now = "a\nB\nc\nnew\nd\n";
    let m = line_marks(head, now);
    assert_eq!(m.get(&1), Some(&CHANGED));
    assert_eq!(m.get(&3), Some(&ADDED));
    assert_eq!(m.get(&0), None);
    let gone = line_marks(head, "a\nd\n");
    assert!(gone.values().any(|k| *k == REMOVED));
    assert!(line_marks(head, head).is_empty());
}

#[test]
fn ages_read_plainly() {
    assert_eq!(ago(100, 110), "just now");
    assert_eq!(ago(0, 7200), "2 h ago");
    assert_eq!(ago(0, 86400 * 3), "3 days ago");
}
