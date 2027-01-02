//! Tests of canvases with few colours.

mod common;

use std::collections::BTreeSet;

use common::{BLUE, RED, SIZE, block, busy, canvas, id, paint, picture};
use kiln_layers::few::{FewColours, Own};
use kiln_layers::fill::{Fill, Filled};
use kiln_layers::machines::{MACHINES, Machine};
use kiln_layers::{Area, Kind, Layer, Place};

const LIST: [[u8; 3]; 4] = [[0, 0, 0], [255, 255, 255], [200, 20, 10], [10, 40, 220]];

fn few() -> FewColours {
    FewColours::new(&LIST, None).expect("there are some")
}

fn colours(few: &FewColours) -> Vec<[u8; 3]> {
    few.list().iter().map(|own| own.colour).collect()
}

#[test]
fn no_two_are_the_same() {
    assert_eq!(colours(&FewColours::new(&[LIST[0], LIST[1], LIST[0]], None).expect("there are some")), LIST[..2]);
    assert!(FewColours::new(&[], None).is_none());
    let few = few();
    assert!(few.with_new(LIST[2]).is_none());
    // One that gets the colour of another one gets the one beside it.
    let red = few.list()[2].id;
    let changed = few.with_colour(red, LIST[3]).expect("it is there");
    let [r, g, b] = colours(&changed)[2];
    assert!([r, g, b] != LIST[3] && r.abs_diff(10) + g.abs_diff(40) + b.abs_diff(220) == 1, "{r} {g} {b}");
    let ids: BTreeSet<_> = changed.list().iter().map(|own| own.id).collect();
    assert_eq!(ids.len(), 4);
    let twice: Vec<Own> = few.list().iter().chain(few.list()).copied().collect();
    assert_eq!(FewColours::from_list(&twice, None), Some(few));
}

#[test]
fn the_palette_changes_by_id() {
    let few = few();
    let ids: Vec<_> = few.list().iter().map(|own| own.id).collect();
    assert_eq!(few.without(ids[1]).map(|few| colours(&few)), Some(vec![LIST[0], LIST[2], LIST[3]]));
    assert_eq!(few.with_moved(ids[0], 2).map(|few| colours(&few)), Some(vec![LIST[1], LIST[2], LIST[0], LIST[3]]));
    assert!(few.with_moved(ids[0], 0).is_none() && few.with_moved(ids[0], 4).is_none());
    let longer = few.with_new([9, 9, 9]).expect("it is new");
    assert_eq!(longer.list()[..4], few.list()[..]);
    let one = FewColours::new(&LIST[..1], None).expect("there is one");
    assert!(one.without(one.list()[0].id).is_none(), "the last one stays");
}

#[test]
fn every_pixel_is_one_of_them_and_follows_it() {
    let filled = Layer::new("fill", Kind::Fill(Filled::new(Fill::solid([190, 30, 10, 255]), SIZE)));
    let mut layers = canvas(vec![(filled, None), (paint("a", busy(1)), None)]);
    let few = few();
    layers.set_colours(Some(few.clone()));
    let only = |layers: &kiln_layers::Layers, list: &[[u8; 3]]| layers.used_colours().iter().all(|(colour, _)| list.contains(colour));
    assert!(only(&layers, &LIST));
    let before = layers.used_colours();
    let count = |used: &[([u8; 3], usize)], colour| used.iter().find(|(own, _)| *own == colour).map_or(0, |(_, count)| *count);

    // Two change places, all at once.
    let swapped = few.with_all(&[LIST[3], LIST[1], LIST[2], LIST[0]]).expect("there are some");
    layers.set_colours(Some(swapped.clone()));
    let after = layers.used_colours();
    assert_eq!(count(&after, LIST[0]), count(&before, LIST[3]));
    assert_eq!(count(&after, LIST[3]), count(&before, LIST[0]));
    assert_eq!(count(&after, LIST[2]), count(&before, LIST[2]));

    // One that goes leaves its pixels to the nearest.
    layers.set_colours(swapped.without(swapped.list()[2].id));
    assert_eq!(count(&layers.used_colours(), LIST[2]), 0);
    let new = paint("new", block([180, 200, 190, 255], Area::new(0, 0, 9, 9)));
    let over = id(&layers, "a");
    let new = layers.add(new, Place::Above, over).expect("it fits");
    assert_eq!(layers.get(new).and_then(Layer::pixels).map(|pixels| pixels.get([2, 2])), Some([255; 4]));
}

#[test]
fn a_stroke_keeps_the_colour_of_the_brush() {
    let near = FewColours::new(&[[100, 100, 100], [102, 102, 102]], None).expect("there are some");
    let area = Area::new(0, 0, 1, 1);
    let snapped = |ink: &[[u8; 3]]| {
        let mut pixels = block([101, 101, 102, 200], area);
        near.snap_stroke(&mut pixels, area, ink);
        pixels.get([0, 0])
    };
    assert_eq!(snapped(&[]), [102, 102, 102, 200]);
    assert_eq!(snapped(&[[100, 100, 100]]), [100, 100, 100, 200]);
    assert_eq!(snapped(&[[7, 7, 7]]), [102, 102, 102, 200], "not one of the canvas");
}

#[test]
fn a_picture_from_outside_follows_what_a_colour_became() {
    let few = few();
    let changed = few.with_colour(few.list()[2].id, [0, 250, 0]).expect("it is there");
    let taken = changed.take_in(&block([190, 30, 20, 255], Area::new(0, 0, 4, 4)));
    assert_eq!(taken.get([1, 1]), [0, 250, 0, 255]);
    assert_eq!(changed.take_in(&block(BLUE, Area::new(0, 0, 4, 4))).get([1, 1]), BLUE);
}

#[test]
fn old_consoles_show_only_what_they_can() {
    for machine in &MACHINES {
        assert_eq!(Machine::from_key(machine.key).map(|found| found.name), Some(machine.name));
        let mut layers = canvas(vec![(paint("a", busy(1)), None), (paint("b", busy(2)), None)]);
        let few = layers.colours_on(machine, &[]).expect("there are some");
        assert!(few.list().len() <= machine.colours, "{}", machine.name);
        assert!(few.list().iter().all(|own| machine.shows(own.colour) == own.colour), "{}", machine.name);
        layers.set_colours(Some(few));
        let used: Vec<_> = picture(&layers).used_pixels().into_iter().collect();
        assert!(used.iter().all(|(pixel, _)| pixel[3] == 255), "{}: nothing is half clear", machine.name);
        let problems = machine.problems([8, 16], &used);
        assert!(problems.iter().all(|problem| !problem.contains("colour")), "{}: {problems:?}", machine.name);
    }
    let boy = Machine::from_key("game_boy").expect("it is known");
    assert_eq!(boy.problems([300, 201], &[(RED, 5), (BLUE, 1)]).len(), 3);
}

#[test]
fn an_empty_canvas_gets_the_palette() {
    let layers = canvas(vec![(paint("a", kiln_layers::Pixels::new(SIZE)), None)]);
    let snes = Machine::from_key("snes").expect("it is known");
    let few = layers.colours_on(snes, &LIST).expect("there are some");
    assert_eq!(few.list().len(), 4);
}

#[test]
fn a_layer_that_is_brought_back_follows_the_palette() {
    let mut layers =
        canvas(vec![(paint("a", block(RED, Area::new(0, 0, 9, 9))), None), (paint("b", block(RED, Area::new(0, 0, 9, 9))), None)]);
    let few = few();
    layers.set_colours(Some(few.clone()));
    let b = id(&layers, "b");
    let removed = layers.remove(&[b]).expect("one is left");
    layers.set_colours(few.with_colour(few.list()[2].id, [0, 250, 0]));
    assert_eq!(layers.bring_back(&removed), Some(b));
    assert_eq!(layers.get(b).and_then(Layer::pixels).map(|pixels| pixels.get([1, 1])), Some([0, 250, 0, 255]));
}

/// A palette as a wire brings it.
fn palette(colours: &[[u8; 3]]) -> Vec<Own> {
    FewColours::new(colours, None).expect("there are some").list().to_vec()
}

#[test]
fn a_canvas_with_all_colours_takes_those_of_a_palette() {
    let mut layers = canvas(vec![(paint("a", block([190, 30, 20, 255], Area::new(0, 0, 9, 9))), None)]);
    let mut own = palette(&LIST);
    layers.take_palette(&own, true);
    let pixel = |layers: &kiln_layers::Layers| layers.get(id(layers, "a")).and_then(Layer::pixels).map(|pixels| pixels.get([1, 1]));
    assert_eq!(pixel(&layers), Some([200, 20, 10, 255]), "the nearest one");
    own[2].colour = [0, 250, 0];
    layers.take_palette(&own, false);
    assert_eq!(pixel(&layers), Some([0, 250, 0, 255]));
    assert_eq!(layers.colours().map(|few| few.list().to_vec()), Some(own));
}

#[test]
fn a_canvas_with_all_colours_goes_by_how_the_palette_began() {
    let mut layers = canvas(vec![(paint("a", block([190, 30, 20, 255], Area::new(0, 0, 9, 9))), None)]);
    let mut own = palette(&LIST);
    own[2].colour = [0, 250, 0];
    layers.take_palette(&own, true);
    assert_eq!(layers.used_colours(), [([0, 250, 0], 81)]);
}

#[test]
fn few_colours_become_those_of_the_palette_by_their_place() {
    let mut layers = canvas(vec![(paint("a", block([200, 20, 10, 255], Area::new(0, 0, 9, 9))), None)]);
    layers.set_colours(Some(few()));
    layers.take_palette(&palette(&[[1, 1, 1], [2, 2, 2], [3, 3, 3], [4, 4, 4]]), true);
    assert_eq!(layers.used_colours(), [([3, 3, 3], 81)], "the third one becomes the third one");
}

#[test]
fn a_palette_takes_no_paint_away() {
    let red = LIST[2];
    let mut layers = canvas(vec![(paint("a", block([200, 20, 10, 255], Area::new(0, 0, 9, 9))), None)]);
    let own = palette(&LIST);
    layers.take_palette(&own, true);
    // Without blue, which nothing uses, and without red.
    layers.take_palette(&own[..2], false);
    let left = layers.colours().map(|few| colours(few));
    assert_eq!(left, Some(vec![LIST[0], LIST[1], red]), "what is on the canvas stays, at the end");
    assert_eq!(layers.used_colours(), [(red, 81)]);
}

#[test]
fn what_changed_is_told_with_what_it_was() {
    let few = few();
    let changed = few.with_colour(few.list()[1].id, [250, 250, 250]).expect("it is there");
    assert_eq!(few.changes(&changed), [[[255; 3], [250; 3]]]);
    assert!(few.changes(&few).is_empty());
}

#[test]
fn a_fill_layer_is_filled_in_colours_that_the_canvas_has() {
    let fill = Layer::new("fill", Kind::Fill(Filled::new(Fill::solid(RED), SIZE)));
    let mut layers = canvas(vec![(fill, None), (paint("a", busy(1)), None)]);
    let (own, other) = (id(&layers, "fill"), id(&layers, "a"));
    let set = |layers: &mut kiln_layers::Layers| {
        assert!(layers.set_fill(own, Fill::solid([12, 41, 219, 255])) && !layers.set_fill(other, Fill::solid(RED)));
        layers.get(own).unwrap().pixels().unwrap().read(Area::new(0, 0, 1, 1))[0]
    };
    assert_eq!(set(&mut layers), [12, 41, 219, 255]);
    layers.set_colours(Some(few()));
    assert_eq!(set(&mut layers), BLUE);
}
