//! Tests of flats layers: their strokes, when their pixels are due, where their lines come from, and what becomes of them.

mod common;

use std::sync::Arc;

use common::{BLUE, RED, SIZE, block, canvas, id, order, paint};
use kiln_base::blend::Blend;
use kiln_layers::flats::{Flats, MOST_COLOURS, Scribble, Scribbles};
use kiln_layers::{Area, Kind, Layer, Layers, Made, Pixels, Reshape};

const WIDE: f32 = 8.0;

fn across(ink: Option<[u8; 3]>, y: f32) -> Scribble {
    Scribble::drawn(ink, WIDE, &[[10.0, y], [50.0, y], [90.0, y]])
}

fn strokes(list: impl IntoIterator<Item = Scribble>) -> Scribbles {
    Scribbles { list: list.into_iter().map(Arc::new).collect(), below: false }
}

/// A flats layer that shows `pixels`.
fn flats(scribbles: Scribbles, pixels: Pixels) -> Layer {
    Layer::new("Flats", Kind::Flats(Flats::new(scribbles, pixels, true)))
}

fn is_due(layers: &Layers) -> bool {
    layers.get(id(layers, "Flats")).unwrap().flats().unwrap().due().is_some()
}

fn lines() -> Layer {
    paint("lines", block([0, 0, 0, 255], Area::new(5, 20, 90, 2)))
}

#[test]
fn a_stroke_keeps_only_the_points_that_it_needs() {
    assert_eq!(across(None, 5.0).points, [[10.0, 5.0], [90.0, 5.0]]);
    let dot = Scribble::drawn(None, WIDE, &[[3.0, 4.0]]);
    assert_eq!(dot.pieces().collect::<Vec<_>>(), [([3.0, 4.0], [3.0, 4.0])]);
}

#[test]
fn a_rubber_cuts_what_it_touches_and_leaves_the_rest() {
    let all = strokes([across(None, 10.0), across(Some([1, 2, 3]), 60.0)]);
    assert!(all.rubbed(&[[50.0, 35.0]], 4.0).is_none(), "it touched nothing");
    let left = all.rubbed(&[[50.0, 0.0], [50.0, 20.0]], 4.0).unwrap();
    assert_eq!(left.list.len(), 3);
    assert!(Arc::ptr_eq(&left.list[2], &all.list[1]));
    let (one, other) = (&left.list[0].points, &left.list[1].points);
    assert!(one.iter().all(|point| point[0] <= 44.0) && other.iter().all(|point| point[0] >= 56.0), "{one:?} {other:?}");
    assert!(strokes([across(None, 10.0)]).rubbed(&[[0.0, 10.0], [100.0, 10.0]], 4.0).unwrap().list.is_empty());
}

#[test]
fn colours_are_told_once_each_and_not_too_many() {
    let inks = [Some([9, 9, 9]), None, Some([1, 2, 3]), Some([9, 9, 9])];
    assert_eq!(strokes(inks.map(|ink| across(ink, 5.0))).colours(), [[9, 9, 9], [1, 2, 3]]);
    let many = (0..300u16).map(|n| across(Some([(n / 256) as u8, n as u8, 0]), 5.0));
    assert_eq!(strokes(many).colours().len(), MOST_COLOURS);
}

#[test]
fn pixels_are_due_until_they_show_the_strokes_of_now() {
    let first = strokes([across(Some([200, 20, 10]), 40.0)]);
    let mut layers = canvas(vec![(flats(first.clone(), block(RED, Area::new(0, 22, 100, 58))), None), (lines(), None)]);
    let flats = id(&layers, "Flats");
    assert!(!is_due(&layers));
    let second = first.with(across(None, 70.0));
    layers.set_scribbles(flats, second);
    assert!(is_due(&layers));
    // Those of an older version come too late.
    layers.show_flats(flats, &Arc::new(first.clone()), Some(&Pixels::new(SIZE)));
    assert!(is_due(&layers));
    let now = layers.get(flats).unwrap().flats().unwrap().scribbles().clone();
    layers.show_flats(flats, &now, Some(&Pixels::new([3, 3])));
    assert!(is_due(&layers), "a picture of another size is not for this canvas");
    layers.show_flats(flats, &now, Some(&block(BLUE, Area::new(0, 22, 100, 20))));
    assert!(!is_due(&layers));
    layers.flats_again(flats);
    assert!(is_due(&layers));
    layers.show_flats(flats, &now, None);
    assert!(!is_due(&layers), "nobody tries again what cannot be made");
}

#[test]
fn another_picture_of_the_same_strokes_is_no_change() {
    let all = strokes([across(None, 5.0)]);
    let (one, other) = (Flats::new(all.clone(), Pixels::new(SIZE), true), Flats::new(all.clone(), block(RED, Area::whole(SIZE)), false));
    assert!(one == other);
    assert!(one != Flats::new(all.with(across(None, 9.0)), Pixels::new(SIZE), true));
}

#[test]
fn the_first_stroke_puts_a_layer_below_the_lines() {
    let blank = || paint("empty", Pixels::new(SIZE));
    let mut layers = canvas(vec![(blank(), None), (lines(), None)]);
    let top = id(&layers, "empty");
    let new = layers.add_flats(top, across(Some([1, 2, 3]), 40.0)).unwrap();
    assert_eq!(order(&layers), "empty Flats lines");
    assert_eq!((layers.flats_near(top), layers.flats_near(new)), (Some(new), Some(new)));
    assert!(is_due(&layers));
    let nothing = canvas(vec![(blank(), None)]);
    assert!(nothing.clone().add_flats(id(&nothing, "empty"), across(None, 4.0)).is_none());
}

/// A scan hides what is below it, so the colours go above it and multiply.
#[test]
fn flats_of_a_drawing_on_paper_go_above_it() {
    let scan = || paint("scan", block([250, 250, 250, 255], Area::whole(SIZE)));
    let mut layers = canvas(vec![(scan(), None)]);
    let near = id(&layers, "scan");
    let new = layers.add_flats(near, across(None, 40.0)).unwrap();
    let layer = layers.get(new).unwrap();
    assert_eq!((&*order(&layers), layer.blend), ("scan Flats", Blend::Multiply));
    assert!(layer.flats().unwrap().scribbles().below);
    assert!(layers.lines_of(&mut Made::default(), new).unwrap() == *layers.list()[0].pixels().unwrap());
    // With lines above it, it is only a background.
    let mut layers = canvas(vec![(scan(), None), (lines(), None)]);
    let near = id(&layers, "scan");
    layers.add_flats(near, across(None, 40.0)).unwrap();
    assert_eq!(order(&layers), "scan Flats lines");
}

#[test]
fn lines_come_from_what_shows_above_or_from_the_reference() {
    let all =
        vec![(paint("below", block(BLUE, Area::new(0, 0, 9, 9))), None), (flats(strokes([]), Pixels::new(SIZE)), None), (lines(), None)];
    let mut layers = canvas(all);
    let (flats, lines, below) = (id(&layers, "Flats"), id(&layers, "lines"), id(&layers, "below"));
    let read = |layers: &Layers| layers.lines_of(&mut Made::default(), flats);
    let pixels = |layers: &Layers, id| layers.get(id).unwrap().pixels().cloned();
    assert!(read(&layers) == pixels(&layers, lines));
    layers.get_mut(lines).unwrap().shown = false;
    assert!(read(&layers).is_none(), "hidden lines are not followed");
    layers.get_mut(below).unwrap().reference = true;
    assert!(read(&layers) == pixels(&layers, below));
}

#[test]
fn one_layer_for_each_colour_that_shows() {
    let mut pixels = block(RED, Area::new(0, 0, 30, 30));
    pixels.write(Area::new(40, 0, 10, 10), &[BLUE; 100]);
    let used = [RED, [1, 2, 3, 255], BLUE].map(|[r, g, b, _]| across(Some([r, g, b]), 5.0));
    let mut layers = canvas(vec![(Layer { opacity: 0.5, ..flats(strokes(used), pixels) }, None), (lines(), None)]);
    let old = id(&layers, "Flats");
    let (top, removed) = layers.split_flats(old).unwrap();
    assert_eq!(order(&layers), "Flats 1 Flats 3 lines", "one of the colours shows nowhere");
    assert_eq!((layers.get(top).unwrap().opacity, removed.layers().count()), (0.5, 1));
    assert!(*layers.list()[0].pixels().unwrap() == block(RED, Area::new(0, 0, 30, 30)));
    assert!(*layers.list()[1].pixels().unwrap() == block(BLUE, Area::new(40, 0, 10, 10)));
}

#[test]
fn strokes_follow_a_canvas_that_is_mirrored() {
    let mut layers = canvas(vec![(flats(strokes([across(None, 10.0)]), block(RED, Area::new(0, 0, 10, 10))), None)]);
    layers.reshape(&Reshape::Mirror { left_right: true });
    let flats = layers.list()[0].flats().unwrap();
    let xs: Vec<f32> = flats.scribbles().list[0].points.iter().map(|point| point[0]).collect();
    assert_eq!((xs, flats.due().is_none()), (vec![90.0, 10.0], true));
    assert!(*flats.pixels() == block(RED, Area::new(90, 0, 10, 10)));
}
