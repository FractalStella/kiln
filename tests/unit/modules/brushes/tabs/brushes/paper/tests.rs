use super::*;

#[test]
fn the_paper_fills_a_narrow_area_and_keeps_its_shape_in_a_wide_one() {
    // The work area at 1024 by 700, and at 1600 by 900.
    let shown = |width: f32, room: f32| paper_h(width, room) as f32 * width / CW as f32;
    let (narrow, wide) = (shown(440.0, 520.0), shown(1000.0, 760.0));
    assert!(narrow <= 520.0 && narrow > 520.0 - CH_STEP, "{narrow}");
    assert!(wide <= 760.0 && wide > 760.0 - 2.0 * CH_STEP, "{wide}");
    assert_eq!(paper_h(900.0, 0.0), CH_LEAST);
    assert_eq!(paper_h(0.0, 900.0), CH_MOST);
}

#[test]
fn every_sample_stroke_stays_on_the_paper() {
    for (w, h) in [(CW as f32, CH_LEAST as f32), (CW as f32, CH_MOST as f32)] {
        let all = samples(w, h);
        assert!(all.iter().any(|s| s.second) && all.iter().any(|s| !s.second), "both colours show");
        for p in all.iter().flat_map(|s| &s.points) {
            assert!((0.0..=w).contains(&p.x) && (0.0..=h).contains(&p.y), "{} {}", p.x, p.y);
        }
    }
}

#[test]
fn the_stamps_of_the_samples_end_stroke_by_stroke() {
    let b = crate::gfx::brush::kiln::default_brush();
    let look = Look { main: [0.0; 3], second: [1.0, 0.0, 0.0], bg: 0 };
    let (dabs, ends) = plan(&b, CW as f32, CH_LEAST as f32, 1.0, &look);
    assert_eq!(ends.len(), samples(CW as f32, CH_LEAST as f32).len());
    assert!(ends.windows(2).all(|e| e[0] < e[1]));
    assert_eq!(ends.last(), Some(&dabs.len()));
}
