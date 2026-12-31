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
#[test]
fn alpha_lock_keeps_alpha_and_clear_pixels() {
    let mut px = vec![0; 8 * 8 * 4];
    px[..4].copy_from_slice(&[10, 10, 10, 128]);
    let mut b = PixBuf::new(8, 8, px);
    b.lock_alpha = true;
    b.begin();
    b.put(0, 0, [200, 100, 50, 255]);
    b.put(3, 3, [200, 100, 50, 255]);
    b.keep_inside_guard();
    assert_eq!(b.get(0, 0), [200, 100, 50, 128]);
    assert_eq!(b.get(3, 3), [0; 4]);
    b.begin();
    b.put(0, 0, [0, 0, 0, 0]);
    b.end();
    assert_eq!(b.get(0, 0)[3], 128);
}
#[test]
fn paint_on_pen_press_is_guarded_after_a_frame_took_the_dirty_area() {
    let mut b = PixBuf::new(8, 8, vec![0; 8 * 8 * 4]);
    b.lock_alpha = true;
    b.begin();
    // Pen press paints (a shift-line), then a frame shows it and takes `dirty` before the next pen move.
    b.put(2, 2, [200, 100, 50, 255]);
    b.dirty = None;
    b.put(6, 6, [200, 100, 50, 255]);
    b.keep_inside_guard();
    assert_eq!(b.get(2, 2), [0; 4], "paint laid on pen press escaped the guard");
    assert_eq!(b.get(6, 6), [0; 4]);
    b.end();
}
#[test]
fn undo_budget_is_shared_by_the_canvas_buffers() {
    let stroke = |b: &mut PixBuf| {
        b.begin();
        b.put(0, 0, [1; 4]);
        b.end();
    };
    let tile = (TILE * TILE * 4) as usize;
    let mut a = PixBuf::new(64, 64, vec![0; 64 * 64 * 4]);
    let mut b = PixBuf::new(64, 64, vec![0; 64 * 64 * 4]);
    for _ in 0..3 {
        stroke(&mut a);
    }
    stroke(&mut b);
    fit_undo(&mut [&mut a, &mut b], 2 * tile);
    assert_eq!((a.undo_bytes, b.undo_bytes), (tile, tile), "the buffer holding the most gives up its oldest steps");
    fit_undo(&mut [&mut a, &mut b], 0);
    assert!(a.can_undo() && b.can_undo(), "each keeps its newest step");
}
#[test]
fn every_buffer_counts_versions_from_its_own_range() {
    let mut a = PixBuf::new(4, 4, vec![0; 64]);
    let b = PixBuf::new(4, 4, vec![0; 64]);
    assert_ne!(a.version, b.version, "a saved PNG is kept by version: two buffers never name the same one");
    let before = a.version;
    a.put(1, 1, [1; 4]);
    assert!(a.version > before && a.version < before + (1 << 40));
}

/// A selection two pixels wide, the first half selected and the second whole.
fn soft_edge() -> super::super::lasso::Shape {
    let mut values = vec![0; 64];
    (values[0], values[1]) = (128, 255);
    super::super::lasso::Shape::from_coverage(Rect::new(0, 0, 8, 8), values, 8, 8).unwrap()
}
#[test]
fn a_soft_selection_edge_lets_its_share_of_the_paint_through_once() {
    let mut b = PixBuf::new(8, 8, [0, 0, 0, 255].repeat(64));
    b.guard = Some(soft_edge());
    b.begin();
    b.put(0, 0, [200, 200, 200, 255]);
    b.keep_inside_guard();
    let once = b.get(0, 0);
    assert!(once[0].abs_diff(100) <= 1, "{once:?}");
    // The pen goes on elsewhere in the tile: the edge must not fade a little more each time.
    for x in 1..6 {
        b.put(x, 0, [200, 200, 200, 255]);
        b.keep_inside_guard();
    }
    assert_eq!(b.get(0, 0), once);
    b.put(0, 0, [200, 200, 200, 255]);
    b.end();
    assert_eq!(b.get(0, 0), once, "painted again in the same stroke, and once more as it ends");
    assert_eq!(b.get(1, 0), [200, 200, 200, 255]);
    assert_eq!(b.get(2, 0), [0, 0, 0, 255], "outside the selection");
}
#[test]
fn paint_at_a_soft_edge_over_nothing_keeps_its_colour() {
    let mut b = PixBuf::new(8, 8, vec![0; 256]);
    b.guard = Some(soft_edge());
    b.begin();
    b.put(0, 0, [200, 100, 50, 255]);
    b.end();
    assert_eq!(b.get(0, 0), [200, 100, 50, 128], "half there, not half black");
}
#[test]
fn locked_alpha_holds_at_a_soft_edge_too() {
    let mut b = PixBuf::new(8, 8, [0, 0, 0, 100].repeat(64));
    (b.guard, b.lock_alpha) = (Some(soft_edge()), true);
    b.begin();
    b.put(0, 0, [200, 200, 200, 255]);
    b.end();
    assert_eq!(b.get(0, 0)[3], 100);
}
#[test]
fn a_shape_drawn_again_at_a_soft_edge_takes_its_share_again() {
    let mut b = PixBuf::new(8, 8, [0, 0, 0, 255].repeat(64));
    b.guard = Some(soft_edge());
    b.begin();
    b.put(0, 0, [200, 200, 200, 255]);
    b.keep_inside_guard();
    let left = b.get(0, 0);
    b.revert();
    b.put(0, 0, left);
    b.end();
    assert!(b.get(0, 0)[0].abs_diff(50) <= 1, "the same colour as was left there, but painted anew: {:?}", b.get(0, 0));
}
#[test]
fn what_a_stroke_opens_is_kept_for_undo_and_known_as_changed() {
    use crate::gfx::brush::live::Canvas;
    let mut b = PixBuf::new(130, 100, vec![255; 130 * 100 * 4]);
    (b.dirty, b.px_dirty, b.unguarded) = (None, None, None);
    b.begin();
    let before = b.version;
    let px = b.open(&[(3, 5, 4, 6), (70, 90, 71, 90)]);
    for (x, y) in [(3, 5), (4, 6), (71, 90)] {
        px[y * 130 + x] = [x as u8, y as u8, 9, 255];
    }
    assert_eq!(b.get(71, 90), [71, 90, 9, 255]);
    let changed = Some(Rect::new(3, 5, 69, 86));
    assert_eq!((b.dirty, b.px_dirty, b.unguarded), (changed, changed, changed));
    assert!(b.version > before);
    b.revert();
    assert!(b.px.iter().all(|v| *v == 255), "undo has every tile that was painted");
}

#[test]
fn a_part_replaced_in_two_goes_is_one_step() {
    let mut b = PixBuf::new(300, 300, vec![0; 300 * 300 * 4]);
    b.replace_rect(Rect::new(10, 10, 2, 1), &[9; 8], false);
    b.replace_rect(Rect::new(200, 250, 1, 1), &[7; 4], true);
    assert_eq!((b.get(11, 10), b.get(200, 250), b.undo_len()), ([9; 4], [7; 4], 1));
    assert!(b.undo());
    assert!(b.px.iter().all(|v| *v == 0));
    assert!(b.redo());
    assert_eq!((b.get(10, 10), b.get(200, 250)), ([9; 4], [7; 4]));
}
