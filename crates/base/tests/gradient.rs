//! Tests of gradients.
use kiln_base::gradient::*;

fn stop(at: f32, colour: [u8; 4]) -> Stop {
    Stop { at, colour }
}

#[test]
fn stops_are_put_in_order_and_mixed_with_their_neighbours() {
    let stops = tidy(&[stop(1.5, [0, 0, 255, 255]), stop(0.0, [255, 0, 0, 255]), stop(0.5, [0, 255, 0, 255])], [[0; 4]; 2]);
    assert_eq!(stops.iter().map(|s| s.at).collect::<Vec<_>>(), [0.0, 0.5, 1.0]);
    assert_eq!(colour_at(&stops, 0.0), [255, 0, 0, 255]);
    assert_eq!(colour_at(&stops, 0.5), [0, 255, 0, 255]);
    assert_eq!(colour_at(&stops, 1.0), [0, 0, 255, 255]);
    assert_eq!(colour_at(&stops, 0.25), [128, 128, 0, 255]);
}

#[test]
fn the_ends_go_on_outside_the_first_and_last_stop() {
    let stops = [stop(0.25, [10, 20, 30, 255]), stop(0.75, [200, 100, 50, 255])];
    assert_eq!(colour_at(&stops, 0.0), [10, 20, 30, 255]);
    assert_eq!(colour_at(&stops, 1.0), [200, 100, 50, 255]);
}

#[test]
fn fewer_than_two_stops_give_the_other_colours() {
    let pair = [[1, 2, 3, 255], [4, 5, 6, 255]];
    for few in [vec![], vec![stop(0.5, [9; 4])]] {
        assert_eq!(tidy(&few, pair), [stop(0.0, pair[0]), stop(1.0, pair[1])]);
    }
    assert_eq!(colour_at(&[], 0.5), [0; 4]);
}

#[test]
fn two_stops_in_one_place_make_a_hard_edge() {
    let stops = [stop(0.0, [0, 0, 0, 255]), stop(0.5, [0, 0, 0, 255]), stop(0.5, [255; 4]), stop(1.0, [255; 4])];
    assert_eq!(colour_at(&stops, 0.499), [0, 0, 0, 255]);
    assert_eq!(colour_at(&stops, 0.501), [255; 4]);
}

#[test]
fn a_see_through_end_adds_none_of_its_colour() {
    assert_eq!(mix([255, 0, 0, 255], [0, 0, 255, 0], 0.5, 0.0), [255, 0, 0, 128]);
    assert_eq!(mix([255, 0, 0, 0], [0, 0, 255, 0], 0.5, 0.0), [0; 4]);
}

#[test]
fn noise_keeps_the_ends_and_stays_between_two_steps() {
    let (a, b) = ([0, 0, 0, 255], [10, 10, 10, 255]);
    assert_eq!(mix(a, b, 0.0, 0.49), a);
    assert_eq!(mix(a, b, 1.0, -0.49), b);
    // A quarter of ten is 2.5: noise makes it 2 or 3.
    assert_eq!(mix(a, b, 0.25, -0.4)[0], 2);
    assert_eq!(mix(a, b, 0.25, 0.4)[0], 3);
}

#[test]
fn the_ready_made_ones_go_from_end_to_end() {
    for (name, colours) in READY_MADE {
        let stops = evenly(colours);
        assert_eq!((stops[0].at, stops[stops.len() - 1].at), (0.0, 1.0), "{name}");
        assert!(stops.windows(2).all(|w| w[0].at < w[1].at), "{name}");
    }
}

#[test]
fn a_gradient_spreads_from_its_start() {
    let end = [10.0, 0.0];
    let is_at = |shape: Shape, at: [f32; 2], place: f32| {
        let found = shape.place(end, at);
        assert!((found - place).abs() < 1e-5, "{shape:?} at {at:?}: {found} and not {place}");
    };
    for (at, place) in [([0.0, 5.0], 0.0), ([5.0, 9.0], 0.5), ([30.0, 0.0], 1.0), ([-4.0, 0.0], 0.0)] {
        is_at(Shape::Linear, at, place);
    }
    for at in [[0.0, 5.0], [-5.0, 0.0]] {
        is_at(Shape::Radial, at, 0.5);
    }
    is_at(Shape::Reflected, [-5.0, 7.0], 0.5);
    for at in [[3.0, 2.0], [-3.0, -2.0]] {
        is_at(Shape::Diamond, at, 0.5);
    }
    for (at, place) in [([5.0, 0.0], 0.0), ([0.0, 5.0], 0.25), ([-5.0, 0.0], 0.5)] {
        is_at(Shape::Angle, at, place);
    }
}

#[test]
fn a_ramp_gives_what_mixing_gives() {
    let stops = [stop(0.0, [200, 40, 10, 255]), stop(0.4, [0, 90, 255, 0]), stop(1.0, [10, 10, 10, 255])];
    let ramp = Ramp::new(&stops);
    for t in (0..=200).map(|n| n as f32 / 200.0) {
        let (a, b, between) = around(&stops, t);
        let (mixed, looked_up) = (mix(a, b, between, 0.2), ramp.at(t, 0.2));
        // Where nothing can be seen, the ramp has no colour.
        let is_near = mixed.iter().zip(looked_up).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(is_near || looked_up == [0; 4] && mixed[3] <= 1, "{t}: {mixed:?} and {looked_up:?}");
    }
    assert_eq!([ramp.at(0.0, 0.3), ramp.at(1.0, 0.3)], [[200, 40, 10, 255], [10, 10, 10, 255]], "noise leaves the ends");
}

#[test]
fn a_smooth_step_is_slow_at_both_ends() {
    use kiln_base::gradient::smooth;
    assert_eq!([-1.0, 0.0, 0.5, 1.0, 3.0].map(smooth), [0.0, 0.0, 0.5, 1.0, 1.0]);
    assert!(smooth(0.1) < 0.1 && smooth(0.9) > 0.9);
}
