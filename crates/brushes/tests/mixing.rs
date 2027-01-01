//! Tests of brushes that mix, carry, move or copy what is there.

mod common;

use common::{BLUE, CLEAR, RED, SIZE, WHITE, YELLOW, across, covered, draw, drawn, halves, ink, paint, round, way};
use kiln_brushes::pigment::{Mixer, mix_srgb};
use kiln_brushes::settings::{Key, key};
use kiln_brushes::stroke::{Paints, works_on_paint};
use kiln_brushes::{Brush, Damp, Filters, Group, Setup, Source, Stroke, carries_no_paint};
use kiln_layers::{Area, Pixel, Pixels};

const PURE_BLUE: [u8; 3] = [0, 0, 255];

/// Whether it is more green than red and blue.
fn is_green([r, g, b, _]: Pixel) -> bool {
    g > r && g > b
}

/// Pixels of a part as rows of red, green, blue and opacity.
fn part(pixels: &Pixels, area: Area) -> Vec<Pixel> {
    pixels.read(area)
}

#[test]
fn a_pigment_mixed_with_nothing_or_itself_stays() {
    for colour in [[1.0, 0.83, 0.0], [0.0, 0.2, 0.9], [0.0; 3], [1.0; 3], [0.4, 0.4, 0.4]] {
        for amount in [0.0, 0.3, 1.0] {
            let mixed = mix_srgb(colour, colour, amount);
            assert!(mixed.iter().zip(colour).all(|(now, was)| (now - was).abs() < 0.01), "{colour:?} {mixed:?}");
        }
        let other = [0.9, 0.1, 0.3];
        assert!(mix_srgb(colour, other, 0.0).iter().zip(colour).all(|(now, was)| (now - was).abs() < 0.01));
        assert!(mix_srgb(other, colour, 1.0).iter().zip(colour).all(|(now, was)| (now - was).abs() < 0.01));
    }
}

#[test]
fn yellow_and_blue_make_green_as_paint_and_grey_as_light() {
    let strength = (key::OPACITY, 50.0);
    let as_paint = drawn(BLUE, &round(20.0, &[strength, (key::MIXING, 1.0)]), paint(YELLOW), &across());
    assert!(is_green(as_paint.get([100, 60])), "{:?}", as_paint.get([100, 60]));
    let as_light = drawn(BLUE, &round(20.0, &[strength]), paint(YELLOW), &across());
    assert!(!is_green(as_light.get([100, 60])), "{:?}", as_light.get([100, 60]));
}

#[test]
fn the_mixer_gives_the_same_answer_twice() {
    let (mut mixer, yellow) = (Mixer::default(), YELLOW.map(|v| f32::from(v) / 255.0));
    let first = mixer.over(PURE_BLUE, yellow, 0.5);
    assert_eq!(mixer.over(PURE_BLUE, yellow, 0.5), first);
    assert_eq!(Mixer::default().over(PURE_BLUE, yellow, 0.5), first);
}

/// A wet brush without paint of its own, which drags what it finds.
fn dragging(more: &[(Key, f32)]) -> Brush {
    round(24.0, &[&[(key::WET_ON, 1.0), (key::WET_LOAD, 0.0), (key::WET_DRAG, 90.0)], more].concat())
}

#[test]
fn brushes_that_drag_or_smear_carry_a_colour_over_the_border() {
    for brush in [dragging(&[]), round(24.0, &[(key::SMEAR, 95.0)])] {
        assert!(carries_no_paint(&brush) && works_on_paint(&brush));
        let mut pixels = halves();
        draw(&mut pixels, &brush, paint([255, 0, 0]), &across());
        let past = pixels.get([108, 60]);
        assert!(past[0] > 30, "{past:?}");
        // Its own colour is on no pixel.
        assert!(!part(&pixels, pixels.area()).contains(&RED));
    }
}

#[test]
fn a_smudge_leaves_an_even_picture_as_it_is() {
    for under in [[90, 140, 30, 255], [90, 140, 30, 100], CLEAR] {
        let seen = drawn(under, &round(24.0, &[(key::SMEAR, 95.0)]), paint([255, 0, 0]), &across());
        let differs = part(&seen, seen.area()).iter().flat_map(|now| now.iter().zip(under).map(|(now, was)| now.abs_diff(was))).max();
        assert!(differs <= Some(2), "{under:?} {differs:?}");
    }
}

#[test]
fn a_wet_brush_runs_out_of_paint_unless_it_is_endless() {
    let long = way((20.0, 60.0), (190.0, 60.0));
    let end = |endless: f32| {
        let changes = [(key::WET_ON, 1.0), (key::WET_LOAD, 15.0), (key::WET_DRAG, 20.0), (key::WET_ENDLESS, endless)];
        drawn(WHITE, &round(10.0, &changes), paint([255, 0, 0]), &long).get([185, 60])
    };
    assert!(end(0.0)[1] > end(1.0)[1], "{:?} {:?}", end(0.0), end(1.0));
}

#[test]
fn a_brush_that_is_not_cleaned_goes_on_with_its_paint() {
    let brush = dragging(&[(key::WET_CLEAN, 0.0)]);
    assert!(Stroke::keeps_paint(&brush) && !Stroke::keeps_paint(&dragging(&[])));
    let (mut on, mut stroke) = (Pixels::filled(SIZE, RED), Stroke::new(&brush, paint(PURE_BLUE), &Group::seeded(3)));
    across().iter().for_each(|pen| stroke.follow(&mut on, pen, true));
    stroke.finish(&mut on, &mut Damp::default(), 0.0);
    let left = stroke.carried().expect("a wet brush carries paint");
    let (mut on, mut stroke) = (Pixels::filled(SIZE, WHITE), Stroke::new(&brush, paint(PURE_BLUE), &Group::seeded(3)));
    stroke.resume(left);
    across().iter().for_each(|pen| stroke.follow(&mut on, pen, true));
    stroke.finish(&mut on, &mut Damp::default(), 0.0);
    let start = on.get([34, 60]);
    assert!(start[0] > start[1] && start[1] < 200, "{start:?}");
}

#[test]
fn a_brush_can_look_at_all_layers() {
    let brush = dragging(&[(key::WET_ALL, 1.0)]);
    assert!(Stroke::looks_at_all(&brush) && !Stroke::looks_at_all(&dragging(&[])));
    let all = Some(Pixels::filled(SIZE, RED));
    let seen = drawn(CLEAR, &brush, Setup { all, ..paint(PURE_BLUE) }, &across());
    let middle = seen.get([100, 60]);
    assert!(middle[3] > 100 && middle[0] > 200 && middle[2] < 60, "{middle:?}");
}

#[test]
fn watercolour_runs_further_into_paper_that_is_still_wet() {
    let brush = round(20.0, &[(key::BLEED, 80.0), (key::WET_TIME, 10.0)]);
    let second = |now: f64| {
        let (mut pixels, mut damp) = (Pixels::new(SIZE), Damp::default());
        // The first stroke is beside the second one, and wets the paper there.
        for (y, time) in [(40.0, 0.0), (64.0, now)] {
            let mut stroke = Stroke::new(&brush, paint([255, 0, 0]), &Group::seeded(3));
            way((40.0, y), (160.0, y)).iter().for_each(|pen| stroke.follow(&mut pixels, pen, true));
            stroke.finish(&mut pixels, &mut damp, time);
        }
        pixels
    };
    assert!(second(1.0) != second(60.0));
    let plain = drawn(CLEAR, &round(20.0, &[]), paint([255, 0, 0]), &across());
    let bled = drawn(CLEAR, &brush, paint([255, 0, 0]), &across());
    assert!(covered(&bled) > covered(&plain));
}

#[test]
fn damp_paper_dries() {
    let mut damp = Damp::default();
    damp.add((10, 10), (40, 40), &[1.0; 1600], 5.0, 8.0);
    let at = |now: f64| damp.wet(30, 30, now);
    assert!(at(5.0) > 0.9 && at(9.0) < at(5.0) && at(9.0) > 0.0 && at(13.5) == 0.0);
    assert_eq!(damp.wet(90, 90, 5.0), 0.0);
    damp.clear();
    assert_eq!(damp.wet(30, 30, 5.0), 0.0);
}

#[test]
fn a_clone_copies_from_beside_and_healing_keeps_the_colour() {
    let with = |paints: Paints, all: Option<Pixels>| {
        let (brush, mut pixels) = (round(16.0, &[(key::PAINTS, paints as u8 as f32)]), halves());
        draw(
            &mut pixels,
            &brush,
            Setup { source: Some(Source { off: (-70, 0), all }), ..paint([255, 0, 0]) },
            &way((110.0, 60.0), (160.0, 60.0)),
        );
        pixels.get([130, 60])
    };
    assert_eq!(with(Paints::Clone, None), [YELLOW[0], YELLOW[1], YELLOW[2], 255]);
    assert_eq!(with(Paints::Clone, Some(Pixels::filled(SIZE, WHITE))), WHITE);
    let healed = with(Paints::Heal, None);
    assert!(healed[2] > 200 && healed[0] < 60, "{healed:?}");
}

#[test]
fn a_clone_without_a_source_paints_its_colour() {
    let seen = drawn(WHITE, &round(16.0, &[(key::PAINTS, Paints::Clone as u8 as f32)]), paint([255, 0, 0]), &across());
    assert_eq!(seen.get([100, 60]), RED);
}

#[test]
fn dither_lays_only_its_two_colours() {
    for pattern in 0..4 {
        let brush = round(20.0, &[(key::PAINTS, Paints::Dither as u8 as f32), (key::DITHER_PATTERN, pattern as f32)]);
        let seen = drawn(CLEAR, &brush, paint([255, 0, 0]), &across());
        let middle = part(&seen, Area::new(60, 56, 80, 8));
        assert!(middle.iter().all(|pixel| [RED, BLUE].contains(pixel)), "{pattern}");
        assert!(middle.contains(&RED) && middle.contains(&BLUE), "{pattern}");
        // A colour that is clear erases instead.
        let seen = drawn(WHITE, &brush, Setup { clear: [false, true], ..paint([255, 0, 0]) }, &across());
        assert!(part(&seen, Area::new(60, 56, 80, 8)).iter().all(|pixel| *pixel == RED || pixel[3] == 0));
    }
}

/// A filter that turns every colour around.
static TURN_AROUND: Filters = Filters {
    run: |_, _, part| {
        assert_eq!(part.pixels.len(), part.size[0] * part.size[1]);
        part.pixels.iter().map(|[r, g, b, a]| [255 - r, 255 - g, 255 - b, *a]).collect()
    },
    reach: |_, _| 0,
    colours: |_, _, _| vec![],
};

#[test]
fn a_filter_brush_runs_its_filter_once_where_it_passes() {
    let brush = round(20.0, &[(key::PAINTS, Paints::Filter as u8 as f32)]);
    let there_and_back = [across(), way((170.0, 60.0), (30.0, 60.0))].concat();
    let seen = drawn(BLUE, &brush, Setup { filters: Some(&TURN_AROUND), ..paint([255, 0, 0]) }, &there_and_back);
    assert_eq!([seen.get([100, 60]), seen.get([100, 20])], [[255, 255, 0, 255], BLUE]);
    // Without filters it does nothing.
    assert!(drawn(BLUE, &brush, paint([255, 0, 0]), &across()) == Pixels::filled(SIZE, BLUE));
}

#[test]
fn every_blend_mode_paints_something_of_its_own() {
    let under = [90, 140, 200, 255];
    let seen: Vec<_> = (0..19)
        .map(|mode| {
            drawn(under, &round(20.0, &[(key::BLEND, mode as f32), (key::OPACITY, 80.0)]), paint([200, 90, 60]), &across()).get([100, 60])
        })
        .collect();
    for (mode, colour) in seen.iter().enumerate() {
        assert!(mode == 0 || *colour != seen[0], "{mode}");
    }
    // The last one takes away.
    assert!(seen[18][3] < 60);
}

#[test]
fn thick_paint_catches_light_on_one_side() {
    let brush = round(30.0, &[(key::IMPASTO, 100.0), (key::IMPASTO_LIGHT, 90.0), (key::HARDNESS, 30.0)]);
    let seen = drawn(WHITE, &brush, paint([120, 120, 120]), &across());
    let rows: Vec<_> = (46..75).map(|y| seen.get([100, y])[0]).collect();
    let flat = drawn(WHITE, &round(30.0, &[(key::HARDNESS, 30.0)]), paint([120, 120, 120]), &across());
    assert!(rows.iter().zip(46..75).any(|(now, y)| *now > flat.get([100, y])[0]));
    assert!(rows.iter().zip(46..75).any(|(now, y)| *now < flat.get([100, y])[0]));
}

#[test]
fn a_pooled_edge_is_darker_than_the_middle() {
    let brush = round(40.0, &[(key::POOL_ON, 1.0), (key::POOL_DARK, 100.0), (key::POOL_CLEAR, 0.0), (key::POOL_BLUR, 0.0)]);
    let seen = drawn(WHITE, &brush, paint([200, 120, 120]), &across());
    assert!(seen.get([100, 42])[0] < seen.get([100, 60])[0]);
    assert!(ink(&seen) > 0);
}
