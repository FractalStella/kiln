//! Tests of how a stroke is laid, whatever it paints with.

mod common;

use common::{BLUE, CLEAR, RED, SIZE, WHITE, across, covered, draw, drawn, ink, paint, round, way};
use kiln_brushes::settings::{DIR, Follow, PRESS, key};
use kiln_brushes::{Damp, Group, Paper, Pen, Setup, Stroke};
use kiln_layers::{Area, Pixels};

const RED_PAINT: [u8; 3] = [255, 0, 0];

#[test]
fn a_stroke_paints_where_the_pen_went_and_nowhere_else() {
    let seen = drawn(CLEAR, &round(20.0, &[]), paint(RED_PAINT), &across());
    assert_eq!([seen.get([30, 60]), seen.get([100, 60]), seen.get([170, 60])], [RED; 3]);
    assert_eq!([seen.get([100, 45]), seen.get([100, 75]), seen.get([10, 60]), seen.get([190, 60])], [CLEAR; 4]);
}

#[test]
fn a_tap_leaves_one_whole_stamp() {
    let pen = [Pen::mouse((100.0, 60.0), 0.0)];
    let mut tapered = round(20.0, &[(key::TAPER_START, 80.0)]);
    tapered.values.set_follow(key::ANGLE_BY, Follow { inputs: DIR, ..Follow::default() });
    for brush in [round(20.0, &[]), tapered] {
        let seen = drawn(CLEAR, &brush, paint(RED_PAINT), &pen);
        assert_eq!(seen.get([100, 60]), RED);
        // The area of a circle of 20 across, give or take its edge.
        assert!((280..380).contains(&covered(&seen)), "{}", covered(&seen));
    }
}

#[test]
fn a_stroke_never_covers_more_than_its_opacity() {
    let faint = round(20.0, &[(key::OPACITY, 50.0)]);
    let back_and_forth = [across(), way((170.0, 60.0), (30.0, 60.0))].concat();
    let once = drawn(CLEAR, &faint, paint(RED_PAINT), &back_and_forth);
    assert!((126..=129).contains(&once.get([100, 60])[3]));
    // A second stroke goes over the first one.
    let mut twice = once;
    draw(&mut twice, &faint, paint(RED_PAINT), &across());
    assert!((189..=194).contains(&twice.get([100, 60])[3]));
}

#[test]
fn a_light_hand_thins_the_line() {
    let mut brush = round(30.0, &[]);
    brush.values.set_follow(key::SIZE_BY, Follow { inputs: PRESS, ..Follow::default() });
    let pens = |pressure: f32| -> Vec<Pen> { across().into_iter().map(|pen| Pen { pressure, ..pen }).collect() };
    let [light, full] = [0.3, 1.0].map(|pressure| covered(&drawn(CLEAR, &brush, paint(RED_PAINT), &pens(pressure))));
    assert!(light * 2 < full && light > 0);
}

#[test]
fn erasing_takes_away_and_paints_nothing() {
    let seen = drawn(BLUE, &round(20.0, &[]), Setup { erase: true, ..paint(RED_PAINT) }, &across());
    assert_eq!(seen.get([100, 60])[3], 0);
    assert_eq!(seen.get([100, 20]), BLUE);
}

#[test]
fn locked_opacity_stays() {
    let mut pixels = Pixels::new(SIZE);
    pixels.write(Area::new(0, 0, 100, 120), &[[0, 0, 255, 90]; 12_000]);
    let before = pixels.clone();
    draw(&mut pixels, &round(20.0, &[]), Setup { lock_opacity: true, ..paint(RED_PAINT) }, &across());
    let opacity = |pixels: &Pixels| pixels.read(pixels.area()).iter().map(|pixel| pixel[3]).collect::<Vec<_>>();
    assert!(opacity(&pixels) == opacity(&before));
    assert_eq!(pixels.get([60, 60]), [255, 0, 0, 90]);
    assert_eq!(pixels.get([150, 60]), CLEAR);
}

#[test]
fn a_stroke_stays_inside_its_area() {
    let within = Area::new(50, 55, 60, 30);
    let seen = drawn(CLEAR, &round(20.0, &[]), Setup { within: Some(within), ..paint(RED_PAINT) }, &across());
    assert_eq!([seen.get([50, 60]), seen.get([109, 60])], [RED; 2]);
    assert_eq!([seen.get([49, 60]), seen.get([110, 60]), seen.get([80, 54])], [CLEAR; 3]);
}

/// A wavy way, so that the curves between the points count.
fn wavy() -> Vec<Pen> {
    across().into_iter().map(|pen| Pen { at: (pen.at.0, 60.0 + (pen.at.0 * 0.09).sin() * 35.0), ..pen }).collect()
}

#[test]
fn a_stroke_does_not_depend_on_how_often_it_is_shown() {
    let brushes = [
        round(14.0, &[(key::OPACITY, 60.0), (key::FLOW, 30.0), (key::HARDNESS, 20.0)]),
        round(24.0, &[(key::BRISTLES_ON, 1.0), (key::BRISTLE_DRY, 40.0)]),
        round(24.0, &[(key::SMEAR, 90.0)]),
        round(24.0, &[(key::POOL_ON, 1.0), (key::IMPASTO, 50.0)]),
    ];
    for brush in brushes {
        let seen = [1, 5, 1000].map(|frame| {
            let mut pixels = common::halves();
            let mut stroke = Stroke::new(&brush, paint(RED_PAINT), &Group::seeded(3));
            for (place, pen) in wavy().iter().enumerate() {
                stroke.follow(&mut pixels, pen, true);
                if place % frame == frame - 1 {
                    stroke.show(&mut pixels);
                }
            }
            stroke.finish(&mut pixels, &mut Damp::default(), 0.0);
            pixels
        });
        assert!(seen[0] == seen[1] && seen[1] == seen[2], "{:?}", brush.values);
    }
}

#[test]
fn the_paint_reaches_the_pen_before_it_is_lifted() {
    let brush = round(12.0, &[(key::STEADY, 90.0)]);
    let (mut pixels, mut stroke) = (Pixels::new(SIZE), Stroke::new(&brush, paint(RED_PAINT), &Group::seeded(3)));
    for pen in across() {
        stroke.follow(&mut pixels, &pen, true);
        stroke.show(&mut pixels);
        let at = [pen.at.0 as i32, pen.at.1 as i32];
        assert_eq!(pixels.get(at), RED, "{at:?}");
    }
}

#[test]
fn the_same_chance_gives_the_same_stroke() {
    let brush = round(20.0, &[(key::SCATTER, 200.0), (key::HUE_JITTER, 50.0), (key::ROUGH_EDGE, 50.0)]);
    let with = |seed: u32| {
        let (mut pixels, mut stroke) = (Pixels::new(SIZE), Stroke::new(&brush, paint(RED_PAINT), &Group::seeded(seed)));
        across().iter().for_each(|pen| stroke.follow(&mut pixels, pen, true));
        stroke.finish(&mut pixels, &mut Damp::default(), 0.0);
        pixels
    };
    assert!(with(1) == with(1));
    assert!(with(1) != with(2));
}

#[test]
fn mirrored_copies_paint_as_one_stroke_where_they_cross() {
    let brush = round(20.0, &[(key::OPACITY, 50.0)]);
    let (mut pixels, group) = (Pixels::new(SIZE), Group::seeded(1));
    let mut copies = [(); 2].map(|()| Stroke::new(&brush, paint(RED_PAINT), &group));
    for pen in way((40.0, 20.0), (160.0, 100.0)) {
        for (copy, x) in copies.iter_mut().zip([pen.at.0, 200.0 - pen.at.0]) {
            copy.follow(&mut pixels, &Pen { at: (x, pen.at.1), ..pen }, true);
        }
        Stroke::show_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut pixels);
    }
    Stroke::finish_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut pixels, &mut Damp::default(), 0.0);
    let most = pixels.read(pixels.area()).iter().map(|pixel| pixel[3]).max();
    assert!(most.is_some_and(|most| most <= 129), "{most:?}");
}

#[test]
fn a_resting_pen_builds_up_only_with_a_brush_that_does() {
    for builds_up in [false, true] {
        let changes = [(key::BUILD_UP, f32::from(u8::from(builds_up))), (key::FLOW, 10.0), (key::AIRBRUSH_RATE, 50.0)];
        let (mut pixels, mut stroke) = (Pixels::new(SIZE), Stroke::new(&round(20.0, &changes), paint(RED_PAINT), &Group::seeded(3)));
        let pen = Pen::mouse((100.0, 60.0), 1.0);
        stroke.follow(&mut pixels, &pen, true);
        let before = ink(&pixels);
        // Too early, then late enough.
        assert_eq!(stroke.rest(&mut pixels, &Pen { time: 1.01, ..pen }), builds_up);
        assert_eq!(ink(&pixels), before);
        assert_eq!(stroke.rest(&mut pixels, &Pen { time: 1.06, ..pen }), builds_up);
        assert_eq!(ink(&pixels) > before, builds_up);
    }
}

#[test]
fn a_corner_stays_sharp() {
    let pens = [way((40.0, 30.0), (160.0, 30.0)), way((160.0, 30.0), (160.0, 100.0))];
    let with = |is_sharp: bool| {
        let (mut pixels, mut stroke) = (Pixels::new(SIZE), Stroke::new(&round(3.0, &[]), paint(RED_PAINT), &Group::seeded(3)));
        // Far between the points, where a curve would bend most.
        for (side, pens) in pens.iter().enumerate() {
            pens.iter().step_by(12).skip(side).for_each(|pen| stroke.follow(&mut pixels, pen, false));
            if is_sharp && side == 0 {
                stroke.corner(&mut pixels);
            }
        }
        stroke.finish(&mut pixels, &mut Damp::default(), 0.0);
        pixels
    };
    // Outside of the corner.
    let outside = |pixels: &Pixels| ink(&Pixels::from_rows([38, 120], &pixels.read(Area::new(162, 0, 38, 120))).unwrap());
    assert_eq!(outside(&with(true)), 0);
    assert!(outside(&with(false)) > 0);
}

#[test]
fn each_way_to_steady_calms_a_shaking_hand() {
    let shaking: Vec<_> = across()
        .into_iter()
        .enumerate()
        .map(|(place, pen)| Pen { at: (pen.at.0, pen.at.1 + if place % 2 == 0 { 12.0 } else { -12.0 }), ..pen })
        .collect();
    let height = |brush| {
        let drawn = drawn(CLEAR, &brush, paint(RED_PAINT), &shaking[..shaking.len() - 1]).drawn();
        drawn.h
    };
    let free = height(round(4.0, &[]));
    for mode in 0..4 {
        let steady = [(key::STEADY, 90.0), (key::STEADY_MODE, mode as f32), (key::STEADY_MASS, 60.0)];
        assert!(height(round(4.0, &steady)) < free, "{mode}");
    }
}

#[test]
fn paper_breaks_up_a_light_stroke_at_the_same_places() {
    let setup = || Setup { paper: Some(Paper::builtin("Rough", 1.0, 1.0)), ..paint(RED_PAINT) };
    let brush = round(30.0, &[(key::OPACITY, 50.0)]);
    let smooth = drawn(CLEAR, &brush, paint(RED_PAINT), &across());
    let rough = drawn(CLEAR, &brush, setup(), &across());
    assert!(ink(&rough) < ink(&smooth));
    let again = drawn(CLEAR, &brush, setup(), &across().into_iter().rev().collect::<Vec<_>>());
    let holes = |pixels: &Pixels| pixels.read(Area::new(60, 55, 80, 10)).iter().map(|pixel| pixel[3] < 20).collect::<Vec<_>>();
    assert_eq!(holes(&rough), holes(&again));
}

#[test]
fn a_big_picture_keeps_only_the_squares_that_a_stroke_touched() {
    let mut pixels = Pixels::new([20_000, 20_000]);
    draw(&mut pixels, &round(20.0, &[]), paint(RED_PAINT), &way((100.0, 100.0), (900.0, 100.0)));
    assert!(pixels.bytes_beside(None) < 2_000_000);
}

#[test]
fn a_stroke_off_the_picture_does_nothing() {
    for (from, to) in [((-90.0, -90.0), (-40.0, -60.0)), ((400.0, 400.0), (900.0, 10.0))] {
        assert!(drawn(WHITE, &round(20.0, &[]), paint(RED_PAINT), &way(from, to)) == Pixels::filled(SIZE, WHITE));
    }
}
