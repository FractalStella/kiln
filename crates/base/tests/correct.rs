//! Corrections of colours.

use kiln_base::correct::{Map, from_hsl, to_hsl, tone_weights};

/// Some colours of every kind.
fn colours() -> impl Iterator<Item = [u8; 3]> {
    let steps = || (0..=255u8).step_by(51);
    steps().flat_map(move |r| steps().flat_map(move |g| steps().map(move |b| [r, g, b])))
}

/// Fails when a map changes one of the colours by more than one step.
fn assert_changes_nothing(name: &str, map: &Map) {
    for colour in colours() {
        let out = map.at(colour);
        assert!(out.iter().zip(colour).all(|(a, b)| a.abs_diff(b) <= 1), "{name}: {colour:?} became {out:?}");
    }
}

#[test]
fn settings_at_rest_change_nothing() {
    assert_changes_nothing("channels", &Map::channels(|_, v| v));
    assert_changes_nothing("hue", &Map::Hue { hue: 0.0, vivid: 0.0, bright: 0.0, contrast: 0.0, one_hue: false });
    for keep_light in [false, true] {
        assert_changes_nothing("balance", &Map::Balance { push: [[0.0; 3]; 3], keep_light });
    }
    assert_changes_nothing("by hue", &Map::by_hue(&[[0.0; 3]; 6]));
}

#[test]
fn a_table_is_read_by_channel_or_by_lightness() {
    let swap = Map::channels(|channel, v| if channel == 0 { 255 - v } else { v });
    assert_eq!(swap.at([10, 20, 30]), [245, 20, 30]);
    let ramp = Map::light(|v| [v, 0, 255 - v]);
    assert_eq!(ramp.at([255; 3]), [255, 0, 0]);
    // Green looks lighter than blue.
    assert!(ramp.at([0, 255, 0])[0] > ramp.at([0, 0, 255])[0]);
}

#[test]
fn a_hue_turns_and_a_grey_has_none() {
    let turn = |hue| Map::Hue { hue, vivid: 0.0, bright: 0.0, contrast: 0.0, one_hue: false };
    assert_eq!(turn(120.0).at([255, 0, 0]), [0, 255, 0]);
    assert_eq!(turn(-120.0).at([255, 0, 0]), [0, 0, 255]);
    assert_eq!(turn(90.0).at([100; 3]), [100; 3]);
    let grey = Map::Hue { hue: 0.0, vivid: -100.0, bright: 0.0, contrast: 0.0, one_hue: false };
    let [r, g, b] = grey.at([200, 30, 90]);
    assert!(r == g && g == b);
}

#[test]
fn one_hue_gives_every_colour_the_same() {
    let map = Map::Hue { hue: 240.0, vivid: 0.0, bright: 0.0, contrast: 0.0, one_hue: true };
    for colour in [[200, 30, 90], [20, 120, 10], [128; 3]] {
        let [hue, ..] = to_hsl(map.at(colour).map(|v| f32::from(v) / 255.0));
        assert!((hue - 240.0).abs() < 2.0, "{colour:?}: {hue}");
    }
}

#[test]
fn balance_moves_only_its_own_tones() {
    let map = Map::Balance { push: [[50.0, 0.0, 0.0], [0.0; 3], [0.0; 3]], keep_light: false };
    assert_eq!(map.at([0; 3]), [50, 0, 0]);
    assert_eq!(map.at([255; 3]), [255; 3]);
    for light in [0.0, 0.2, 0.5, 0.9, 1.0] {
        assert!((tone_weights(light).iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }
}

#[test]
fn a_hue_of_six_leaves_the_others_alone() {
    let mut six = [[0.0; 3]; 6];
    six[0] = [100.0, 0.0, 0.0];
    let map = Map::by_hue(&six);
    let [r, g, b] = map.at([255, 0, 0]);
    assert!(r >= 253 && g >= 250 && b <= 2, "red turns to yellow: {:?}", [r, g, b]);
    let cyan = map.at([0, 255, 255]);
    assert!(cyan.iter().zip([0u8, 255, 255]).all(|(a, b)| a.abs_diff(b) <= 1), "{cyan:?}");
}

#[test]
fn hue_and_back_is_the_same_colour() {
    for colour in colours() {
        let unit = colour.map(|v| f32::from(v) / 255.0);
        let back = from_hsl(to_hsl(unit));
        assert!(back.iter().zip(unit).all(|(a, b)| (a - b).abs() < 1e-5), "{colour:?}: {back:?}");
    }
}
