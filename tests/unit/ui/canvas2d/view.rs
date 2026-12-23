use super::*;
use eframe::egui::{Rect, pos2, vec2};

fn rect() -> Rect {
    Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 300.0))
}

#[test]
fn screen_and_image_round_trip() {
    for a in [Anchor::Center, Anchor::TopLeft] {
        let mut v = View2D::new(a, 3.0, 0.1, 50.0);
        v.pan = vec2(17.0, -9.0);
        let size = vec2(64.0, 32.0);
        let s = v.to_screen(rect(), size, vec2(10.0, 20.0));
        let back = v.to_image(rect(), size, s);
        assert!((back - vec2(10.0, 20.0)).length() < 1e-3);
    }
}

#[test]
fn zoom_keeps_the_point_under_the_cursor() {
    for a in [Anchor::Center, Anchor::TopLeft] {
        let mut v = View2D::new(a, 2.0, 0.1, 50.0);
        let size = vec2(64.0, 64.0);
        let at = pos2(250.0, 200.0);
        let before = v.to_image(rect(), size, at);
        v.set_zoom(rect(), at, 7.0);
        assert!((v.to_image(rect(), size, at) - before).length() < 1e-3);
    }
}

#[test]
fn zoom_is_clamped() {
    let mut v = View2D::new(Anchor::Center, 2.0, 1.0, 8.0);
    v.set_zoom(rect(), rect().center(), 100.0);
    assert_eq!(v.zoom, 8.0);
    v.set_zoom(rect(), rect().center(), 0.001);
    assert_eq!(v.zoom, 1.0);
}

#[test]
fn fit_centres_and_fills() {
    let mut v = View2D::new(Anchor::Center, 1.0, 0.02, 40.0);
    v.pan = vec2(30.0, 30.0);
    v.fit(rect(), vec2(100.0, 100.0), 0.0);
    assert_eq!(v.pan, vec2(0.0, 0.0));
    assert!((v.zoom - 3.0).abs() < 1e-4);
}

#[test]
fn snapped_fit_uses_whole_numbers() {
    let mut v = View2D::new(Anchor::Center, 1.0, 1.0, 64.0);
    v.snap_zoom = true;
    v.fit(rect(), vec2(64.0, 64.0), 0.0);
    assert_eq!(v.zoom, 4.0);
}

#[test]
fn texel_under_screen_point() {
    let v = View2D::new(Anchor::TopLeft, 4.0, 1.0, 64.0);
    assert_eq!(v.to_texel(rect(), vec2(10.0, 10.0), pos2(100.0 + 9.0, 50.0 + 4.5)), (2, 1));
}

#[test]
fn ruler_steps_grow_as_zoom_falls() {
    assert!(nice_step(0.1) > nice_step(1.0));
    assert!(nice_step(32.0) <= 5.0);
    assert_eq!(nice_step(1.0), 100.0);
}

#[test]
fn ruler_ticks_follow_origin_and_scale() {
    let t = ruler_ticks(0.0, 300.0, 100.0, 1.0);
    assert!(t.contains(&(100.0, 0)));
    assert!(t.contains(&(200.0, 100)));
    assert!(t.iter().all(|(at, _)| (0.0..=300.0).contains(at)));
    assert!(t.iter().any(|(_, v)| *v < 0));
}

#[test]
fn mirrored_ruler_counts_leftwards() {
    let t = ruler_ticks(0.0, 400.0, 400.0, -2.0);
    assert!(t.contains(&(400.0, 0)));
    let at = t.iter().find(|(_, v)| *v == 50).map(|(a, _)| *a);
    assert_eq!(at, Some(300.0));
}

#[test]
fn ruler_without_scale_has_no_ticks() {
    assert!(ruler_ticks(0.0, 100.0, 0.0, 0.0).is_empty());
    assert!(ruler_ticks(100.0, 0.0, 0.0, 1.0).is_empty());
}

#[test]
fn a_part_that_runs_past_the_content_is_shown_whole() {
    let rect = Rect::from_min_size(pos2(50.0, 20.0), vec2(300.0, 200.0));
    let (size, part) = (vec2(64.0, 64.0), Rect::from_min_max(pos2(-10.0, 0.0), pos2(128.0, 64.0)));
    for anchor in [Anchor::Center, Anchor::TopLeft] {
        let mut v = View2D::new(anchor, 1.0, 0.01, 64.0);
        v.fit_part(rect, size, part, 8.0);
        let drawn = Rect::from_two_pos(v.to_screen(rect, size, part.min.to_vec2()), v.to_screen(rect, size, part.max.to_vec2()));
        assert!(rect.shrink(7.9).contains_rect(drawn), "{drawn:?}");
        assert!((drawn.center() - rect.center()).length() < 0.01, "{drawn:?}");
    }
}
