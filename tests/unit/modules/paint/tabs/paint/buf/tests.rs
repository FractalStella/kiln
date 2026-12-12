use super::*;
#[test]
fn undo_redo_roundtrip() {
    let mut b = PixBuf::new(200, 100, vec![0; 200 * 100 * 4]);
    b.begin();
    b.put(5, 5, [1, 2, 3, 255]);
    b.put(150, 90, [9, 9, 9, 255]);
    assert!(b.end());
    b.begin();
    b.put(5, 5, [7, 7, 7, 255]);
    b.end();
    assert_eq!(b.get(5, 5), [7, 7, 7, 255]);
    assert!(b.undo());
    assert_eq!(b.get(5, 5), [1, 2, 3, 255]);
    assert!(b.undo());
    assert_eq!(b.get(150, 90), [0; 4]);
    assert!(b.redo());
    assert!(b.redo());
    assert_eq!(b.get(5, 5), [7, 7, 7, 255]);
    assert_eq!(b.get(150, 90), [9, 9, 9, 255]);
}
#[test]
fn revert_restores_and_keeps_stroke() {
    let mut b = PixBuf::new(64, 64, vec![0; 64 * 64 * 4]);
    b.begin();
    b.put(1, 1, [5; 4]);
    b.revert();
    assert_eq!(b.get(1, 1), [0; 4]);
    b.put(2, 2, [6; 4]);
    assert!(b.end());
    assert!(b.undo());
    assert_eq!(b.get(2, 2), [0; 4]);
}
#[test]
fn full_replace_undo() {
    let mut b = PixBuf::new(4, 4, vec![1; 64]);
    b.replace_all(2, 2, vec![2; 16]);
    assert_eq!((b.w, b.h), (2, 2));
    assert!(b.undo());
    assert_eq!((b.w, b.h, b.px[0]), (4, 4, 1));
    assert!(b.redo());
    assert_eq!(b.w, 2);
}
#[test]
fn drawn_area_is_the_box_around_visible_pixels() {
    let mut b = PixBuf::new(10, 8, vec![0; 10 * 8 * 4]);
    assert!(b.drawn_area().is_none());
    b.put(2, 3, [1, 1, 1, 255]);
    assert_eq!(b.drawn_area(), Some(Rect::new(2, 3, 1, 1)));
    b.put(6, 5, [1, 1, 1, 9]);
    assert_eq!(b.drawn_area(), Some(Rect::new(2, 3, 5, 3)));
}

/// QA-0138: under the alpha lock paint lands only where the layer has some, and keeps its see-through amount.
#[test]
fn alpha_lock_keeps_each_pixels_alpha() {
    let mut px = vec![0; 4 * 4 * 4];
    px[0..4].copy_from_slice(&[10, 10, 10, 128]);
    let mut b = PixBuf::new(4, 4, px);
    b.lock_alpha = true;
    b.begin();
    b.put(0, 0, [200, 0, 0, 255]);
    b.put(1, 0, [200, 0, 0, 255]);
    assert!(b.end());
    assert_eq!(b.get(0, 0), [200, 0, 0, 128]);
    assert_eq!(b.get(1, 0), [0; 4]);
    b.begin();
    b.put(0, 0, [0; 4]);
    b.end();
    assert_eq!(b.get(0, 0), [200, 0, 0, 128], "erasing under the lock leaves the pixel");
}
