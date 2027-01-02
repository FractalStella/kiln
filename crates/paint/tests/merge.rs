//! Tests of two people who changed the same drawing: each row of what was agreed on.

mod common;

use common::{BLUE, RED, SIZE, block, entries, from_palette, id, opened, paint, received, simple, stroke, text, with_text};
use kiln_layers::few::FewColours;
use kiln_layers::{Kind, Layers, Pixels, Place};
use kiln_nodes::id::Id;
use kiln_paint::merge::{Answer, Answers, Merged, merge, merge_entries};
use kiln_paint::{Drawing, On, Painting};
use serde_json::json;

const GREEN: [u8; 3] = [8, 200, 8];

/// A drawing with one canvas, and who changes it.
fn start() -> (Drawing, Id) {
    Drawing::new("Hero", simple())
}

/// The drawing after one of them changed the layers of the canvas.
fn changed(base: &Drawing, canvas: Id, change: impl FnOnce(&mut Layers)) -> Drawing {
    let mut drawing = base.clone();
    change(drawing.canvases.get_mut(&canvas).unwrap());
    drawing
}

/// After one of them painted a line on a layer.
fn painted(base: &Drawing, canvas: Id, place: usize, colour: [u8; 3], y: f32) -> Drawing {
    changed(base, canvas, |layers| {
        let on = On { layer: layers.list()[place].id, mask: false };
        let mut painting = Painting::new(layers.clone());
        stroke(&mut painting, on, colour, y).unwrap();
        *layers = painting.layers().clone();
    })
}

/// Merges, checks that the result can be saved and opened, and that the other one gets the same.
#[track_caller]
fn merged(base: &Drawing, mine: &Drawing, theirs: &Drawing, answers: &Answers) -> Merged {
    let merged = merge(base, mine, theirs, answers).unwrap();
    assert!(opened(&entries(&merged.drawing)) == merged.drawing);
    if answers.is_empty() && merged.questions.is_empty() {
        let other = merge(base, theirs, mine, answers).unwrap();
        assert!(other.questions.is_empty());
        assert_eq!(other.drawing.canvases.keys().collect::<Vec<_>>(), merged.drawing.canvases.keys().collect::<Vec<_>>());
    }
    merged
}

fn pixels(drawing: &Drawing, canvas: Id, place: usize) -> &Pixels {
    drawing.canvases[&canvas].list()[place].pixels().unwrap()
}

/// The same answer to all that is asked.
fn all(merged: &Merged, answer: Answer) -> Answers {
    merged.questions.iter().map(|question| (question.place.clone(), answer)).collect()
}

#[test]
fn different_layers_and_canvases_come_together() {
    let (base, canvas) = start();
    let mut mine = painted(&base, canvas, 0, BLUE, 30.0);
    let theirs = painted(&base, canvas, 1, GREEN, 60.0);
    let second = mine.add("Second", [500, 0], simple());
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty() && both.told.is_empty(), "{:?} {:?}", both.questions, both.told);
    assert!(pixels(&both.drawing, canvas, 0) == pixels(&mine, canvas, 0));
    assert!(pixels(&both.drawing, canvas, 1) == pixels(&theirs, canvas, 1));
    assert!(both.drawing.canvases[&second] == mine.canvases[&second]);
}

#[test]
fn settings_and_paint_of_one_layer_come_together() {
    let (base, canvas) = start();
    let mine = painted(&base, canvas, 1, BLUE, 30.0);
    let theirs = changed(&base, canvas, |layers| {
        let top = layers.list()[1].id;
        let layer = layers.get_mut(top).unwrap();
        (layer.opacity, layer.name) = (0.5, "Hair".into());
    });
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty());
    let layer = &both.drawing.canvases[&canvas].list()[1];
    assert_eq!((layer.opacity, &*layer.name), (0.5, "Hair"));
    assert!(layer.pixels() == mine.canvases[&canvas].list()[1].pixels());
}

#[test]
fn a_layer_that_both_painted_is_asked_about() {
    let (base, canvas) = start();
    let mine = painted(&base, canvas, 1, BLUE, 30.0);
    let theirs = painted(&base, canvas, 1, GREEN, 60.0);
    let asked = merged(&base, &mine, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    assert!(asked.questions[0].can_both && asked.questions[0].says.contains("Layer 1"), "{:?}", asked.questions);
    assert!(pixels(&asked.drawing, canvas, 1) == pixels(&mine, canvas, 1), "mine, until it is answered");
    let picked = merged(&base, &mine, &theirs, &all(&asked, Answer::Theirs));
    assert!(pixels(&picked.drawing, canvas, 1) == pixels(&theirs, canvas, 1));
    let two = merged(&base, &mine, &theirs, &all(&asked, Answer::Both));
    assert_eq!(two.questions, asked.questions, "it can be answered anew");
    let list = two.drawing.canvases[&canvas].list();
    assert_eq!(list.iter().map(|layer| &*layer.name).collect::<Vec<_>>(), ["Background", "Layer 1", "Layer 1 (theirs)"]);
    assert!(pixels(&two.drawing, canvas, 1) == pixels(&mine, canvas, 1) && pixels(&two.drawing, canvas, 2) == pixels(&theirs, canvas, 1));
}

#[test]
fn the_same_setting_is_asked_about() {
    let (base, canvas) = start();
    let with = |opacity| {
        changed(&base, canvas, |layers| {
            let top = layers.list()[1].id;
            layers.get_mut(top).unwrap().opacity = opacity;
        })
    };
    let (mine, theirs) = (with(0.25), with(0.75));
    let asked = merged(&base, &mine, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1);
    assert!(!asked.questions[0].can_both);
    assert!(asked.drawing == mine);
    assert!(merged(&base, &mine, &theirs, &all(&asked, Answer::Theirs)).drawing == theirs);
    // The same change by both is nothing to ask.
    assert!(merged(&base, &mine, &mine, &Answers::new()).questions.is_empty());
}

#[test]
fn a_layer_that_one_deleted_and_the_other_painted_stays() {
    let (base, canvas) = start();
    let mine = changed(&base, canvas, |layers| {
        let top = layers.list()[1].id;
        layers.remove(&[top]).unwrap();
    });
    let theirs = painted(&base, canvas, 1, BLUE, 30.0);
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty());
    assert!(both.told.iter().any(|told| told.contains("Layer 1") && told.contains("stays")), "{:?}", both.told);
    assert!(pixels(&both.drawing, canvas, 1) == pixels(&theirs, canvas, 1));
    // One that nobody else touched goes.
    assert_eq!(merged(&base, &mine, &base, &Answers::new()).drawing.canvases[&canvas].list().len(), 1);
}

#[test]
fn a_canvas_of_another_size_is_asked_about_as_a_whole() {
    let (base, canvas) = start();
    let mine = painted(&base, canvas, 1, BLUE, 30.0);
    let mut theirs = base.clone();
    theirs.canvases.insert(canvas, Layers::blank([300, 200], [255; 4]));
    let asked = merged(&base, &mine, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    assert!(asked.drawing.canvases[&canvas] == mine.canvases[&canvas]);
    let picked = merged(&base, &mine, &theirs, &all(&asked, Answer::Theirs));
    assert!(picked.drawing.canvases[&canvas] == theirs.canvases[&canvas]);
    // When nobody changed anything else on it, there is nothing to ask.
    let only = merged(&base, &base, &theirs, &Answers::new());
    assert!(only.questions.is_empty() && only.drawing.canvases[&canvas].size() == [300, 200]);
}

/// A canvas with white, red and black, the only colours there are.
fn few() -> (Drawing, Id, [Id; 3]) {
    let mut layers = simple();
    layers.set_colours(FewColours::new(&[[255; 3], RED, [0; 3]], None));
    let ids: Vec<Id> = layers.colours().unwrap().list().iter().map(|own| own.id).collect();
    let (drawing, canvas) = Drawing::new("Few", layers);
    (drawing, canvas, ids.try_into().unwrap())
}

fn recoloured(base: &Drawing, canvas: Id, change: impl FnOnce(&FewColours) -> Option<FewColours>) -> Drawing {
    changed(base, canvas, |layers| {
        let colours = change(layers.colours().unwrap());
        assert!(colours.is_some());
        layers.set_colours(colours);
    })
}

fn looks(drawing: &Drawing, canvas: Id) -> Vec<[u8; 3]> {
    drawing.canvases[&canvas].colours().unwrap().list().iter().map(|own| own.colour).collect()
}

#[test]
fn new_paint_follows_a_colour_that_the_other_changed() {
    let (base, canvas, [_, red, _]) = few();
    let mine = recoloured(&base, canvas, |few| few.with_colour(red, BLUE)?.with_new([9; 3]));
    let theirs = recoloured(&base, canvas, |few| few.with_new(GREEN));
    let theirs = painted(&theirs, canvas, 0, RED, 70.0);
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty(), "{:?}", both.questions);
    let looks = looks(&both.drawing, canvas);
    assert!(looks[1] == BLUE && looks.contains(&[9; 3]) && looks.contains(&GREEN), "{looks:?}");
    assert!(!both.drawing.canvases[&canvas].used_colours().iter().any(|(colour, _)| *colour == RED));
    assert_eq!(pixels(&both.drawing, canvas, 0).get([60, 70]), [20, 60, 210, 255]);
}

#[test]
fn the_same_colour_is_asked_about_once() {
    let (base, canvas, [.., black]) = few();
    let mine = recoloured(&base, canvas, |few| few.with_colour(black, [50; 3]));
    let theirs = recoloured(&base, canvas, |few| few.with_colour(black, [90; 3]));
    let asked = merged(&base, &mine, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    assert!(asked.questions[0].says.contains("#323232") && asked.questions[0].says.contains("#5a5a5a"), "{:?}", asked.questions);
    assert_eq!(looks(&asked.drawing, canvas)[2], [50; 3]);
    let picked = merged(&base, &mine, &theirs, &all(&asked, Answer::Theirs));
    assert_eq!(looks(&picked.drawing, canvas)[2], [90; 3]);
}

#[test]
fn a_colour_that_one_took_out_is_no_paint_of_theirs() {
    let (base, canvas, [_, red, _]) = few();
    let mine = recoloured(&base, canvas, |few| few.without(red));
    let theirs = painted(&base, canvas, 1, [0; 3], 50.0);
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty(), "{:?}", both.questions);
    assert_eq!(pixels(&both.drawing, canvas, 1).get([60, 50]), [0, 0, 0, 255]);
    assert!(!looks(&both.drawing, canvas).contains(&RED));
}

#[test]
fn few_colours_that_only_one_has_count_as_a_whole() {
    let (base, canvas, [_, red, _]) = few();
    let off = changed(&base, canvas, |layers| layers.set_colours(None));
    let theirs = recoloured(&base, canvas, |few| few.with_colour(red, BLUE));
    let asked = merged(&base, &off, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    assert!(asked.drawing.canvases[&canvas].colours().is_none());
    assert_eq!(pixels(&asked.drawing, canvas, 1).get([15, 15]), [200, 30, 20, 255]);
    let picked = merged(&base, &off, &theirs, &all(&asked, Answer::Theirs));
    assert!(picked.drawing.canvases[&canvas] == theirs.canvases[&canvas]);
    // Both turned them on, each in their own way.
    let asked = merged(&off, &base, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    assert!(asked.drawing.canvases[&canvas] == base.canvases[&canvas]);
    // When only one of them did, there is nothing to ask.
    let only = merged(&off, &off, &theirs, &Answers::new());
    assert!(only.questions.is_empty() && only.drawing.canvases[&canvas] == theirs.canvases[&canvas]);
}

/// The canvas of `few` with its colours from a palette node.
fn follows(base: &Drawing, canvas: Id) -> Drawing {
    changed(base, canvas, |layers| {
        let mut painting = Painting::new(layers.clone());
        let own = layers.colours().unwrap().list().to_vec();
        painting.wire_palette(&from_palette());
        painting.receive_palette(Some(&own), 1);
        *layers = painting.layers().clone();
    })
}

#[test]
fn the_wire_of_a_palette_comes_together_with_paint() {
    let (base, canvas, _) = few();
    let (mine, theirs) = (follows(&base, canvas), painted(&base, canvas, 0, RED, 70.0));
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty(), "{:?}", both.questions);
    let layers = &both.drawing.canvases[&canvas];
    assert!(layers.palette == mine.canvases[&canvas].palette && layers.palette.is_some());
    assert!(pixels(&both.drawing, canvas, 0) == pixels(&theirs, canvas, 0));
}

#[test]
fn two_palettes_for_one_canvas_are_asked_about() {
    let (base, canvas, _) = few();
    let (mine, theirs) = (follows(&base, canvas), follows(&base, canvas));
    let asked = merged(&base, &mine, &theirs, &Answers::new());
    assert!(!asked.questions.is_empty());
    assert!(asked.drawing.canvases[&canvas].palette == mine.canvases[&canvas].palette);
    let picked = merged(&base, &mine, &theirs, &all(&asked, Answer::Theirs));
    assert!(picked.drawing.canvases[&canvas].palette == theirs.canvases[&canvas].palette);
}

#[test]
fn a_palette_that_one_cut_and_the_other_changed_goes_with_its_colours() {
    let (base, canvas, [_, red, _]) = few();
    let base = follows(&base, canvas);
    let cut = changed(&base, canvas, |layers| {
        let mut painting = Painting::new(layers.clone());
        painting.lose_palette().unwrap();
        *layers = painting.layers().clone();
    });
    let theirs = changed(&base, canvas, |layers| {
        let colours = layers.colours().unwrap().with_colour(red, BLUE);
        layers.set_colours(colours);
    });
    let asked = merged(&base, &cut, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    let mine = &asked.drawing.canvases[&canvas];
    assert!(mine.colours().is_none() && mine.palette.is_none());
    let picked = merged(&base, &cut, &theirs, &all(&asked, Answer::Theirs));
    assert!(picked.drawing.canvases[&canvas] == theirs.canvases[&canvas]);
}

#[test]
fn the_palette_and_the_places_of_layers_come_together() {
    let (mut base, canvas) = start();
    let names = ["a", "b", "c"];
    let layers = base.canvases.get_mut(&canvas).unwrap();
    for name in names {
        let top = layers.list().last().unwrap().id;
        layers.add(paint(name, block(RED, [5, 5])), Place::Above, top).unwrap();
    }
    let mut mine = changed(&base, canvas, |layers| {
        let (a, c) = (id(layers, "a"), id(layers, "c"));
        assert!(layers.move_to(&[a], Place::Above, c));
    });
    mine.palette = vec![RED];
    let theirs = changed(&base, canvas, |layers| {
        let b = id(layers, "b");
        layers.add(paint("new", Pixels::new(SIZE)), Place::Above, b).unwrap();
    });
    let both = merged(&base, &mine, &theirs, &Answers::new());
    assert!(both.questions.is_empty(), "{:?}", both.questions);
    assert_eq!(both.drawing.palette, [RED]);
    let list: Vec<_> = both.drawing.canvases[&canvas].list().iter().map(|layer| &*layer.name).collect();
    assert_eq!(list, ["Background", "Layer 1", "b", "new", "c", "a"]);
}

/// The layer of `wired` lies so far to the right.
fn moved(base: &Drawing, canvas: Id, by: f32) -> Drawing {
    changed(base, canvas, |layers| {
        let hero = id(layers, "Hero");
        let Kind::Received(received) = &layers.get(hero).unwrap().kind else { panic!("it is one") };
        let lies = received.lies().moved(|[x, y]| [x + by, y]);
        layers.place_received(hero, lies);
    })
}

/// A drawing with a layer that a wire brings.
fn wired() -> (Drawing, Id) {
    let mut layers = simple();
    let (top, hero) = (layers.list()[1].id, received("Hero"));
    let hero = layers.add(hero, Place::Above, top).unwrap();
    layers.receive(hero, Some(block(BLUE, [5, 5])), None);
    Drawing::new("Hero", layers)
}

#[test]
fn where_a_received_layer_lies_is_one_thing() {
    let (base, canvas) = wired();
    let (mine, theirs) = (moved(&base, canvas, 10.0), moved(&base, canvas, 20.0));
    let asked = merged(&base, &mine, &theirs, &Answers::new());
    assert_eq!(asked.questions.len(), 1, "{:?}", asked.questions);
    let both = merged(&base, &mine, &theirs, &all(&asked, Answer::Theirs));
    assert!(both.drawing.canvases[&canvas] == theirs.canvases[&canvas]);
    let faint = changed(&base, canvas, |layers| layers.get_mut(id(layers, "Hero")).unwrap().opacity = 0.5);
    let both = merged(&base, &mine, &faint, &Answers::new());
    assert!(both.questions.is_empty(), "{:?}", both.questions);
    assert!(both.drawing.canvases[&canvas] == moved(&faint, canvas, 10.0).canvases[&canvas]);
}

#[test]
fn a_received_layer_that_one_made_their_own_and_the_other_moved_opens() {
    let (base, canvas) = wired();
    let mine = changed(&base, canvas, |layers| assert!(layers.to_paint(id(layers, "Hero"))));
    let theirs = moved(&base, canvas, 10.0);
    let asked = merge(&base, &mine, &theirs, &Answers::new()).unwrap();
    for answer in [Answer::Mine, Answer::Theirs] {
        let both = merge(&base, &mine, &theirs, &all(&asked, answer)).unwrap();
        assert!(opened(&entries(&both.drawing)) == both.drawing);
    }
}

#[test]
fn files_come_together_only_when_all_are_whole() {
    let (base, canvas) = start();
    let (mine, theirs) = (painted(&base, canvas, 0, BLUE, 30.0), painted(&base, canvas, 1, GREEN, 60.0));
    let [base_file, mine_file, theirs_file] = [&base, &mine, &theirs].map(entries);
    let (both, clashes, told) = merge_entries(&base_file, &mine_file, &theirs_file).unwrap();
    assert!(clashes.is_empty() && told.is_empty());
    assert!(opened(&both) == merge(&base, &mine, &theirs, &Answers::new()).unwrap().drawing);
    let mut broken = text(&theirs_file);
    broken["canvases"][0]["size"] = json!("large");
    assert!(merge_entries(&base_file, &mine_file, &with_text(&theirs_file, &broken)).is_none());
    let another = entries(&start().0);
    assert!(merge_entries(&base_file, &mine_file, &another).is_none(), "another drawing");
}
