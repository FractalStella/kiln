use super::transport::{key_after, key_before};
use super::*;

/// 2 seconds at 24 fps over 960 pixels: 20 pixels a frame.
fn axis() -> Axis {
    Axis { left: 100.0, right: 1060.0, start: 0.0, scale: 480.0, length: 2.0, fps: 24.0 }
}

#[test]
fn pixels_and_times_go_both_ways() {
    let a = axis();
    assert_eq!(a.x(1.0), 580.0);
    assert_eq!(a.at(580.0), 1.0);
    assert_eq!(a.time(5000.0), 2.0, "kept inside the clip");
    assert_eq!(a.time(0.0), 0.0);
    assert_eq!(a.frame(a.snap(0.51)), 12);
    assert_eq!(Axis { length: 0.99, ..a }.snap(0.99), 0.99, "never past a length that is not on a frame");
}

#[test]
fn the_ruler_counts_in_parts_of_a_second() {
    assert_eq!(axis().steps(), (3, 1), "24 fps, 20 pixels a frame");
    let far = Axis { scale: 30.0, ..axis() };
    assert_eq!(far.steps(), (48, 8), "two seconds apart, a dot each third of a second: 10 pixels is room enough");
    let (label, dot) = Axis { scale: 0.01, ..axis() }.steps();
    assert!(label > 0 && dot > 0 && label % dot == 0);
}

#[test]
fn the_whole_clip_fits_until_it_is_zoomed() {
    let mut view = View::default();
    let a = view.axis(100.0, 1060.0, 2.0, 24.0);
    assert_eq!((a.x(0.0), a.x(2.0)), (100.0, 1060.0));
    view.zoom_at(2.0, &a, 340.0);
    let b = view.axis(100.0, 1060.0, 2.0, 24.0);
    assert!((b.at(340.0) - a.at(340.0)).abs() < 1e-4, "the time under the pointer stays");
    assert_eq!(b.scale, 2.0 * a.scale);
    view.zoom_at(1e9, &b, 340.0);
    let c = view.axis(100.0, 1060.0, 2.0, 24.0);
    assert!(c.scale / c.fps <= 60.5, "a frame never fills the screen: {}", c.scale / c.fps);
    view.fit();
    assert_eq!(view.axis(100.0, 1060.0, 2.0, 24.0), a);
}

#[test]
fn an_empty_clip_is_no_trouble() {
    let a = View::default().axis(10.0, 5.0, 0.0, 0.0);
    assert!(a.scale.is_finite() && a.x(0.0).is_finite());
    assert_eq!(a.time(400.0), 0.0);
}

#[test]
fn the_key_buttons_go_to_the_neighbour() {
    let keys = [0.0, 0.5, 1.0];
    assert_eq!(key_before(&keys, 0.5), Some(0.0));
    assert_eq!(key_after(&keys, 0.5), Some(1.0));
    assert_eq!(key_before(&keys, 0.0), None);
    assert_eq!(key_after(&keys, 1.0), None);
}
