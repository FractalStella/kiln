use super::*;

#[test]
fn undo_redo_and_cap() {
    let mut doc = 0;
    let mut h = History::new(doc, 2);
    for n in 1..=3 {
        doc = n;
        assert!(h.observe(&doc));
        assert!(!h.observe(&doc));
    }
    assert!(h.step(&mut doc, false) && doc == 2);
    assert!(h.step(&mut doc, false) && doc == 1);
    assert!(!h.step(&mut doc, false));
    assert!(h.step(&mut doc, true) && doc == 2);
    doc = 9;
    h.observe(&doc);
    assert!(!h.step(&mut doc, true));
}

struct Add(i32);
impl Step<Vec<i32>> for Add {
    fn undo(&mut self, doc: &mut Vec<i32>) {
        doc.pop();
    }
    fn redo(&mut self, doc: &mut Vec<i32>) {
        doc.push(self.0);
    }
    fn name(&self) -> &str {
        "Add"
    }
    fn bytes(&self) -> usize {
        4
    }
}

#[test]
fn steps_undo_redo_and_limits() {
    let mut doc = vec![];
    let mut s = Steps::new(2, 1 << 20);
    for n in [1, 2, 3] {
        doc.push(n);
        s.record(Add(n));
    }
    assert!(s.undo(&mut doc) && s.undo(&mut doc));
    assert!(!s.undo(&mut doc), "only two steps are kept");
    assert_eq!(doc, [1]);
    assert_eq!(s.redo_name(), Some("Add"));
    assert!(s.redo(&mut doc));
    assert_eq!(doc, [1, 2]);
    doc.push(9);
    s.record(Snapshot { name: "Paste".into(), before: vec![1, 2], after: vec![1, 2, 9], size: 12 });
    assert!(!s.redo(&mut doc), "recording clears redo");
    assert_eq!(s.undo_name(), Some("Paste"));
    assert!(s.undo(&mut doc));
    assert_eq!(doc, [1, 2]);
    // 3 records, 2 undos, 1 redo, 1 record, 1 undo; a failed undo or redo is no change.
    assert_eq!(s.revision(), 8);
}
