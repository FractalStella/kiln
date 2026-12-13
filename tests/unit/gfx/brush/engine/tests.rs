use super::*;
#[test]
fn a_hand_drawn_stroke_paints_where_it_was_drawn() {
    let look = Look { main: [0.0, 0.0, 0.0], second: [1.0, 0.0, 0.0], bg: 0 };
    let b = super::super::model::preset("Inking pen");
    let stroke: Vec<Pt> = (0..40).map(|i| Pt { x: 20.0 + i as f32 * 2.0, y: 20.0, p: 0.8, tilt: 0.0, az: 0.0, speed: 0.4 }).collect();
    let dabs = plan_strokes(CSP, &b, 160.0, 80.0, 0.4, &look, &[stroke]);
    assert_eq!(dabs.len(), 1);
    assert!(!dabs[0].is_empty());
    let pics = Pics { tip: b.mask(0), grain: b.mask(1), dual: b.mask(2) };
    let mut buf = Buf::new(160, 80);
    paint(CSP, &b, &pics, &mut buf, &dabs[0]);
    let px = compose(CSP, &b, std::slice::from_ref(&buf), &look, &[true], 0.4);
    let dark = |x: usize, y: usize| px[(y * 160 + x) * 4] < 150;
    assert!(dark(60, 20) && !dark(60, 60));
}
#[test]
fn every_preset_paints_in_every_app() {
    let look = Look { main: [0.1, 0.1, 0.3], second: [0.9, 0.3, 0.2], bg: 0 };
    for n in super::super::model::PRESETS {
        let b = super::super::model::preset(n);
        for app in [CSP, PS, PC, KILN] {
            let px = render(app, &b, 160, 80, &look);
            assert_eq!(px.len(), 160 * 80 * 4);
            assert!(px.chunks_exact(4).any(|c| c[0] < 200), "{n} drew nothing in app {app}");
        }
    }
}

#[test]
fn a_small_kiln_tip_covers_its_true_area() {
    // QA-0008: one sample per pixel made small dabs stepped; 4 × 4 samples give the area.
    for radius in [0.6f32, 1.2, 2.0] {
        let mut sum = 0.0;
        for y in -4..=4 {
            for x in -4..=4 {
                sum += tip_cover(x as f32 + 0.3, y as f32 + 0.1, radius, 1.0, 0.0, 1.0);
            }
        }
        let area = std::f32::consts::PI * radius * radius;
        assert!((sum - area).abs() < area * 0.15, "radius {radius}: covered {sum}, area {area}");
    }
}

#[test]
fn a_flat_kiln_tip_is_thin_across_its_angle() {
    assert!(tip_cover(6.0, 0.0, 8.0, 0.25, 0.0, 1.0) > 0.9, "long along its angle");
    assert_eq!(tip_cover(0.0, 4.0, 8.0, 0.25, 0.0, 1.0), 0.0, "thin across it");
    assert!(tip_cover(0.0, 6.0, 8.0, 0.25, std::f32::consts::FRAC_PI_2, 1.0) > 0.9);
}

#[test]
fn kiln_paint_draws_every_preset_too() {
    let look = Look { main: [0.1, 0.1, 0.3], second: [0.9, 0.3, 0.2], bg: 0 };
    for b in super::super::kiln::builtins() {
        // Smudge and Blur carry no paint of their own: over a flat preview paper they lay down only the paper.
        if b.on(KILN, "wet_on") && b.num(KILN, "wet_load") == 0.0 {
            continue;
        }
        let px = render(KILN, b, 160, 80, &look);
        assert!(px.chunks_exact(4).any(|c| c[0] < 200), "{} drew nothing in Kiln Paint", b.name);
    }
}

#[test]
fn a_direction_turns_the_short_way_round() {
    use std::f32::consts::PI;
    assert!((turn(PI * 1.9) + PI * 0.1).abs() < 1e-4);
    assert!((turn(-PI * 1.5) - PI * 0.5).abs() < 1e-4);
    assert!((turn(0.3) - 0.3).abs() < 1e-6);
}

#[test]
fn a_tip_outline_follows_the_tip_shape() {
    let mut b = super::super::model::preset("Inking pen");
    b.vals.set("tip_kind", 0.0);
    b.pics[0].builtin = "Square".into();
    let far = |b: &super::super::model::Brush| b.tip_outline().iter().map(|p| (p.0 * p.0 + p.1 * p.1).sqrt()).fold(0.0_f32, f32::max);
    assert!(far(&b) > 1.2, "a square tip reaches its corners");
    b.pics[0].builtin = "Round".into();
    assert!(far(&b) < 1.1, "a round tip stays on the circle");
}
