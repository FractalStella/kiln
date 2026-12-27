use super::*;
use eframe::egui::vec2;

#[test]
fn the_point_under_the_anchor_stays_put() {
    let (pan, at) = (vec2(30.0, -12.0), vec2(200.0, 90.0));
    let under = (at - pan) / 2.0;
    let moved = zoom_about(pan, at, 2.0, 5.0);
    assert!((moved + under * 5.0 - at).length() < 1e-3);
}
