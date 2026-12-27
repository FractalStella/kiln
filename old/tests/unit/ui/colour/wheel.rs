use super::*;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn colours_go_to_hsv_and_back() {
    for c in [[255, 0, 0], [12, 200, 90], [128, 128, 128], [0, 0, 0], [255, 255, 255]] {
        assert_eq!(rgb_from_hsv(hsv_from_rgb(c)), c);
    }
}

#[test]
fn the_ring_reads_hue_anticlockwise_from_the_right() {
    let lay = Layout::new(pos2(100.0, 100.0), 200.0);
    assert!(close(lay.hue_at(pos2(190.0, 100.0)), 0.0));
    assert!(close(lay.hue_at(pos2(100.0, 10.0)), 0.25), "up is a quarter turn");
    assert!(close(lay.hue_at(pos2(10.0, 100.0)), 0.5));
}

#[test]
fn a_shade_put_in_a_shape_reads_back_the_same() {
    let lay = Layout::new(pos2(50.0, 50.0), 100.0);
    for shape in [Shape::Square, Shape::Triangle] {
        for (s, v) in [(0.0, 1.0), (1.0, 1.0), (0.5, 0.5), (0.3, 0.8), (1.0, 0.2)] {
            let (s2, v2) = lay.sv_at(shape, lay.sv_point(shape, s, v));
            assert!(close(s, s2) && close(v, v2), "{shape:?} {s},{v} came back as {s2},{v2}");
        }
    }
}

#[test]
fn points_outside_a_shape_are_held_on_its_edge() {
    let lay = Layout::new(pos2(50.0, 50.0), 100.0);
    for shape in [Shape::Square, Shape::Triangle] {
        let (s, v) = lay.sv_at(shape, pos2(-500.0, 900.0));
        assert!((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&v), "{shape:?}");
    }
    let [_, white, black] = [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|t| lay.ring_point(t, lay.shape_radius));
    assert!(close(lay.sv_at(Shape::Triangle, white).1, 1.0) && close(lay.sv_at(Shape::Triangle, white).0, 0.0));
    assert!(close(lay.sv_at(Shape::Triangle, black).1, 0.0));
}

#[test]
fn a_grey_picked_elsewhere_keeps_the_hue() {
    let mut hsv = [0.6, 1.0, 1.0];
    follow(&mut hsv, [128, 128, 128]);
    assert_eq!(hsv[0], 0.6);
    assert_eq!(rgb_from_hsv(hsv), [128, 128, 128]);
    follow(&mut hsv, [255, 0, 0]);
    assert_eq!(rgb_from_hsv(hsv), [255, 0, 0]);
}
