use super::*;

#[test]
fn edits_keep_the_points_sorted_by_x() {
    let mut pts = vec![[0.0, 0.0], [255.0, 255.0]];
    apply(&mut pts, Edit::Add([100.0, 40.0]));
    assert_eq!(pts[1], [100.0, 40.0]);
    apply(&mut pts, Edit::Move(1, [120.0, 60.0]));
    assert_eq!(pts[1], [120.0, 60.0]);
    apply(&mut pts, Edit::Delete(1));
    apply(&mut pts, Edit::Delete(9));
    assert_eq!(pts.len(), 2);
}

#[test]
fn kept_ends_and_the_last_points_stay() {
    assert!(!removable(0, 3, 1, true));
    assert!(!removable(2, 3, 1, true));
    assert!(removable(1, 3, 1, true));
    assert!(removable(0, 2, 1, false));
    assert!(!removable(0, 1, 1, false));
}
