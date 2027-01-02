//! Every kind of node that Paint has: how it is described, and that it works as it is when it is new.

use std::sync::Arc;

use kiln_layers::Pixels;
use kiln_layers::correction::Correction;
use kiln_nodes::board::Node;
use kiln_nodes::fields::{Fields, Wrong};
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Kind, Takes};
use kiln_nodes::wires::Dot;
use kiln_paint_nodes::forms::{Corrects, PICTURE, Picture};
use kiln_paint_nodes::mask::Mask;
use kiln_paint_nodes::{PICTURE_DOT, correction_of, kinds, saved};
use serde_json::{Value, json};

const SIZE: [u32; 2] = [30, 20];

fn picture() -> Pixels {
    let rows: Vec<[u8; 4]> = (0..SIZE[0] * SIZE[1]).map(|i| [(i % 251) as u8, (i % 30 * 8) as u8, 120, 255]).collect();
    Pixels::from_rows(SIZE, &rows).unwrap()
}

fn node(kind: &Kind, settings: Value) -> Node {
    Node { kind: kind.key.into(), settings: settings.as_object().unwrap().clone(), ..Node::default() }
}

fn run(kind: &'static Kind, settings: Value, picture: Option<Pixels>) -> Vec<Option<Arc<dyn Thing>>> {
    let picture = picture.map(|pixels| (Dot::new(PICTURE_DOT), Arc::new(Picture(pixels)) as Arc<dyn Thing>));
    let asked = Asked::new(kind, node(kind, settings), picture.into_iter().collect());
    (kind.run)(&asked).unwrap_or_else(|why| panic!("{}: {why}", kind.key))
}

fn pixels(made: &Option<Arc<dyn Thing>>) -> &Pixels {
    &made.as_deref().and_then(is::<Picture>).expect("a picture").0
}

fn corrections() -> impl Iterator<Item = &'static Kind> {
    Correction::KINDS.iter().map(|(key, _)| kinds().get(key).unwrap_or_else(|| panic!("no node for {key}")))
}

#[test]
fn the_kinds_are_described_without_mistakes() {
    assert_eq!(kinds().mistakes(), Vec::<String>::new());
    for kind in kinds().all() {
        assert!(kinds().colour(kind.key).is_some(), "the menu does not offer {}", kind.key);
    }
}

/// Kinds that make a picture of another size.
const RESIZES: [&str; 3] = ["resize", "tileset", "repeat"];
/// Those that need nothing, and make nothing of it.
const NEEDS_NOTHING: [&str; 3] = ["switch", "channels_join", "if_picture"];
/// Those that take more than one picture at once, and make nothing of blank ones.
const TAKES_FRAMES: [&str; 1] = ["sprite_sheet"];

/// Blank pictures for all that a node needs, and it makes one as large.
#[test]
fn every_kind_makes_a_picture_as_large_as_the_one_it_gets() {
    let others = [&RESIZES[..], &NEEDS_NOTHING, &TAKES_FRAMES].concat();
    let makes = |kind: &&'static Kind| kind.gives(PICTURE_DOT).is_some() && !others.contains(&kind.key);
    for kind in kinds().all().filter(makes) {
        for size in [SIZE, [1, 1]] {
            let needed = kind.takes.iter().filter(|takes| takes.needed || takes.key == PICTURE_DOT);
            let blank = |takes: &Takes| -> Arc<dyn Thing> {
                let is_mask = !takes.forms.contains(&PICTURE);
                let mask = || Mask::new(size, vec![0; (size[0] * size[1]) as usize]).unwrap();
                if is_mask { Arc::new(mask()) } else { Arc::new(Picture(Pixels::new(size))) }
            };
            let inputs = needed.map(|takes| (Dot::new(takes.key), blank(takes))).collect();
            let made = (kind.run)(&Asked::new(kind, node(kind, json!({})), inputs)).unwrap_or_else(|why| panic!("{}: {why}", kind.key));
            assert!([0, 1].contains(&(made.len() - kind.gives.len())), "{}", kind.key);
            assert_eq!(pixels(&made[0]).size(), if kind.key == "trim" { [1, 1] } else { size }, "{}", kind.key);
        }
        let _ = run(kind, json!({}), Some(picture()));
    }
}

/// A node and a correction layer are saved with the same fields, so that one can become the other.
#[test]
fn the_settings_of_a_correction_are_the_fields_of_its_layer() {
    for kind in corrections() {
        let mut own: Vec<_> = kind.settings.iter().map(|setting| setting.field.key).collect();
        let mut saved: Vec<_> = saved::fields_of(kind.key).unwrap().iter().map(|field| field.key).collect();
        own.sort_unstable();
        saved.sort_unstable();
        assert_eq!(own, saved, "{}", kind.key);
    }
}

#[test]
fn a_correction_reads_back_as_it_was_written() {
    for kind in corrections() {
        let new = correction_of(kind, &node(kind, json!({}))).unwrap();
        assert_eq!(new.key(), kind.key);
        assert_eq!(saved::with(kind.key, saved::write(&new)), Some(new), "{}", kind.key);
    }
    let curves = json!({ "red": [[0.0, 10.0], [255.0, 200.0]] });
    let kind = kinds().get("curves").unwrap();
    let Some(Correction::Curves(bent)) = correction_of(kind, &node(kind, curves)) else { panic!("no curves") };
    assert_eq!(bent[1], [[0.0, 10.0], [255.0, 200.0]]);
}

#[test]
fn a_correction_goes_out_without_a_picture() {
    for kind in corrections() {
        let made = run(kind, json!({}), None);
        assert!(made[0].is_none() && made[1].as_deref().and_then(is::<Corrects>).is_some(), "{}", kind.key);
    }
}

#[test]
fn a_picture_is_corrected_as_by_a_correction_layer() {
    let was = picture();
    for (kind, settings) in [("invert", json!({})), ("posterize", json!({ "steps": 3 })), ("hue", json!({ "turn": 90.0 }))] {
        let kind = kinds().get(kind).unwrap();
        let made = run(kind, settings, Some(was.clone()));
        let map = made[1].as_deref().and_then(is::<Corrects>).unwrap().0.map();
        let right = was.read(was.area()).into_iter().map(|[r, g, b, a]| {
            let [r, g, b] = map.at([r, g, b]);
            [r, g, b, a]
        });
        let now = pixels(&made[0]);
        assert_eq!(now.read(now.area()), right.collect::<Vec<_>>(), "{}", kind.key);
    }
}

#[test]
fn settings_that_do_not_count_are_not_shown() {
    let shown = |settings: Value| {
        let kind = kinds().get("radial_blur").unwrap();
        kind.settings_of(&node(kind, settings)).map(|setting| setting.field.key).collect::<Vec<_>>()
    };
    assert_eq!(shown(json!({})), ["way", "turn"]);
    assert_eq!(shown(json!({ "way": "zoom" })), ["way", "zoom"]);
}

#[test]
fn a_wrong_setting_of_a_correction_is_told_and_the_rest_stays() {
    let item = json!({ "turn": "far", "vivid": 20.0 });
    let mut wrongs: Vec<Wrong> = vec![];
    let mut fields = Fields::new(saved::fields_of("hue").unwrap(), item, "hue", &mut wrongs).unwrap();
    let read = saved::read("hue", &mut fields);
    assert_eq!(read, Some(Correction::Hue { hue: 0.0, vivid: 20.0, bright: 0.0, contrast: 0.0, one_hue: false }));
    assert_eq!(wrongs.len(), 1);
}
