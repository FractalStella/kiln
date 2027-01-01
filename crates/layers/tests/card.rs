//! The graphics card shows the same picture as the processor makes, also when only a part is sent again.

mod common;
#[path = "../../gpu/tests/common/mod.rs"]
mod gpu;

use common::{BLUE, SIZE, busy, canvas, folder, id, paint};
use kiln_base::blend::{Blend, BlendSpace};
use kiln_layers::correction::Correction;
use kiln_layers::effects::{Effects, Glow, Outline, Shadow};
use kiln_layers::few::FewColours;
use kiln_layers::fill::{Fill, Filled};
use kiln_layers::wiggle::Wiggle;
use kiln_layers::{Area, Kind, Layer, Layers, Made, Mask, Pixels, Place, Shown};

/// Fails when the card shows something else than the processor makes. `few` pixels may differ.
fn compare(name: &str, shown: &mut Shown, layers: &Layers, wave: Option<u8>, few: usize) {
    let card = shown.show(layers, wave).expect("it fits on the card").read(gpu::card()).expect("the card gives no pixels");
    let processor = layers.picture(&mut Made::default(), wave);
    gpu::assert_same(name, card.as_chunks().0, &processor.read(processor.area()), few);
}

fn mask(seed: u32) -> Option<Mask> {
    let values: Vec<u8> = (0..SIZE[0] * SIZE[1]).map(|n| ((n % SIZE[0]) * seed + n / SIZE[0]) as u8).collect();
    Mask::from_values(SIZE, &values)
}

fn effects() -> Effects {
    Effects {
        outlines: vec![Outline { colour: BLUE, size: 2 }],
        shadow: Some(Shadow::default()),
        glow: Some(Glow::default()),
        wiggle: None,
    }
}

/// Layers from the bottom to the top, each with the place of its folder in the list.
type List = Vec<(Layer, Option<usize>)>;

/// What a clipped layer can be cut to.
fn bases() -> Vec<(&'static str, List)> {
    let inside = || vec![(paint("in", busy(2)), Some(1))];
    let with = |mut list: Vec<(Layer, Option<usize>)>, layer: Layer| {
        list.push((layer, None));
        list
    };
    let invert = || Layer::new("invert", Kind::Correction(Correction::Invert));
    vec![
        ("paint", vec![(Layer { opacity: 0.6, ..paint("a", busy(2)) }, None)]),
        ("paint with a mask", vec![(Layer { mask: mask(2), ..paint("a", busy(2)) }, None)]),
        ("paint with effects", vec![(Layer { effects: effects(), ..paint("a", busy(2)) }, None)]),
        ("a hidden layer", vec![(Layer { shown: false, ..paint("a", busy(2)) }, None)]),
        ("a fill", vec![(Layer::new("fill", Kind::Fill(Filled::new(Fill::solid([9, 200, 80, 120]), SIZE))), None)]),
        ("a folder", with(inside(), Layer { opacity: 0.6, mask: mask(2), ..folder("f", true) })),
        ("an open folder", with(inside(), Layer { opacity: 0.6, mask: mask(2), ..folder("f", false) })),
        ("a correction", vec![(Layer { mask: mask(3), opacity: 0.6, ..invert() }, None)]),
    ]
}

#[test]
fn every_way_to_put_layers_together() {
    for space in [BlendSpace::Linear, BlendSpace::Gamma] {
        for (name, base) in bases() {
            for blend in [Blend::Normal, Blend::Multiply, Blend::Overlay] {
                let count = base.len();
                let mut list: Vec<_> = base.to_vec();
                let clipped = |name, seed| Layer { clipped: true, ..paint(name, busy(seed)) };
                list.push((Layer { blend, tint: Some([200, 30, 60]), ..clipped("b", 3) }, None));
                list.push((Layer { mask: mask(5), effects: effects(), ..clipped("c", 4) }, None));
                assert_eq!(list.len(), count + 2);
                let mut layers = canvas(list);
                layers.space = space;
                compare(&format!("over {name}, {}", blend.key()), &mut Shown::new(gpu::card()), &layers, None, 0);
            }
        }
    }
}

#[test]
fn a_mask_that_is_the_same_everywhere() {
    for v in [0, 90, 255] {
        let mask = Mask { pixels: Pixels::filled(SIZE, [v, v, v, 255]), on: true };
        let layers = canvas(vec![(paint("a", busy(1)), None), (Layer { mask: Some(mask), ..paint("b", busy(2)) }, None)]);
        compare(&format!("mask of {v}"), &mut Shown::new(gpu::card()), &layers, None, 0);
    }
}

#[test]
fn after_each_change_only_that_is_sent_and_all_is_right() {
    let inner = Layer { effects: effects(), ..paint("a", busy(1)) };
    let mut layers = canvas(vec![
        (paint("low", Pixels::new(SIZE)), None),
        (inner, Some(3)),
        (Layer { mask: mask(3), ..paint("b", busy(2)) }, Some(3)),
        (Layer { effects: effects(), ..folder("f", true) }, None),
    ]);
    let mut shown = Shown::new(gpu::card());
    compare("at first", &mut shown, &layers, None, 0);
    let start = layers.clone();
    for (name, x) in [("low", 2), ("a", 60), ("b", 30), ("low", 90), ("a", 1)] {
        let layer = id(&layers, name);
        let pixels = layers.get_mut(layer).and_then(Layer::paint).expect("it is painted");
        pixels.write(Area::new(x, 20, 9, 30), &[[40, 220, 70, 200]; 270]);
        compare(&format!("painted on {name} at {x}"), &mut shown, &layers, None, 0);
    }
    let b = id(&layers, "b");
    layers.get_mut(b).and_then(|layer| layer.mask.as_mut()).expect("a mask").pixels.write(Area::new(0, 0, 20, 20), &[[0; 4]; 400]);
    compare("painted on a mask", &mut shown, &layers, None, 0);
    layers.get_mut(b).expect("b").blend = Blend::Screen;
    compare("another blend mode", &mut shown, &layers, None, 0);
    compare("all undone", &mut shown, &start, None, 0);
    shown.rest();
    assert_eq!(shown.bytes(), 0);
    compare("after a rest", &mut shown, &layers, None, 0);
}

#[test]
fn layers_that_shake_are_nearly_the_same() {
    let wiggle = Effects { wiggle: Some(Wiggle { amount: 5, size: 24 }), ..effects() };
    let mut layers = canvas(vec![
        (paint("low", busy(3)), None),
        (Layer { effects: wiggle, mask: mask(1), ..paint("a", common::block(BLUE, Area::new(20, 20, 50, 40))) }, None),
        (Layer { clipped: true, ..paint("b", common::block([250, 200, 10, 255], Area::new(30, 10, 20, 60))) }, None),
    ]);
    let mut shown = Shown::new(gpu::card());
    // The processor finds the place that a pixel came from in two steps, and the card exactly.
    let few = (SIZE[0] * SIZE[1] / 20) as usize;
    for wave in 0..3 {
        compare(&format!("copy {wave}"), &mut shown, &layers, Some(wave), few);
    }
    let invert = Layer::new("invert", Kind::Correction(Correction::Invert));
    let a = id(&layers, "a");
    layers.add(Layer { clipped: true, mask: mask(7), ..invert }, Place::Above, a).expect("it fits");
    compare("a mask that bends without a picture", &mut shown, &layers, Some(1), few);
    layers.set_colours(FewColours::new(&[[0; 3], [255; 3], [10, 40, 220]], None));
    compare("few colours", &mut shown, &layers, Some(1), few);
}

#[test]
fn a_canvas_that_is_too_large_is_not_shown() {
    let size = [gpu::card().largest() + 1, 8];
    assert!(Shown::new(gpu::card()).show(&Layers::blank(size, [255; 4]), None).is_none());
}
