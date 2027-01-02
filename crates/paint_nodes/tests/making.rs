//! The nodes that make pictures and put them together, and the masks that they use.

use std::sync::Arc;

use kiln_layers::{Area, Pixel, Pixels};
use kiln_nodes::board::{Node, Place};
use kiln_nodes::form::{Thing, is};
use kiln_nodes::id::Id;
use kiln_nodes::kind::Asked;
use kiln_nodes::wires::{Dot, From, Took};
use kiln_paint_nodes::forms::Picture;
use kiln_paint_nodes::kinds;
use kiln_paint_nodes::mask::{Join, Mask};
use serde_json::{Value, json};

const SIDE: u32 = 11;
const RED: Pixel = [255, 0, 0, 255];
const BLUE: Pixel = [0, 0, 255, 255];
const WHITE: Pixel = [255; 4];
const BLACK: Pixel = [0, 0, 0, 255];
const CLEAR: Pixel = [0; 4];

/// A red square of 3 pixels in the middle of nothing.
fn square() -> Pixels {
    let mut pixels = Pixels::new([SIDE, SIDE]);
    pixels.write(Area::new(4, 4, 3, 3), &[RED; 9]);
    pixels
}

fn given(dot: &str, pixels: Pixels) -> (Dot, Arc<dyn Thing>) {
    (Dot::new(dot), Arc::new(Picture(pixels)))
}

fn make(kind: &str, settings: Value, inputs: Vec<(Dot, Arc<dyn Thing>)>) -> Pixels {
    let kind = kinds().get(kind).unwrap();
    let node = Node { kind: kind.key.into(), settings: settings.as_object().unwrap().clone(), ..Node::default() };
    let made = (kind.run)(&Asked { kind, node, inputs }).unwrap();
    made[0].as_deref().and_then(is::<Picture>).expect("a picture").0.clone()
}

fn of_one(kind: &str, settings: Value, pixels: Pixels) -> Pixels {
    make(kind, settings, vec![given("picture", pixels)])
}

#[test]
fn a_blend_uses_its_mode_opacity_and_mask() {
    let (lower, upper) = (Pixels::filled([4, 2], [200, 100, 50, 255]), Pixels::filled([4, 2], [128, 128, 128, 255]));
    let both = || vec![given("picture", lower.clone()), given("upper", upper.clone())];
    let multiplied = make("blend", json!({ "mode": "multiply" }), both()).get([0, 0]);
    assert!(multiplied[0].abs_diff(100) <= 1 && multiplied[1].abs_diff(50) <= 1, "{multiplied:?}");
    assert_eq!(make("blend", json!({ "strength": 0.0 }), both()).get([1, 1]), [200, 100, 50, 255]);
    let mask = Mask::new([4, 2], [255, 0, 0, 0].repeat(2)).unwrap();
    let inputs = both().into_iter().chain([(Dot::new("mask"), Arc::new(mask) as Arc<dyn Thing>)]).collect();
    let some = make("blend", json!({}), inputs);
    assert_eq!([some.get([0, 0]), some.get([1, 0])], [[128, 128, 128, 255], [200, 100, 50, 255]]);
}

#[test]
fn a_smaller_picture_is_blended_in_the_middle() {
    let made = make("blend", json!({}), vec![given("picture", Pixels::filled([5, 5], BLACK)), given("upper", Pixels::filled([1, 1], RED))]);
    assert_eq!([made.get([2, 2]), made.get([1, 2])], [RED, BLACK]);
}

#[test]
fn a_transform_moves_flips_and_turns_by_whole_pixels_exactly() {
    let mut pixels = square();
    assert_eq!(of_one("transform", json!({}), pixels.clone()), pixels);
    assert_eq!(of_one("transform", json!({ "x": 3.0 }), pixels.clone()).get([9, 5]), RED);
    // One corner of its own to tell the sides apart.
    pixels.set([0, 0], RED);
    let last = SIDE as i32 - 1;
    assert_eq!(of_one("transform", json!({ "flip_across": true }), pixels.clone()).get([last, 0]), RED);
    assert_eq!(of_one("transform", json!({ "turn": 90.0, "sharp": true }), pixels.clone()).get([last, 0]), RED, "clockwise");
    assert_eq!(of_one("transform", json!({ "size": 50.0 }), pixels).size(), [SIDE, SIDE], "the canvas keeps its size");
}

#[test]
fn sizes_follow_and_stay_within_reason() {
    let twice = of_one("resize", json!({ "sharp": true }), square());
    assert_eq!((twice.size(), twice.get([8, 8]), twice.get([7, 7])), ([22, 22], RED, CLEAR));
    let long = of_one("resize", json!({ "size": 800.0, "sharp": true }), Pixels::filled([4000, 1], RED));
    assert_eq!(long.size(), [8192, 2]);
    let framed = of_one("trim", json!({ "space": 2 }), square());
    assert_eq!((framed.size(), framed.get([1, 1]), framed.get([2, 2])), ([7, 7], CLEAR, RED));
    let whole = of_one("trim", json!({ "trim": false, "space": 2 }), square());
    assert_eq!((whole.size(), whole.get([6, 6])), ([SIDE + 4, SIDE + 4], RED));
    assert_eq!(of_one("trim", json!({ "trim": false, "space": 512 }), Pixels::filled([8000, 1], RED)).size()[0], 8192);
}

#[test]
fn a_picture_is_bent_by_the_red_and_green_of_another() {
    let bent = |by: Pixel| {
        let inputs = vec![given("picture", square()), given("by", Pixels::filled([2, 2], by))];
        make("displace", json!({ "strength": 2.0 }), inputs)
    };
    assert_eq!(bent([128, 128, 0, 255]), square(), "middle grey moves nothing");
    assert_eq!(bent(CLEAR), square());
    // All of red reads from two pixels to the right.
    let moved = bent([255, 128, 0, 255]);
    assert_eq!([moved.get([2, 5]), moved.get([4, 5]), moved.get([5, 5])], [RED, RED, CLEAR]);
}

#[test]
fn a_switch_passes_on_the_one_it_shows() {
    let ids = [Id::random(), Id::random()];
    let from = From { place: Place::node(Id::random(), Id::random()), dot: Dot::new("picture") };
    let shown = |settings: Value, came: &[usize]| {
        let kind = kinds().get("switch").unwrap();
        let mut node = Node { kind: "switch".into(), settings: settings.as_object().unwrap().clone(), ..Node::default() };
        node.takes.insert("picture".into(), Took::Many(ids.iter().map(|id| (*id, from.clone())).collect()));
        let colour = [RED, BLUE];
        let picture = |n: &usize| Arc::new(Picture(Pixels::filled([1, 1], colour[*n]))) as Arc<dyn Thing>;
        let inputs = came.iter().map(|n| (Dot::of("picture", ids[*n]), picture(n))).collect();
        let made = (kind.run)(&Asked { kind, node, inputs }).unwrap();
        made[0].as_deref().and_then(is::<Picture>).map(|picture| picture.0.get([0, 0]))
    };
    assert_eq!(shown(json!({}), &[0, 1]), Some(RED));
    assert_eq!(shown(json!({ "shows": 2 }), &[0, 1]), Some(BLUE));
    assert_eq!(shown(json!({ "shows": 9 }), &[0, 1]), Some(BLUE), "the last one when there are fewer");
    assert_eq!(shown(json!({ "shows": 2 }), &[1]), Some(BLUE), "the wire counts, and not what came");
    assert_eq!(shown(json!({}), &[1]), None);
}

#[test]
fn an_outline_lies_outside_or_inside_the_edge() {
    let drawn = |side: &str| of_one("outline", json!({ "side": side, "colour": "#0000ff", "width": 1.0, "sharp": true }), square());
    let out = drawn("outside");
    assert_eq!([out.get([3, 5]), out.get([5, 5]), out.get([2, 5])], [BLUE, RED, CLEAR]);
    assert_eq!(out.get([3, 3]), CLEAR, "sharp pixels leave the corner out");
    let inner = drawn("inside");
    assert_eq!([inner.get([4, 5]), inner.get([5, 5]), inner.get([3, 5])], [BLUE, RED, CLEAR]);
}

#[test]
fn a_shadow_lies_under_the_shape() {
    let cast = |alone: bool| of_one("shadow", json!({ "x": 2, "y": 0, "blur": 0, "strength": 100.0, "alone": alone }), square());
    let out = cast(false);
    assert_eq!([out.get([6, 5]), out.get([8, 5]), out.get([3, 5])], [RED, BLACK, CLEAR]);
    assert_eq!(cast(true).get([4, 5]), CLEAR);
}

#[test]
fn a_rim_light_is_on_the_side_of_the_light_and_within_the_shape() {
    let lit = |from: f64| {
        let settings = json!({ "colour": "#ffffff", "from": from, "width": 1.0, "soft": 0.0, "strength": 100.0 });
        of_one("rim_light", settings, square())
    };
    let right = lit(0.0);
    assert_eq!([right.get([6, 5]), right.get([4, 5]), right.get([7, 5])], [WHITE, RED, CLEAR]);
    let above = lit(90.0);
    assert_eq!([above.get([5, 4]), above.get([5, 6])], [WHITE, RED]);
}

#[test]
fn a_gradient_goes_from_edge_to_edge_or_outwards() {
    let red = |shape: &str, turn: f64, size: [u32; 2], at: [i32; 2]| {
        of_one("gradient", json!({ "shape": shape, "turn": turn }), Pixels::new(size)).get(at)[0]
    };
    assert!(red("straight", 0.0, [100, 20], [0, 10]) < 5 && red("straight", 0.0, [100, 20], [99, 10]) > 250);
    assert!(red("straight", 90.0, [20, 100], [10, 0]) < 5 && red("straight", 90.0, [20, 100], [10, 99]) > 250);
    assert!(red("round", 0.0, [101, 101], [50, 50]) < 5 && red("round", 0.0, [101, 101], [0, 50]) > 245);
}

#[test]
fn a_pattern_has_two_colours_and_can_be_clear_between() {
    let settings = json!({ "pattern": "checker", "marks": "#ff0000", "clear": true, "cell": 2 });
    let made = of_one("pattern", settings, Pixels::new([8, 8]));
    assert_eq!([made.get([0, 0]), made.get([2, 0]), made.get([2, 2])], [RED, CLEAR, RED]);
}

/// All nodes that turn into each other with the solid colour.
#[test]
fn what_draws_over_a_picture_goes_by_its_opacity() {
    let all = kinds();
    let family = all.family(all.get("solid").unwrap());
    assert_eq!(family.len(), 9);
    for kind in family {
        assert_eq!(of_one(kind.key, json!({ "strength": 0.0 }), square()), square(), "{}", kind.key);
        let size = [90, 70];
        let drawn = || of_one(kind.key, json!({}), Pixels::new(size));
        assert!(!drawn().is_empty(), "{} draws nothing", kind.key);
        assert_eq!(drawn(), drawn(), "{} is another one each time", kind.key);
    }
}

#[test]
fn another_variation_looks_different() {
    for kind in ["clouds", "paper", "cells", "waves", "speed_lines", "focus_lines"] {
        let drawn = |variation: u32| of_one(kind, json!({ "size": 30.0, "variation": variation }), Pixels::new([90, 70]));
        assert_ne!(drawn(1), drawn(2), "{kind}");
    }
}

/// A mask that is full in the square from `from` to `to`, 21 pixels wide and high.
fn mask(from: u32, to: u32) -> Mask {
    let is_in = |i: u32| (from..to).contains(&(i % 21)) && (from..to).contains(&(i / 21));
    Mask::new([21, 21], (0..21 * 21).map(|i| if is_in(i) { 255 } else { 0 }).collect()).unwrap()
}

fn covered(mask: &Mask) -> usize {
    mask.values().iter().filter(|v| **v >= 128).count()
}

#[test]
fn a_mask_grows_and_shrinks_by_pixels() {
    let own = mask(8, 13);
    assert_eq!(covered(&own.grown(0.0, 0.0)), 25);
    let wide = own.grown(3.0, 0.0);
    assert_eq!([wide.at([5, 10]), wide.at([4, 10])], [255, 0]);
    assert_eq!(covered(&own.grown(-1.0, 0.0)), 9);
    let soft = own.grown(0.0, 6.0);
    assert!(soft.at([7, 10]) > 0 && soft.at([10, 10]) < 255, "its edge is blurred");
}

#[test]
fn masks_come_together_three_ways() {
    let (a, b) = (mask(0, 10), mask(5, 15));
    assert_eq!([Join::Add, Join::TakeAway, Join::Overlap].map(|how| covered(&a.joined(&b, how))), [175, 75, 25]);
}

#[test]
fn a_mask_of_another_size_is_stretched() {
    let small = Mask::new([2, 1], vec![255, 0]).unwrap();
    assert_eq!(small.fitted([4, 2]).values(), [255, 255, 0, 0, 255, 255, 0, 0]);
    assert_eq!(Mask::new([0, 0], vec![]).unwrap().fitted([2, 1]).values(), [0, 0]);
    assert!(Mask::new([2, 2], vec![0; 3]).is_none());
}
