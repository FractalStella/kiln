//! Nodes that only show something of a picture, and those that go on with one thing or another.

mod common;

use std::sync::Arc;

use common::{BLACK, BLUE, CLEAR, RED, WHITE, all_of, at, given, given_mask, make, row};
use kiln_layers::Pixels;
use kiln_nodes::form::{Number, Thing, is};
use kiln_nodes::wires::Dot;
use kiln_paint_nodes::forms::Picture;
use kiln_paint_nodes::mask::Mask;
use kiln_paint_nodes::palette::Palette;
use kiln_paint_nodes::told::{Compared, Facts, Info, Matches, Toned};
use serde_json::{Value, json};

#[test]
fn a_picture_is_shown_in_each_way() {
    let first = |kind: &str| at::<Picture>(&all_of(kind, json!({}), vec![given("picture", row(&[RED, CLEAR]))]), 0).0.get([0, 0]);
    assert_eq!(first("view_values"), [127, 127, 127, 255]);
    assert_eq!(first("view_mirror"), CLEAR);
    assert_eq!(first("view_silhouette"), BLACK);
    assert_eq!(first("view_saturation"), WHITE);
    assert!(first("colour_blind")[1] > 100, "red gains green");
    assert_eq!(first("view_blur")[3], 255);
}

#[test]
fn a_silhouette_asks_for_a_see_through_picture() {
    let Facts(said) = at(&all_of("view_silhouette", json!({}), vec![given("picture", row(&[RED]))]), 0);
    assert_eq!(said.len(), 2);
}

#[test]
fn the_three_tones_come_with_their_shares() {
    let toned: Toned = at(&all_of("view_tones", json!({}), vec![given("picture", row(&[BLACK, BLACK, BLACK, WHITE]))]), 0);
    assert_eq!((toned.shares, toned.picture.size()), ([0.75, 0.0, 0.25], [4, 1]));
}

#[test]
fn before_and_after_needs_both() {
    let before = || given("picture", row(&[RED]));
    let compared: Compared = at(&all_of("before_after", json!({}), vec![before(), given("after", row(&[BLUE]))]), 0);
    assert_eq!([compared.before.get([0, 0]), compared.after.get([0, 0])], [RED, BLUE]);
    assert!(all_of("before_after", json!({}), vec![before()])[0].is_none());
}

#[test]
fn a_picture_is_told_in_words() {
    let info: Info = at(&all_of("picture_info", json!({}), vec![given("picture", row(&[RED, RED, RED, RED, RED, RED, RED, CLEAR]))]), 0);
    assert_eq!(info, Info { size: [8, 1], colours: 1, clear: 1 });
    assert_eq!(info.facts(300.0).0, ["8 × 1 pixels", "0.1 × 0.0 cm at 300 dpi", "1 colour", "12% see-through", "Power-of-two size"]);
    let large = Info { size: [1000, 1000], colours: usize::MAX, clear: 1 };
    let right =
        ["1000 × 1000 pixels", "35.3 × 35.3 cm at 72 dpi", "Over 100000 colours", "Under 1% see-through", "Not a power-of-two size"];
    assert_eq!(large.facts(72.0).0, right);
}

#[test]
fn pictures_with_the_same_colours_match() {
    let all = [RED, RED, BLUE].map(|colour| given("picture", Pixels::filled([20, 20], colour)));
    let Matches(all) = at(&all_of("compare_colours", json!({}), all.to_vec()), 0);
    assert!(all[1].close > 0.95 && all[2].close < 0.5, "{all:?}");
    let Facts(said) = at(&all_of("compare_colours", json!({}), vec![given("picture", row(&[RED]))]), 0);
    assert_eq!(said, ["Join another picture"]);
}

#[test]
fn a_part_is_left_out_when_the_other_picture_is_not_there() {
    let shown = |yes: bool| make("if_picture", json!({ "yes": yes }), vec![given("then", row(&[RED, RED]))]);
    assert_eq!([shown(true).get([0, 0]), shown(false).get([0, 0])], [RED, CLEAR]);
    assert_eq!(shown(false).size(), [2, 1]);
    assert!(all_of("if_picture", json!({}), vec![])[0].is_none());
    let mask = Mask::new([2, 1], vec![255, 90]).unwrap();
    let masked = |yes: bool| at::<Mask>(&all_of("if_mask", json!({ "yes": yes }), vec![given_mask("then", &mask)]), 0);
    assert_eq!([masked(true).values().to_vec(), masked(false).values().to_vec()], [vec![255, 90], vec![0, 0]]);
}

#[test]
fn if_goes_on_with_a_whole_palette_or_one_colour() {
    let palette: Arc<dyn Thing> = Arc::new(Palette::new(&[[1, 2, 3], [4, 5, 6]]));
    let colours = |yes: bool| {
        let settings = json!({ "yes": yes, "otherwise": "#0000ff" });
        at::<Palette>(&all_of("if_colour", settings, vec![(Dot::new("then"), palette.clone())]), 0)
    };
    assert_eq!([colours(true).colours().len(), colours(false).colours().len()], [2, 1]);
}

#[test]
fn a_picture_is_measured() {
    let made = all_of("measure", json!({}), vec![given("picture", row(&[WHITE, CLEAR]))]);
    let numbers: Vec<Value> = made[..4].iter().map(|made| is::<Number>(made.as_deref().unwrap()).unwrap().0.round().into()).collect();
    assert_eq!(numbers, [2.0, 1.0, 100.0, 50.0]);
    assert_eq!(at::<Facts>(&made, 4).0, ["2 × 1 pixels", "100% light", "50% painted"]);
}
