use super::*;

#[test]
fn the_wheel_fills_the_dock_width_when_there_is_room() {
    assert_eq!(wheel_size(244.0, 900.0), 244.0);
}

#[test]
fn a_short_dock_shrinks_the_wheel_to_keep_the_rows_under_it() {
    let w = wheel_size(244.0, 300.0);
    assert!(w < 244.0 && w >= WHEEL_MIN);
    assert_eq!(w, 300.0 - BELOW_WHEEL);
    // Never under the least size, and never wider than the dock.
    assert_eq!(wheel_size(244.0, 50.0), WHEEL_MIN);
    assert_eq!(wheel_size(60.0, 900.0), 60.0);
}

#[test]
fn palette_swatches_fill_each_row_with_whole_swatches() {
    for width in [180.0, 244.0, 300.0, 404.0] {
        let s = palette_swatch_size(width);
        let cols = ((width + PALETTE_GAP) / (s + PALETTE_GAP)).floor();
        let used = cols * s + (cols - 1.0) * PALETTE_GAP;
        assert!(used <= width && width - used < s + PALETTE_GAP, "{width}: {s}");
        assert!((s - PALETTE_SWATCH).abs() < PALETTE_SWATCH * 0.5, "{width}: {s}");
    }
}
