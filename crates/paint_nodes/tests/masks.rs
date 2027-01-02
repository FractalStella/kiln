//! The nodes that make masks, change them and use them.

mod common;

use common::*;
use kiln_layers::Pixels;
use kiln_paint_nodes::mask::Mask;
use serde_json::{Value, json};

/// A mask in one row.
fn mask(values: &[u8]) -> Mask {
    Mask::new([values.len() as u32, 1], values.to_vec()).unwrap()
}

fn mask_of(kind: &str, settings: Value, pixels: Pixels) -> Vec<u8> {
    at::<Mask>(&all_of(kind, settings, vec![given("picture", pixels)]), 0).values().to_vec()
}

#[test]
fn a_colour_makes_a_mask_of_where_it_is() {
    let exact = json!({ "colour": "#ff0000", "reach": 1.0, "soft": 0.0 });
    assert_eq!(mask_of("mask_colour", exact, row(&[RED, BLUE, CLEAR, RED])), [255, 0, 0, 255]);
    let all = json!({ "colour": "#ff0000", "reach": 100.0, "soft": 0.0 });
    assert_eq!(mask_of("mask_colour", all, row(&[RED, BLUE, CLEAR]))[..2], [255, 255]);
}

#[test]
fn light_is_three_masks_that_come_to_the_whole() {
    let grey = |v: u8| [v, v, v, 255];
    let picture = row(&[BLACK, grey(128), WHITE]);
    let made = all_of("mask_light", json!({ "soft": 0.0 }), vec![given("picture", picture)]);
    let values = |n: usize| at::<Mask>(&made, n).values().to_vec();
    assert_eq!([values(0), values(1), values(2)], [[255, 0, 0], [0, 255, 0], [0, 0, 255]].map(Vec::from));
    assert_eq!(made.len(), 4, "the last one is what the node shows");
    let shown = values(3);
    assert!(shown[0] < shown[1] && shown[1] < shown[2]);
}

#[test]
fn a_shape_is_where_there_is_paint() {
    let picture = row(&[RED, CLEAR, [0, 0, 0, 90]]);
    assert_eq!(mask_of("mask_shape", json!({}), picture.clone()), [255, 0, 90]);
    assert_eq!(mask_of("mask_shape", json!({ "invert": true }), picture), [0, 255, 165]);
}

#[test]
fn a_picture_shows_only_in_the_mask() {
    let cut = |settings: Value| {
        let inputs = vec![given("picture", row(&[RED, RED, BLUE])), given_mask("mask", &mask(&[255, 0, 128]))];
        make("mask_apply", settings, inputs).read(kiln_layers::Area::new(0, 0, 3, 1))
    };
    assert_eq!(cut(json!({})), [RED, CLEAR, [0, 0, 255, 128]]);
    assert_eq!(cut(json!({ "invert": true })), [CLEAR, RED, [0, 0, 255, 127]]);
}

#[test]
fn masks_go_through_their_nodes() {
    let run = |kind: &str, settings: Value, inputs: Vec<Input>| at::<Mask>(&all_of(kind, settings, inputs), 0).values().to_vec();
    let (a, b) = (mask(&[255, 255, 0, 0]), mask(&[0, 255, 255, 0]));
    let both = || vec![given_mask("mask", &a), given_mask("mask", &b)];
    assert_eq!(run("mask_combine", json!({}), both()), [255, 255, 255, 0]);
    assert_eq!(run("mask_combine", json!({ "how": "take_away" }), both()), [255, 0, 0, 0]);
    assert_eq!(run("mask_combine", json!({ "how": "overlap" }), both()), [0, 255, 0, 0]);
    assert_eq!(run("mask_grow", json!({ "grow": 0.0, "invert": true }), vec![given_mask("mask", &a)]), [0, 0, 255, 255]);
}

#[test]
fn a_fade_falls_from_the_inner_mask_to_the_edge_of_the_outer_one() {
    let side = 41;
    let disc = |r: i32| {
        let is_in = |i: i32| (i % side - 20).pow(2) + (i / side - 20).pow(2) <= r * r;
        Mask::new([side as u32; 2], (0..side * side).map(|i| if is_in(i) { 255 } else { 0 }).collect()).unwrap()
    };
    for how in ["curve", "straight"] {
        let inputs = vec![given_mask("inner", &disc(4)), given_mask("outer", &disc(16))];
        let made = at::<Mask>(&all_of("mask_fade", json!({ "how": how }), inputs), 0);
        let along = [20, 26, 30, 34, 39].map(|x| made.at([x, 20]));
        assert!(along.is_sorted_by(|a, b| a >= b) && along[0] == 255 && along[4] == 0, "{how}: {along:?}");
        assert!(along[2] > 0 && along[2] < 255, "{how}: {along:?}");
    }
}

#[test]
fn channels_come_apart_and_together_again() {
    let picture = row(&[[10, 20, 30, 255], [200, 100, 50, 128]]);
    let made = all_of("channels_split", json!({}), vec![given("picture", picture.clone())]);
    let masks: Vec<Mask> = (0..4).map(|n| at(&made, n)).collect();
    assert_eq!(masks[1].values(), [20, 100]);
    let dots = ["red", "green", "blue", "alpha"];
    let inputs = dots.iter().zip(&masks).map(|(dot, mask)| given_mask(dot, mask)).collect();
    assert_eq!(make("channels_join", json!({}), inputs), picture);
    let one = make("channels_join", json!({}), vec![given_mask("green", &masks[1])]);
    assert_eq!(one.get([1, 0]), [0, 100, 0, 255], "what is missing is black and solid");
}

/// Every filter and every correction with a dot for a mask changes nothing outside it.
#[test]
fn filters_and_corrections_work_only_in_their_mask() {
    let rows: Vec<_> = (0..24 * 24).map(|i| [(i * 7 % 256) as u8, (i % 24 * 10) as u8, (i / 24 * 10) as u8, 255]).collect();
    let picture = Pixels::from_rows([24, 24], &rows).unwrap();
    let none = Mask::new([24, 24], vec![0; 24 * 24]).unwrap();
    let has = |kind: &&kiln_nodes::kind::Kind| {
        let needs_one = kind.takes.iter().filter(|takes| takes.needed).all(|takes| takes.key == "picture");
        needs_one && kind.takes("mask").is_some_and(|takes| !takes.needed) && kind.takes("picture").is_some_and(|takes| takes.needed)
    };
    let mut count = 0;
    for kind in kiln_paint_nodes::kinds().all().filter(has) {
        let inputs = vec![given("picture", picture.clone()), given_mask("mask", &none)];
        assert_eq!(make(kind.key, json!({}), inputs), picture, "{}", kind.key);
        count += 1;
    }
    assert!(count > 30, "only {count} take a mask");
}
