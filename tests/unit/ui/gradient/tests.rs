use super::*;

fn st(at: f32, c: [u8; 4]) -> Stop {
    Stop { at, col: c }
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
    for &(name, cols) in sets::SETS.iter().flat_map(|(_, ramps)| ramps.iter()) {
        let set = sets::stops(cols);
        assert!(set.len() >= 2, "{name}");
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

#[test]
fn edits_change_the_stops() {
    let mut s = two([0, 0, 0], [200, 200, 200]);
    apply(&mut s, Edit::Add(0.5));
    assert_eq!(s[2], st(0.5, [100, 100, 100, 255]));
    apply(&mut s, Edit::Move(2, 0.25));
    apply(&mut s, Edit::Colour(2, [9, 8, 7, 255]));
    apply(&mut s, Edit::Flip);
    assert_eq!(s[2], st(0.75, [9, 8, 7, 255]));
    apply(&mut s, Edit::Delete(2));
    apply(&mut s, Edit::Delete(5));
    assert_eq!(s.len(), 2);
}
