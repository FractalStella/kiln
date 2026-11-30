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
