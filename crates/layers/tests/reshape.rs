//! Tests of changes to a whole canvas, and of moving layers with all that is on them.

mod common;

use common::{BLUE, RED, SIZE, block, busy, canvas, folder, id, paint};
use kiln_layers::few::FewColours;
use kiln_layers::received::{Lies, Received};
use kiln_layers::{Area, Kind, Layer, Layers, Mask, Pixels, Place, Reshape};
use kiln_nodes::board::Place as Board;
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, WHOLE};
use std::collections::BTreeSet;

const WIDE: i32 = SIZE[0] as i32;
const HIGH: i32 = SIZE[1] as i32;

/// A canvas with a layer that has a mask, and with guides.
fn full() -> Layers {
    let mut top = paint("top", busy(1));
    top.mask = Some(Mask { pixels: busy(2).map(|[r, ..]| [r, r, r, 255]), on: true });
    let mut layers = canvas(vec![(paint("low", busy(3)), None), (top, None)]);
    layers.guides.list_mut(true).push(30.0);
    layers.guides.list_mut(false).push(10.0);
    layers
}

fn pixels(layers: &Layers, name: &str) -> Pixels {
    layers.get(id(layers, name)).unwrap().pixels().unwrap().clone()
}

#[test]
fn turning_and_mirroring_go_back_exactly() {
    let was = full();
    let quarter = |clockwise| Reshape::Quarter { clockwise };
    let mirror = |left_right| Reshape::Mirror { left_right };
    for way in [vec![quarter(true); 4], vec![quarter(true), quarter(false)], vec![mirror(true); 2], vec![mirror(false); 2]] {
        let mut layers = was.clone();
        way.iter().for_each(|how| layers.reshape(how));
        assert!(layers == was, "{way:?}");
    }
}

#[test]
fn a_quarter_turn_takes_pixels_masks_and_guides_along() {
    let was = full();
    let mut layers = was.clone();
    layers.reshape(&Reshape::Quarter { clockwise: true });
    assert_eq!(layers.size(), [SIZE[1], SIZE[0]]);
    // What was at the upper left is at the upper right.
    assert_eq!(pixels(&layers, "top").get([HIGH - 1 - 7, 3]), pixels(&was, "top").get([3, 7]));
    let mask = |layers: &Layers, at| layers.get(id(layers, "top")).unwrap().mask.as_ref().unwrap().pixels.get(at);
    assert_eq!(mask(&layers, [HIGH - 1 - 7, 3]), mask(&was, [3, 7]));
    assert_eq!((layers.guides.list(true), layers.guides.list(false)), (&vec![HIGH as f32 - 10.0], &vec![30.0]));
}

#[test]
fn a_frame_cuts_and_gives_room() {
    let was = full();
    let mut layers = was.clone();
    layers.reshape(&Reshape::Frame(Area::new(-10, 20, WIDE, 30)));
    assert_eq!(layers.size(), [SIZE[0], 30]);
    let top = pixels(&layers, "top");
    assert_eq!((top.get([0, 0]), top.get([15, 5])), ([0; 4], pixels(&was, "top").get([5, 25])));
    let mask = layers.get(id(&layers, "top")).unwrap().mask.as_ref().unwrap().pixels.get([0, 0]);
    assert_eq!(mask, [255; 4], "new room is not hidden");
    assert_eq!((layers.guides.list(true), layers.guides.list(false)), (&vec![40.0], &vec![]), "one guide is not on it any more");
    layers.reshape(&Reshape::Frame(Area::new(0, 0, 0, 5)));
    assert_eq!(layers.size(), [SIZE[0], 30], "nothing would be left");
}

#[test]
fn hard_pixels_stay_hard_and_few_colours_stay_few() {
    let mut layers = canvas(vec![(paint("one", block(RED, Area::new(0, 0, 50, 40))), None)]);
    let (w, h) = (SIZE[0] * 2, SIZE[1] * 2);
    layers.reshape(&Reshape::Size { size: [w, h], smooth: false });
    let drawn = pixels(&layers, "one");
    assert!(drawn.read(Area::new(0, 0, 100, 80)).iter().all(|pixel| *pixel == RED) && drawn.drawn() == Area::new(0, 0, 100, 80));
    let own = |[r, g, b, _]: [u8; 4]| [r, g, b];
    let mut both = block(RED, Area::new(0, 0, 50, 80));
    both.write(Area::new(50, 0, 50, 80), &[BLUE; 4000]);
    let mut layers = canvas(vec![(paint("one", both), None)]);
    layers.set_colours(FewColours::new(&[own(RED), own(BLUE)], None));
    layers.reshape(&Reshape::Size { size: [33, 27], smooth: true });
    assert!(pixels(&layers, "one").used_pixels().keys().all(|pixel| [own(RED), own(BLUE)].contains(&own(*pixel))));
}

#[test]
fn a_folder_is_moved_with_all_that_is_in_it() {
    let inside = paint("inside", block(RED, Area::new(10, 10, 10, 10)));
    let beside = paint("beside", block(BLUE, Area::new(10, 10, 10, 10)));
    let mut layers = canvas(vec![(inside, Some(1)), (folder("folder", false), None), (beside, None)]);
    let all = [id(&layers, "folder"), id(&layers, "inside")];
    layers.move_by(&all, [5, -4]);
    assert_eq!(pixels(&layers, "inside").drawn(), Area::new(15, 6, 10, 10), "once, though it was named twice");
    assert_eq!(pixels(&layers, "beside").drawn(), Area::new(10, 10, 10, 10));
}

#[test]
fn a_layer_that_was_deleted_before_fits_the_new_canvas() {
    let mut layers = canvas(vec![(paint("low", busy(1)), None), (paint("top", busy(2)), None)]);
    let removed = layers.remove(&[id(&layers, "top")]).unwrap();
    layers.reshape(&Reshape::Frame(Area::new(0, 0, 40, 200)));
    layers.bring_back(&removed);
    let top = pixels(&layers, "top");
    assert_eq!((top.size(), top.get([30, 70]), top.get([30, 150])), ([40, 200], busy(2).get([30, 70]), [0; 4]));
    assert!(layers.list().iter().all(|layer| !matches!(&layer.kind, Kind::Paint(pixels) if pixels.size() != layers.size())));
}

#[test]
fn layers_go_back_to_where_they_were_and_the_others_stay_as_they_are() {
    let mut layers = canvas(vec![(paint("one", busy(1)), None), (paint("two", busy(2)), None)]);
    let was = layers.clone();
    let (one, two) = (id(&layers, "one"), id(&layers, "two"));
    layers.move_by(&[one], [90, 0]);
    layers.get_mut(two).unwrap().opacity = 0.5;
    layers.back_to(&was, &[one]);
    assert!(pixels(&layers, "one") == busy(1), "also what had gone over the edge");
    assert_eq!(layers.get(two).unwrap().opacity, 0.5);
}

#[test]
fn a_wired_layer_fits_a_canvas_that_gets_its_old_size_back() {
    let from = From { place: Board::canvas(Id::random(), Id::random()), dot: Dot::new(WHOLE) };
    let old = canvas(vec![(paint("low", busy(1)), None)]);
    let mut now = old.clone();
    now.reshape(&Reshape::Frame(Area::new(0, 0, 40, 40)));
    let wired = Layer { from: Some(from), ..Layer::new("wired", Kind::Received(Received::new(Lies::waiting([40, 40]), [40, 40]))) };
    now.add(wired, Place::Above, id(&now, "low")).unwrap();
    let mut back = old.clone();
    back.keep_wires(&now, &BTreeSet::new());
    assert_eq!(back.get(id(&back, "wired")).unwrap().pixels().unwrap().size(), SIZE);
}
