use super::*;

#[test]
fn fit_keeps_the_whole_picture_inside() {
    let area = ERect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    let (r, tiles) = place(area, 640.0, 360.0, Scale::Fit, false, 1.0);
    assert!(area.expand(0.01).contains_rect(r));
    assert_eq!(tiles, vec2(1.0, 1.0));
    assert!((r.width() - 300.0).abs() < 0.01);
}

#[test]
fn one_x_draws_a_pixel_per_screen_pixel() {
    let area = ERect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    let (r, _) = place(area, 64.0, 32.0, Scale::One, false, 1.0);
    assert_eq!(r.size(), vec2(64.0, 32.0));
    assert_eq!(r.center(), area.center());
    let (r, _) = place(area, 64.0, 32.0, Scale::Two, false, 1.0);
    assert_eq!(r.size(), vec2(128.0, 64.0));
    let (r, _) = place(area, 64.0, 32.0, Scale::One, false, 2.0);
    assert_eq!(r.size(), vec2(32.0, 16.0), "half the points where a point is two screen pixels");
}

#[test]
fn tiled_fills_the_area_with_copies() {
    let area = ERect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    let (r, tiles) = place(area, 50.0, 50.0, Scale::One, true, 1.0);
    assert_eq!(r, area);
    assert_eq!(tiles, vec2(6.0, 4.0));
    let (_, tiles) = place(area, 600.0, 400.0, Scale::Fit, true, 1.0);
    assert!((tiles.x - 3.0).abs() < 0.01 && (tiles.y - 3.0).abs() < 0.01);
}
