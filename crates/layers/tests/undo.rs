//! Tests of undo: a step keeps a copy of all layers, which shares what did not change.

mod common;

use common::{BLUE, canvas, folder, id, paint};
use kiln_base::blend::{Blend, BlendSpace};
use kiln_layers::few::FewColours;
use kiln_layers::{Area, Edit, Layer, Layers, Made, Pixels, Place, SIDE};
use kiln_undo::{Limit, Undo};

fn start() -> Layers {
    canvas(vec![(paint("Sky", common::busy(1)), None), (paint("Hat", common::busy(2)), Some(2)), (folder("Hero", false), None)])
}

/// A change, and the name its step has.
type Step = (&'static str, fn(&mut Layers));

/// Does all that can be done, one after the other.
fn all_changes() -> Vec<Step> {
    fn layer<'a>(layers: &'a mut Layers, name: &str) -> &'a mut Layer {
        let id = id(layers, name);
        layers.get_mut(id).expect("it is there")
    }
    vec![
        ("Paint on Hat", |layers| layer(layers, "Hat").paint().expect("paint").set([5, 5], BLUE)),
        ("Hide Hat", |layers| layer(layers, "Hat").shown = false),
        ("Show Hat", |layers| layer(layers, "Hat").shown = true),
        ("Opacity of Hat", |layers| layer(layers, "Hat").opacity = 0.5),
        ("Blend mode of Hat", |layers| layer(layers, "Hat").blend = Blend::Screen),
        ("Colour of Hat", |layers| layer(layers, "Hat").tint = Some([1, 2, 3])),
        ("Lock on Hat", |layers| layer(layers, "Hat").keep_alpha = true),
        ("Clip Hat", |layers| layer(layers, "Hat").clipped = true),
        ("Isolate Hero", |layers| layer(layers, "Hero").kind = kiln_layers::Kind::Folder { isolated: true }),
        ("Effects of Hat", |layers| assert!(layer(layers, "Hat").effects.add_outline())),
        ("Add mask on Hat", |layers| assert!(layers.add_mask(id(layers, "Hat"), None))),
        ("Paint on the mask of Hat", |layers| layer(layers, "Hat").mask.as_mut().expect("a mask").pixels.set([5, 5], [0; 4])),
        ("Turn Hat mask off", |layers| layer(layers, "Hat").mask.as_mut().expect("a mask").on = false),
        ("Delete mask on Hat", |layers| layer(layers, "Hat").mask = None),
        ("Move layer", |layers| assert!(layers.shift(id(layers, "Sky"), true))),
        ("New layer: Cloud", |layers| {
            let to = id(layers, "Sky");
            layers.add(paint("Cloud", Pixels::new(common::SIZE)), Place::Above, to).expect("it fits");
        }),
        ("New folder: Folder 1", |layers| assert!(layers.group(&[id(layers, "Cloud")]).is_some())),
        ("Delete Folder 1", |layers| assert!(layers.remove(&[id(layers, "Folder 1")]).is_some())),
        ("Rename to Blue", |layers| layer(layers, "Sky").name = "Blue".into()),
        ("Mix colours as numbers", |layers| layers.space = BlendSpace::Gamma),
        ("Colours of the canvas", |layers| layers.set_colours(FewColours::new(&[[0; 3], [255; 3]], None))),
        ("Delete Blue", |layers| assert!(layers.merge(&mut Made::default(), &layers.shown()).is_some())),
    ]
}

#[test]
fn every_change_goes_back_and_forth_exactly_and_has_a_name() {
    let mut layers = start();
    let mut undo = Undo::new(&layers, Limit { steps: 100, bytes: 1 << 30 });
    let mut states = vec![layers.clone()];
    for (name, change) in all_changes() {
        change(&mut layers);
        assert!(undo.keep_with(&layers, Layers::step_name), "{name}");
        assert_eq!(undo.past().undo_name(), Some(name));
        states.push(layers.clone());
    }
    for state in states.iter().rev().skip(1) {
        assert!(undo.back(&mut layers));
        assert!(layers == *state);
    }
    assert!(!undo.back(&mut layers));
    for state in &states[1..] {
        assert!(undo.forward(&mut layers));
        assert!(layers == *state);
    }
}

#[test]
fn a_step_takes_only_the_squares_that_changed() {
    let mut layers = start();
    let mut undo = Undo::new(&layers, Limit::default());
    let hat = id(&layers, "Hat");
    assert!(layers.why_not(Edit::Paint, hat, false).is_none());
    let pixels = layers.get_mut(hat).and_then(Layer::paint).expect("paint");
    pixels.change(Area::new(70, 70, 5, 5), |part, square| part.rows().for_each(|(_, row)| square[row].fill(BLUE)));
    undo.keep_with(&layers, Layers::step_name);
    let square = SIDE * SIDE * 4;
    assert!((square..square + 4000).contains(&undo.past().bytes()), "{}", undo.past().bytes());
}
