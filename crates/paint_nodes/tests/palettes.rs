//! The nodes that find colours, and those that give a picture other ones.

mod common;

use std::sync::Arc;

use common::*;
use kiln_layers::few::Own;
use kiln_layers::{Pixel, Pixels};
use kiln_nodes::form::{Plain, Thing};
use kiln_nodes::wires::Dot;
use kiln_paint_nodes::forms::Picture;
use kiln_paint_nodes::mask::Mask;
use kiln_paint_nodes::palette::{Palette, Shares};
use kiln_paint_nodes::palettes::keeping;
use serde_json::{Value, json};

const GREEN: [u8; 3] = [0, 200, 0];

fn rgb([r, g, b, _]: Pixel) -> [u8; 3] {
    [r, g, b]
}

/// Three quarters red, one quarter blue.
fn picture() -> Pixels {
    row(&[RED, RED, RED, BLUE])
}

fn given_palette(colours: &[[u8; 3]]) -> Input {
    (Dot::new("palette"), Arc::new(Palette::new(colours)) as Arc<dyn Thing>)
}

/// What a node keeps once the user made `was` another colour.
fn changed(was: [u8; 3], to: [u8; 3]) -> Value {
    let own = Palette::new(&[was]).0[0];
    json!({ "colours": keeping(&[Own { colour: to, ..own }]) })
}

#[test]
fn a_palette_has_the_colours_of_its_picture_and_shows_their_shares() {
    let made = all_of("palette", json!({}), vec![given("picture", picture())]);
    assert_eq!(at::<Palette>(&made, 0).colours(), [rgb(RED), rgb(BLUE)]);
    let Shares(shares) = at(&made, 1);
    assert_eq!(shares.iter().map(|(_, share)| (share * 100.0).round()).collect::<Vec<_>>(), [75.0, 25.0]);
    assert_eq!(at::<Palette>(&made, 0).plain(), Some(Plain::Colour(rgb(RED))), "a setting takes the first one");
}

#[test]
fn each_picture_counts_the_same_whatever_its_size() {
    let inputs = vec![given("picture", Pixels::filled([40, 10], RED)), given("picture", Pixels::filled([4, 4], BLUE))];
    let Shares(shares) = at(&all_of("palette", json!({}), inputs), 1);
    assert!(shares.len() == 2 && shares.iter().all(|(_, share)| (share - 0.5).abs() < 0.01), "{shares:?}");
}

/// What follows a palette goes by the ids of its colours.
#[test]
fn the_same_colour_has_the_same_id_each_time() {
    let (one, other) = (Palette::new(&[rgb(RED), rgb(BLUE)]), Palette::new(&[GREEN, rgb(BLUE)]));
    assert_eq!(one.0[1].id, other.0[1].id);
    assert_ne!(one.0[0].id, other.0[0].id);
}

#[test]
fn a_palette_that_keeps_its_colours_does_not_look_at_the_picture() {
    let made = all_of("palette", changed(rgb(RED), GREEN), vec![given("picture", picture())]);
    assert_eq!(at::<Palette>(&made, 0).colours(), [GREEN]);
    assert_eq!(at::<Palette>(&all_of("palette", changed(rgb(RED), GREEN), vec![]), 0).colours(), [GREEN], "nor does it need one");
}

#[test]
fn a_changed_colour_finds_what_it_stands_for() {
    let own = Own { colour: GREEN, ..Palette::new(&[[250, 4, 0]]).0[0] };
    let near = Palette::found(&[rgb(BLUE), rgb(RED)], &[own]);
    assert_eq!(near.colours(), [rgb(BLUE), GREEN], "the picture was painted on since");
    let gone = Palette::found(&[rgb(BLUE)], &[own]);
    assert_eq!(gone.colours(), [rgb(BLUE), GREEN], "it stays at the end");
}

#[test]
fn shades_go_from_light_to_dark_around_each_colour() {
    let made = at::<Palette>(&all_of("shades", json!({}), vec![given_palette(&[[100, 100, 100], GREEN])]), 0).colours();
    assert_eq!(made.len(), 10);
    assert_eq!((made[2], made[7]), ([100; 3], GREEN));
    assert!(made[..5].is_sorted_by(|a, b| a[0] > b[0]), "{made:?}");
}

#[test]
fn a_shade_keeps_its_id_when_its_colour_changes() {
    let own = Palette::new(&[rgb(RED), rgb(BLUE)]).0.to_vec();
    let shades = |list: &[Own]| {
        let given = (Dot::new("palette"), Arc::new(Palette::from_list(list)) as Arc<dyn Thing>);
        at::<Palette>(&all_of("shades", json!({}), vec![given]), 0).0.to_vec()
    };
    let (before, after) = (shades(&own), shades(&[Own { colour: GREEN, ..own[0] }, own[1]]));
    let same = |of: fn(&Own) -> String| before.iter().map(of).eq(after.iter().map(of));
    assert!(same(|own| own.id.to_string()) && same(|own| format!("{:?}", own.began)));
    assert_eq!((after[2].colour, after[7].colour), (GREEN, rgb(BLUE)));
    assert_eq!(shades(&after).len(), 50, "shades of shades are all there");
}

#[test]
fn a_palette_that_keeps_its_colours_still_tells_how_much_each_takes() {
    let own = Palette::new(&[rgb(RED), rgb(BLUE)]).0.to_vec();
    let kept = json!({ "colours": keeping(&[Own { colour: GREEN, ..own[0] }, own[1]]) });
    let made = all_of("palette", kept.clone(), vec![given("picture", picture())]);
    let shares = &at::<Shares>(&made, 1).0;
    assert_eq!(shares.iter().map(|(colour, _)| *colour).collect::<Vec<_>>(), [GREEN, rgb(BLUE)]);
    assert!((shares.iter().map(|(_, share)| share).sum::<f32>() - 1.0).abs() < 1e-5);
    assert!(all_of("palette", kept, vec![]).get(1).is_none_or(Option::is_none), "there is no picture");
}

#[test]
fn indexed_pictures_have_only_the_colours_of_the_palette() {
    let noisy: Vec<Pixel> = (0..=255).map(|v| [v, 255 - v, v / 2, 255]).collect();
    let list = [[0, 255, 0], [255, 0, 120]];
    for dither in [0.0, 100.0] {
        let made = make("index", json!({ "dither": dither }), vec![given("picture", row(&noisy)), given_palette(&list)]);
        assert!((0..256).all(|x| list.contains(&rgb(made.get([x, 0])))));
    }
    let made = all_of("index", changed(rgb(RED), GREEN), vec![given("picture", picture())]);
    assert_eq!(rgb(at::<Picture>(&made, 0).0.get([0, 0])), GREEN, "a colour that is changed in the node changes the picture");
    assert!(at::<Palette>(&made, 1).colours().contains(&GREEN));
}

#[test]
fn colours_are_swapped_by_hand_or_by_their_order() {
    let made = make("palette_swap", changed(rgb(RED), GREEN), vec![given("picture", picture())]);
    assert_eq!([0, 3].map(|x| made.get([x, 0])), [[0, 200, 0, 255], BLUE]);
    let by_palette = vec![given("picture", picture()), given_palette(&[GREEN, [9, 9, 9]])];
    let made = make("palette_swap", json!({}), by_palette);
    assert_eq!([0, 3].map(|x| made.get([x, 0])), [[0, 200, 0, 255], [9, 9, 9, 255]]);
}

#[test]
fn a_palette_recolours_by_nearness_and_by_light() {
    let to = [[10, 0, 60], [250, 220, 200]];
    let run = |kind: &str, pixels: &[Pixel]| make(kind, json!({}), vec![given("picture", row(pixels)), given_palette(&to)]);
    let near = run("palette_snap", &[BLUE, WHITE, CLEAR]);
    assert_eq!([0, 1].map(|x| rgb(near.get([x, 0]))), to);
    assert_eq!(near.get([2, 0]), CLEAR);
    let lit = run("palette_light", &[BLACK, WHITE]);
    assert_eq!([0, 1].map(|x| rgb(lit.get([x, 0]))), to);
}

#[test]
fn a_picture_takes_the_mood_of_another() {
    let warm = Pixels::from_rows([2, 1], &[[200, 90, 40, 255], [240, 160, 90, 255]]).unwrap();
    let cold = row(&[[40, 60, 120, 255], [90, 120, 200, 255]]);
    let made = make("palette_mood", json!({}), vec![given("picture", cold.clone()), given("palette", warm)]);
    let [r, _, b, _] = made.get([0, 0]);
    assert!(r > b, "it is warm now: {r} {b}");
    let empty = make("palette_mood", json!({}), vec![given("picture", cold.clone()), given("palette", Pixels::new([2, 1]))]);
    assert_eq!(empty, cold, "a picture with nothing on it has no mood");
}

#[test]
fn each_ink_prints_where_its_colour_is() {
    let made = all_of("ink_split", json!({ "count": 2 }), vec![given("picture", picture())]);
    assert_eq!(at::<Mask>(&made, 0).values(), [255, 255, 255, 0]);
    assert_eq!(at::<Mask>(&made, 1).values(), [0, 0, 0, 255]);
    assert!(made[2].is_none() && made.len() == 9, "eight dots, and the picture that it shows");
}
