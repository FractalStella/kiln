use super::*;

#[test]
fn the_wheel_fills_the_dock_width() {
    assert_eq!(wheel_size(244.0), 244.0);
    assert_eq!(wheel_size(500.0), 500.0);
}

#[test]
fn the_wheel_never_goes_under_its_least_size() {
    assert_eq!(wheel_size(60.0), WHEEL_MIN);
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
