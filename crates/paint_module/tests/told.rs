//! What nodes show of a picture: words, tones, how near colours are, and two pictures with a line between them.
mod common;

use common::canvas::{SIZE, drawing};
use common::*;
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_nodes::board::{Node, Place};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, Took, WHOLE};
use serde_json::json;

const GRIP: &str = "The line between the two pictures";

/// The user in a white canvas, which goes into these dots of a node of this kind beside it.
fn beside(kind: &str, dots: &[&str], dpi: Option<u32>) -> (Kiln, Place) {
    let mut hero = drawing();
    let (document, node) = (hero.board.id, Id::random());
    let (canvas, own) = hero.board.canvases.iter_mut().next().unwrap();
    own.other.extend(dpi.map(|dpi| ("dpi".to_string(), json!(dpi))));
    let whole = From { place: Place::canvas(document, *canvas), dot: Dot::new(WHOLE) };
    let took = |dot: &&str| match *dot {
        "many" => ("picture".into(), Took::Many(vec![(Id::random(), whole.clone()), (Id::random(), whole.clone())])),
        dot => (dot.into(), Took::One(whole.clone())),
    };
    let takes = dots.iter().map(took).collect();
    hero.board.nodes.insert(node, Node { kind: kind.into(), at: [SIZE[0] as i32 + 60, 0], takes, ..Node::default() });
    let mut kiln = with_drawings(&[("hero", &hero)]);
    kiln.go_into("hero");
    (kiln, Place::node(document, node))
}

/// Waits until these words are there.
#[track_caller]
fn says(kiln: &mut Kiln, words: &str) {
    for _ in 0..200 {
        if kiln.shows(words) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        kiln.harness.step();
    }
    panic!("it never said {words}");
}

#[test]
fn picture_info_prints_as_large_as_its_canvas_says() {
    let [w, h] = SIZE;
    for (dpi, right) in [(None, 72.0), (Some(300), 300.0)] {
        let (mut kiln, _) = beside("picture_info", &["picture"], dpi);
        says(&mut kiln, &format!("{w} × {h} pixels"));
        let [wide, high] = SIZE.map(|side| side as f32 / right * 2.54);
        says(&mut kiln, &format!("{wide:.1} × {high:.1} cm at {right} dpi"));
    }
}

#[test]
fn three_tones_say_how_much_each_takes() {
    let (mut kiln, _) = beside("view_tones", &["picture"], None);
    says(&mut kiln, "Dark 0%, Middle 0%, Light 100%");
}

#[test]
fn compared_colours_have_the_names_of_their_pictures() {
    let names = |kiln: &Kiln| kiln.harness.query_all_by_label("hero").count();
    let (mut kiln, _) = beside("picture_info", &["picture"], None);
    says(&mut kiln, "1 colour");
    let without = names(&kiln);
    let (mut kiln, _) = beside("compare_colours", &["many"], None);
    says(&mut kiln, "Reference");
    says(&mut kiln, "100%");
    assert_eq!(names(&kiln), without + 2);
}

#[test]
fn a_silhouette_says_what_it_needs() {
    let (mut kiln, _) = beside("view_silhouette", &["picture"], None);
    says(&mut kiln, "Nothing here is see-through");
}

/// The line changes only what is seen: it is no step, and nothing is unsaved.
#[test]
fn the_line_between_two_pictures_is_dragged() {
    let (mut kiln, _) = beside("before_after", &["picture", "after"], None);
    says(&mut kiln, GRIP);
    let place = |kiln: &Kiln| kiln.harness.get_by_label(GRIP).rect().center();
    let from = place(&kiln);
    let to = from + vec2(30.0, 0.0);
    let button = |pos: Pos2, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for event in [
        Event::PointerMoved(from),
        button(from, true),
        Event::PointerMoved(from + vec2(15.0, 0.0)),
        Event::PointerMoved(to),
        button(to, false),
    ] {
        kiln.harness.event(event);
        kiln.harness.step();
    }
    kiln.step();
    assert!((place(&kiln).x - to.x).abs() < 3.0);
    assert!(!kiln.project().has_unsaved());
}
