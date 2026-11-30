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
        for app in [CSP, PS, PC] {
            let px = render(app, &b, 160, 80, &look);
            assert_eq!(px.len(), 160 * 80 * 4);
            assert!(px.chunks_exact(4).any(|c| c[0] < 200), "{n} drew nothing in app {app}");
        }
    }
}
