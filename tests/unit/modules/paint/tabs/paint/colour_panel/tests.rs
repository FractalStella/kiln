use super::*;

#[test]
fn the_wheel_fills_the_dock_width_in_a_tall_dock() {
    assert_eq!(wheel_size(244.0, 900.0), 244.0);
    assert_eq!(wheel_size(500.0, 900.0), 500.0);
}

#[test]
fn a_short_dock_shrinks_the_wheel_so_what_is_under_it_still_shows() {
    assert_eq!(wheel_size(328.0, 200.0 + UNDER_WHEEL[0]), 200.0);
}

#[test]
fn a_shorter_dock_ends_under_a_whole_row_of_swatches() {
    for height in [220.0, 240.0, 270.0, 300.0, 360.0] {
        let under = height - wheel_size(328.0, height);
        assert!(UNDER_WHEEL.iter().any(|u| (u - under).abs() < 0.5), "{height}: {under} under the wheel");
    }
}

#[test]
fn the_wheel_never_goes_under_its_least_size() {
    assert_eq!(wheel_size(60.0, 900.0), WHEEL_TIGHT);
    assert_eq!(wheel_size(328.0, 60.0), WHEEL_TIGHT);
    // The two least heights of the dock show exactly the wheel they promise.
    assert_eq!(wheel_size(328.0, least_body() - size::INSET * 2.0), WHEEL_MIN);
    assert_eq!(wheel_size(328.0, tight_body() - size::INSET * 2.0), WHEEL_TIGHT);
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
