//! Tests of the rules for wires.

mod common;

use common::{Project, from_first};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, Refused, To};

fn refusal(project: &mut Project, from: From, to: Place, key: &str) -> Option<String> {
    project.whole().refuses(&from, &To { place: to, dot: Dot::new(key) }).map(|why| why.to_string())
}

#[test]
fn a_dot_says_what_it_takes() {
    let mut project = Project::new();
    let (hero, front, blur, number) = (project.shape("Hero"), project.picture("Front"), project.node("blur"), project.node("number"));
    let number = From { place: number, dot: Dot::new("number") };
    assert_eq!(refusal(&mut project, from_first(front), blur, "picture"), None);
    let why = refusal(&mut project, from_first(hero), blur, "picture");
    assert_eq!(why.as_deref(), Some("This dot takes picture, and the wire brings shape"));
    assert_eq!(refusal(&mut project, number.clone(), blur, "size"), None, "a wire can set a setting");
    assert_eq!(refusal(&mut project, number.clone(), blur, "wrap").as_deref(), Some("No number goes in here"));
    assert_eq!(refusal(&mut project, number.clone(), blur, "note").as_deref(), Some("No number goes in here"));
    assert_eq!(refusal(&mut project, number, front, "layer").as_deref(), Some("A canvas with pictures takes no number"));
    assert_eq!(refusal(&mut project, from_first(front), hero, "layer").as_deref(), Some("A canvas with shapes takes no picture"));
    let gone = Place::node(project.pictures, Id::random());
    assert_eq!(project.whole().refuses(&from_first(gone), &To { place: blur, dot: Dot::new("picture") }), Some(Refused::Gone));
}

#[test]
fn nothing_feeds_itself() {
    let mut project = Project::new();
    let (front, back, blur) = (project.picture("Front"), project.picture("Back"), project.node("blur"));
    project.join(front, blur, "picture");
    project.join(blur, back, "layer");
    let why = Some("This would feed itself: cut a wire of the loop first".to_string());
    assert_eq!(refusal(&mut project, from_first(back), front, "layer"), why);
    assert_eq!(refusal(&mut project, from_first(front), front, "layer"), why);
    assert_eq!(refusal(&mut project, from_first(blur), blur, "picture"), why);
}

#[test]
fn going_back_and_forth_between_modules_is_fine() {
    let mut project = Project::new();
    let (first, second) = (project.shape("First"), project.picture("Second"));
    let third = project.shape("Third");
    project.drawn(second).form = common::SHAPE;
    project.join(first, second, "layer");
    project.join(second, third, "layer");
    assert_eq!(project.whole().wires().len(), 2);
}

#[test]
fn a_dot_for_one_wire_takes_the_new_one() {
    let mut project = Project::new();
    let (front, back, blur) = (project.picture("Front"), project.picture("Back"), project.node("blur"));
    project.join(front, blur, "picture");
    project.join(back, blur, "picture");
    let wires = project.whole().wires_into(blur);
    assert_eq!(wires.iter().map(|wire| wire.from.place).collect::<Vec<_>>(), [back]);
}

#[test]
fn a_dot_for_many_keeps_their_order_and_none_twice() {
    let mut project = Project::new();
    let (front, back, stack) = (project.picture("Front"), project.picture("Back"), project.node("stack"));
    project.join(front, stack, "pictures");
    project.join(back, stack, "pictures");
    let sources = |project: &mut Project| project.whole().wires_into(stack).iter().map(|wire| wire.from.place).collect::<Vec<_>>();
    assert_eq!(sources(&mut project), [front, back]);
    project.join(front, stack, "pictures");
    assert_eq!(sources(&mut project), [back, front], "it goes to the end");
    let side = project.picture("Side");
    let first = project.whole().wires_into(stack)[0].to.clone();
    drop(project.whole().join(from_first(side), first.clone()).unwrap());
    assert_eq!(sources(&mut project), [side, front], "one of them can be replaced");
    drop(project.whole().cut(&first));
    assert_eq!(sources(&mut project), [front]);
}

#[test]
fn a_canvas_that_follows_another_source_keeps_what_is_on_top() {
    let mut project = Project::new();
    let (front, side, back) = (project.picture("Front"), project.picture("Side"), project.picture("Back"));
    project.join(front, back, "layer");
    project.drawn(back).layers[0].on_top = "hat".into();
    let wire = project.whole().wires_into(back)[0].clone();
    project.there_and_back(|whole| whole.join(from_first(side), wire.to.clone()).unwrap());
    let layer = &project.drawn(back).layers[0];
    assert_eq!((&layer.from.place, layer.on_top.as_str()), (&side, "hat"));
}

#[test]
fn one_layer_of_a_canvas_can_go_out_alone() {
    let mut project = Project::new();
    let (front, back, blur) = (project.picture("Front"), project.picture("Back"), project.node("blur"));
    project.join(front, back, "layer");
    let layer = Dot::of("layer", project.drawn(back).layers[0].id);
    assert_eq!(refusal(&mut project, From { place: back, dot: layer }, blur, "picture"), None);
    let gone = Dot::of("layer", Id::random());
    let why = refusal(&mut project, From { place: back, dot: gone }, blur, "picture");
    assert_eq!(why.as_deref(), Some("Nothing comes out here yet: join something to it first"));
}

#[test]
fn a_reroute_gives_what_goes_in() {
    let mut project = Project::new();
    let (front, blur, reroute, number) = (project.picture("Front"), project.node("blur"), project.node("reroute"), project.node("number"));
    let out = From { place: reroute, dot: Dot::new("out") };
    assert_eq!(project.whole().refuses(&out, &To { place: blur, dot: Dot::new("picture") }), Some(Refused::NothingComes));
    project.join(front, reroute, "in");
    drop(project.whole().join(out.clone(), To { place: blur, dot: Dot::new("picture") }).unwrap());
    let why = refusal(&mut project, From { place: number, dot: Dot::new("number") }, reroute, "in");
    assert_eq!(why.as_deref(), Some("This dot takes picture, and the wire brings number"), "what comes after has to take it");
    assert_eq!(project.whole().form(&out), Some(common::PICTURE));
}

#[test]
fn a_node_goes_in_the_middle_of_a_wire() {
    let mut project = Project::new();
    let (front, back) = (project.picture("Front"), project.picture("Back"));
    project.join(front, back, "layer");
    let (blur, palette) = (project.node("blur"), project.node("palette"));
    let wire = project.whole().wires_into(back)[0].clone();
    let before = project.seen();
    assert!(project.whole().insert(palette, &wire).is_err(), "a canvas takes no palette");
    assert_eq!(project.seen(), before, "nothing stays half done");
    project.there_and_back(|whole| whole.insert(blur, &wire).unwrap());
    assert_eq!(project.whole().wires_into(back)[0].from.place, blur);
    assert_eq!(project.whole().wires_into(blur)[0].from.place, front);
}

#[test]
fn two_canvases_can_look_at_each_other() {
    let mut project = Project::new();
    let (first, second) = (project.picture("First"), project.picture("Second"));
    project.join(first, second, "layer");
    project.join(second, first, "layer");
    assert!(project.drawn(first).layers[0].is_guide && !project.drawn(second).layers[0].is_guide);
    let third = project.picture("Third");
    project.join(second, third, "layer");
    project.join(third, first, "layer");
    assert!(project.drawn(first).layers[1].is_guide, "also round another one");
    // A node in between cannot be only looked at.
    let blur = project.node("blur");
    project.join(third, blur, "picture");
    assert!(refusal(&mut project, from_first(first), first, "layer").is_some(), "nothing looks at itself");
    for canvas in [first, second, third] {
        assert!(project.whole().wrong_at(canvas).is_none());
    }
}

#[test]
fn a_canvas_that_was_changed_without_its_wires_says_what_is_wrong() {
    let mut project = Project::new();
    let (first, second) = (project.picture("First"), project.picture("Second"));
    project.join(first, second, "layer");
    project.join(second, first, "layer");
    // The guide becomes a layer like any other.
    project.drawn(first).layers[0].is_guide = false;
    assert!(matches!(project.whole().wrong_at(first), Some(Refused::Loop)));
    project.drawn(first).layers[0].is_guide = true;
    let layer = project.drawn(second).layers[0].clone();
    let third = project.picture("Third");
    let alone = From { place: second, dot: Dot::of("layer", layer.id) };
    drop(project.whole().join(alone, To { place: third, dot: Dot::new("layer") }).unwrap());
    project.drawn(second).layers.clear();
    assert!(matches!(project.whole().wrong_at(second), Some(Refused::InUse { users, .. }) if users == [third]));
}
