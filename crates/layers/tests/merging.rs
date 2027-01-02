//! Tests of making one layer of several: the picture stays the same.

mod common;

use common::{SIZE, busy, canvas, folder, id, order, paint, picture};
use kiln_base::blend::Blend;
use kiln_layers::correction::Correction;
use kiln_layers::effects::{Effects, Glow};
use kiln_layers::fill::{Fill, Filled};
use kiln_layers::{Kind, Layer, Layers, Made, Mask, Pixels};

/// How far two pictures are apart at most: a merged layer is rounded to bytes once more.
fn apart(a: &Pixels, b: &Pixels) -> u8 {
    let pairs = a.read(a.area()).into_iter().zip(b.read(b.area()));
    // The less a pixel shows, the less its colour counts.
    let far = |(a, b): ([u8; 4], [u8; 4])| {
        let seen = |p: [u8; 4]| [p[0], p[1], p[2], 255].map(|v| (u16::from(v) * u16::from(p[3]) / 255) as u8);
        seen(a).iter().zip(seen(b)).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0)
    };
    pairs.map(far).max().unwrap_or(0)
}

fn mask() -> Mask {
    let values: Vec<u8> = (0..SIZE[0] * SIZE[1]).map(|n| (n % SIZE[0] * 2) as u8).collect();
    Mask::from_values(SIZE, &values).expect("one for each place")
}

/// Much at once: a picture, a folder with effects in it, a correction, and a layer above.
fn much() -> Layers {
    let glow = Effects { glow: Some(Glow::default()), ..Effects::default() };
    canvas(vec![
        (paint("low", busy(1)), None),
        (Layer { mask: Some(mask()), ..paint("a", busy(2)) }, Some(4)),
        (Layer { effects: glow, opacity: 0.7, ..paint("b", busy(3)) }, Some(4)),
        (Layer::new("invert", Kind::Correction(Correction::Invert)), Some(4)),
        (Layer { opacity: 0.8, ..folder("f", true) }, None),
        (Layer { blend: Blend::Multiply, ..paint("top", busy(4)) }, None),
    ])
}

#[test]
fn all_that_shows_becomes_one() {
    let mut layers = much();
    let before = picture(&layers);
    let shown = layers.shown();
    let (low, removed) = layers.merge(&mut Made::default(), &shown).expect("it can be merged");
    assert_eq!((order(&layers), id(&layers, "low")), ("low".into(), low));
    assert!(apart(&picture(&layers), &before) <= 1);
    assert_eq!(removed.layers().count(), 5);
}

#[test]
fn some_in_a_folder_leave_it_as_it_is() {
    let mut layers = much();
    let before = picture(&layers);
    let ids = ["a", "b"].map(|name| id(&layers, name));
    layers.merge(&mut Made::default(), &ids).expect("it can be merged");
    assert_eq!(order(&layers), "low f/a f/invert f top");
    assert!(layers.get(ids[0]).is_some_and(|layer| layer.mask.is_none() && layer.opacity == 1.0));
    assert!(apart(&picture(&layers), &before) <= 1);
}

#[test]
fn a_folder_that_is_merged_with_others_goes() {
    let mut layers = much();
    let before = picture(&layers);
    let ids = ["a", "b", "invert", "top"].map(|name| id(&layers, name));
    let whole = layers.clone();
    let (_, removed) = layers.merge(&mut Made::default(), &ids).expect("it can be merged");
    assert_eq!(order(&layers), "low a");
    // The top one multiplied all below it, and now only what it was merged with.
    assert!(apart(&picture(&layers), &before) > 1);
    layers.bring_back(&removed);
    // The folder is back with what was in it, but the lowest layer stays what it became.
    assert_eq!((order(&layers), whole.list().len()), ("low a f/b f/invert f top".into(), 6));
    assert!(layers.get(id(&layers, "f")).is_some_and(|folder| folder.opacity == 0.8));
}

#[test]
fn clipped_layers_stay_clipped() {
    let clipped = |name, seed| Layer { clipped: true, ..paint(name, busy(seed)) };
    let mut layers = canvas(vec![(paint("low", busy(1)), None), (clipped("a", 2), None), (clipped("b", 3), None)]);
    let before = picture(&layers);
    let ids = ["a", "b"].map(|name| id(&layers, name));
    let (a, _) = layers.merge(&mut Made::default(), &ids).expect("it can be merged");
    assert!(layers.get(a).is_some_and(|layer| layer.clipped));
    assert!(apart(&picture(&layers), &before) <= 1);
    assert!(!layers.get(a).and_then(Layer::pixels).expect("it has paint").is_empty());
}

#[test]
fn what_cannot_be_merged_says_why() {
    let mut layers = much();
    let [low, a, invert, f, top] = ["low", "a", "invert", "f", "top"].map(|name| id(&layers, name));
    assert!(layers.merge_why_not(&[low]).is_some() && layers.merge_why_not(&[invert, f]).is_some());
    assert!(layers.merge_why_not(&[low, invert]).is_none());
    assert!(layers.below(top).is_err_and(|why| why.contains("folder is below")));
    assert!(layers.below(low).is_err() && layers.below(a).is_err() && layers.below(f).is_err());
    assert_eq!(layers.below(id(&layers, "b")), Ok(a));
    layers.get_mut(low).expect("low").lock_pixels = true;
    assert!(layers.merge_why_not(&[low, top]).is_some_and(|why| why.contains("locked")));
    let before = layers.clone();
    assert!(layers.merge(&mut Made::default(), &[low, top]).is_none() && layers == before);
}

#[test]
fn a_folder_becomes_a_layer_that_looks_the_same() {
    let mut layers = much();
    let before = picture(&layers);
    let f = id(&layers, "f");
    let (new, removed) = layers.folder_to_layer(&mut Made::default(), f).expect("it is a folder");
    assert_eq!(order(&layers), "low f top");
    assert!(layers.get(new).is_some_and(|layer| layer.opacity == 0.8 && layer.pixels().is_some()));
    assert!(apart(&picture(&layers), &before) <= 1);
    assert_eq!(removed.layers().count(), 4);
    assert!(layers.folder_to_layer(&mut Made::default(), new).is_none());
}

#[test]
fn a_mask_becomes_part_of_the_paint() {
    let mut layers = much();
    let before = picture(&layers);
    let [a, invert] = ["a", "invert"].map(|name| id(&layers, name));
    assert!(layers.apply_mask(a) && !layers.apply_mask(a));
    assert!(layers.get(a).is_some_and(|layer| layer.mask.is_none()));
    assert!(apart(&picture(&layers), &before) <= 1);
    layers.add_mask(invert, None);
    assert!(!layers.apply_mask(invert), "it says where the correction is");
    assert!(layers.get(invert).is_some_and(|layer| layer.mask.is_some()));
}

#[test]
fn effects_become_part_of_the_paint() {
    let mut layers = much();
    let before = picture(&layers);
    let [b, f] = ["b", "f"].map(|name| id(&layers, name));
    layers.get_mut(b).expect("b").tint = Some([20, 90, 200]);
    let tinted = picture(&layers);
    assert!(tinted != before);
    assert!(layers.apply_effects(b) && !layers.apply_effects(b) && !layers.apply_effects(f));
    assert!(layers.get(b).is_some_and(|layer| layer.tint.is_none() && layer.opacity == 0.7 && !layer.effects.is_drawn()));
    assert!(apart(&picture(&layers), &tinted) <= 1);
}

#[test]
fn what_has_no_mask_or_no_effects_stays_as_it_is() {
    let fill = Layer::new("fill", Kind::Fill(Filled::new(Fill::solid([9, 9, 9, 255]), SIZE)));
    let mut layers = canvas(vec![(fill, None)]);
    let (before, fill) = (layers.clone(), id(&layers, "fill"));
    assert!(!layers.apply_mask(fill) && !layers.apply_effects(fill) && layers == before);
}

#[test]
fn a_mask_alone_is_white_where_the_layer_shows() {
    let layers = canvas(vec![(Layer { mask: Some(mask()), ..paint("a", busy(1)) }, None), (paint("b", busy(2)), None)]);
    let own = id(&layers, "a");
    let alone = picture(&layers.mask_alone(own).expect("it has one"));
    let seen: Vec<u8> = alone.read(alone.area()).iter().map(|pixel| pixel[0]).collect();
    let wanted = (0..SIZE[0] * SIZE[1]).map(|n| (n % SIZE[0] * 2) as u8);
    assert!(seen.iter().zip(wanted).all(|(seen, wanted)| seen.abs_diff(wanted) <= 1));
    assert!(layers.mask_alone(own).unwrap() == layers.mask_alone(own).unwrap(), "the same layers each time");
    assert!(layers.mask_alone(id(&layers, "b")).is_none());
}
