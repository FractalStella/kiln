use super::*;

fn st(at: f32, c: [u8; 4]) -> Stop {
    Stop { at, col: c }
}

#[test]
fn linear_runs_along_the_drag_and_clamps() {
    let d = (10.0, 0.0);
    assert_eq!(param(Shape::Linear, d, (0.0, 5.0)), 0.0);
    assert!((param(Shape::Linear, d, (5.0, 9.0)) - 0.5).abs() < 1e-5);
    assert_eq!(param(Shape::Linear, d, (30.0, 0.0)), 1.0);
    assert_eq!(param(Shape::Linear, d, (-4.0, 0.0)), 0.0);
}

#[test]
fn radial_reflected_and_diamond_are_symmetric_round_the_start() {
    let d = (10.0, 0.0);
    assert!((param(Shape::Radial, d, (0.0, 5.0)) - 0.5).abs() < 1e-5);
    assert!((param(Shape::Radial, d, (-5.0, 0.0)) - 0.5).abs() < 1e-5);
    assert!((param(Shape::Reflected, d, (-5.0, 7.0)) - 0.5).abs() < 1e-5);
    assert!((param(Shape::Diamond, d, (3.0, 2.0)) - 0.5).abs() < 1e-5);
    assert!((param(Shape::Diamond, d, (-3.0, -2.0)) - 0.5).abs() < 1e-5);
}

#[test]
fn angle_sweeps_from_the_drag_direction() {
    let d = (10.0, 0.0);
    assert!(param(Shape::Angle, d, (5.0, 0.0)) < 0.01);
    assert!((param(Shape::Angle, d, (0.0, 5.0)) - 0.25).abs() < 1e-5);
    assert!((param(Shape::Angle, d, (-5.0, 0.0)) - 0.5).abs() < 1e-5);
}

#[test]
fn stops_are_sorted_and_sampled_between_neighbours() {
    let s = tidy(&[st(1.0, [0, 0, 255, 255]), st(0.0, [255, 0, 0, 255]), st(0.5, [0, 255, 0, 255])], ([0; 4], [0; 4]));
    assert_eq!(s[0].at, 0.0);
    assert_eq!(sample(&s, 0.5), [0, 255, 0, 255]);
    assert_eq!(sample(&s, 0.0), [255, 0, 0, 255]);
    assert_eq!(sample(&s, 1.0), [0, 0, 255, 255]);
    let mid = sample(&s, 0.25);
    assert!(mid[0] > 100 && mid[1] > 100 && mid[2] == 0);
}

#[test]
fn ends_hold_outside_the_first_and_last_stop() {
    let s = vec![st(0.25, [10, 20, 30, 255]), st(0.75, [200, 100, 50, 255])];
    assert_eq!(sample(&s, 0.0), [10, 20, 30, 255]);
    assert_eq!(sample(&s, 1.0), [200, 100, 50, 255]);
}

#[test]
fn fewer_than_two_stops_fall_back_to_the_pair() {
    let s = tidy(&[], ([1, 2, 3, 255], [4, 5, 6, 255]));
    assert_eq!(s.len(), 2);
    assert_eq!(s[1].col, [4, 5, 6, 255]);
}

#[test]
fn presets_are_sorted_and_span_the_ramp() {
    for (_, set) in presets() {
        assert!(set.len() >= 2);
        assert_eq!(set[0].at, 0.0);
        assert_eq!(set[set.len() - 1].at, 1.0);
        assert!(set.windows(2).all(|w| w[0].at <= w[1].at));
    }
}

/// The fine dither keeps the ends exact and only moves a value between two steps to one of them.
#[test]
fn noise_keeps_the_ends_and_stays_between_steps() {
    let (a, b) = ([0, 0, 0, 255], [10, 10, 10, 255]);
    assert_eq!(mix_noisy(a, b, 0.0, 0.49), a);
    assert_eq!(mix_noisy(a, b, 1.0, -0.49), b);
    // 10 * 0.25 = 2.5: noise picks 2 or 3, never further.
    assert_eq!(mix_noisy(a, b, 0.25, -0.4)[0], 2);
    assert_eq!(mix_noisy(a, b, 0.25, 0.4)[0], 3);
    assert_eq!(mix(a, b, 0.5), [5, 5, 5, 255]);
}

/// The drag's lookup table gives what mixing per pixel gave, to within one level, and the ends exactly.
#[test]
fn the_ramp_table_matches_mixing_per_pixel() {
    let stops = tidy(&[st(0.0, [200, 40, 10, 255]), st(0.4, [0, 90, 255, 0]), st(1.0, [10, 10, 10, 255])], ([0; 4], [0; 4]));
    let ramp = Ramp::new(&stops);
    for i in 0..=200 {
        let t = i as f32 / 200.0;
        let (a, b, k) = segment(&stops, t);
        let (want, got) = (mix_noisy(a, b, k, 0.2), ramp.at(t, 0.2));
        for c in 0..4 {
            assert!((want[c] as i32 - got[c] as i32).abs() <= 1, "t {t}: {want:?} vs {got:?}");
        }
    }
    assert_eq!(ramp.at(0.0, 0.3), [200, 40, 10, 255]);
    assert_eq!(ramp.at(1.0, 0.3), [10, 10, 10, 255]);
}

/// A hard stop (two stops at one place) turns within one table step, and the ends stay exact.
#[test]
fn the_ramp_keeps_a_hard_stop_hard_to_one_step() {
    let ramp = Ramp::new(&tidy(
        &[st(0.0, [255, 0, 0, 255]), st(0.5, [255, 0, 0, 255]), st(0.5, [0, 0, 255, 255]), st(1.0, [0, 0, 255, 255])],
        ([0; 4], [0; 4]),
    ));
    assert_eq!(ramp.at(0.49, 0.0), [255, 0, 0, 255]);
    assert_eq!(ramp.at(0.51, 0.0), [0, 0, 255, 255]);
}

/// A pixel whose alpha rounds to nothing is fully clear, as the per-pixel mix gives it (not a faint colour).
#[test]
fn the_ramp_gives_clear_pixels_no_colour() {
    let stops = tidy(&[st(0.0, [200, 40, 10, 255]), st(0.4, [0, 90, 255, 0]), st(1.0, [10, 10, 10, 255])], ([0; 4], [0; 4]));
    assert_eq!(Ramp::new(&stops).at(0.4, 0.2), [0; 4]);
}
