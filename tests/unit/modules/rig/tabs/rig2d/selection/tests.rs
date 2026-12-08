use super::*;
#[test]
fn toggle_adds_and_removes() {
    let mut v = vec![1, 2];
    assert!(toggle_in(&mut v, 3));
    assert_eq!(v, vec![1, 2, 3]);
    assert!(!toggle_in(&mut v, 2));
    assert_eq!(v, vec![1, 3]);
}
#[test]
fn range_either_direction() {
    let o = [10, 20, 30, 40, 50];
    assert_eq!(range_between(&o, 20, 40), vec![20, 30, 40]);
    assert_eq!(range_between(&o, 40, 20), vec![20, 30, 40]);
    assert_eq!(range_between(&o, 99, 30), vec![30]);
}
#[test]
fn top_level_drops_descendants() {
    let parent = |i: usize| match i {
        2 => Some(1),
        3 => Some(2),
        _ => None,
    };
    assert_eq!(top_level(&[1, 2, 3, 4], parent), vec![1, 4]);
    assert_eq!(top_level(&[3, 2], parent), vec![2]);
    assert_eq!(top_level(&[3], parent), vec![3]);
}
#[test]
fn segment_rect() {
    let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0));
    assert!(seg_hits_rect(pos2(-5.0, 5.0), pos2(15.0, 5.0), r));
    assert!(seg_hits_rect(pos2(2.0, 2.0), pos2(3.0, 3.0), r));
    assert!(!seg_hits_rect(pos2(-5.0, -5.0), pos2(-1.0, 20.0), r));
    assert!(!seg_hits_rect(pos2(11.0, 0.0), pos2(20.0, 10.0), r));
    assert!(seg_hits_rect(pos2(-2.0, 8.0), pos2(8.0, -2.0), r));
}
#[test]
fn rotate_about_pivot() {
    let p = rot_about([2.0, 0.0], [1.0, 0.0], 90.0);
    assert!((p[0] - 1.0).abs() < 1e-5 && (p[1] - 1.0).abs() < 1e-5);
    let q = rot_about([5.0, 5.0], [5.0, 5.0], 77.0);
    assert!((q[0] - 5.0).abs() < 1e-5 && (q[1] - 5.0).abs() < 1e-5);
}
#[test]
fn bounds_union() {
    let b = bounds_of([pos2(3.0, 4.0), pos2(-1.0, 9.0), pos2(2.0, 0.0)].into_iter()).unwrap();
    assert_eq!((b.min, b.max), (pos2(-1.0, 0.0), pos2(3.0, 9.0)));
    assert!(bounds_of(std::iter::empty()).is_none());
}
#[test]
fn locks_roundtrip_in_ext_json() {
    let mut e = ext::Ext::default();
    e.locked.insert(3);
    e.locked.insert(1);
    e.locked_bones.insert(7);
    let s = serde_json::to_string(&e).unwrap();
    let b: ext::Ext = serde_json::from_str(&s).unwrap();
    assert!(b.locked.contains(&1) && b.locked.contains(&3) && b.locked_bones.contains(&7));
    let old: ext::Ext = serde_json::from_str("{}").unwrap();
    assert!(old.locked.is_empty());
}
