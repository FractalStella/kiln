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

/// QA-0273: a click on the square after one on the ring changed the hue, because the last press still counted.
#[test]
fn each_press_takes_the_part_under_it() {
    let ctx = egui::Context::default();
    let mut hsv = [0.0, 0.5, 0.5];
    let mut middle = Pos2::ZERO;
    let mut frame = |hsv: &mut Hsv, events: Vec<egui::Event>| {
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0)));
        let _ = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| {
            middle = ui.next_widget_position();
            wheel(ui, hsv, Shape::Square, 200.0);
        });
        middle
    };
    let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut hsv, vec![]);
    let corner = frame(&mut hsv, vec![]);
    let centre = pos2(corner.x + 100.0, corner.y.max(0.0) + 100.0);
    let up = centre - vec2(0.0, 95.0);
    let mut click = |hsv: &mut Hsv, at: Pos2| {
        frame(hsv, vec![egui::Event::PointerMoved(at)]);
        frame(hsv, vec![button(at, true)]);
        frame(hsv, vec![]);
        frame(hsv, vec![button(at, false)]);
    };
    click(&mut hsv, up);
    let hue = hsv[0];
    assert!((hue - 0.25).abs() < 0.05, "the ring sets the hue: {hue}");
    click(&mut hsv, centre + vec2(30.0, 30.0));
    assert_eq!(hsv[0], hue, "the square leaves it");
    assert!(hsv[1] > 0.6 && hsv[2] < 0.4, "and sets the shade: {hsv:?}");
}
