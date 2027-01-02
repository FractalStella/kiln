//! Tests of flats layers in a drawing: their file, what two people did to them, and their steps.

mod common;

use common::{BLUE, RED, entries, flats, id, opened, simple, text, with_text};
use kiln_layers::{Kind, Layer, Layers, Place};
use kiln_nodes::id::Id;
use kiln_paint::file::{Saved, from_entries};
use kiln_paint::merge::{Answers, merge};
use kiln_paint::{Drawing, Painting};
use serde_json::json;

const GREEN: [u8; 3] = [0, 200, 0];

fn with_flats(is_made: bool) -> Layers {
    let mut layers = simple();
    let top = layers.list()[1].id;
    layers.add(flats("Flats", RED, is_made), Place::Below, top).unwrap();
    layers
}

fn layer_in(drawing: &Drawing, canvas: Id) -> &Layer {
    let layers = &drawing.canvases[&canvas];
    layers.get(id(layers, "Flats")).unwrap()
}

/// The same drawing with other strokes, whose picture is there and blue.
fn scribbled(base: &Drawing, canvas: Id, ink: [u8; 3]) -> Drawing {
    let mut drawing = base.clone();
    let layers = drawing.canvases.get_mut(&canvas).unwrap();
    let flats_id = id(layers, "Flats");
    let other = flats("", ink, true);
    layers.set_scribbles(flats_id, other.flats().unwrap().scribbles().as_ref().clone());
    let now = layers.get(flats_id).unwrap().flats().unwrap().scribbles().clone();
    layers.show_flats(flats_id, &now, Some(&common::block(BLUE, [50, 50])));
    drawing
}

#[test]
fn strokes_come_back_exactly_and_so_does_what_is_due() {
    for is_made in [true, false] {
        let (drawing, canvas) = Drawing::new("Hero", with_flats(is_made));
        let again = opened(&entries(&drawing));
        assert!(again == drawing);
        let (before, after) = (layer_in(&drawing, canvas).flats().unwrap(), layer_in(&again, canvas).flats().unwrap());
        assert!(after.pixels() == before.pixels());
        assert_eq!(after.due().is_none(), is_made);
    }
}

#[test]
fn a_stroke_without_a_point_is_left_out_and_told() {
    let (drawing, canvas) = Drawing::new("Hero", with_flats(true));
    let file = entries(&drawing);
    let mut broken = text(&file);
    let layers = broken["canvases"][0]["layers"].as_array_mut().unwrap();
    let own = layers.iter_mut().find(|layer| layer["kind"] == "flats").unwrap();
    own["flats"]["scribbles"][0]["points"] = json!([]);
    let read = from_entries(with_text(&file, &broken), None, &Saved::default()).unwrap();
    assert!(!read.wrongs.is_empty());
    assert_eq!(layer_in(&read.drawing, canvas).flats().unwrap().scribbles().list.len(), 1);
    assert!(opened(&entries(&read.drawing)) == read.drawing);
}

/// The picture follows from the strokes, so nobody is asked about it.
#[test]
fn merged_strokes_have_the_picture_of_their_own_side() {
    let (base, canvas) = Drawing::new("Hero", with_flats(true));
    let mine = scribbled(&base, canvas, GREEN);
    let mut theirs = base.clone();
    let layers = theirs.canvases.get_mut(&canvas).unwrap();
    layers.get_mut(id(layers, "Flats")).unwrap().opacity = 0.5;
    for (mine, theirs) in [(&mine, &theirs), (&theirs, &mine)] {
        let merged = merge(&base, mine, theirs, &Answers::default()).unwrap();
        assert!(merged.questions.is_empty());
        let layer = layer_in(&merged.drawing, canvas);
        let flats = layer.flats().unwrap();
        assert_eq!((layer.opacity, flats.scribbles().colours()), (0.5, vec![GREEN]));
        assert!(flats.due().is_none() && *flats.pixels() == common::block(BLUE, [50, 50]));
    }
}

#[test]
fn one_layer_for_each_colour_is_a_step_and_the_old_one_is_in_the_bin() {
    let mut painting = Painting::new(with_flats(true));
    let flats = id(painting.layers(), "Flats");
    let top = painting.split_flats(flats).unwrap();
    assert!(painting.layers().get(flats).is_none() && matches!(painting.layers().get(top).unwrap().kind, Kind::Paint(_)));
    assert!(painting.split_flats(top).is_none(), "it is no flats layer");
    assert_eq!(&*painting.take_step().unwrap().name, "One layer for each colour");
    assert_eq!(painting.bring_back(), Some(flats));
    assert!(painting.layers().get(flats).unwrap().flats().is_some() && painting.layers().get(top).is_some());
}

/// Somebody changed the lines and had the colours made again: the strokes are the same and the picture is not.
#[test]
fn a_picture_that_followed_new_lines_is_kept_and_two_are_made_again() {
    let (base, canvas) = Drawing::new("Hero", with_flats(true));
    let followed = |corner| {
        let mut drawing = base.clone();
        let layers = drawing.canvases.get_mut(&canvas).unwrap();
        let flats = id(layers, "Flats");
        let now = layers.get(flats).unwrap().flats().unwrap().scribbles().clone();
        layers.show_flats(flats, &now, Some(&common::block(BLUE, corner)));
        drawing
    };
    let (one, two) = (followed([50, 50]), followed([70, 20]));
    for (mine, theirs) in [(&one, &base), (&base, &one)] {
        let merged = merge(&base, mine, theirs, &Answers::default()).unwrap();
        let flats = layer_in(&merged.drawing, canvas).flats().unwrap();
        assert!(flats.due().is_none() && *flats.pixels() == common::block(BLUE, [50, 50]));
    }
    let merged = merge(&base, &one, &two, &Answers::default()).unwrap();
    assert!(merged.questions.is_empty() && layer_in(&merged.drawing, canvas).flats().unwrap().due().is_some());
}
