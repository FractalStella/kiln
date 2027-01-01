//! Tests of layers that are made from settings: fills and corrections.

mod common;

use common::{BLUE, RED, SIZE};
use kiln_layers::correction::{Correction, Level, curve_table};
use kiln_layers::fill::{Fill, Filled, Pattern};
use kiln_layers::{Kind, Layer, Layers};

#[test]
fn every_pattern_begins_where_it_is_told() {
    for (pattern, key, _) in Pattern::ALL {
        assert_eq!((pattern.key(), Pattern::from_key(key)), (key, Some(pattern)));
        let fill = Fill { pattern, ink: RED, paper: BLUE, cell: 10, at: [0; 2] };
        let (here, moved) = (Filled::new(fill, SIZE), Filled::new(Fill { at: [7, -3], ..fill }, SIZE));
        for at in [[0, 0], [5, 5], [3, 40], [64, 63], [80, 79]] {
            assert_eq!(here.pixels().get(at), fill.at_place(at), "{key}");
            assert_eq!(moved.pixels().get([at[0] + 7, at[1] - 3]), if at[1] < 3 { [0; 4] } else { fill.at_place(at) }, "{key}");
        }
        let used = here.pixels().used_pixels();
        assert_eq!(used.contains_key(&BLUE), pattern != Pattern::Solid, "{key}");
    }
    let colours =
        |pattern| [[0, 0], [5, 5], [10, 0], [10, 10]].map(|at| Fill { pattern, ink: RED, paper: BLUE, cell: 10, at: [0; 2] }.at_place(at));
    assert_eq!(colours(Pattern::Checker), [RED, RED, BLUE, RED]);
    assert_eq!(colours(Pattern::Dots), [BLUE, RED, BLUE, BLUE]);
    assert_eq!(colours(Pattern::Stripes), [RED, RED, RED, BLUE]);
    assert_eq!(colours(Pattern::Diagonal), [RED, BLUE, BLUE, RED]);
    assert_eq!(colours(Pattern::Grid), [RED, BLUE, RED, RED]);
}

#[test]
fn a_fill_becomes_paint() {
    let mut layers = Layers::blank(SIZE, [255; 4]);
    let filled = Filled::new(Fill::solid(RED), SIZE);
    assert_eq!(filled.pixels().bytes_beside(None), 0);
    let id = layers.add(Layer::new("fill", Kind::Fill(filled)), kiln_layers::Place::Above, layers.list()[1].id).expect("it fits");
    assert!(layers.get_mut(id).and_then(Layer::paint).is_none());
    assert!(layers.to_paint(id) && !layers.to_paint(id));
    assert_eq!(layers.get_mut(id).and_then(Layer::paint).map(|pixels| pixels.get([5, 5])), Some(RED));
}

#[test]
fn every_kind_of_correction_has_a_name_of_its_own() {
    for (key, label) in Correction::KINDS {
        let correction = Correction::new(key).expect("it can be made");
        assert_eq!((correction.key(), correction.label()), (key, label));
    }
    assert!(Correction::new("blur").is_none());
}

#[test]
fn the_ones_set_by_eye_change_nothing_at_first() {
    for key in ["levels", "curves", "hue", "balance", "hue_mix"] {
        let map = Correction::new(key).expect("it can be made").map();
        for colour in [[0, 0, 0], [255, 255, 255], [200, 20, 10], [10, 40, 220], [128, 127, 90]] {
            assert!(map.at(colour).iter().zip(colour).all(|(a, b)| a.abs_diff(b) <= 1), "{key} {colour:?} {:?}", map.at(colour));
        }
    }
}

#[test]
fn what_they_do() {
    let at = |correction: Correction, colour: [u8; 3]| correction.map().at(colour);
    let level = Level { black: 50.0, white: 150.0, ..Level::default() };
    let levels = Correction::Levels([Level::default(), level, Level::default(), Level { out_black: 100.0, ..Level::default() }]);
    assert_eq!(at(levels, [100, 100, 0]), [128, 100, 100]);
    assert_eq!(at(Correction::Threshold(128.0), [255, 0, 0]), [0; 3]);
    assert_eq!(at(Correction::Threshold(128.0), [0, 255, 0]), [255; 3]);
    assert_eq!(at(Correction::Posterize(2), [100, 130, 255]), [0, 255, 255]);
    assert_eq!(at(Correction::Invert, [1, 2, 3]), [254, 253, 252]);
    let [red, _, blue] = at(Correction::new("split_tone").expect("it can be made"), [30; 3]);
    assert!(blue > red, "blue in the shadows");
    let [red, _, blue] = at(Correction::new("split_tone").expect("it can be made"), [220; 3]);
    assert!(red > blue, "and yellow in the light");
    let black_to_white = Correction::new("gradient_map").expect("it can be made");
    let [r, g, b] = at(black_to_white, [200, 20, 10]);
    assert!(r == g && g == b);
}

#[test]
fn a_curve_goes_through_its_points_and_not_past_them() {
    let points = [[20.0, 30.0], [60.0, 200.0], [61.0, 200.0], [150.0, 90.0], [230.0, 90.0]];
    let table = curve_table(&points);
    for [x, y] in points {
        assert_eq!(f32::from(table[x as usize]), y);
    }
    assert!(table[..20].iter().all(|v| *v == 30) && table[231..].iter().all(|v| *v == 90));
    for pair in points.windows(2) {
        let (low, high) = (pair[0][1].min(pair[1][1]), pair[0][1].max(pair[1][1]));
        let between = &table[pair[0][0] as usize..=pair[1][0] as usize];
        assert!(between.iter().all(|v| (low..=high).contains(&f32::from(*v))), "{between:?}");
    }
    assert!(curve_table(&[]).iter().enumerate().all(|(k, v)| k == usize::from(*v)));
    assert_eq!(curve_table(&[[5.0, 7.0]]), [7; 256]);
}
