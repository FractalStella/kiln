use super::*;

#[test]
fn shelf_packing_never_overlaps_or_leaves_the_page() {
    let sizes: Vec<(String, u32, u32)> = (0..30).map(|i| (format!("s{i}"), 40 + (i * 7) % 60, 30 + (i * 13) % 70)).collect();
    let placed = shelf_pack(&sizes, 256, 2).unwrap();
    assert_eq!(placed.len(), 30);
    for (i, a) in placed.iter().enumerate() {
        assert!(a.x + a.w <= 256 && a.y + a.h <= 256);
        for b in &placed[i + 1..] {
            if a.page == b.page {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?}");
            }
        }
    }
    assert!(placed.iter().map(|p| p.page).max().unwrap() >= 1);
    assert!(shelf_pack(&[("big".into(), 300, 10)], 256, 2).is_err());
}
