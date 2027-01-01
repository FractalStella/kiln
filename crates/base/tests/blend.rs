//! Mixing one colour over another.

use kiln_base::blend::{Blend, BlendSpace, CLEAR, fade, mix, tinted, to_byte};

/// Fails when two colours are not the same to the eye.
fn assert_near<const N: usize>(got: [f32; N], expected: [f32; N], what: &str) {
    assert!(got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.002), "{what}: {got:?} is not {expected:?}");
}

#[test]
fn every_mode_has_its_place_and_its_own_names() {
    for (place, (blend, key, label)) in Blend::ALL.into_iter().enumerate() {
        assert_eq!((blend.index(), blend.key(), blend.label()), (place, key, label));
        assert_eq!(Blend::from_key(key), Some(blend));
    }
    assert_eq!(Blend::from_key("nothing"), None);
}

#[test]
fn each_channel_follows_the_known_sums() {
    // Worked out by hand for 0.6 under 0.3.
    let expected = [
        (Blend::Normal, 0.3),
        (Blend::Multiply, 0.18),
        (Blend::Screen, 0.72),
        (Blend::Overlay, 0.44),
        (Blend::SoftLight, 0.504),
        (Blend::HardLight, 0.36),
        (Blend::ColourDodge, 0.857),
        (Blend::ColourBurn, 0.0),
        (Blend::Add, 0.9),
        (Blend::LinearBurn, 0.0),
        (Blend::Darken, 0.3),
        (Blend::Lighten, 0.6),
        (Blend::Difference, 0.3),
        (Blend::Exclusion, 0.54),
        (Blend::Subtract, 0.3),
        (Blend::Divide, 1.0),
        (Blend::VividLight, 0.333),
        (Blend::LinearLight, 0.2),
        (Blend::PinLight, 0.6),
        (Blend::HardMix, 0.0),
    ];
    for (blend, value) in expected {
        assert_near(blend.colour([0.6; 3], [0.3; 3]), [value; 3], blend.key());
    }
}

#[test]
fn black_and_white_never_leave_the_range() {
    for (blend, key, _) in Blend::ALL {
        for under in [0.0, 1.0] {
            for top in [0.0, 1.0] {
                let out = blend.colour([under, 0.5, under], [top, top, 0.5]);
                assert!(out.iter().all(|v| (-0.001..=1.001).contains(v)), "{key}: {out:?}");
            }
        }
    }
}

#[test]
fn modes_of_whole_colours_take_what_they_say() {
    let (under, top) = ([0.2, 0.4, 0.6], [0.8, 0.3, 0.3]);
    let light = |[r, g, b]: [f32; 3]| 0.3 * r + 0.59 * g + 0.11 * b;
    for blend in [Blend::Hue, Blend::Saturation, Blend::Colour] {
        assert_near([light(blend.colour(under, top))], [light(under)], blend.key());
    }
    assert_near([light(Blend::Luminosity.colour(under, top))], [light(top)], "luminosity");
    assert_near(Blend::DarkerColour.colour(under, top), under, "darker");
    assert_near(Blend::LighterColour.colour(under, top), top, "lighter");
}

#[test]
fn opacity_counts_on_both_sides() {
    let (red, blue) = ([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.5]);
    assert_near(mix(red, blue, 1.0, Blend::Normal, [0, 0]), [0.5, 0.0, 0.5, 1.0], "half over whole");
    assert_near(mix(CLEAR, blue, 1.0, Blend::Multiply, [0, 0]), blue, "over nothing, a mode changes nothing");
    assert_near(mix(red, blue, 0.0, Blend::Normal, [0, 0]), red, "not there");
    // What is under it is as clear as it is: each gives its part.
    assert_near(mix([1.0, 0.0, 0.0, 0.5], blue, 1.0, Blend::Normal, [0, 0]), [0.333, 0.0, 0.667, 0.75], "both half");
}

#[test]
fn dissolve_keeps_whole_pixels_in_no_lines() {
    let top = [0.0, 1.0, 0.0, 0.4];
    let is_there = |x, y| match mix(CLEAR, top, 1.0, Blend::Dissolve, [x, y]) {
        CLEAR => false,
        pixel => {
            assert_near(pixel, [0.0, 1.0, 0.0, 1.0], "a pixel is there or not");
            true
        }
    };
    let share = |places: Vec<(i32, i32)>| places.iter().filter(|(x, y)| is_there(*x, *y)).count() as f32 / places.len() as f32;
    let all = share((-50..50).flat_map(|y| (-50..50).map(move |x| (x, y))).collect());
    assert!((all - 0.4).abs() < 0.02, "{all}");
    for line in -5..5 {
        let (across, down) = (share((0..500).map(|x| (x, line)).collect()), share((0..500).map(|y| (line, y)).collect()));
        assert!((across - 0.4).abs() < 0.1 && (down - 0.4).abs() < 0.1, "line {line}: {across}, {down}");
    }
}

#[test]
fn fading_goes_from_one_to_the_other() {
    let (from, to) = ([1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.5]);
    assert_near(fade(from, to, 0.0), from, "start");
    assert_near(fade(from, to, 1.0), to, "end");
    assert_near(fade(from, to, 0.5), [0.667, 0.333, 0.0, 0.75], "middle");
    assert_eq!(fade(CLEAR, CLEAR, 0.5), CLEAR);
}

#[test]
fn a_tint_colours_black_and_leaves_white() {
    let tint = [128, 25, 204];
    assert_eq!(tinted([0; 3], tint), tint);
    assert_eq!(tinted([255; 3], tint), [255; 3]);
    assert_eq!(tinted([200, 100, 50], [0, 100, 255]), [124, 175, 255], "rounded down");
}

#[test]
fn every_byte_survives_both_spaces() {
    for space in [BlendSpace::Linear, BlendSpace::Gamma] {
        assert_eq!(BlendSpace::from_key(space.key()), Some(space));
        for v in 0..=255 {
            assert_eq!(space.encode(space.decode(v)), v, "{}", space.key());
            assert_near([space.decode_between(f32::from(v) / 255.0)], [space.decode(v)], space.key());
        }
        let pixel = [3, 128, 250, 77];
        assert_eq!(space.encode_pixel(space.decode_pixel(pixel)), pixel);
    }
    assert_eq!(BlendSpace::from_key("nothing"), None);
    assert_eq!([0.0, 0.5, 1.0, 2.0, -1.0].map(to_byte), [0, 128, 255, 255, 0]);
}
