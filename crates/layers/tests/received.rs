//! Tests of pictures that came by a wire, and of where they lie.

mod common;

use std::collections::BTreeSet;

use common::{BLUE, RED, SIZE, block, busy, canvas, id, order, paint};
use kiln_layers::correction::Correction;
use kiln_layers::received::{Came, Lies, Received};
use kiln_layers::{Area, Given, Kind, Layer, Layers, Made, Pixel, Pixels, Place};
use kiln_nodes::board;
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, WHOLE};

/// A layer that a wire from some other canvas brings.
fn received(name: &str) -> Layer {
    let place = board::Place::canvas(Id::random(), Id::random());
    let kind = Kind::Received(Received::new(Lies::waiting(SIZE), SIZE));
    Layer { from: Some(From { place, dot: Dot::new(WHOLE) }), ..Layer::new(name, kind) }
}

/// A canvas with a blue layer and one above it that a wire brings.
fn start() -> (Layers, Id) {
    let layers = canvas(vec![(paint("Own", block(BLUE, Area::new(0, 0, 10, 10))), None), (received("Hero"), None)]);
    let hero = id(&layers, "Hero");
    (layers, hero)
}

fn of(layers: &Layers, id: Id) -> &Received {
    match &layers.get(id).unwrap().kind {
        Kind::Received(received) => received,
        _ => panic!("it is an ordinary layer"),
    }
}

/// A picture of one colour.
fn plain(size: [u32; 2], colour: Pixel) -> Pixels {
    let mut pixels = Pixels::new(size);
    pixels.write(Area::whole(size), &vec![colour; (size[0] * size[1]) as usize]);
    pixels
}

fn at(pixels: &Pixels, x: i32, y: i32) -> Pixel {
    pixels.read(Area::new(x, y, 1, 1))[0]
}

/// The corners of a box that stands straight.
fn straight([x, y]: [f32; 2], [w, h]: [f32; 2]) -> [[f32; 2]; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

#[test]
fn a_picture_comes_into_the_middle_as_large_as_it_is() {
    let (mut layers, hero) = start();
    assert!(of(&layers, hero).lies().is_waiting() && layers.get(hero).unwrap().brought.0.is_none());
    assert!(layers.receive(hero, Some(plain([20, 10], RED)), Some(3)));
    let received = of(&layers, hero);
    assert_eq!(received.lies(), Lies { size: [20, 10], corners: straight([40.0, 35.0], [20.0, 10.0]), smooth: true });
    assert_eq!((layers.get(hero).unwrap().brought.0, received.pixels().size()), (Some(3), SIZE));
    assert_eq!([(40, 35), (59, 44), (39, 35), (60, 44)].map(|(x, y)| at(received.pixels(), x, y)), [RED, RED, [0; 4], [0; 4]]);
    let own = id(&layers, "Own");
    assert!(!layers.receive(own, None, None), "an ordinary layer takes nothing");
}

#[test]
fn what_lies_in_its_own_place_is_not_changed_by_a_single_pixel() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    assert!(*of(&layers, hero).pixels() == busy(1));
}

#[test]
fn a_change_of_the_picture_keeps_where_it_lies() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    let moved = of(&layers, hero).lies().moved(|[x, y]| [x + 7.0, y - 5.0]);
    let turned = of(&layers, hero).lies().moved(|[x, y]| [90.0 - y, x * 0.5 + 4.0]);
    for lies in [moved, turned] {
        layers.place_received(hero, lies);
        // A stroke on it: only a part is another one.
        let mut next = busy(1);
        next.write(Area::new(30, 30, 9, 9), &[RED; 81]);
        layers.receive(hero, Some(next.clone()), None);
        let (mut all, _) = start();
        let other = id(&all, "Hero");
        all.receive(other, Some(next), None);
        all.place_received(other, lies);
        assert!(of(&layers, hero).pixels() == of(&all, other).pixels(), "a part that changed is laid as the whole is");
        assert_eq!(of(&layers, hero).lies(), lies);
        layers.receive(hero, Some(busy(1)), None);
    }
}

#[test]
fn a_picture_of_another_size_keeps_its_corner_and_its_scale() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(plain([10, 10], RED)), None);
    layers.place_received(hero, Lies { size: [10, 10], corners: straight([10.0, 10.0], [20.0, 20.0]), smooth: false });
    layers.receive(hero, Some(plain([20, 10], RED)), None);
    let pixels = of(&layers, hero).pixels();
    assert_eq!([(10, 10), (49, 29), (50, 20), (20, 30)].map(|(x, y)| at(pixels, x, y)), [RED, RED, [0; 4], [0; 4]]);
}

#[test]
fn hard_pixels_stay_hard_and_smooth_ones_mix() {
    let (mut layers, hero) = start();
    let mut two = plain([2, 2], RED);
    two.write(Area::new(1, 0, 1, 2), &[BLUE; 2]);
    layers.receive(hero, Some(two), None);
    let lies = |smooth| Lies { size: [2, 2], corners: straight([0.0, 0.0], [40.0, 40.0]), smooth };
    layers.place_received(hero, lies(false));
    let only = |pixels: &Pixels| pixels.read(Area::new(0, 0, 40, 40)).iter().all(|pixel| [RED, BLUE].contains(pixel));
    assert!(only(of(&layers, hero).pixels()));
    assert_eq!([19, 20].map(|x| at(of(&layers, hero).pixels(), x, 20)), [RED, BLUE]);
    layers.place_received(hero, lies(true));
    assert!(!only(of(&layers, hero).pixels()));
}

#[test]
fn corners_without_room_between_them_show_nothing() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    for corners in [[[5.0, 5.0]; 4], [[0.0, 0.0], [50.0, 50.0], [20.0, 20.0], [70.0, 70.0]]] {
        layers.place_received(hero, Lies { size: SIZE, corners, smooth: true });
        assert_eq!(of(&layers, hero).pixels().size(), SIZE);
    }
}

#[test]
fn nothing_comes_any_more_and_then_it_does_again() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), Some(1));
    let lies = of(&layers, hero).lies().moved(|[x, y]| [x + 3.0, y]);
    layers.place_received(hero, lies);
    layers.receive(hero, None, Some(0));
    assert!(of(&layers, hero).source().is_none() && *of(&layers, hero).pixels() == Pixels::new(SIZE));
    layers.receive(hero, Some(busy(1)), Some(2));
    assert_eq!(of(&layers, hero).lies(), lies);
    assert_eq!(at(of(&layers, hero).pixels(), 23, 60), at(&busy(1), 20, 60));
}

#[test]
fn another_picture_is_no_change_of_the_canvas_but_another_place_is() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    let before = layers.clone();
    layers.receive(hero, Some(busy(2)), None);
    assert!(layers == before);
    layers.place_received(hero, of(&before, hero).lies().moved(|[x, y]| [x, y + 1.0]));
    assert!(layers != before);
}

#[test]
fn it_becomes_an_ordinary_layer_that_looks_the_same() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    let whole = Area::whole(SIZE);
    let before = layers.picture(&mut Made::default(), None).read(whole);
    assert!(layers.to_paint(hero));
    let layer = layers.get(hero).unwrap();
    assert!(matches!(layer.kind, Kind::Paint(_)) && layer.from.is_none());
    assert!(layers.picture(&mut Made::default(), None).read(whole) == before);
}

#[test]
fn a_cut_wire_takes_the_layer_and_undo_brings_it_back() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    let before = layers.clone();
    let lost = layers.lose(hero, Id::random()).unwrap();
    assert_eq!(order(&layers), "Own");
    assert!(layers.lose(id(&layers, "Own"), Id::random()).is_none(), "no wire brought this one");
    layers.give_back(&lost);
    assert!(layers == before && *of(&layers, hero).pixels() == busy(1));
}

#[test]
fn a_canvas_keeps_a_layer_when_its_last_wire_is_cut() {
    let mut layers = canvas(vec![(received("Hero"), None)]);
    let (hero, instead) = (id(&layers, "Hero"), Id::random());
    let before = layers.clone();
    let lost = layers.lose(hero, instead).unwrap();
    assert_eq!(layers.list().iter().map(|layer| layer.id).collect::<Vec<_>>(), [instead]);
    layers.give_back(&lost);
    assert!(layers == before, "the empty one goes again");
    let lost = layers.lose(hero, instead).unwrap();
    *layers.get_mut(instead).unwrap().paint().unwrap() = busy(1);
    layers.give_back(&lost);
    assert_eq!(layers.list().len(), 2, "but not once something was painted on it");
}

#[test]
fn undo_of_a_stroke_leaves_the_wires_as_they_are_now() {
    let (mut older, hero) = start();
    older.receive(hero, Some(busy(1)), Some(1));
    let mut now = older.clone();
    now.receive(hero, Some(busy(2)), Some(2));
    let friend = now.add(received("Friend"), Place::Above, id(&now, "Own")).unwrap();
    older.keep_wires(&now, &BTreeSet::new());
    assert_eq!(order(&older), "Own Friend Hero");
    assert!(*of(&older, hero).pixels() == busy(2) && older.get(hero).unwrap().brought.0 == Some(2), "the newest picture stays");
    // Cut since then.
    now.lose(friend, Id::random());
    now.lose(hero, Id::random());
    older.keep_wires(&now, &[friend].into());
    assert_eq!(order(&older), "Own Friend", "a wire of the step itself is left alone");
}

#[test]
fn what_is_only_to_look_at_is_in_no_picture_that_goes_out() {
    let (mut layers, hero) = start();
    let whole = |picture: Pixels| picture.read(Area::whole(SIZE));
    let (own, mut given) = (id(&layers, "Own"), Given::default());
    let without = whole(given.picture(&layers, None));
    layers.receive(hero, Some(busy(1)), None);
    assert!(whole(given.picture(&layers, None)) != without);
    layers.get_mut(hero).unwrap().only_here = true;
    assert!(layers.is_private(hero) && !layers.is_private(own));
    assert!(whole(given.picture(&layers, None)) == without);
}

#[test]
fn one_layer_goes_out_alone_and_follows_what_changes() {
    let (mut layers, hero) = start();
    layers.receive(hero, Some(busy(1)), None);
    let (own, mut given) = (id(&layers, "Own"), Given::default());
    assert!(given.picture(&layers, Some(own)) == *layers.get(own).unwrap().pixels().unwrap());
    layers.get_mut(own).unwrap().paint().unwrap().write(Area::new(50, 50, 4, 4), &[RED; 16]);
    assert!(given.picture(&layers, Some(own)) == *layers.get(own).unwrap().pixels().unwrap());
    assert!(given.picture(&layers, None) == Given::default().picture(&layers, None), "only a part was made again");
}

#[test]
fn a_correction_layer_follows_its_wire_until_it_is_made_ones_own() {
    let from = From { place: board::Place::node(Id::random(), Id::random()), dot: Dot::new("correction") };
    let wired = Layer { from: Some(from), ..Layer::new("Wired", Kind::Correction(Correction::new("curves").unwrap())) };
    let mut layers = canvas(vec![(paint("Own", block(BLUE, Area::new(0, 0, 10, 10))), None), (wired, None)]);
    let wired = id(&layers, "Wired");
    assert!(layers.receive(wired, Came::Correction(Correction::Invert), Some(4)));
    let now = |layers: &Layers| match &layers.get(wired).unwrap().kind {
        Kind::Correction(correction) => correction.clone(),
        _ => panic!("it is no correction any more"),
    };
    assert_eq!((now(&layers), layers.get(wired).unwrap().brought.0), (Correction::Invert, Some(4)));
    // Nothing comes, or a picture does: it stays as it was.
    layers.receive(wired, Came::Nothing, Some(5));
    layers.receive(wired, Some(plain([5, 5], RED)), Some(6));
    assert_eq!(now(&layers), Correction::Invert);
    layers.to_paint(wired);
    assert!(layers.get(wired).unwrap().from.is_none());
    assert_eq!(now(&layers), Correction::Invert);
}

#[test]
fn a_correction_layer_has_the_name_of_what_its_node_does_until_the_user_names_it() {
    let from = From { place: board::Place::node(Id::random(), Id::random()), dot: Dot::new("correction") };
    let wired = Layer { from: Some(from), ..Layer::new("Invert colours 2", Kind::Correction(Correction::Invert)) };
    let mut layers = canvas(vec![(wired, None)]);
    let id = layers.list()[0].id;
    let posterize = Correction::new("posterize").unwrap();
    layers.receive(id, Came::Correction(posterize.clone()), Some(1));
    assert_eq!(layers.get(id).unwrap().name, format!("{} 2", posterize.label()));
    layers.get_mut(id).unwrap().name = "Mood".into();
    layers.receive(id, Came::Correction(Correction::Invert), Some(2));
    assert_eq!(layers.get(id).unwrap().name, "Mood");
}
