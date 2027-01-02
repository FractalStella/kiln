//! Nodes for sprites, and those that put line art and pixel art right.

mod common;

use std::sync::Arc;

use common::{BLACK, BLUE, CLEAR, RED, WHITE, all_of, at, given, given_mask, make, row};
use kiln_layers::{Pixel, Pixels};
use kiln_nodes::board::Node;
use kiln_nodes::wires::Dot;
use kiln_paint_nodes::forms::{Frames, Picture};
use kiln_paint_nodes::kinds;
use kiln_paint_nodes::mask::Mask;
use serde_json::json;

/// Four pieces of four pixels, the second one clear.
fn strip() -> Pixels {
    let pixels: Vec<Pixel> = (0..16 * 4).map(|n| [RED, CLEAR, BLUE, WHITE][n % 16 / 4]).collect();
    Pixels::from_rows([16, 4], &pixels).unwrap()
}

#[test]
fn a_sheet_gives_its_pieces_and_shows_where_it_is_cut() {
    let made = all_of("slice_sheet", json!({ "width": 4, "height": 4 }), vec![given("picture", strip())]);
    let Frames(frames) = at(&made, 0);
    let colours = |pictures: &[Pixels]| pictures.iter().map(|picture| (picture.size(), picture.get([1, 1]))).collect::<Vec<_>>();
    assert_eq!(colours(&frames), [([4, 4], RED), ([4, 4], BLUE), ([4, 4], WHITE)], "the clear one is left out");
    assert_eq!(at::<Picture>(&made, 2).0.get([0, 0]), BLUE);
    assert!(made[4].is_none(), "there is no fourth piece");
    let shown = at::<Picture>(&made, made.len() - 1).0;
    assert_eq!(shown.size(), [16, 4]);
}

#[test]
fn a_sliced_sheet_has_a_dot_more_than_wires_take() {
    let (kind, node) = (kinds().get("slice_sheet").unwrap(), Node::default());
    let names = |wired: &str| -> Vec<String> {
        kind.gives_of(&node, |dot| dot == wired).iter().map(|gives| kind.called(&node, gives.key).unwrap().name).collect()
    };
    assert_eq!(names(""), ["Frames", "Piece 1"]);
    assert_eq!(names("piece_2"), ["Frames", "Piece 1", "Piece 2", "Piece 3"]);
}

#[test]
fn frames_and_sprites_go_on_one_sheet() {
    let frames = (Dot::new("sprites"), Arc::new(Frames(vec![Pixels::filled([4, 4], RED), Pixels::filled([4, 4], BLUE)])) as _);
    let settings = json!({ "layout": "even", "margin": 1 });
    let sheet = make("sprite_sheet", settings, vec![frames, given("sprites", Pixels::filled([4, 4], WHITE))]);
    assert_eq!(sheet.size(), [12, 12]);
    assert_eq!([[1, 1], [7, 1], [1, 7], [7, 7], [0, 0]].map(|place| sheet.get(place)), [RED, BLUE, WHITE, CLEAR, CLEAR]);
}

#[test]
fn a_sprite_faces_both_ways() {
    for (drawn, right) in [("left", [RED, BLUE]), ("right", [BLUE, RED])] {
        let made = all_of("facing", json!({ "drawn": drawn }), vec![given("picture", row(&[RED, BLUE]))]);
        assert_eq!([0, 1].map(|dot| at::<Picture>(&made, dot).0.get([0, 0])), right, "drawn facing {drawn}");
        assert_eq!(at::<Picture>(&made, 2).0.get([0, 0]), BLUE, "it shows the one that is not drawn");
    }
}

#[test]
fn a_picture_is_repeated_as_often_as_asked() {
    let many = make("repeat", json!({ "across": 3, "down": 2 }), vec![given("picture", row(&[RED, BLUE]))]);
    assert_eq!(many.size(), [6, 2]);
    assert_eq!([[0, 0], [1, 0], [4, 1], [5, 1]].map(|place| many.get(place)), [RED, BLUE, RED, BLUE]);
}

#[test]
fn ground_needs_a_middle_and_an_edge() {
    let (middle, edge) = (given("picture", Pixels::filled([8, 8], RED)), given("edge", Pixels::filled([16, 16], BLUE)));
    assert_eq!(make("tileset", json!({}), vec![middle.clone(), edge]).size(), [64, 48]);
    assert!(all_of("tileset", json!({}), vec![middle])[0].is_none());
}

#[test]
fn a_flat_picture_has_a_flat_normal_map() {
    let map = make("normal_map", json!({}), vec![given("picture", Pixels::filled([3, 3], RED))]);
    assert_eq!(map.get([1, 1]), [128, 128, 255, 255]);
}

#[test]
fn lines_come_off_their_paper() {
    let lines = make("extract_lines", json!({}), vec![given("picture", row(&[WHITE, BLACK]))]);
    assert_eq!([lines.get([0, 0])[3], lines.get([1, 0])[3]], [0, 255]);
}

#[test]
fn only_what_the_mask_shows_is_filled() {
    let size = [32, 32];
    let is_in = |n: usize| (12..20).contains(&(n % 32)) && (12..20).contains(&(n / 32));
    let picture: Vec<Pixel> = (0..32 * 32).map(|n| if is_in(n) { BLUE } else { RED }).collect();
    let picture = || given("picture", Pixels::from_rows(size, &picture).unwrap());
    let mask = Mask::new(size, (0..32 * 32).map(|n| if is_in(n) { 255 } else { 0 }).collect()).unwrap();
    let filled = make("fill_holes", json!({}), vec![picture(), given_mask("mask", &mask)]);
    assert!(filled.read(filled.area()).iter().all(|pixel| *pixel == RED));
    assert!(all_of("fill_holes", json!({}), vec![picture()])[0].is_none(), "without a mask there is nothing to fill");
}

#[test]
fn stray_pixels_go_only_when_ticked() {
    let dotted =
        || given("picture", Pixels::from_rows([5, 5], &(0..25).map(|n| if n == 12 { BLUE } else { RED }).collect::<Vec<_>>()).unwrap());
    let middle = |strays: bool| make("clean_pixels", json!({ "strays": strays, "corners": false }), vec![dotted()]).get([2, 2]);
    assert_eq!([middle(true), middle(false)], [RED, BLUE]);
}
